# Round 4 — Diego (VJ) — simulation-driven functional test

Persona: Diego, VJ. I want crowd + music reactivity I can map into Ableton/Resolume over
OSC, and a kill switch I can trust mid-set. I run my own gear, I always bring a backup, and
I don't believe a feature until I've watched it misbehave. This round I actually ran the app
headless on port **7911** (data dir `/tmp/lumencast-r4/diego`) and drove simulated people
through it, then looked at the pixels.

No real hardware here: no wall, no projector, no camera, no mic, no phone, no crowd. Every
verdict below is "in simulation" unless I say otherwise.

---

## 1. What I ran (commands + snapshots)

Setup: `lumencast-cli new show.ron`; launched `Lumencast.app` offscreen
(`LUMENCAST_TEST_HIDE=offscreen`) on control port 7911; drove it with
`lumencast-cli send --addr 127.0.0.1:7911 "<cmd>"`.

Core music-events workflow:
- `events on`; `events osc 127.0.0.1 9000` then moved to `9001` (see port clash below).
- `zone add dancefloor floor -1 0 1 2`; `zone add stage floor -1 2 1 4`.
- Stood up a UDP sink on 9001 and ran `events test` → captured the full message set.
- `simulate at-projector 1`; `simulate on 3 walk` → captured **live** zone enter/leave/count
  OSC as the walkers crossed zones. Decoded the OSC args.
- Snapshots: `00_baseline.png` (test card), `10_silhouette.png` (people effect),
  `11_room.png` (3D room).

People-mask / camera-loss (task 3):
- `source 1 pattern`/`pattern 1 solid`/`color 1 .1 .9 1` (lit cyan content so mask holes show).
- `people-mask 1 on`; `grow 20`; `simulate at-projector 1`; `simulate on 3 stand`.
- Snapshots: `20_mask_on.png` (bodies blacked out), `30_before.png` (re-run), then
  `simulate off` and a timed burst: `21_mask_hold.png` (t+0.19s), `22_mask_faded.png`
  (t+2.68s), `31_a..f.png` (t+0.23 → 3.22s), and a `people-hold 3` retest
  `40/41/42_hold3_*.png`.

Break tests (task 2): `blackout on/off` (`50_blackout.png`); `simulate on 10` / `on 0`;
`events osc …99999` / `…0`; `zone add bad floor 0 0`; zero-area zone; `zone remove ghost`;
`events channel 99`. Cues: `cue-record 1 drop`/`cues`/`go`. Two features at once:
`shadow-outline 1 on`/`style neon` over the people-mask with `simulate on 3 wave`
(`60_shadow.png`).

---

## 2. Per-feature functional verdicts

