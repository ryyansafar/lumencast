#!/usr/bin/env python3
"""Checks that the editor keeps working while its window is in the background.

Starts its own editor (a fresh data folder, its own control port, never the editor you have
open), lets it run with the main window shown, then hides that window through the test hook
(LUMENCAST_TEST_HIDE_AFTER / LUMENCAST_TEST_HIDE) and measures again:

  * how long control commands take to answer (`status`, `blackout on/off`, a snapshot),
  * the projector output window's frame rate (from `status`: "output P1 60 fps"),
  * the editor's CPU use.

Then it quits that editor and deletes its temp folder.

    scripts/background-check.py                      # minimise the editor window
    scripts/background-check.py --mode cover         # cover it with another app's window (macOS,
                                                     # needs swiftc; the output stays on top)
    scripts/background-check.py --mode offscreen     # move it off screen
    scripts/background-check.py --mode hide          # hide it completely
    scripts/background-check.py --no-output          # no output window (3D room only)
    scripts/background-check.py --release            # use the release build
    scripts/background-check.py --people-mask        # also run "Don't light people" on simulated
                                                     # people and check the mask keeps updating

Exit status 0 when every check passed, 1 otherwise. Needs a desktop session (it opens windows)
and Python 3 (standard library only).
"""

import argparse
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# A reply slower than this while hidden fails the check (a GO must feel instant).
MAX_REPLY_S = 0.5
# The output may lose this share of its shown frame rate while the editor is hidden.
MAX_FPS_DROP = 0.2


def request(port, line, timeout=12.0):
    """Sends one command line and returns (seconds, reply text)."""
    start = time.monotonic()
    with socket.create_connection(("127.0.0.1", port), timeout=timeout) as s:
        s.settimeout(timeout)
        s.sendall((line + "\n").encode())
        buf = b""
        while not (buf == b".\n" or buf.endswith(b"\n.\n")):
            chunk = s.recv(65536)
            if not chunk:
                break
            buf += chunk
    lines = [l[1:] if l.startswith("..") else l for l in buf.decode().splitlines() if l != "."]
    return time.monotonic() - start, "\n".join(lines)


# A window from another app covering the main screen for the seconds given (--mode cover).
COVER_SWIFT = r"""
import AppKit
let seconds = Double(CommandLine.arguments[1]) ?? 30
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let frame = NSScreen.main!.frame
let w = NSWindow(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: false)
w.backgroundColor = NSColor.darkGray
w.level = .normal
w.makeKeyAndOrderFront(nil)
app.activate(ignoringOtherApps: true)
DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { app.terminate(nil) }
app.run()
"""


def start_cover(tmp, seconds):
    """Compiles and starts the cover window; returns its process."""
    src, exe = os.path.join(tmp, "cover.swift"), os.path.join(tmp, "cover")
    with open(src, "w") as f:
        f.write(COVER_SWIFT)
    subprocess.run(["swiftc", "-O", src, "-o", exe], check=True, capture_output=True)
    return subprocess.Popen([exe, str(seconds)])


def port_in_use(port):
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=0.5):
            return True
    except OSError:
        return False


def cpu_percent(pid, seconds):
    """Average CPU use of `pid` over `seconds` (sampled with ps)."""
    samples = []
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        out = subprocess.run(["ps", "-o", "%cpu=", "-p", str(pid)], capture_output=True, text=True).stdout
        if out.strip():
            samples.append(float(out.strip()))
        time.sleep(0.5)
    return sum(samples) / len(samples) if samples else float("nan")


def measure(port, pid, samples, shot):
    """Reply times, output frame rate and CPU in the current window state."""
    times, fps, window, ui_fps, mask = [], None, "?", None, None
    errors = []
    for _ in range(samples):
        try:
            t, reply = request(port, "status")
        except OSError as e:
            errors.append(f"status: {e}")
            times.append((float("inf"), "status"))
            continue
        times.append((t, "status"))
        if reply.startswith("error"):
            errors.append(reply)
        m = re.search(r"output P\d+ (\d+) fps", reply)
        fps = int(m.group(1)) if m else None
        m = re.search(r"editor window (\w+) \((\d+) fps\)", reply)
        if m:
            window, ui_fps = m.group(1), int(m.group(2))
        m = re.search(r"people mask P\d+ (\w+)[^,]*, (\d+) masks/s, ([\d.]+) ms", reply)
        if m:
            mask = (m.group(1), int(m.group(2)), float(m.group(3)))
        time.sleep(0.1)
    for line in ["blackout on", "blackout off", f"snapshot 1 {shot}"]:
        try:
            t, reply = request(port, line)
            times.append((t, line.split()[0]))
            if reply.startswith("error"):
                errors.append(f"{line}: {reply}")
        except OSError as e:
            errors.append(f"{line}: {e}")
            times.append((float("inf"), line.split()[0]))
    cpu = cpu_percent(pid, 3.0)
    return {"times": times, "fps": fps, "ui_fps": ui_fps, "window": window, "cpu": cpu, "errors": errors,
            "mask": mask}


