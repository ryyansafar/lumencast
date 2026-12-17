# Lumencast — Real-Hardware Test Plan

**Purpose:** prove on a real wall the things four rounds of review and the simulation pass could not. Everything in Lumencast has been exercised with simulated people and headless snapshots; this plan validates it against a real projector, a real camera, and real people moving.

Run it with two people: one at the laptop (the **operator**), one in the beam (the **subject**). Budget ~2 hours for a full pass, ~45 min for the critical safety subset (Part B).

---

## 0. What simulation already proved vs. what this plan must prove

**Proved in simulation (don't re-litigate, just spot-check):** the spray wall and palette render; shadow outline styles; soft edges; blackout is a hard kill; input validation never crashes; music events emit real OSC; the camera-loss *hold-then-fade* draws and status is honest; people de-dup across two virtual cameras.

**Only real hardware can settle these — this plan's targets:**
| # | Question simulation can't answer | Where |
|---|---|---|
| 1 | Does an actually-unplugged / knocked camera take the same safe hold-then-fade path as `simulate off`? | B1 |
| 2 | Mask accuracy & latency on a *real moving* person (the CPU pose/seg model already blew its 200 ms budget headless) | B2 |
| 3 | Real projector↔camera alignment accuracy (sim used a perfect virtual camera at the lens; the founder's one real try was 6/9 dots, 6.3 px) | A2 |
| 4 | "Ignore the projection" with a real light calibration (the one real try scored "fit 40% — poor" vs the 25% bar) | A3 |
| 5 | Picking a palette colour with a real hand on the wall | C1 |
| 6 | Events → real Ableton/TouchDesigner over the venue network, with jitter | C4 |
| 7 | Phone camera over real Wi-Fi, and its dropout behaviour | C5 |
| 8 | Thermal / endurance on a fanless MacBook over a show-length run | D1 |

---

## 1. Equipment checklist

**Have (confirmed):**
- MacBook (Apple Silicon), Lumencast built (`projmap/target/Lumencast.app`).
- Projector: "hayas projector friend bff" (AirPlay, 1920×1080).
- FaceTime webcam (built-in).
- Android phone (phone-camera over Wi-Fi).

**Bring / prepare:**
- A **wired display path** if possible (HDMI + adapter). AirPlay adds latency and can drop — note it as a variable; prefer wired for the real test.
- A **USB webcam** that can be mounted *right next to the projector lens* and *physically unplugged* mid-test (the built-in laptop webcam can't face the wall while you use the laptop, and can't be "unplugged"). ~€20–30.
- A **clamp / mini-tripod** to fix the camera at the lens.
- A **second phone** to film tests in **slow-motion (240 fps)** — this is how you measure latency and the camera-loss hold by eye.
- A tape measure.
- *(Optional, best-in-class):* an **IR webcam** (no IR-cut filter) + **850 nm IR flood** + IR-pass filter — makes the projection invisible to the camera so people are always seen. And/or the **LD2450 radar** (firmware is in `firmware/`) as a light-independent presence source. If you have these, add tests A4 and B2-IR.
- A dark-ish room. Note the ambient light level; redo calibration if it changes.

---

## 2. Setup & baseline (do once, record everything)

1. **Mount.** Projector fixed, throwing across the room at the wall. Camera clamped **as close to the lens as possible, pointing the same way**, seeing the whole projected image. Record the throw distance and the wall size (m).
2. **Launch** from the app bundle (so the macOS camera prompt works), open your saved show, send P1 to the projector. Accept the camera permission.
3. **Baseline snapshot.** `lumencast-cli send "snapshot 1 ~/htest/00_baseline.png"` with a test pattern — confirm the control port + snapshot work on the real output.
4. **Record a RESULTS LOG** (template at the end). Every test gets a row: pass/fail, the measured number, the snapshot/video filename.

> Throughout: drive by CLI `lumencast-cli send --addr 127.0.0.1:7878 "<cmd>"`, read `status` for live numbers, and `snapshot 1 <file>` to capture the real output. Film the wall in slow-mo for anything timing-related.

---

## Part A — Calibration (must pass before B/C are meaningful)

### A1 — Projector throw & surface map
- **Steps:** map the wall surface as normal; project the test card; check corners land where you want.
- **Pass:** corners within ~1 cm of the intended marks; no keystone left uncorrected.
- **If fail:** re-map; note if AirPlay scaling is distorting the raster.

### A2 — Camera→projector alignment  *(sim gap #3)*
- **Steps:** projector chip → **Align webcam to projector… → Start**. Keep the beam clear ~10 s. Try both 9-dot auto and, if dots are missed, **Touch the dots** and **Click 4 corners**.
- **Pass:** **error < 3 px**, ≥ 8/9 dots found. Record the px error and dot count from the window.
- **If fail:** dim the room, clean the lens view, re-run; if still poor, use Touch-the-dots (a person taps each dot) — note which method got you under 3 px. **Below ~6 px, people effects will visibly mis-register — do not proceed to B2 until this passes.**

### A3 — Light calibration for "Ignore the projection"  *(sim gap #4)*
- **Steps:** after A2, **Learn how the projection looks** (the ~3 s black/white/R/G/B/grey flash). Keep people out.
- **Pass:** **fit < 25%** ("good" or "usable", not "poor"). Record the fit % and the measured latency (frames/ms) it reports.
- **If fail:** dim the room, lock the webcam's exposure if the app/driver allows, re-run. If it stays "poor", **Ignore-the-projection is not reliable here** — fall back to plain Don't-light-people (segmentation only) and note it. (An IR camera removes this problem entirely — see A4.)

### A4 — *(optional)* IR camera / radar presence
- IR webcam + 850 nm flood + IR-pass filter: align it (A2) — the projection is invisible to it, so skip A3. Radar: flash the ESP32 LD2450 firmware, bring it up on the sensor bus (`sensors on`), confirm `people` lists its tracks.
- **Pass:** people are seen cleanly regardless of what's projected on them.

---

## Part B — Safety (the critical subset — run this even if short on time)

### B1 — CAMERA DROPOUT  ★ the one sim could not prove ★  *(sim gap #1)*
This is the whole reason for the real test. Simulation removes the camera *and* the people together; a real unplugged/knocked camera keeps the last frame, which may take a different path.
- **Setup:** Don't-light-people ON, `people-hold 1` (or your show value). Subject stands in the beam, blacked out. Start filming in slow-mo.
- **Steps, run each and film:**
  1. **Unplug the USB camera** mid-stand. 
  2. Re-plug it.
  3. **Knock / cover** the camera (occlude the lens) and uncover.
  4. If using the phone camera: **drop it off Wi-Fi** (airplane mode) and back.
- **Pass:** on loss, the mask **holds the subject dark for the hold window (~0.6 s), then fades over ~1 s** — the subject is NOT instantly blasted with full light. `status` reads "camera lost — holding (…s)" then "fading (strength …)", never "working … 1.00" over a lit subject. After the fade, the wall is lit (show never permanently blacks out). On reconnect, the mask recovers.
- **Record:** slow-mo clip of each; the time from loss to first light on the face; the `status` strings.
- **If fail (instant relight):** this is a **release blocker** for lighting real people. Capture the exact event (which camera, unplug vs occlude) and the `status` at that instant — that tells us whether a *present-but-silent* camera differs from a *removed* one, which the fix may need to cover. Until fixed, **run only with a hand on Blackout** (see B4).

### B2 — Mask accuracy & latency on a MOVING person  *(sim gap #2)*
- **Setup:** mask ON, aligned (A2 passed). Subject walks slowly, then briskly, then waves arms, across and toward/away from the wall.
- **Measure latency** from the slow-mo: how far does light spill onto the leading edge of the body before the mask catches up?
- **Pass:** at walking pace, light spill on the body edge **< ~15 cm**; mask tracks without flicker; `status` cost stays under frame budget and does **not** show "mask late (using last)" continuously. Tune **Grow** up if fast motion leaks light; note the Grow value that holds.
- **Record:** `status` mask ms + masks/s while moving; the Grow value; slow-mo of a brisk walk. Note if the pose/seg model stalls (log: "masks took longer than 200 ms").
- **If fail:** raise Grow; reduce camera resolution; if the model can't keep up on this Mac, note it (IR + simpler blob tracking, or radar, is the fallback).

### B3 — Crowd coverage cap
- **Steps:** 3, then 5+ people crowd the beam close to the wall.
- **Pass:** when coverage jumps past the cap the mask **pauses** (lights the crowd) rather than freezing on a wrong shape, and `status` says which rule fired ("coverage jumped" vs "covers too much"); it recovers when people thin out.
- **Record:** at what head-count it pauses; recovery behaviour.

### B4 — Blackout as the panic button
- **Steps:** with everything running, hit Blackout (and via `lumencast-cli send "blackout on"`).
- **Pass:** output goes **fully black within a frame**; `status` shows the global blackout; releasing restores. Confirm the operator can reach it instantly (hardware key / MIDI). This is the safety net for any B1 failure.

---

## Part C — Interactive features on the wall

### C1 — Spray graffiti + pick a colour by hand  *(sim gap #5)*
- **Setup:** Drawable wall, `fx <S> brush-style spray`, `palette on`, drawing camera set, Touch-the-dots done.
- **Steps:** subject sprays a tag; **reaches for each palette swatch** and checks the colour changes; holds on a spot (build-up); checks drips; two people tag at once.
- **Pass:** a bare hand **selects a swatch reliably** and the next stroke uses it; the swatch isn't erased by the mask if Don't-light-people is also on (the palette draws above the mask now — verify); spray builds up and drips; two hands = two colours.
- **Record:** snapshot of a multi-colour tag; note mis-picks and how close the hand must get.

### C2 — Shadow outline on a real shadow
- **Steps:** each style (glow/neon/contours/sparks/echo) with the subject moving.
- **Pass:** the outline hugs the real shadow edge, reads well at the real brightness, doesn't lag badly on motion.

### C3 — Soft edges / borderless
- **Pass:** the surface fades into the dark room with no visible rectangle; projector edge fade hides the raster edge; confirm the projector's black level (it still glows faintly — note how much, whether a matte/cloth is needed).

### C4 — Events → real music  *(sim gap #6)*
- **Setup:** `events on`; `sensors` NOT on 9000 unless intended; add floor zones; point OSC/MIDI at Ableton or TouchDesigner (virtual "Lumencast" MIDI port on macOS).
- **Steps:** people walk in/out and through zones; watch the music app receive enter/leave/count/zone events.
- **Pass:** events arrive in time, counts are right (no double-count from a second camera), zones fire on the real floor positions. If the sensor bus is on 9000, confirm the `status` loopback warning shows and move a port.
- **Record:** event→sound latency feel; any phantom counts.

### C5 — Phone camera over real Wi-Fi  *(sim gap #7)*
- **Steps:** Add phone camera → scan QR in Chrome → Proceed → Start. Use it as a camera; then drop it off Wi-Fi mid-use.
- **Pass:** it streams usably (note the fps and lag); on dropout, Health says "phone camera stopped sending" and the mask does the B1 safe behaviour. On venue Wi-Fi with client isolation, confirm the phone-hotspot fallback works.

---

## Part D — Endurance & recovery

### D1 — Show-length run (thermal)  *(sim gap #8)*
- **Steps:** run the full show (mask + outline + events + video) for the real show duration with the lid closed/propped as it'll be on the night.
- **Pass:** fps stays > 30; no thermal throttle that drops the mask; memory stable; the editor stays responsive. Record fps over time and whether the Mac gets hot enough to throttle.

### D2 — Crash / power recovery
- **Steps:** force-quit the app mid-show; relaunch.
- **Pass:** it reopens the saved show, recovers from autosave, and the projector choice sticks. Confirm nothing is lost (workshop drawings: Save-as-PNG first).

---

## 3. How to measure the hard numbers
- **Alignment px error / light fit %:** read directly from the Align / Learn windows and `status`.
- **Latency & the camera-loss hold:** film the wall at **240 fps**; count frames between the real event (foot moves / camera unplugged) and the on-wall response. 240 fps = ~4 ms/frame.
- **Light spill on a moving body:** slow-mo + the tape on the wall for scale.
- **fps / mask cost / masks-per-second / coverage:** the live `status` line.
- **Events:** a receiver in Ableton/TD, or `nc -u -l 9000`-style sink to see raw OSC.

---

## 4. Go / No-Go gate (before lighting real people at an event)
**GO requires:** A2 < 3 px · **B1 passes (hold-then-fade on a real dropout)** · B2 spill < 15 cm at walking pace · B4 blackout instant · D1 no throttle.
**Conditional GO (with a technician on Blackout):** B1 passes but B2 spill is high, or A3 light-fit is "poor" (run plain Don't-light-people, not Ignore-the-projection).
**NO-GO (don't light real people):** B1 fails (instant relight on dropout) — run video/scenes only, interactive layer off, until fixed.

---

## 5. Results log template
```
Test | Pass/Fail | Measured value        | Evidence file            | Notes
A2   |           | __ px, __/9 dots      | htest/A2_align.png       |
A3   |           | fit __%, latency __ms | htest/A3_light.png       |
B1a  |           | __ ms loss→face lit   | htest/B1_unplug.mov      | unplug USB
B1b  |           |                       | htest/B1_occlude.mov     | cover lens
B2   |           | spill __cm, __ masks/s| htest/B2_walk.mov        | Grow=__
B3   |           | pauses at __ people   | htest/B3_crowd.png       |
B4   |           | __ ms to black        | htest/B4_blackout.png    |
C1   |           | pick ok? y/n          | htest/C1_tag.png         |
C4   |           | event→sound __        | —                        |
C5   |           | __ fps, __ lag        | —                        |
D1   |           | fps __→__, throttle?  | —                        |
```

---

### One-line summary for the operator
Mount the camera at the lens, pass A2 (<3 px) and A3, then the only thing that can stop the show is **B1**: unplug the camera while someone stands in the beam and confirm they stay dark for a beat and *fade*, not flash. If that holds, you're clear to light people; if it doesn't, keep a thumb on Blackout and run visuals-only until it's fixed.