| Feature | Verdict | Evidence |
|---|---|---|
| **Music events — OSC out** | **PASS** | Live walkers fired `/lumencast/person/enter`, `/count`, `/first`, and crucially `/lumencast/zone/dancefloor/enter`+`/count`, `/zone/stage/enter`+`/count`, and matching `/leave` as they crossed zones. Captured 50 packets in one 25 s run. This is exactly the hook I'd map to music. |
| `events test` | **PASS** | Sent one of every message: person enter/leave, count, first, empty, zone enter/count/leave. |
| **Zones (floor, room metres)** | **PASS** | Two floor zones; enter/leave/count fire per zone with person-id and count ints (`/zone/stage/enter [14]`, `/zone/stage/count [0]`). |
| OSC message args | **PARTIAL** | `/person/enter`/`leave` carry an id; `/people` carries `[4.0]`; but `/lumencast/count` came through with **no int arg** while `/people` carries the value — two ways to read the same count, one empty (#3). |
| **Port-9000 clash warning** | **PARTIAL** | Warning string exists verbatim: *"Music events are being sent to port 9000, which Lumencast's own sensor input is also using — your music app won't receive them. Change the events port or the sensor port."* With events on 9000, `lsof` shows the process bound **only** on control TCP 7911 and an ephemeral OSC sender socket — **nothing on UDP 9000 / ws:9101**, i.e. the sensor/remote-control input bus is genuinely off. So the guard correctly does **not** false-fire (true negative verified). But the warning **never surfaces through `status`/the control port** — it's GUI-panel-only — and the sensor bus is GUI-only to enable, so I could not positively trigger it headless. See #2. |
| **people-mask (don't light people)** | **PASS** | `20_mask_on.png`: lit cyan surface with clean black human-shaped cutouts where the 3 (clustered) people stand. |
| **Camera-loss hold-then-fade** | **FAIL** | `simulate off` drops the camera; `21_mask_hold.png` at **t+0.19s is already fully lit cyan — no hold**. Reproduced: `31_a` (t+0.23s) fully lit. Set `people-hold 3` and retried → `41_hold3_t02.png` (t+0.20s) still instantly cleared. Expected hold ~0.6s then ~1s fade; actual = instant snap to full light, no fade. See #1. |
| **Blackout** | **PASS** | `50_blackout.png` fully black; `blackout off` restores. |
| **Cues (control port)** | **PASS** | `cue-record 1 drop` → `cues` lists it (fade 2.0s) → `go` fires "GO: Cue 1 'drop'". Show/lock ("Press Show to lock everything") is GUI-only. |
| **Silhouette source** | **PASS** | `10_silhouette.png`: two pink neon figures, one standing, one mid-stride, driven by the sim people. |
| **Shadow-outline + mask together** | **PASS** | `60_shadow.png`: neon crowd shadows outlined (a clear waving arm), magenta/cyan glow, running at the same time as the people-mask, no crash. |
| **Input validation** | **PASS (strong)** | Every bad input rejected with a specific, human message: `simulate on 10/0` → "runs 1 to 6 people"; `osc 99999` → "not a valid OSC port"; `osc 0` → "must be 1 to 65535"; empty zone → "the second corner must be past the first"; `zone remove ghost` → "no event zone called 'ghost'"; `channel 99` → "must be 1 to 16". |

---

## 3. Bugs & surprises (numbered)

1. **Camera-loss does NOT hold-then-fade the people-mask (worst bug).** On `simulate off`
   the mask clears in under 0.2 s — no 0.6 s hold, no 1 s fade — even with `people-hold 3`
   set. `people-hold` is documented as keeping *a person the camera loses*; on full camera
   removal there's apparently no "last known crowd" retained and the mask just blinks off.
   For me this is the whole ballgame: if a camera USB gets kicked mid-set, the crowd goes
   from protected-black to **full projector blast instantly**. That's the exact moment the
   hold-then-fade is supposed to cover, and in sim it doesn't. (Caveat: `simulate off` yanks
   the camera *and* the people at once; a real single-camera dropout may hit a different code
   path — but the only camera-loss lever I have shows no safety ramp.)
2. **The port-9000 clash warning is invisible to a headless/remote operator.** The text
   exists and the logic is gated correctly, but it only lives in the GUI Events panel.
   `status` says nothing about events at all. A VJ driving over OSC/CLI (my setup) gets zero
   warning that their events are being swallowed. Put it in `status`.
3. **Redundant/inconsistent count reporting.** `/lumencast/count` arrived with an empty arg
   list while `/lumencast/people` carried the float count. Pick one; a count message with no
   number is a trap for a mapping.
4. **`people-mask on` warns "camera is not aligned to P1 yet"** yet the mask still renders
   (using the sim camera's built-in calibration). In sim it looks perfect; on a real wall an
   unaligned mask lands in the wrong place. Simulation can't catch this.
5. **Events state is hidden from `status`/`list`.** On/off, OSC target, zones only show in
   `get-project` JSON. No one-line "events on → 127.0.0.1:9001, 2 zones". Operator blind spot.

---

## 4. Does the simulation convince me — and what still needs a real wall

**Convinced:** the music side. Watching real OSC packets fire `/zone/*/enter` with person-ids
as simulated people walk across a floor zone is the real thing — that's not a doc promise,
that's bytes on 9001 I decoded myself. Zones, enter/leave/count, `events test`, blackout,
cues over the control port, and the crowd visuals (silhouette, shadow-outline) all genuinely
work. Input validation is genuinely excellent.

**Not convinced / needs a REAL wall:**
- **The safety ramp on camera loss** — the one thing I most need to trust, and sim shows it
  failing. A real camera dropout (vs `simulate off`) must be tested on hardware, but I have
  no reason to believe it's safe given what I saw.
- **people-mask / align-camera accuracy** — sim uses a perfectly calibrated virtual camera at
  the lens. Real projector↔camera alignment is exactly where masks drift onto faces.
- **The port-9000 clash positive case** — I could never get the sensor bus bound on 9000
  headless, so I only proved the warning *doesn't* false-fire, not that it *does* fire.
- **Projector black level** — "black" mask and shadow contrast depend on a real projector's
  grey; a snapshot is perfect black.
- **OSC latency/jitter** to a real DAW under a real moving crowd — localhost loopback tells
  me nothing about timing on a venue network.

---

## 5. Rubric scores vs round 3

| Dimension | R3 | R4 | Why it moved (this round, in simulation) |
|---|---|---|---|
| First impression (locked) | 3 | 3 | Locked. |
| Clarity | 3 | 3 | Events fire cleanly, but state hidden from `status` (#5), count/people overlap (#3). |
| Learnability | 3 | **4** | Big change: **every CLI command worked this round** (round 3 they all failed). I drove the whole music workflow from the control port. |
| Efficiency / power | 3 | **4** | Zone OSC with ids genuinely fires; cues + blackout over the control port. Still no Spout/tempo (my old asks). |
| Sense of control / safety | 4 | **2** | **Down.** Round 3 I gave 4 believing it "fades out on camera loss." Simulation contradicts that: mask snaps off instantly on `simulate off`, even with `people-hold 3` (#1). My backup-plan paranoia was right. |
| Feedback / responsiveness | 3 | **4** | OSC fires immediately and reliably; validation errors are specific and fast. Docked from 5 by the invisible clash warning (#2). |
| Delight / expressiveness | 4 | 4 | Neon silhouettes + neon crowd shadows render well (`10`, `60`). Blobby standing silhouette and chaotic stacking keep it off 5. |
| Trust / show-readiness | 3 | **2** | **Down.** A kill-safety that doesn't ramp on camera loss is a show-killer for me; I'd run people-mask only with a hard manual blackout ready. |
| Results worth effort | 3 | 3 | Music events are worth it on their own; mask safety is not yet. |

---

## 6. Top 3 fixes before production-ready

1. **Make the camera-loss hold-then-fade actually engage on camera loss.** Hold the last
   crowd mask ~0.6 s, then fade ~1 s to lit — on *camera removal*, not just single-person
   loss. This is the trust fix; nothing else matters if a kicked cable flashes the room.
2. **Surface the port-9000 clash (and events state) in `status`/over the control port.** A
   one-line "events on → 127.0.0.1:9001, 2 zones  ⚠ clash with sensor port" so a headless VJ
   sees it. Right now the warning might as well not exist for me.
3. **Fix the count messages:** make `/lumencast/count` always carry the int, or drop it in
   favour of `/people`. Don't ship a count event with no count.

---

## 7. One blunt line to a friend

"The music-reactive OSC is legit — I watched dancers trip real zone events into my sink — but
the don't-blind-the-crowd mask drops the instant the camera dies, so I'd only run it with my
thumb on a hardware blackout."
