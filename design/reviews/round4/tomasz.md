# Round 4 — Tomasz (installer) — simulation-driven functional test

Persona: installer. I care about one thing — does this survive a real wall, a real crowd,
and a camera that dies at 9pm with 200 people in the room. Resolume is in the rack as backup
and I will cut to it the moment Lumencast does something unsafe. I ran everything headless on
my own instance (port 7912, data dir /tmp/lumencast-r4/tomasz), drove simulated people, and
read every PNG with my own eyes. No real hardware was touched — flagged where that limits me.

## 1) What I ran (commands + snapshots)

Boot: `lumencast-cli new show.ron`, launched the app offscreen (TEST_HIDE=offscreen), port 7912.
Driven with `lumencast-cli send --addr 127.0.0.1:7912 "<cmd>"`.

Core sequence:
- `pattern 1 testcard; source 1 pattern` (bright content so a mask/fade is visible)
- `simulate at-projector 1; simulate on 3 mixed; people` — sim camera at the lens, 3 people seen
- `people-mask 1 on` → **01_baseline.png** (lit), **02_mask_on.png** (people blacked)
- Camera-loss: `simulate off` then snapshots at measured +0.17s / +0.93s / +2.76s
  (**03/04/05**), repeated with `people-hold 3` at +0.23s/+1.67s/+3.96s (**07/08/09**),
  and `06_mask_before_loss.png` as the "people present" reference.
- Per-person hold (camera stays alive): `simulate on 3` → `simulate on 1`, snapshots
  +0.23s/+0.81s/+2.9s (**11/12/13**).
- Break-it: `simulate on 6`, `simulate on 0` and `on 7` (rejected), grow/feather/dim/
  ignore-projection, out-of-range values (**14/15/16/18**), 3-person recheck (**17**).
- Shadow-outline glow/neon/contours+fill/sparks (**19/20/21/22**).
- Soft-edges width 120 all, width 300 long top-bottom, bad inputs (**23/24**).
- Two/three features at once (**25**), rapid mask toggle x6 (**26**), blackout (**27**).

## 2) Per-feature functional verdict

**Don't-light-people mask — PASS (with a latency caveat).**
02/06/17: with 3 people the camera-at-lens mask paints clean, body-shaped black over each
person while the testcard stays lit everywhere else. Soft feathered edges, grow/feather/
black-vs-dim(0.3) all take effect (15). Validation is solid: 0 and 7 people, grow 999,
hold 9, projector 9 all rejected with clear messages. Caveat: see Bug 2 (convergence lag).

**Camera-loss hold-then-fade — PARTIAL / FAIL on the case that matters most.**
- Per-person loss, camera still alive (drop 3→1): **PASS**. 11/12/13 show the two removed
  people held and rendered as predicted silhouettes that keep drifting the way they were
  heading, then persist for the hold window. This is the feature working, and it looks good.
- Whole-camera loss via `simulate off` (camera gone): **FAIL**. 03 at +0.17s and 07 at
  +0.23s are already **fully lit** — no hold, no fade, instant full light onto exactly
  where people were standing. Re-ran with `people-hold 3` (max): same instant release.
  Both the +0.3s "should still hold" reading and the +2.5s "should have faded" reading come
  out identical: lit. The hold never engages when the whole camera feed drops. That is the
  precise event I lose sleep over, and in sim it does the dangerous thing. (See Bug 1.)

**Shadow outline — PASS.** 19 glow (soft cyan halo), 20 neon (crisp bright line), 21
contours+fill (concentric topo rings + filled wash), 22 sparks (particle trail). All four
styles are visually distinct, track the body, and `fill on/off`/`thickness` respond. Bad
style name rejected cleanly.

**Soft edges — PASS.** 23 width 120 all → clean vignette fade to black on all four sides,
rounded corners, projector frame gone. 24 width 300 long top-bottom → strong gentle fade on
top/bottom only, left/right stay hard — `edges` scoping works. Width 999 and `edges diagonal`
rejected. `soft-edges P1 all on` works.

**Combination (mask + shadow + soft-edges, 3 people) — PASS.** 25 composites correctly:
black body mask, spark outline tracing it, vignette on the content. No fighting.

**Blackout — PASS.** 27 is pure black with all three features live. Hard kill works — this is
my real safety net if the mask ever lets me down.

