# Lumencast — Show-Night Runbook (one page)

Keep this open on the night. One operator at the laptop, hand near Blackout. Commands: `lumencast-cli send "<cmd>"` (or the UI). The golden rule: **if anything looks wrong, hit Blackout first, diagnose second.**

---

## T-60 min — Set up (do in order, don't skip)
1. Projector mounted & throwing; camera clamped **at the lens**, seeing the whole image. Lid propped as it'll stay all night.
2. Launch from the app bundle, open the saved show, send P1 to the projector, accept the camera prompt.
3. **Save-As to a permanent folder** (not /tmp). Confirm the projector choice sticks.
4. **Align:** projector chip → Align webcam to projector → Start. Need **< 3 px**. If dots miss, dim the room / Touch-the-dots. *Don't go live above ~6 px — effects will mis-register.*
5. **Light calibration** (only if using "Ignore the projection"): Learn how the projection looks. Need **fit < 25%**. If "poor", turn Ignore-the-projection OFF and run plain Don't-light-people.
6. Set `people-hold` to your value (default 1 s). Turn on the effects you're using (mask / shadow outline / spray / events).
7. **Dress-rehearse once:** a person walks the beam — confirm they black out and track. Spray a test tag. Trigger one music event. Then **Clear drawing**.

## T-5 min — Lock in
8. Save. Enter **Show** (press 3) — accept "save before going live". Confirm the health bar says all good.
9. Blackout ON, held, until doors. Check you can hit Blackout instantly (key / MIDI).

---

## During the show — watch these, in priority
| Watch | Good | If bad |
|---|---|---|
| **People in the beam** | blacked out, tracking | → see "camera drops" below |
| **`status` mask line** | "working …" | "camera lost", "mask late", "paused" → act below |
| **fps** | > 30 | climbing heat / throttle → close other apps, see thermal |
| **The wall itself** | matches intent | looks wrong anywhere → **Blackout, then fix** |

**Trust your eyes over the numbers, but the numbers catch what your eyes miss.**

---

## If X happens → do Y
- **Camera drops / knocked / unplugged:** the mask should hold the person dark ~0.6 s then fade (show stays lit). If instead someone gets **flashed with full light** → **Blackout immediately**, re-seat/replug the camera, re-align if it moved, then release Blackout. If it keeps happening, run **visuals-only** (mask off) for the rest of the set.
- **Crowd lights up** (mask paused "covers too much"): expected when the beam is packed at the wall; it recovers as they thin. If it's a problem, nudge people back or accept it for that moment.
- **Mask lags a fast mover** (light on edges): raise **Grow** a notch.
- **Spray won't pick a colour / palette erased:** the palette draws above the mask now; if a hand can't pick, it needs to get closer to the swatch — or re-run Touch-the-dots.
- **Music stops reacting:** check `status` shows "events on → …" and no port-9000 warning; if warned, move the events port off the sensor port.
- **Projector picture drops** (AirPlay): re-send P1 to the display; the project remembers it. *(Wired HDMI avoids this — prefer it.)*
- **App crashes:** relaunch from the bundle → it reopens the show and autosaves; projector choice sticks. Re-enter Show, re-Blackout, release.
- **Phone camera freezes:** Health says "phone camera stopped sending"; reconnect it (or switch to the USB camera). On venue Wi-Fi, use the phone-hotspot fallback.

---

## Teardown
10. **Save any workshop drawings as PNG** before quitting (a crash loses them otherwise).
11. Blackout, exit Show, quit. Back up the .ron.

---

### The one thing to remember
A real camera dropout is the only failure that can hurt someone (light in the face). The mask is built to hold-then-fade, **but it is not an eye-safety device** — your hand on Blackout is. Pass test **B1** in the hardware plan before you ever light real people, and keep Blackout reachable all night.
