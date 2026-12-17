# Persona review round 4 — SIMULATION-DRIVEN functional testing (2026-12-17)

New this round: you don't just read screenshots — you **run the app and drive the simulation**, then look at what it actually renders. You are the SAME persona you played in rounds 1-3. No relationship with the makers, no reason to be nice. A feature that looks right in a doc but misbehaves when you run simulated people through it is NOT working.

## How you run it (headless, invisible, your own instance)
A prebuilt app and CLI already exist — do NOT compile anything (`cargo build` is banned; it would blow the disk and you share one binary).
- App binary: `/Users/rybosafar/projmap/target/Lumencast.app/Contents/MacOS/lumencast`
- CLI: `/Users/rybosafar/projmap/target/release/lumencast-cli`

Each persona gets its OWN data dir, OWN control port, and runs the editor **offscreen** so no window appears on the user's screen:
```
mkdir -p /tmp/lumencast-r4/<you>
LUMENCAST_DATA_DIR=/tmp/lumencast-r4/<you> \
LUMENCAST_CONTROL_PORT=<your port> \
LUMENCAST_TEST_HIDE=offscreen LUMENCAST_TEST_HIDE_AFTER=0 \
"/Users/rybosafar/projmap/target/Lumencast.app/Contents/MacOS/lumencast" \
  /tmp/lumencast-r4/<you>/show.ron >/tmp/lumencast-r4/<you>/log.txt 2>&1 &
```
Make the project first with `lumencast-cli new /tmp/lumencast-r4/<you>/show.ron`. Give it ~4 s to boot, then drive it:
```
B=/Users/rybosafar/projmap/target/release/lumencast-cli
$B send --addr 127.0.0.1:<port> "status"
$B send --addr 127.0.0.1:<port> "<command>"
$B send --addr 127.0.0.1:<port> "snapshot 1 /tmp/lumencast-r4/<you>/shot1.png"
```
Then **Read the PNG** and judge it with your own eyes. Snapshot often — before/after each change. `snapshot <projector-id|room> <abs.png> [guides]`.

### Hard rules
- NEVER use port 7878 (the founder's live editor). Use only YOUR assigned port.
- Do NOT modify anything under `/Users/rybosafar/projmap` except your own review file `design/reviews/round4/<you>.md`. Do NOT commit. Do NOT `cargo build`/`clean`.
- KILL your instance when done: `kill` the PID you backgrounded (save `$!`), and `rm -rf /tmp/lumencast-r4/<you>`.
- This is SIMULATION only — no real camera, wall, projector, mic, phone or two real people. Say so where it limits a verdict. Never claim something works on real hardware.

## Simulation commands you'll use
- `simulate on [1..6] [motion]` — motions: `mixed walk stand wave touch crouch jump turn`. `simulate off` removes the sim people AND the sim camera (use this to force a **camera-lost** event).
- `simulate at-projector 1` — adds a virtual camera at the projector's lens; while simulating it's the default camera (so the people effects "see" the sim people). Do this before snapshotting people effects.
- `people` lists who the cameras see. `status` and `list` report the whole state.

## Feature commands (verify against `help` / guide; report any that error unexpectedly)
- Drawable wall / spray: FIRST make the surface follow drawing with `source <S> drawing` (a bare `fx <S> ...` errors with "surface N does not follow people" until you do). Then `fx <S> brush-style spray`, `fx <S> spread <v>`, `fx <S> palette on`, `fx <S> palette colors #fff #000 #f22 ...`, `fx <S> drips on`. `clear`/save.
- Don't light people: `people-mask 1 on`, `grow`/`feather`/black|dim, `people-mask 1 ignore-projection on`, `people-hold <s>`.
- Shadow outline: `shadow-outline 1 on|style glow|neon|contours|sparks|echo`.
- Soft edges: `soft-edges <S> on|width|...`.
- Music events: `events on`, `events osc <host> <port>`, `zone add <name> floor x0 z0 x1 z1`, `events test`. Note the port-9000 Health/status warning when the sensor bus is on 9000.
- Blackout, cues, lock: whatever the control port allows (some Show/lock actions are GUI-only — note that as a limit).

## Your tasks (do them AS your persona, think aloud, tie confusions to what you saw)
1. Set up and RUN your persona's core workflow with simulated people, and snapshot the result. Does it actually render what you expect?
2. Try to break it: too many/zero people, switch things mid-run, `simulate off` to drop the camera, bad inputs, two features at once.
3. **Camera-loss (everyone with a mask):** mask on + `simulate at-projector 1` + `simulate on 3`, snapshot (people blacked out). Then `simulate off`; snapshot at ~0.3 s (mask should still HOLD) and again at ~2.5 s (mask should have faded off, show lit). Report whether the new hold-then-fade behaves (hold ~0.6 s, then ~1 s fade).
4. Report what a beginner/your-persona would hit.

## Write your review → `design/reviews/round4/<you>.md`
Sections: 1) what you ran (commands + which snapshots), 2) per-feature functional PASS / PARTIAL / FAIL with the snapshot as evidence, 3) bugs & surprises (numbered), 4) does the simulation convince you the feature works, and what still needs a REAL wall, 5) rubric scores vs round 3, 6) top 3 fixes before this is production-ready, 7) one blunt line to a friend.

Report back a 10-line summary: your verdict, the biggest thing that actually worked in simulation, the worst bug you hit, and the single biggest risk that simulation can't cover.
