# Calibration: teach Lumencast the room

Calibration tells Lumencast where things really are, in metres: the floor, the main wall, each projector and each camera. Once it knows, a click on your feet in the camera picture lands under your feet on the floor, a surface drawn on a 3D scan of the venue is mapped from where the projector really is, and the 3D practice room matches the real room.

Contents: [The room frame](#the-room-frame) · [With your MacBook webcam (5 minutes)](#with-your-macbook-webcam-5-minutes) · [With a LiDAR scan](#with-a-lidar-scan) · [Calibrate a projector](#calibrate-a-projector) · [Map surfaces from the scan](#map-surfaces-from-the-scan) · [Calibrate a camera](#calibrate-a-camera) · [Tap mode](#tap-mode) · [Check](#check-the-marker-under-your-feet) · [Commands and agents](#commands-and-agents) · [Limits](#honest-limits)

Everything lives in the **Room** view (press **2**): the **Scan & calibration** section of the left panel, and the **Output** menu (**Align Scan…**, **Calibrate Projector…**, **Calibrate Camera…**, **Check Calibration**). **File ▸ Import Scan…** brings in a scan, **Surface ▸ Draw Surface on Scan…** draws on it. Each tool opens a small window at the top right; close it with its **×**. Every change is one undo step and is saved with the project.

## The room frame

All positions are in metres in one frame:

- **x** runs to the right along the main wall,
- **y** goes up,
- **z** comes out of the wall towards the audience.

The origin is the main wall's bottom-left corner on the floor. So a point 1.5 m along the wall, on the floor, 2 m out into the room is `x 1.5, y 0, z 2`. Measure with a tape from that corner.

Without a scan, the 3D practice room stands in for the venue: its back wall is the main wall.

## With your MacBook webcam (5 minutes)

The quickest setup: one built-in webcam and four tape marks on the floor. It gives the floor (where people stand), which is what footsteps and follow spots need.

1. **Place the laptop.** At the side of the space on a table or shelf, 1 to 1.5 m up, with the screen tilted back so the camera looks down across the floor where people will stand. Not facing the projector. From 3 m away a laptop camera sees about 4 m of floor. Do not move it afterwards; if it moves, calibrate again.
2. **Tape four marks** on the floor, a square of about 2 × 2 m in front of the wall is fine. Measure each one from the main wall's bottom-left corner: how far along the wall (x) and how far out from it (z).
3. In the **Room** view, under **Cameras**, click **Calibrate…** next to the camera (on a Mac it is called something like *FaceTime HD Camera*). If macOS asks, allow camera access.
4. Pick **Floor (4 marks)**. Type each mark's x and z into the table (the defaults are a 2 × 2 m square from x 0.5, z 1).
5. Click mark 1 in the camera picture, then 2, 3 and 4. The built-in camera is shown mirrored, like a mirror; the points are kept the right way round. Untick **Mirror the picture** if that confuses you. If the camera's own stream is a mirror image (its **Mirror** is ticked in the Cameras panel, for example a phone streaming its selfie view), the window shows the stream as it arrives and the calibration is solved on it flipped back, the same picture people are tracked in, so tick that Mirror before you calibrate.
6. Click **Solve**. The window reports the error in pixels (under 3 px is good) and, when the camera looks down at an angle, its field of view too: then the camera has a full position, not just the floor.
7. **Live check** turns on by itself: a grid every 0.5 m is drawn on the floor in the picture. Stand in the space and click your feet in the picture: every projector shows a gold ring with a cross at that spot. If it sits under your feet, you are calibrated.

No tape? Tick **Projector shows the marks** and the projector draws the four numbered marks on the floor where it thinks they are (good enough when the projector's placement in the 3D room is right, better after [projector calibration](#calibrate-a-projector)).

No mouse at the camera? Use [tap mode](#tap-mode): stand on each mark and hold still.

## With a LiDAR scan

An iPhone or iPad Pro with LiDAR scans a room in a few minutes. Lumencast then calibrates against the real geometry: walls, floor, boxes, pillars.

**Scan the venue** (before the event, with the room as it will be on show day):

- Apps: **Polycam**, **Scaniverse**, **3D Scanner App** (LiDAR mode), or any **RoomPlan** app for clean flat walls.
- Walk slowly, cover the floor in front of the wall, the whole main wall up to its top edge, and any objects you want to project on.
- Export **GLB** (best: keeps colours and textures), glTF, OBJ (+ MTL and textures) or PLY (mesh or point cloud), **in metres** (the iPhone apps export metres). USDZ is not read yet: convert it to GLB with Reality Converter or Blender.

**Import and align it:**

1. **File ▸ Import Scan…** (or **Import scan…** in the panel). The scan appears on the floor in front of the wall and the **Align the scan** window opens. Large scans are reduced to 1.5 million triangles (or 2 million points) and textures to 4096 pixels; the panel says what was reduced.
2. **Click 3 points on the floor**, spread out, not in a line.
3. **Click 2 points along the bottom of the main wall**, where it meets the floor. The left end becomes the origin, so click at the wall's real left end if you can.
4. Optional: **click the wall's top-left and top-right corners** to measure it (or **Skip**). The panel then shows *Main wall: w × h m*.
5. Click **Done**. Red, green and blue axes (x, y, z) mark the origin.

Orbit (drag) and zoom (scroll) to find the spots; clicks land exactly on the scan, and the point under the mouse shows its room coordinates.

**Wrong size?** If the app exported centimetres, millimetres or inches, pick the unit under **Scan units**, or type the factor in **Scale**. An aligned scan keeps its alignment when the scale changes. **Show the scan** hides it; **Scan light** changes its shading.

Then calibrate the projector against it.

## Calibrate a projector

Lumencast projects 6 to 12 numbered white dots on black; for each one you show it where the dot really lands. From that it works out the projector's position, aim, throw ratio and lens shift.

1. Select the projector (the outputs strip), then **Output ▸ Calibrate Projector…** (or **Calibrate P1…** in the panel).
2. Choose how many **Dots** (8 is a good start) and click **Show the dots**. The dots keep clear of masks.
3. Look at the real wall: the current dot has a gold ring. In the Room view, click exactly where that dot lands on the scan (or the practice room). The next dot is ringed. Orbit and zoom as you go.
4. When 6 or more are in, it solves by itself (or click **Solve**). Each dot shows its error in pixels; a dot much worse than the others turns red: click **Redo** next to it and click it again. **Start over** lays the dots out again.
5. The window reports where the projector is (with an uncertainty in cm), its throw ratio and lens shift, and the projector moves to that place in the 3D room.

**Put a few dots on the floor or on a box.** Dots that are all on one flat wall tell Lumencast where the projector is, but not its lens: then the throw ratio and lens shift come from the projector's placement, and the window says so.

How it works: a direct linear solve for a first guess, then a least-squares refinement that also uses what Lumencast knows (square pixels, the throw ratio and lens shift from the placement). Only plain point correspondences are used.

## Map surfaces from the scan

With the projector calibrated, draw a surface straight onto the scan:

1. **Surface ▸ Draw Surface on Scan…** (or **Draw on scan…**).
2. Click a flat part: a wall, a box side, a pillar's face. Lumencast fits a plane to the scan around the click.
3. Click the corners of the surface on that face. Four make a quad; more make a shape.
4. Click **Finish**. It becomes a surface of the current projector, its corners computed from where the projector really is.

These surfaces follow the calibration: when you calibrate the projector again, they move with it. Flat faces only for now; true per-pixel mapping onto curved geometry is **Later**.

## Calibrate a camera

Open the camera's wizard from the **Cameras** list (**Calibrate…**) or **Output ▸ Calibrate Camera…**. Three ways:

| Method | You need | You get |
|---|---|---|
| **Floor (4 marks)** | 4 or more marks on the floor at measured positions | The floor (feet positions); a full position too when the camera looks down at an angle |
| **Match to the scan** | A scan or the practice room, 6 or more features you can see in both | Position, aim and field of view |
| **Projected dots** | A calibrated projector the camera can see | Position, aim and field of view, automatically |

**Match to the scan.** Click a sharp feature in the camera picture (a corner, an outlet, a poster's corner), then the same feature in the Room view. Repeat 6 or more times, spread out, not all on one wall. **Solve.** Each point's error is in the result; **Remove the last pair** undoes one.

**Projected dots.** Dim the room, point the camera at the projection, keep everyone out of the picture and click **Start**. The calibrated projector shows dots one at a time; the camera finds each one (the difference from a dark picture) and, since Lumencast knows where each dot lands, solves the camera. It reports how many dots it found; it needs 6.

The result is saved with the project, and the people effects use it straight away ([Following people](07-following-people.md#several-cameras-and-sensors)). **Clear** in the Cameras list forgets it.

## Tap mode

Tap mode measures a point without a mouse at the camera: you touch the projected target, or stand on it.

- **Find a hand or feet**: the pose model watches the camera. Hold a hand on a wall target (**Hand on the wall**) or stand on a floor target (**Feet on the floor**) and keep still for 1 second: the point is captured with a chime and the next target comes up. It needs the pose model: run `scripts/fetch-models.sh` once (see [Following people](07-following-people.md)). When the camera already tracks people with **Pose** on (Cameras panel), tap mode uses that pose model instead of starting a second one; the line under the switches says so.
- **Find a printed tag**: print the AprilTag sheet [apriltag-36h11.svg](apriltag-36h11.svg) (tag family 36h11) and hold a tag still on the spot for 1 second. Works without the pose model, in any light the camera can see in.
- **Capture in 3 s** (Space): the camera picture freezes 3 seconds later; click your hand or foot in it.

In the camera wizard, tap mode marks the floor marks (**Floor**) or the picture side of a pair (**Match to the scan**).

In the projector wizard, open **Tap mode (a calibrated camera watches)** and tick **Measure dots by touching them**: touch each dot (or stand on a floor dot) instead of clicking it. The camera's ray through your hand meets the scan where the dot lands. **Capture now** (Space) takes the hand, feet or tag seen at that moment. Calibrate the camera first; tapping is a little less precise than clicking (a wrist is a few centimetres from the fingertip), so prefer clicking when you can see the dots in the scan.

## Check: the marker under your feet

**Output ▸ Check Calibration** (or **Check** in the Cameras list) opens the camera picture with the room drawn into it: the floor grid every 0.5 m and, when known, the main wall's outline. Click your feet in the picture and every projector marks that spot with a gold ring and cross. With **Find a hand or feet** on, or when the camera tracks people with **Pose** on in the Cameras panel, the marker follows the feet of the person nearest the camera by itself.

If the marker sits under your feet and the grid lies flat on the floor, you are calibrated. Do this again on show day after the gear is set up: one bumped camera or projector is enough to spoil it.

## Commands and agents

The same calibration works from the [command line](11-command-line.md) and for agents:

```
calibrate projector P1 start 8        lay out 8 dots (6..12), clear of the masks
calibrate projector P1 dot 1 0.42 1.83 0     where dot 1 landed, in room metres
calibrate projector P1 solve          solve and move P1 there
calibrate projector P1 clear          forget P1's calibration
camera-calibration "FaceTime HD Camera" clear
```

`list` and the MCP `get_project` tool include a short `space_summary`: what is calibrated and how well, never meshes or pictures.

## Honest limits

- With one camera, positions come from the floor: someone jumping or sitting reads wrong. Two calibrated cameras that see the same person triangulate the head and hands and remove that limit ([Following people](07-following-people.md#several-cameras-and-sensors)).
- Projector light on people confuses a normal camera; calibrate with the room lit, or use the printed tag.
- A laptop webcam has a wide, slightly distorted lens; errors grow towards the edges of the picture. Keep the marks near the middle.
- Calibration is only as good as the clicks. The error per point tells you which one to redo.
- Projector–camera calibration here uses plain point correspondences, one global solve per device and floor homographies only; no structured-light patterns.
