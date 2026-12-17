# Persona review round 4: simulation-driven synthesis (17 Dec 2026)

This round the personas ran the app instead of reading screenshots. Each persona:
- ran its own headless, offscreen Lumencast on its own control port;
- drove simulated people through the features from the CLI;
- judged the real `snapshot` PNGs by eye.

Five personas took part: Priya, Diego, Tomasz, Helen and Kenji. All five shared one prebuilt binary, so none of them compiled anything. Everything below is simulation only: no real camera, wall, projector or people.

## Scores and verdicts
| Persona | Verdict | Biggest thing that worked | Worst thing they hit |
|---|---|---|---|
| Priya (student) | Thumbs up for the graffiti wall; still no to real people in the beam | Spray wall: the paint builds up, drips, and the palette strip renders | Camera loss: the wall lights up while `status` still says strength 1.00 |
| Diego (VJ) | Music events are production-grade; the crowd mask is not | **Real OSC traffic**: simulated walkers sent 50 zone enter/count/leave packets with person IDs to his own UDP receiver | Camera loss: the mask is gone in under 0.2 s, even with people-hold 3 |
| Tomasz (installer) | Polished, but not ready to install: camera-loss safety is broken | A clean body-shaped mask, all outline styles, soft edges, and the per-person hold | Camera loss: everything is lit within 0.2 s (CRITICAL) |
| Helen (producer) | Would not sign off a live night on simulation alone | Blackout is a real kill switch (the frame goes fully black) | `status` reports the wrong state in exactly the crisis moments |
| Kenji (TD power user) | A big step up: the CLI now reaches every people feature | Spray wall plus a crisp feathered mask; 18 malformed commands, 0 crashes | The mask and the drawable wall on one projector undo each other |

**What passed in simulation:**
- input validation: every bad command was refused with a clear message, and nothing crashed;
- blackout;
- the spray wall, palette and drips;
- the shadow outline styles and soft edges;
- the per-person hold while the camera stays alive;
- music zones and OSC on the wire;
- cues over the control port.

## The one bug all five hit (CRITICAL)
**Camera loss: the hold-then-fade is computed but never drawn.** When the camera disappears (`simulate off`, and probably a real webcam being unplugged), the wall goes fully lit in about 0.15 s. Meanwhile `status` still says "people mask working … strength 1.00".

The root cause is in `people_mask_live.rs`: `job()` gives no drawing step once the camera or its mapping is gone, and `layers()` only draws projectors that have a step. So the held, fading envelope (`LOST_HOLD_S` 0.6 s, then the 1 s fade) is invisible.

Fix in progress (branch `fix/round4-sim`): keep each projector's last step, and keep drawing until the envelope reaches 0.

## Other confirmed bugs (fixes in progress)
1. **`status` doesn't match the output.**
   - It shows strength 1.00 over a lit wall.
   - Global `blackout on` shows "0 blacked out".
   - It says "working" when 0 masks per second are arriving.
2. **The mask and the drawable wall undo each other.** The mask blacks out the palette swatch a hand is reaching for. Decision: draw the palette and hand cursors above the mask, and keep the paint masked.
3. **The black swatch can't be seen on a black wall.** Fix: give every swatch a thin contrasting frame.
4. **People are over-counted across cameras.** 4 simulated people read as 6, and 6 as 10–12, which would fire phantom music events. Fix: de-duplicate room people across cameras.
5. **`ignore-projection on` without a light calibration** is accepted silently and does nothing. Fix: say that it needs `align-camera … light` first.
6. **Crowd pause:** 6 people make the mask pause and light everyone. The threshold looked inconsistent (66% paused, 74% ran), which is probably the "sudden jump" rule versus the "gradual" rule. Fix: `status` names the rule that fired.
7. **Mask lag under load:** "masks took longer than 200 ms" appears only in the log. Fix: show it in `status`.
8. **`/lumencast/count` OSC has no count argument.**
9. **Events state doesn't show** in `list` or `status`.
10. **The port-9000 warning can't be reached headless,** because the sensor bus can only be switched on from the GUI. Fix: add a `sensors on|off` command.

## What simulation cannot prove (needs the real wall)
- **Real camera dropout:** does a knocked or unplugged webcam take the same path as `simulate off`?
- **Mask accuracy and delay on real moving people:**
  - with a real camera-to-projector alignment (the simulation uses a perfect virtual camera at the lens);
  - with real CPU model load (the 200 ms budget was already exceeded headless).
- **Choosing a palette colour with a real hand:** the simulated hands never reach the swatches.
- **Ignore the projection** with a real light calibration.
- **OSC/MIDI** into Ableton, and network jitter at the venue.

## GUI-only (not reachable from the control port)
- Entering or locking Show.
- Turning on the sensor bus (a command is being added).
- MIDI learn.
- A dedicated `health` command (Health is only partly reflected in `status`).
