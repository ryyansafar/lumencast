# Following people

**Coming before the show.** The engine that finds and follows people is built and tested, but it is **not yet connected to the editor**. There is no button for it in today's app. This page explains what the engine does, the workflow planned for the editor, and how to set up a space so it works well. Labels in the planned workflow may change.

What you can do today instead: [React to movement](06-tutorial-interactive-camera.md), which reacts to how much moves, not to where people are.

Contents: [What the engine does](#what-the-engine-does-today) · [Planned workflow](#planned-workflow) · [Setting up the space](#setting-up-the-space) · [Settings and ranges](#settings-and-their-ranges) · [Limits](#limits)

## What the engine does today

The tracking engine (`lumencast-track`) takes camera pictures and returns the people in them. It uses no GPU and about a millisecond of processor time for a 1080p picture.

For each person it reports:

- a **stable id** (1, 2, 3… never reused while the program runs),
- the **centre** of the person's silhouette and their **feet** point (the bottom centre of their outline, where they stand),
- a **box** around them, how much of the picture they cover, and their **velocity**,
- a **confidence** from 0 to 1: 1 when clearly seen, lower when someone is hidden in a group, missing or tiny.

It also returns a **silhouette mask** (sharp, and a soft blurred version for glow effects) and a **motion amount** (how much of the picture changed).

How it finds people, in order: it shrinks each picture to a working grid of 320 by 180 cells, compares it with either a learned picture of the **empty scene** (the default, "Background" mode, which sees people who stand still) or the last few frames ("Motion" mode, which sees only people who move but copes with a changing background), ignores brightness changes that affect the whole picture, ignores any **ignore zones** you draw, cleans up speckle, joins the parts of a body, finds separate blobs, and tracks them. Positions are smoothed with a filter that is steady when someone stands still and quick when they move.

People are confirmed after about three consecutive frames. A person keeps their id for about half a second (15 frames at 30 per second) if they pass behind something. At most eight people are reported at a time, largest first.

A second piece, the **camera-to-projector mapping**, converts positions in the camera picture into positions in the projector's picture, from four pairs of points. Using the feet point, it can say where on the floor, and so where in the projection, someone stands.

## Planned workflow

This is the intended way to use it in the editor.

1. **Learn the empty background.** Clear the space and ask Lumencast to learn it. It averages about one second of camera pictures (30 frames). While it learns, no people are reported. The scene must be stable, so keep the projection out of the camera's view, or cover it with an ignore zone. It then keeps following slow lighting changes, and takes something that stays still for a long time (about a minute) into the background, such as a dropped bag.
2. **Calibrate with four points** (the camera side of this is in the app now: **Calibrate camera** with **Floor (4 marks)**, see [Calibration](13-calibration.md)). Mark four spots that you can see in the camera picture and that you also know on the projector's picture, spread out as a large four-sided area on the floor (no three in a line). Lumencast then knows how camera positions map to projector positions. This is why the camera and projector may be in different places.
3. **Choose an effect.** Effects that follow people are planned. The engine can supply a position for each person and a silhouette (including a soft one meant for glow effects), but which effects ship first, and what they are called, is not fixed yet.

The **Scene** source for depth illusions already has a fixed viewer; when this engine is connected, a tracked person may be able to become that viewer, so an illusion stays correct as one person walks. That is an experiment and works for one person at a time. See [Trompe-l'œil](08-trompe-loeil.md).

## Setting up the space

The engine only works as well as the picture it gets. These are practical recommendations.

- **Mount the camera high and angled down.** A steep downward angle separates people from each other and makes the feet point a good estimate of where they stand. A camera at eye level sees people overlap.
- **Keep the projection out of the camera's view,** or exclude it with ignore zones. A moving, bright projection looks like movement to the engine.
- **Use an infrared camera and an infrared light for dark venues.** A webcam with its infrared filter removed, or a camera made for infrared, plus an **850 nm infrared illuminator**, lights people for the camera without lighting the room, and is not affected by the projector's visible light. This is general practice for interactive projection, not something Lumencast checks.
- **Keep the room's light steady.** The engine ignores brightness changes that hit the whole picture, but not changes in one corner.
- **Use a camera with a fixed exposure** if it has the setting, so it does not constantly adapt.
- **Fix the camera in place** after calibration. If it moves, calibrate again.

## Settings and their ranges

The engine has these settings, each with a default for a 30 frames per second webcam. Values outside the range are refused.

| Setting | Default | Range | What it does |
|---|---|---|---|
| Mode | Background | Background or Motion | See above. |
| Threshold | 18 | 1 to 254 | How much brighter or darker than the background a cell must be to count. Raise it if you get false people. |
| Learn frames | 30 | 1 to 600 | Frames averaged into the empty background. |
| Learning rate | 0.002 | 0 to 1 | How fast the background follows slow lighting drift. |
| Absorb after | 1800 frames | 0 to 60000 | A still object becomes background after this long (0 = never). |
| Motion window | 3 | 1 to 8 | Motion mode: frames compared. |
| Close radius | 2 | 0 to 8 | Joins parts of one body; larger also joins people standing close. |
| Minimum area | 0.002 | 0 to 0.5 | Ignore blobs smaller than this fraction of the picture. |
| Maximum jump | 0.1 | 0.001 to 2 | Largest move per frame for a blob to keep a person's id. |
| Linger | 15 frames | 0 to 300 | How long a hidden person keeps their id. |
| Confirm | 3 frames | 1 to 30 | Frames before a new blob counts as a person. |
| Maximum people | 8 | 1 to 64 | Most people reported. |
| Glow radius | 4 | 0 to 16 | Blur of the soft silhouette mask. |
| Mirror | off | on or off | Flip left and right in everything reported. |
| Ignore zones | none | polygons of 3 or more points | Areas where nothing counts as a person. |

## Limits

- It sees silhouettes, not faces or identities. Two people who stand very close become one blob until they separate.
- It needs a steady background. A projection in view, or a lot of moving curtains, will confuse it.
- It follows people on a floor plane. Calibration assumes the four points lie on one flat surface.

Back to: [Tutorial: react to the audience](06-tutorial-interactive-camera.md) · On to: [Trompe-l'œil](08-trompe-loeil.md).