def show(label, r):
    t = sorted(r["times"])
    p50, (worst, worst_cmd) = t[len(t) // 2][0], t[-1]
    fps = "-" if r["fps"] is None else f"{r['fps']} fps"
    ui = "-" if r["ui_fps"] is None else f"{r['ui_fps']} fps"
    print(f"{label:8} window={r['window']:9} reply p50={p50 * 1000:7.1f} ms  worst={worst * 1000:8.1f} ms ({worst_cmd})"
          f"  editor ui={ui:8}  output={fps:8}  cpu={r['cpu']:5.1f} %")
    if r["mask"]:
        state, rate, cost = r["mask"]
        print(f"         people mask: {state}, {rate} masks/s, {cost:.2f} ms per mask")
    for e in r["errors"]:
        print(f"         error: {e}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--mode", choices=["minimise", "hide", "offscreen", "cover"], default="minimise")
    ap.add_argument("--no-output", action="store_true", help="no output window (projector set to 3D room only)")
    ap.add_argument("--release", action="store_true", help="build and run the release build")
    ap.add_argument("--no-build", action="store_true", help="use the binaries already built")
    ap.add_argument("--port", type=int, default=7895, help="control port for this editor (default 7895)")
    ap.add_argument("--hide-after", type=float, default=12.0, help="seconds before the window is hidden")
    ap.add_argument("--samples", type=int, default=15, help="status requests per phase")
    ap.add_argument("--people-mask", action="store_true",
                    help="simulated people, a virtual camera at P1 and Don't light people on")
    ap.add_argument("--through-models", action="store_true",
                    help="with --people-mask: the virtual camera's pictures go through the real segmentation model")
    args = ap.parse_args()

    if port_in_use(args.port):
        sys.exit(f"port {args.port} is in use; pick another with --port (this script never talks to "
                 "an editor it did not start)")
    profile = "release" if args.release else "debug"
    if not args.no_build:
        cmd = ["cargo", "build", "-p", "lumencast-app", "-p", "lumencast-cli"] + (["--release"] if args.release else [])
        subprocess.run(cmd, cwd=ROOT, check=True)
    bins = os.path.join(ROOT, "target", profile)
    editor, cli = os.path.join(bins, "lumencast"), os.path.join(bins, "lumencast-cli")

    tmp = tempfile.mkdtemp(prefix="lumencast-bg-check-")
    proc = cover = None
    try:
        show_file = os.path.join(tmp, "show.ron")
        subprocess.run([cli, "new", show_file], check=True, capture_output=True)
        if args.no_output:
            subprocess.run([cli, "exec", show_file, "output 1 room"], check=True, capture_output=True)
        if args.people_mask:
            for line in ["simulate on 3 walk", "simulate at-projector 1", "people-mask 1 on"]:
                subprocess.run([cli, "exec", show_file, line], check=True, capture_output=True)
            if args.through_models:
                with open(show_file) as f:
                    text = f.read()
                with open(show_file, "w") as f:
                    f.write(text.replace("through_models: false", "through_models: true"))
        env = dict(os.environ,
                   LUMENCAST_DATA_DIR=os.path.join(tmp, "data"),
                   LUMENCAST_CONTROL_PORT=str(args.port),
                   LUMENCAST_TEST_HIDE_AFTER=str(args.hide_after),
                   LUMENCAST_TEST_HIDE=args.mode)
        if args.mode == "cover":
            del env["LUMENCAST_TEST_HIDE_AFTER"], env["LUMENCAST_TEST_HIDE"]
        started = time.monotonic()
        proc = subprocess.Popen([editor, show_file], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        print(f"editor pid {proc.pid}, control port {args.port}, hides ({args.mode}) after {args.hide_after:.0f} s")
        while True:
            if proc.poll() is not None:
                sys.exit("the editor quit before it answered")
            if time.monotonic() - started > 90:
                sys.exit("the editor did not answer within 90 s")
            try:
                request(args.port, "status", timeout=2)
                break
            except OSError:
                time.sleep(0.5)
        time.sleep(3)  # the output window opens and settles
        shown = measure(args.port, proc.pid, args.samples, os.path.join(tmp, "shown.png"))
        wait = args.hide_after + 3 - (time.monotonic() - started)
        if wait < 0:
            print("warning: the shown phase ran past --hide-after; raise it for a clean measurement")
        time.sleep(max(wait - 3, 0) if args.mode == "cover" else max(wait, 0))
        if args.mode == "cover":
            cover = start_cover(tmp, 60)
            time.sleep(3)
        hidden = measure(args.port, proc.pid, args.samples, os.path.join(tmp, "hidden.png"))
        show("shown", shown)
        show("hidden", hidden)

        failed = []
        if shown["window"] == hidden["window"]:
            print(f"note: the window state did not change ({hidden['window']}); a hidden window or a locked "
                  "screen may not report it")
        if hidden["errors"]:
            failed.append("commands failed while hidden")
        if max(t for t, _ in hidden["times"]) > MAX_REPLY_S:
            failed.append(f"a reply took over {MAX_REPLY_S * 1000:.0f} ms while hidden")
        if not args.no_output:
            if not shown["fps"] or not hidden["fps"]:
                failed.append("no output frame rate reported")
            # A locked screen does not pace frames; compare with at most the usual 60 Hz.
            elif hidden["fps"] < min(shown["fps"], 60) * (1 - MAX_FPS_DROP):
                failed.append(f"the output slowed from {shown['fps']} to {hidden['fps']} fps while hidden")
        if args.people_mask:
            if not shown["mask"] or not hidden["mask"]:
                failed.append("no people mask in the status")
            # The mask keeps up with whatever the output draws (and works) while hidden.
            elif hidden["mask"][0] != "working" or (hidden["fps"] and hidden["mask"][1] < hidden["fps"] * 0.8):
                failed.append(f"the people mask slowed or stopped while hidden: {shown['mask']} -> {hidden['mask']}")
        for f in failed:
            print(f"FAIL: {f}")
        if not failed:
            print("PASS")
        return 1 if failed else 0
    finally:
        if cover and cover.poll() is None:
            cover.kill()
            cover.wait()
        if proc and proc.poll() is None:
            proc.send_signal(signal.SIGTERM)
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
