# Keep light off people

When someone walks between the projector and the wall, the picture lands on their body and face (and dazzles them) and leaves a shadow on the wall. **Don't light people** fixes that: a camera sees the people, and the projector shows black (or a dim level) exactly where their bodies are. Nobody is lit, and the shadow reads as a clean, intentional cut-out.

The same camera alignment also makes every people effect (Silhouette, Follow spot, Footsteps, Drawable wall) land exactly where people are on the wall: see [Quick webcam setup](#quick-webcam-setup-for-the-people-effects).

**Shadow outline** goes the other way: instead of hiding the shadow, it draws around it, live: a glow, a neon line, rippling rings, sparks or an echo of where people just were. See [Shadow outline](#shadow-outline).

Contents: [How it works](#how-it-works) · [Setting it up](#setting-it-up) · [Settings](#settings) · [Shadow outline](#shadow-outline) · [Quick webcam setup for the people effects](#quick-webcam-setup-for-the-people-effects) · [Testing with simulated people](#testing-with-simulated-people) · [During the show](#during-the-show) · [Commands](#commands) · [Limits](#limits)

## How it works

What blocks the light is the person as seen **from the projector**. So the camera should sit right next to the projector's lens: then what the camera sees is almost exactly what the projector lights.

1. The people pipeline already finds people in the camera picture (the segmentation model's soft body mask, or the tracker's coarser mask when the model is missing). The people mask uses that same mask; it never starts a second model on the camera.
2. **Align camera to projector** measures how the camera's picture maps onto the projector's image (a homography for the wall): the projector shows dots one at a time and Lumencast finds each one in the camera picture.
3. Every frame the mask is grown, held and feathered (to cover the camera's and the model's delay when people move), warped onto the projector's image and multiplied into the output: black (or dim) under people, untouched everywhere else. It is the very last step before the editing guides, so the guides stay visible while you work.

If both the camera and the projector are fully calibrated against the room ([Calibration](13-calibration.md)) and the camera was never aligned, the mapping comes from the calibrations instead, for a plane where the tracked people stand. A measured alignment always wins.

## Setting it up

1. **Mount the camera next to the projector's lens**: as close as you can, pointing the same way, seeing the whole projected image. A laptop webcam on top of the projector works. Fix it so it cannot move.
2. Click the projector's chip in the Outputs strip. Under **People**, click **Align webcam to projector…** (with a virtual or other camera chosen it says **Align camera to projector…**).
3. The projector goes black and shows 9 dots, one at a time (about 10 seconds). Keep people out of the picture meanwhile. The window shows the camera picture with every dot found: `Dot 4 of 9 · found 4`.
4. It ends with, for example, `Aligned with 9 of 9 dots: 1.2 px error (good)`. Under 3 px is good, up to 8 px usable; more than that, try again. If dots are missed (`Found only 3 of 9 dots`), point the camera at the projection, dim the room and press **Retry**.
5. If the dots are never found (a very bright room, a camera that keeps changing its exposure), click **Click 4 corners instead**: the projector shows four numbered targets; click each in the camera picture. Or click **Touch the dots**: the projector shows numbered targets and someone touches each with a hand, holding still for a second (see [Draw on the wall](16-draw-on-the-wall.md#touch-the-dots)); it works from any camera angle.
6. Switch on **Don't light people**. Walk into the light: the projector should go black on you, with a margin.
7. Check **Health**: it says nothing about the people mask when all is well.

The alignment is saved in the project (per projector and camera) and survives a restart. Align again whenever the camera or the projector moves.

## Settings

All in the projector's chip popover, under **People**, once **Don't light people** is on.

| Setting | What it does |
|---|---|
| **Camera** | The camera that sees the people. **Default camera** is the first camera found (the simulation's camera while simulating). |
| **Grow** | How far the black reaches past the body, in projector pixels (for a 1080-line projector; scaled for others). Default 40. More covers fast movement and a less exact alignment, at the cost of a bigger cut-out. |
| **Feather** | The soft edge outside Grow. Default 20. |
| **Black / Dim** | Black: no light on people. Dim: the **Level** of light that still lands on them (0.15 keeps a faint glow). |
| **Show mask** | Tints the mask in pink over the editor's picture and in the Cameras panel. Never shown on the projector. |

The line under the settings reads, for example, `people mask P1 working (FaceTime HD Camera, 30 masks/s, 0.4 ms, covers 12%, strength 1.00)`.

**Latency.** The camera and the model are always a little late (typically 60 to 120 ms), so a moving person is slightly ahead of their mask. Lumencast compensates in three ways: Grow; the masks of the last 150 ms are kept, so the trailing side never uncovers early; and where the body is arriving, the mask is pushed further ahead by how fast that edge moves. A cell turns on at half strength and only turns off again well below that, so soft edges do not flicker.

## Shadow outline

People walking through the light cast shadows on the wall. **Shadow outline** draws around those shadows in real time, so the shadow becomes part of the show.

Turn it on in the projector's chip popover, under **People**: switch on **Shadow outline** (right under **Don't light people**). It uses the same camera and the same alignment as the people mask, and the same mask the people pipeline already makes: no second model runs. It works with **Don't light people** on (the shadow is black inside, with the outline around it) or off (the picture still lands on people, with the outline around them).

The outline is always drawn **outside** the body, past the people mask's **Grow** margin (40 px by default), so the outline itself never lands on anyone. Raise Grow if a fast arm ever catches it.

| Style | What you see |
|---|---|
| **Glow** | A soft coloured halo just outside the shadow. |
| **Neon** | A crisp bright line hugging the shadow, with a faint glow. |
| **Contours** | Rings rippling outward from the shadow, like a drop in water. |
| **Sparks** | Sparks thrown off the shadow's edge, drifting out and fading. Standing still gives a trickle; moving throws many more. |
| **Echo** | Fading copies of the outlines of the last moment and a half: people leave a trail as they walk. |

![Neon](../../design/renders/shadow_outline_neon.png)

| Setting | What it does |
|---|---|
| **Style** | One of the five above. |
| **Colour** | **Cycle**: deep neon colours that slowly cycle and drift across the wall. **Colour**: one fixed colour (pick it with the swatch). **From picture**: the colour of the picture just outside the shadow, so the outline belongs to whatever is playing (the fixed colour where the picture is black). |
| **Strength** | How bright it is. Default 0.9. |
| **Thickness** | The line width, the size of the halo or of the sparks, in projector pixels (for a 1080-line projector). Default 8. |
| **Speed** | How fast it moves: ripples, colour cycling, sparks. 0 holds it still. Default 1. |
| **Fill the shadow** | Washes the shadow itself with the outline's colour. That light lands on people (instead of the picture, or instead of black with Don't light people on). |

The line under the settings reads, for example, `shadow outline P1 working (sparks, 0.08 ms, 214 sparks)`. Like the people mask it fades out when the camera is lost or the mask suddenly covers most of the image, and Health says so (`Shadow outline on P1: camera lost` when the people mask is off).

It is drawn after everything else on the projector (after the people mask), before the editing guides; **Blackout** still wins. On/off works in Show: `lumencast-cli send "shadow-outline 1 off"`.

**Cost.** On a 1920 × 1080 projector it adds roughly 0.7 to 1.1 ms of GPU time per frame (Echo, which reads eight past outlines, about 2.3 ms), measured on an Apple laptop GPU; the sparks and echoes take a fraction of a millisecond of CPU when a new mask arrives.

## Quick webcam setup for the people effects

The fastest way to get people effects exactly on people, with nothing but a MacBook:

1. Put the MacBook (or a webcam) so it **sees the projection on the wall**, ideally near the projector.
2. Projector chip → **Align webcam to projector…** (above). This works whether or not you use the people mask.
3. Give a surface a people effect (Look ▸ **People**). Its **Placement** is **Auto**, which now uses the alignment: the Look says `Aligned to the projector: people land where its light meets them`. You can also choose **Aligned to projector** explicitly.

With **Aligned to projector**, the effect's own Mirror, Flip, Crop and Fill are not used: the alignment already knows exactly where every camera pixel lands. Auto falls back to the room calibration, then to the plain camera picture, when there is no alignment.

## Testing with simulated people

1. In the Cameras panel tick **Simulate people** (or `simulate on 3 walk`). While simulating, every effect and people mask on the **Default camera** follows the simulated people; the Look says `Following: Simulation (3 people)`, and the Cameras panel shows the virtual camera with a SIM badge.
2. Run `simulate at-projector 1`: a virtual camera sits exactly at P1's lens (its calibration, or its place in the 3D room) and becomes the default camera.
3. `people-mask 1 on`. The output goes black over every mannequin's body. No alignment is needed for the virtual camera: in the simulation the projector's place in the 3D room is exact.
4. `shadow-outline 1 on` (then `shadow-outline 1 sparks`, `… echo`): the outline appears around every mannequin.

Simulated people never reach the locked Show view unless **Allow simulation in Show** is ticked.

## During the show

- The mask works in the Show view and while the editor is behind other windows or minimised, as long as the projector output is on screen.
- **People mask and Shadow outline on/off are the only such changes allowed in Show**: `lumencast-cli send "people-mask 1 off"` or `"shadow-outline 1 off"` (or MCP `set_people_mask` / `set_shadow_outline` with `on`). Nothing else about them can change while locked.
- **Blackout** still overrides everything.
- **The camera stops** (unplugged, lost): the mask fades out over a second and Health says `People mask on P1: camera lost`. The show keeps playing, people are lit again until the camera is back; it fades back in by itself.
- **The mask suddenly covers most of the image** (it jumps past 60% within half a second, or covers 90%: the camera sees the projection, or the light changed): instead of blacking out the show, the mask fades out and Health says `it covered most of the image, so it is paused`. It comes back once it covers less than half. Someone walking up to the lens grows the mask gradually and stays masked.

## Commands

| Command | What it does |
|---|---|
| `people-mask 1 on` / `off` | Switch it (also in Show). |
| `people-mask 1` | Report the settings. |
| `people-mask 1 camera FaceTime HD Camera`, `people-mask 1 camera default` | The camera. |
| `people-mask 1 grow 60`, `people-mask 1 feather 15` | Grow and Feather (projector pixels at 1080 lines). |
| `people-mask 1 mode black`, `people-mask 1 mode dim 0.2` | Black, or dim to a level. |
| `shadow-outline 1 on` / `off` | Switch the shadow outline (also in Show). |
| `shadow-outline 1 style neon` (or just `shadow-outline 1 neon`) | Glow, neon, contours, sparks or echo. |
| `shadow-outline 1 color cycle`, `… color content`, `… color 1 0.3 0` | Cycling colours, from the picture, or a fixed colour (red green blue, 0..1). |
| `shadow-outline 1 thickness 12`, `… strength 0.6`, `… speed 2`, `… fill on` | Thickness (projector pixels at 1080 lines), strength, speed, filling the shadow. |
| `align-camera 1 default start` | Run the dots on the running editor. |
| `align-camera 1 default point 0.1 0.12 0 0` … then `align-camera 1 default solve` | Enter point pairs (camera picture x y, projector image x y, 0..1) by hand and solve. |
| `align-camera 1 default clear` | Forget the alignment. |
| `simulate at-projector 1` | A virtual camera at P1's lens. |
| `fx 1 space aligned` | Place a people effect through the alignment. |

`status` ends with each mask's state, for example `; people mask P1 working (…)`, and each outline's (`; shadow outline P1 working (glow, 0.05 ms)`). `list` and `get-project` show the settings and the alignments. Agents use `set_people_mask`, `set_shadow_outline` and `align_camera` (see [Agents and MCP](12-ai-agents-mcp.md)).

## Limits

- **One camera cannot see people hidden behind others.** Someone standing in another person's shadow, seen from the camera, is masked only as far as the front person covers them. Next to the lens that is exactly the projector's view, so it rarely matters.
- **Parallax.** The alignment is exact for the wall. The further the camera is from the lens, the more a person standing well in front of the wall is offset in the mask (about camera-to-lens distance × the person's distance from the wall / the projector's distance from the wall). Mount the camera next to the lens, or raise Grow; with full calibrations of both, Lumencast uses the people's depth instead of the wall.
- **Latency.** Very fast movement (running, a swung arm) can briefly outrun the mask; raise Grow if you see light on people's edges.
- **The camera sees the projection.** A normal camera next to the lens sees the projected picture on people too, which can confuse the tracker; the segmentation model copes better. An infrared camera with an 850 nm light ignores the projection.
- Dim **Level** is a share of the light, so 0.5 looks brighter than half.
- **The outline follows the mask, not the body.** It hugs the people mask (grown, held a moment and pushed ahead of moving people), so it is a little larger and rounder than the person; the mask's grid is coarse, so the outline is smoothed rather than following every finger.

Back to: [Following people](07-following-people.md) · [Show day](10-show-day.md) · [Calibration](13-calibration.md).
