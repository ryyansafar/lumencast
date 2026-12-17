# Following people

Lumencast can see the people in front of a camera and light them: their silhouettes in colour, a soft spot on each person, footprints where they walk, paint where they touch the wall. It works with **one webcam and no calibration** (the camera's picture is mapped onto the surface), and gets more exact once cameras are calibrated against the room. More cameras, network cameras and ESP32 sensors add up.

Contents: [Quick start with one webcam](#quick-start-with-one-webcam) · [Exactly on people: align the webcam](#exactly-on-people-align-the-webcam) · [The Cameras panel](#the-cameras-panel) · [The effects](#the-effects) · [Testing without people](#testing-without-people) · [Several cameras and sensors](#several-cameras-and-sensors) · [Setting up the space](#setting-up-the-space) · [Commands](#commands) · [Limits](#limits)

## Quick start with one webcam

1. Draw a surface over the wall (or use the whole projector image).
2. Select it, click **People** in **Source**. Accept the macOS camera prompt. (Run Lumencast from the app bundle so the prompt appears, see [Install](01-install-and-first-run.md#macos-use-the-app-bundle-for-shows-and-cameras).)
3. **Effect: Silhouette**, **Style: Liquid colour**. Walk in front of the webcam: your body appears on the surface in flowing colour.
4. If the picture is the wrong way round, toggle **Mirror**. If you appear too small or in the wrong place, use **Crop** (the part of the camera picture used) and **Fill** / **Stretch**.
5. Open **View > Cameras Panel** to see what the camera sees: the picture, people boxes with ids, skeletons, the silhouette mask.

![Liquid colour silhouettes](../../design/screenshots/40_silhouette_liquid.png)

## Exactly on people: align the webcam

The quickest exact setup with one webcam (a MacBook's is fine): put it so it sees the projection on the wall, then click the projector's chip and **Align webcam to projector…**. The projector shows 9 dots one at a time, Lumencast finds them in the webcam picture (`Dot 4 of 9 · found 4`) and saves how the picture maps onto the projector (`Aligned with 9 of 9 dots: 1.2 px error (good)`). From then on every people effect with **Placement: Auto** (or **Aligned to projector**) lands exactly where people are on the wall, and their shadows line up. The same alignment drives [Don't light people](15-keep-light-off-people.md), which keeps the light off people's bodies and faces. Details, the 4-click fallback and limits: [Keep light off people](15-keep-light-off-people.md#quick-webcam-setup-for-the-people-effects).

## The Cameras panel

**View > Cameras Panel** (also **Open Cameras panel** in Look) lists every camera that watches people as a live picture. Click a picture to enlarge it.

- **Add camera**: a connected webcam, or **Default camera**. **Add camera URL**: an MJPEG network camera (ESP32-CAM, phone camera apps). **Add video as camera…**: any MP4 or MOV, looping, treated exactly like a webcam. **Add phone camera**: an Android phone's camera over Wi-Fi, no app to install: scan the QR code, see [Use your phone as a camera](18-phone-camera.md).
- **Show**: **People** (boxes and ids; simulated people say SIM), **Skeletons** (pose keypoints), **Silhouette** (the mask; blue from the segmentation model, orange when the coarser tracker mask stands in), **Floor grid** (calibrated cameras only), **Room positions** (metres, calibrated cameras only).
- Per camera: **Tracking**, **Pose** (body keypoints, needed for the drawable wall and better feet and heads), **Mirror** (only when the camera's own picture is a mirror image: a phone app streaming its selfie view, or a camera looking through a mirror; tracking, the panel's picture and calibration then all use the picture flipped back, so calibrated room positions stay right; to flip how an effect looks on the wall use the effect's own **Mirror** in Look instead), **Background** or **Motion** mode, **Learn empty room** (step out of view and press it), **Record test clip** (20 seconds to an MP4, then **Add clip as camera**), **Remove**.
- The line under each picture gives the frame rate, the number of people, whether it is calibrated, and the models' state (for example `pose 18 ms · silhouette 9 ms`, or why a model is missing).

Cameras run only while a surface uses them, tracking is on for them, or the panel shows them. Camera access is only ever asked for from a click.

![The Cameras panel with simulated people](../../design/screenshots/39_cameras_panel.png)

How a camera sees people: a blob tracker finds silhouettes against the learned empty room (or by motion), a pose model (RTMO) finds 17 body keypoints per person with stable ids, and a segmentation model (Robust Video Matting) cuts out a soft per-pixel body mask for silhouettes. Each runs on its own thread on the newest picture only, so the editor never waits. Without the model files (`scripts/fetch-models.sh`; the app bundle includes them) the tracker alone still gives people and a coarser mask.

## The effects

All four are in Look under **People**; every setting is listed in [Looks](05-looks.md#people).

- **Silhouette**: six styles (Liquid colour, Rainbow echoes, Neon outline, Ripples, Reveal / cut-out, Particles) with palettes, plus an optional echo trail and outline over any style. Reveal shows the surface's pattern, an image or a video only inside (or outside) the people.
- **Follow spot**: a soft light circle on every person.
- **Footsteps**: prints every so many centimetres walked, pointing the way the person walks, left and right in turn, fading.
- **Drawable wall**: hold a hand still over the surface for 0.3 s and it paints until the hand leaves the surface. With a calibrated camera, a hand within 12 cm of the wall paints. **Clear drawing** (or `clear 1`) wipes it. For a drawing workshop choose a **Drawing camera** (often one close to the wall) and **Touch the dots** to align it: then only that camera's hands draw, exactly under the fingertips from any angle, several people at once, with a cursor ring for every hand. See [Draw on the wall](16-draw-on-the-wall.md).

| **Rainbow echoes** | **Follow spot** | **Footsteps** |
|---|---|---|
| ![Rainbow echoes](../../design/screenshots/41_silhouette_echoes.png) | ![Follow spot](../../design/screenshots/42_follow_spot.png) | ![Footsteps](../../design/screenshots/43_footsteps.png) |

**Picture, aligned or room.** Without calibration, the camera picture (or its crop) covers the surface: people show where the camera sees them. Once the camera is aligned to the surface's projector, **Placement: Auto** maps through that alignment (the Look says `Aligned to the projector`; you can also pick **Aligned to projector**). Once a camera is calibrated against the room and the surface's place in the room is known (its projector is calibrated, or the wall's real size was measured), **Placement: Auto** puts silhouettes, spots, prints and paint where people really are on the wall or floor. **Camera picture** always keeps the simple mapping.

A cue records a people look like any other and can fade between looks.

## Testing without people

- **Video as a camera.** Record yourself once with **Record test clip**, then **Add clip as camera** and choose that camera in the effect. The clip loops all day through the same pipeline as the webcam.
- **Simulate people.** In the Cameras panel, tick **Simulate people**, choose how many (1 to 6) and what they do (Mixed, Walk, Stand, Wave, Touch the wall, Crouch, Jump, Turn). Mannequins move in the 3D room and a **virtual camera** sees them exactly as a calibrated real camera would: keypoints, silhouette mask, room positions, and triangulation with a second virtual camera (**Add virtual camera**). While simulating, the first virtual camera is the **Default camera**: every effect (and people mask) set to the default camera follows the simulated people, even with a webcam plugged in, and the Look says `Following: Simulation (3 people)`. Effects set to a real camera by name keep it. `simulate at-projector 1` adds a virtual camera exactly at P1's lens (and makes it the default), to test [Don't light people](15-keep-light-off-people.md#testing-with-simulated-people) end to end. **Through the real models** feeds the virtual camera's rendered picture to the pose and segmentation models instead of the exact keypoints. Simulated people are marked SIM and never reach the locked Show view unless **Allow simulation in Show** is ticked. The Room view draws them as stick figures with their ids.

The mannequins walk in front of the main wall: its measured width (see [Calibration](13-calibration.md)), or 3 m, the wall the 3D room centres, when it has not been measured. The first virtual camera stands at the back facing the middle of that wall; **Add virtual camera** puts the next ones 1 m to either side, aimed at the room, and **Aim at the room** turns a camera to the floor in front of the wall's middle.

Command: `simulate on 3 walk`, `simulate off`.

## Several cameras and sensors

- Calibrate a camera with **Calibrate…** in the Room view's **Cameras** list or **Output ▸ Calibrate Camera…** (Floor (4 marks), Match to the scan or Projected dots; see [Calibration](13-calibration.md)). The Cameras panel then says *calibrated* for it and the effects switch to room placement.
- Each calibrated camera puts people in the room in metres: the feet where the ankles (or the bottom of the silhouette) meet the floor, the head straight above them, the hands on the wall when the person is close enough to touch it. A camera calibrated with floor marks only (no full position) gives the feet; the head is then taken as 1.6 m above them.
- When a camera tracks people with **Pose** on, the calibration wizards' [tap mode](13-calibration.md#tap-mode) and live check use that same pose model, so one camera never runs two.
- Two or more calibrated cameras that see the same person triangulate the head and hands from their rays (to about a centimetre in tests), which also fixes jumping and sitting.
- A person is counted once however many cameras see them, even when one camera's picture cuts off their feet (a camera low or close to them): that view is matched by where its ray through the body passes over the floor, and the other cameras' feet decide where they stand.
- **Listen for sensors** in the Cameras panel (or `sensors on`) merges people reported over the sensor bus (ESP32 mmWave radar, phones, MediaPipe or TouchDesigner on UDP 9100, WebSocket 9101, OSC 9000) with the cameras' people. Positions are smoothed and predicted 80 ms ahead, and the person nearest the sweet spot becomes the **primary viewer** for head-coupled scenes ([Trompe-l'œil](08-trompe-loeil.md#head-coupled-viewer)).

## Setting up the space

- **Mount the camera high and angled down.** People overlap less and the feet point is a good estimate of where they stand.
- **Keep the projection out of the camera's view** if you can. A bright, moving projection on a person confuses a normal camera; the segmentation model copes better than the tracker.
- **Dark venues:** an infrared camera (or a webcam without its IR filter) plus an 850 nm infrared light sees people without lighting the room and ignores the projector.
- **Learn the empty room** again when the lighting changes a lot (Background mode), or use **Motion** mode for a room that keeps changing.
- **Fix the camera** after calibration; if it moves, calibrate again.

## Commands

| Command | What it does |
|---|---|
| `source 1 silhouette neon` | A Silhouette in a style (liquid, echoes, neon, ripples, reveal, particles). |
| `silhouette 1 palette lava`, `silhouette 1 glow 0.8`, `silhouette 1 echo on` | Silhouette settings. |
| `source 1 follow-spot`, `source 1 footsteps`, `source 1 drawing` | The other effects. |
| `fx 1 size 0.6`, `fx 1 camera FaceTime HD Camera`, `fx 1 mirror off`, `fx 1 crop 0.1 0 0.9 1` | Effect and camera view settings. |
| `tracking FaceTime HD Camera on`, `pose off` | Tracking and pose for a camera. |
| `people` | Who is seen, per camera and in the room (live). |
| `learn-background` | Learn the empty room now (live). |
| `clear 1` | Wipe a Drawable wall (live). |
| `simulate on 3 walk` | Simulated people. |
| `simulate at-projector 1` | A virtual camera at P1's lens (the default camera while simulating). |
| `fx 1 space aligned` | Place an effect through the camera's alignment with the projector. |
| `people-mask 1 on`, `align-camera 1 default start` | [Keep light off people](15-keep-light-off-people.md#commands). |

Agents (MCP) can use `set_source` with the people effects, `list_people`, and every command above through `run_command`.

## Limits

- With one uncalibrated camera, effects show where the camera sees people, not where they are in the room. A camera beside the projector looks almost right; one off to the side needs **Crop** or calibration.
- With one calibrated camera, depth comes from the floor: jumping or sitting reads wrong. Two calibrated cameras fix it.
- The tracker sees silhouettes, not identities: two people standing close become one blob until they separate. The pose model separates them better.
- Strokes on a Drawable wall last for the session only (use **Save as PNG…**).

Back to: [Tutorial: react to the audience](06-tutorial-interactive-camera.md) · On to: [Trompe-l'œil](08-trompe-loeil.md) · See also: [Keep light off people](15-keep-light-off-people.md).
