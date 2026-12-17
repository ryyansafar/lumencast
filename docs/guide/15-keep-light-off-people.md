# Keep light off people

When someone walks between the projector and the wall, the picture lands on their body and face (and dazzles them) and leaves a shadow on the wall. **Don't light people** fixes that: a camera sees the people, and the projector shows black (or a dim level) exactly where their bodies are. Nobody is lit, and the shadow reads as a clean, intentional cut-out.

The same camera alignment also makes every people effect (Silhouette, Follow spot, Footsteps, Drawable wall) land exactly where people are on the wall: see [Quick webcam setup](#quick-webcam-setup-for-the-people-effects).

**Shadow outline** goes the other way: instead of hiding the shadow, it draws around it, live: a glow, a neon line, rippling rings, sparks or an echo of where people just were. See [Shadow outline](#shadow-outline).

**Ignore the projection** keeps people visible to the camera while the projection lands on them (its colours on their bodies otherwise hide them against the wall). See [When the projection lands on people](#when-the-projection-lands-on-people).

Contents: [How it works](#how-it-works) · [Setting it up](#setting-it-up) · [Settings](#settings) · [When the projection lands on people](#when-the-projection-lands-on-people) · [Shadow outline](#shadow-outline) · [Quick webcam setup for the people effects](#quick-webcam-setup-for-the-people-effects) · [Testing with simulated people](#testing-with-simulated-people) · [During the show](#during-the-show) · [Commands](#commands) · [Limits](#limits)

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

Two more settings sit right under **Don't light people** (they work with it on or off):

| Setting | What it does |
|---|---|
| **Ignore the projection** | The camera also finds people the projection lands on. Needs the light learned once: see [When the projection lands on people](#when-the-projection-lands-on-people). Off by default. |
| **Hold people for** | When the camera loses someone for a moment (the projection hid them, a missed picture, a quick turn), they stay covered and followed where they were heading, for this long. Default 1 s; 0 drops them at once. It applies to every camera and to the people in the room. |

The line under the settings reads, for example, `people mask P1 working (FaceTime HD Camera, 30 masks/s, 0.4 ms, covers 12%, strength 1.00)`. It always says what reaches the projector: `waiting for the camera` until masks arrive, `camera lost — holding (0.4 s)` / `camera lost — fading (strength 0.42)` while a lost camera's last mask is still drawn, `paused: coverage jumped (past 60% within 0.5 s)` or `paused: covers too much (over 90%)` when the coverage cap fired, and `not drawn: …` with the reason when nothing is drawn. `, mask late (using last)` at the end means the mask processing fell behind for a moment and the last mask was used.

**Latency.** The camera and the model are always a little late (typically 60 to 120 ms), so a moving person is slightly ahead of their mask. Lumencast compensates in three ways: Grow; the masks of the last 150 ms are kept, so the trailing side never uncovers early; and where the body is arriving, the mask is pushed further ahead by how fast that edge moves. A cell turns on at half strength and only turns off again well below that, so soft edges do not flicker.

## When the projection lands on people

The projector lights people with the same colours and patterns as the wall behind them. To a normal camera they melt into the picture: the segmentation model can lose them, and the tracker's background model (which compares with a picture of the empty room) sees the whole changing wall as "people" or nothing at all. That is worst exactly when it matters: when someone walks in, and at fast edges.

**Ignore the projection** fixes this in software. Lumencast knows what each projector shows, so it can predict what the camera should see on the empty, lit wall, and find people as whatever does not match:

1. **Learn how the projection looks** (once, about 3 seconds): the projector shows black, white, red, green, blue and a mid grey (every other projector goes black), and the camera picture of each is taken. From them Lumencast learns, for every part of the camera picture, how the camera sees the room's own light and each of the projector's colours (with how the colours bleed into each other), the projector's and camera's brightness curve, and the camera's delay (the time from a new frame on the projector to the camera picture showing it).
2. **Every camera picture** is compared with the projector frame from one camera delay ago, warped into the camera picture through the alignment and passed through what was learned: the predicted picture of the empty lit wall. Where the live picture differs in colour, more than the brightness there explains, there is a person. A person in skin and clothes reflects the projected pattern differently from the wall, so they stand out even when the pattern is all over them.
3. That projection-aware mask is **combined** with the others: a pixel is a person if the segmentation model says so **or** the projection-aware mask does. Inside the projector's light it replaces the tracker's background model; outside it nothing changes. Every effect that uses the camera's person mask (Don't light people, Shadow outline, Silhouettes, hand tips) gets the combined mask.

### Setting it up

1. Align the camera to the projector first (**Align webcam to projector…**, above).
2. In the projector's chip popover, under **People**, switch on **Ignore the projection**. The line under it says `Needs light calibration`.
3. Click **Learn how the projection looks…** (also in the Align window, once the camera is aligned). Keep people out of the picture and the room's light as it will be during the show. It ends with, for example, `Learned how the projection looks: latency 120 ms (7 frames), fit 6% (good), lights 64% of the picture`. Under 10% is good, up to 25% usable; more than that, dim the room and learn it again.
4. The line now reads `Working (people in 8% of the lit area)`. Walk into the light: the mask should hold on you even where the projection is bright and busy.

![Ignore the projection](../../design/screenshots/50_ignore_the_projection.png)

What was learned is saved in Lumencast's data folder (one small file per projector, camera and alignment), not in the project: it describes this camera and projector in this room. It survives a restart. Aligning again (the camera moved) asks for the light to be learned again by itself.

### What keeps it safe

- **Cameras that change their exposure.** Most webcams brighten and re-balance their colours by themselves. Lumencast measures the camera's brightness and colour balance every picture on the wall away from people, so the prediction follows. While learning, it corrects the pictures the same way on parts of the picture the projector does not reach.
- **The wall's detail.** A poster or a seam the learned light misses is learned slowly, only where nobody stands.
- **No floods.** A patch bigger than a person is never reported, and when most of the lit area differs at once (the room's lights went on, the projector was changed) the projection-aware mask pauses instead of blacking out the show: `Paused: most of the picture differs from the learned light`. Don't light people's own safety (pause when it suddenly covers most of the image) still applies on top.
- **The camera moved.** When the empty wall keeps not matching for a few seconds, Health says `Ignore the projection on P1: camera seems to have moved: align again`, and the projection-aware mask stops until you align (and learn the light) again.
- **Where the camera cannot tell.** Where neither the room nor the projector gives enough light (for example on a person Don't light people has just blacked out, in a dark room), the projection-aware mask keeps what it had for a second and a half, and **Hold people for** keeps the person covered. A little room light, or **Dim** instead of Black, gives the camera something to see.

**Cost.** About 1 ms per camera picture on an Apple M2 (a 1280 × 720 webcam), on a thread of its own, plus a small copy of each learned projector's output read back after every frame (never waited for). The people mask processing itself (about 1.4 ms per new mask) also runs on its own thread now, so neither holds up the editor's frame.

### The hardware way: light the camera can see and the projector cannot

For a permanent installation, the most robust fix is a camera that does not see the projection at all:

- **An infrared camera.** A USB camera without an infrared-cut filter (many cheap "night vision" or "NoIR" webcams), an **850 nm infrared flood light** pointed at the people, and an **infrared-pass filter** over the lens. The projector's light is visible light, so it is invisible to this camera: people are seen against a steady wall whatever plays. It is just another camera in the Cameras panel, so everything works with it (align it like any camera; the dots are visible light, so align it with **Click 4 corners** or **Touch the dots**, or briefly take the filter off). Ignore the projection is then not needed.
- **The LD2450 radar.** A 24 GHz radar sensor that tracks up to three people's positions on the floor, ignoring light completely. The ESP32 sketch in `firmware/` sends them over Wi-Fi to the sensor bus (tick **Listen for sensors** in the Cameras panel). Radar people join the people in the room (Follow spot, Footsteps, events, the primary viewer); they do not draw a body mask.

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
- **The camera stops** (unplugged, lost): the mask stays drawn where it last was, at full strength for about a second, so a brief webcam dropout never re-lights anyone, and only then fades out over a second. Health and `status` say `camera lost — holding (0.4 s)`, then `camera lost — fading (strength 0.42)`, then `People mask on P1: no picture from its camera` once it has faded. The show keeps playing, people are lit again until the camera is back; it fades back in by itself.
- **The mask suddenly covers most of the image** (it jumps past 60% within half a second, or covers 90%: the camera sees the projection, or the light changed): instead of blacking out the show, the mask fades out and Health and `status` say which rule fired: `paused: coverage jumped (past 60% within 0.5 s)` or `paused: covers too much (over 90%)`. It comes back once it covers less than half. Someone walking up to the lens grows the mask gradually and stays masked.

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
| `align-camera 1 default light` | Learn how the projection looks to the camera (running editor, after the alignment; about 3 s). |
| `people-mask 1 ignore-projection on` / `off` | Ignore the projection. |
| `people-hold 1.5`, `people-hold` | Hold people the camera loses for 1.5 s (0..3, default 1); alone: report it. |
| `simulate at-projector 1` | A virtual camera at P1's lens. |
| `fx 1 space aligned` | Place a people effect through the alignment. |

`status` ends with each mask's state, for example `; people mask P1 working (…)`, each outline's (`; shadow outline P1 working (glow, 0.05 ms)`), Ignore the projection's (`; ignore the projection P1: Working (people in 8% of the lit area), 0.9 ms`) and how many people are held right now. `list` and `get-project` show the settings and the alignments. Agents use `set_people_mask` (with `ignore_projection`), `set_people_hold`, `set_shadow_outline` and `align_camera` (with action `light`) (see [Agents and MCP](12-ai-agents-mcp.md)).

## Limits

- **One camera cannot see people hidden behind others.** Someone standing in another person's shadow, seen from the camera, is masked only as far as the front person covers them. Next to the lens that is exactly the projector's view, so it rarely matters.
- **Parallax.** The alignment is exact for the wall. The further the camera is from the lens, the more a person standing well in front of the wall is offset in the mask (about camera-to-lens distance × the person's distance from the wall / the projector's distance from the wall). Mount the camera next to the lens, or raise Grow; with full calibrations of both, Lumencast uses the people's depth instead of the wall.
- **Latency.** Very fast movement (running, a swung arm) can briefly outrun the mask; raise Grow if you see light on people's edges.
- **The camera sees the projection.** A normal camera next to the lens sees the projected picture on people too, which can confuse the tracker and the segmentation model. Switch on [Ignore the projection](#when-the-projection-lands-on-people), or use an infrared camera with an 850 nm light, which does not see the projection at all.
- **Ignore the projection's limits.** Where two projectors overlap, both must have their light learned (each is learned with the other black). A person in the same colour as the wall, lit only by black content in a dark room, gives the camera nothing to tell them apart by; segmentation, the hold and the people mask's own margins cover them. A camera far from the lens also sees the shadows people cast on the wall as "different" and masks them too (harmless for Don't light people; the outline gets a little wider). Learn the light again when the room's own lighting changes a lot.
- **Radar and other cameras do not yet steer the mask.** A radar person or a person seen by another camera where this camera's mask has nothing does not (yet) widen the hold there; that is planned.
- Dim **Level** is a share of the light, so 0.5 looks brighter than half.
- **The outline follows the mask, not the body.** It hugs the people mask (grown, held a moment and pushed ahead of moving people), so it is a little larger and rounder than the person; the mask's grid is coarse, so the outline is smoothed rather than following every finger.

Back to: [Following people](07-following-people.md) · [Show day](10-show-day.md) · [Calibration](13-calibration.md).