## 3) Bugs & surprises (numbered)

1. **(CRITICAL for me) Camera-loss does not hold or fade — it snaps to full light.**
   `simulate off` = camera feed gone. Mask releases within ~0.2s to 100% light, with
   `people-hold` at both 1s and 3s. The advertised "hold ~0.6s then ~1s fade" only fires when
   the camera stays alive and loses an individual person; a dead/unplugged/power-glitched
   camera gets no protection at all. In an install this is the difference between "graceful"
   and "blind someone." Limitation: sim's `simulate off` may be a cleaner teardown than a real
   camera dropping frames — I can't prove real hardware behaves the same — but per the brief's
   own protocol this path fails, and it's the one worth hardening.

2. **Mask convergence lag on crowd spikes.** Jumping to 6 people (or `mixed` motion) left the
   output nearly fully lit for 1.5–2.5s (14/15/16) before the mask caught up; a clean 5s
   settle (18) finally blacked both clusters. Log shows `people masks took longer than 200 ms;
   using the last ones`. So fast movement or a sudden crowd can briefly outrun the mask. Not a
   hard cap (6 works once settled) but a real-world risk with a moving audience.

3. **`ignore-projection on` accepted with no light-calibration warning.** Help says it "needs
   align-camera ... light first," but turning it on only prints the generic "camera not aligned"
   note — nothing tells me the feature won't actually do its job without a light cal. Easy trap
   on-site.

4. **Performance headroom collapses with everything on.** Idle 686 fps → 41 fps with 3 cameras
   + mask + shadow-outline + soft-edges (status line). Still above 30, but that's a thin margin
   on a loaded show machine, and I don't know the real camera/GPU cost yet.

5. **Nice surprise:** the status line is genuinely useful for an installer — "people mask P1
   working (38 masks/s, 3.08 ms, covers 36%, strength 1.00); shadow outline P1 working (736
   sparks)". That's the kind of live telemetry I want on a confidence monitor.

## 4) Does the simulation convince me, and what still needs a real wall

Convinced the *rendering and compositing* are real: mask shape, hold-while-camera-alive,
all shadow styles, soft-edge fades, and the way the three layer. The sim genuinely drove
people through the pipeline and the pixels came out right.

Still needs a real wall / real camera before I'd trust it live:
- Real camera-loss behaviour (cable yank, USB brown-out, power glitch) vs. the clean
  `simulate off` — Bug 1 must be verified and fixed on actual hardware.
- Mask latency against a real moving crowd and real camera framerate (Bug 2).
- `ignore-projection` with a genuine `align-camera ... light` pass on a bright projector.
- Whether 41 fps holds on the actual show box with a real camera decode load.
- Edge-blend seam between two real projectors (I only had one surface).

## 5) Rubric vs round 3 (functional, this round)

| Axis | R3 | R4 | Note |
|------|----|----|------|
| Don't-light-people (core) | 7 | 8 | Visibly works + good validation; latency caps it |
| Camera-loss safety | 6 | 4 | Per-person holds nicely; whole-camera loss = instant light |
| Shadow outline | 7 | 9 | Four distinct styles all render and track |
| Soft edges | 7 | 8 | Scoping + shape work cleanly |
| Reliability under stress | 6 | 6 | Survives toggling/combos; lag + fps drop under load |
| Installer trust (ship it?) | 6 | 6 | Up on polish, held down by Bug 1 |

## 6) Top 3 fixes before production

1. **Make whole-camera loss trigger the hold-then-fade.** Detect "no frames from the mask
   camera" (not just "person left frame") and run the same hold→fade. Fail safe to the last
   mask or to dim, never to instant full light. This is the one that keeps people from getting
   blinded.
2. **Cut mask convergence lag / fail-safe on spikes.** When inference runs >200ms or the
   people count jumps, hold the previous mask region rather than showing lit; target sub-second
   catch-up for a moving crowd.
3. **Warn loudly when `ignore-projection` is on without a light calibration**, and surface the
   mask/fps telemetry on a confidence monitor so an operator sees it degrade before the audience does.

## 7) One blunt line to a friend

"The light-off-people and the shadow/soft-edge stuff genuinely work and look great in sim — but
if the camera dies mid-show it floods full light on whoever's standing there, so I'm keeping
Resolume patched and my finger on blackout until they fix the camera-loss hold."
