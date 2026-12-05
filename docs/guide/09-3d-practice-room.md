# The 3D practice room

The **Room** view is a virtual room with a virtual projector. You see where the light lands, work out how far back a projector has to stand, and edit surfaces directly on the walls, all without a projector. Use it to rehearse at home before a site visit.

Open it with **Room** in the top bar, or press **2**. Start there with `--room` (see [Install and first run](01-install-and-first-run.md#starting-options)).

Contents: [Practising without a projector](#practising-without-a-projector) · [Moving around](#moving-around-the-room) · [The trompe-l'œil viewer](#the-trompe-lœil-viewer) · [Placing a projector](#placing-a-projector) · [Throw ratio and lens shift](#throw-ratio-and-lens-shift) · [Editing surfaces in 3D](#editing-surfaces-in-3d) · [Your own room model](#your-own-room-model) · [Rendering a picture](#rendering-a-picture-of-the-room)

![The Room view](../../design/screenshots/04_room.png)

## Practising without a projector

1. On the first-run screen, choose **This screen**, or in a projector's output popover choose **Preview window (this screen)** or **3D room only**.
2. Draw surfaces in the **Map** view as usual.
3. Switch to **Room** to see them on the walls of a virtual room.

With **3D room only**, the projector has no window at all and only shows in the room.

## A box in the room

The room only has the objects your project has. The "Boxes and wall" sample has a box for its box faces; other projects start with an empty room. With nothing selected in the Room view, the panel's **Box in the room** section has **Add a box**, and for a project with a box: **Left / right**, **From the wall** (from the back wall to the box's middle), **Width**, **Height**, **Depth** (metres) and **Remove box**. The box is saved with the project.

Light is blocked by the box like by a real one: what lands on the box does not also appear on the wall behind it, so a face that does not land on the box shows where it really goes.

## Moving around the room

The hint line gives the controls: "Drag to orbit · scroll to zoom · drag a point along the wall · Shift-drag a projector to move it".

| Action | Result |
|---|---|
| Drag on an empty part of the view | Orbit the camera. |
| Scroll | Zoom. |
| Click a lit surface | Select that surface. |
| Click a projector's lens (the circle labelled `P1`) | Select that projector and show its placement. |
| Shift-drag a lens | Move that projector around the room at its current height. |
| Drag a point of the selected surface | Move that point across the walls (see below). |

## The trompe-l'œil viewer

When a projector has a **Scene** surface, the room shows that scene's viewer: a head at the eye position, sight lines to the surface corners, and a dashed line down to a ring on the floor where the viewer should stand. The position comes from the surface's **Viewer** settings and from where its corners land in the room. Only the first Scene surface of each projector gets a marker; if the corners do not all land on the room's walls, a note explains that its viewer is not shown.

Click **View from viewer** at the top left to put the room camera at that eye, looking at the surface. The camera stays there while you zoom; orbiting returns you to a free camera, as does clicking **Free view**. Use this to check the illusion from the sweet spot. Full setup: [Trompe-l'œil](08-trompe-loeil.md).

![The viewer marker in the 3D room](../../design/screenshots/20_room_viewer.png)

## Placing a projector

When no surface is selected, the left panel changes to **Projector · P1 in the room**. Click a lens, or click a bare part of a wall (no light on it) to deselect the surface, to see it. (When a surface is selected, the panel shows its Look instead.) The back wall of the room is the reference for distance.

| Control | Range | Meaning |
|---|---|---|
| **Distance from wall (m)** | 0.5 to 11 | How far the projector stands from the back wall. |
| **Height (m)** | 0.1 to 3.4 | Height of the lens. |
| **Left / right (m)** | -6 to 6 | Side to side. |
| **Turn (°)** | -90 to 90 | Turn left or right. |
| **Tilt (°)** | -60 to 60 | Tilt up or down. |
| **Lens** | list | Throw ratio: **Standard 1.2**, **Standard (1.5)**, **Short throw (0.8)**, **Ultra short (0.4)**, **Long (2.0)** or **Custom…**, which opens a numeric throw-ratio field. |

Under the controls, a line tells you the number you probably want: **Image on the wall: 2.00 m × 1.12 m** (for example). Type the real distance to your wall to see the true image size; until you change something, the panel reminds you: "Type the real distance to your wall to see the true image size."

A new projector uses **Standard 1.2**. A throw ratio outside the named lenses is shown as **Custom (N)** and can be edited in the numeric field.

With **Advanced** on, the panel adds **Throw ratio** (0.3 to 3), **Lens shift** (-0.6 to 0.6), **Brightness** (0 to 4), **Room light** (0 to 0.5), and **Load 3D model…**.

## Throw ratio and lens shift

**Throw ratio** is the distance from projector to wall divided by the width of the picture. It is on your projector's spec sheet, often as a range (for example 1.2 to 1.5 for a zoom lens). Use this to plan:

> picture width = distance ÷ throw ratio

A projector with a throw ratio of 1.5 standing 3 m from a wall makes a picture 2 m wide. The room panel does this sum for you and shows the height too, using the projector's resolution for the shape.

**Lens shift** moves the picture up or down without tilting the projector (so the picture stays square). In Lumencast it is the vertical shift in picture heights: 0 is centred, and 0.5 puts the bottom edge of the picture level with the lens. It is in Advanced, in both the room panel and the output popover (it is the same setting). Cheap projectors usually have no lens shift. They use keystone instead; switch keystone off and let Lumencast correct the shape.

## Editing surfaces in 3D

1. Select a surface (click its light, or pick it in the list).
2. Its points appear as rings on the walls, joined by an outline.
3. Drag a ring. The point follows the mouse across the geometry under it, and the picture on the projector follows. In other words, you place light where you want it on the walls and the projector's picture adjusts.

Everything can be undone with **⌘Z**.

## Your own room model

In Advanced, **Load 3D model…** loads a `.glb` or `.gltf` file, for example a model of a stage or building. **Remove model** goes back to the default room. A model error is shown under the buttons. Model files are not copied into the project, so keep them with it.

For the real venue, import a LiDAR scan instead (**File ▸ Import Scan…**): it is aligned with the room frame and used to calibrate projectors and cameras. See [Calibration](13-calibration.md).

## Rendering a picture of the room

Without opening the editor you can save the room as a picture: `lumencast-cli render show.ron --out room.png --room`. See [Command line](11-command-line.md#render).

Next: [Show day](10-show-day.md).
