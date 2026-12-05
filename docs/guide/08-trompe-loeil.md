# Trompe-l'œil

Depth illusions are built in. A **Scene** source makes a surface look like a hole, tunnel, window or extension of the room from one chosen eye position.

Contents: [How the illusion works](#how-the-illusion-works) · [What to measure](#what-to-measure-at-the-venue) · [Workflow](#workflow) · [Scenes](#scenes) · [Practising in the 3D room](#practising-in-the-3d-room) · [Illusions that hold up](#illusions-that-hold-up-from-wider-angles) · [Masking objects](#masking-objects-in-front-of-the-wall) · [Risks](#risks-to-plan-for)

## How the illusion works

A depth illusion is only correct from one eye position, the **viewer**, also called the **sweet spot**. Think of the wall as a window. For each projected pixel Lumencast follows a line from the viewer's eye through that point into a virtual 3D scene, and colours the pixel with what the line hits. From the sweet spot the wall looks like a window into that scene. From anywhere else the picture bends; this bending is the classic anamorphic look.

## What to measure at the venue

- **Wall size** (width and height, in metres) of each surface the illusion is on.
- **Viewer distance** from the wall (0.3 to 30 m).
- **Eye height**, measured upward from the surface's bottom edge (-10 to 10 m).
- **Left or right offset** of the viewer from the centre of the surface (-30 to 30 m).

Mark the sweet spot on the floor with tape and tell the audience where to stand. Until you enter a size, a surface is assumed to be 3 m wide, with its height estimated from its shape.

## Workflow

1. Map the wall as usual (see [Tutorial: your first wall](02-tutorial-first-wall.md)).
2. Select the surface. In **Look → Source**, choose **Scene**.
3. Pick a scene in the **Scene** list.
4. Adjust **Depth** (0 to 1), **Contrast** (0 to 1, extra contrast for projectors with grey blacks), **Light** where shown (0 to 360°: 0 right, 90 above), **Speed** and the two **Colours**.
5. In the **Viewer** block enter **Wall size** in metres. Then set **Distance (m)**, **Eye height (m)** and **Left / right (m)**, or drag the viewer dot in the sketch.
6. Stand on the sweet spot and look. Adjust depth first; shallow usually reads better.

![Scene controls with the Viewer block](../../design/screenshots/18_look_scene.png)

The command language can set the same things: `source 1 scene window`, `scene 1 depth 0.5`, `scene 1 contrast 0.4` (`punch` is its old name and still works), `scene 1 light 135`, `viewer 1 2.5 1.6 0`, and `size 1 3 1.7` (or `size 1 auto`). Scenes are `window`, `tunnel`, `cubes`, `room` and `bricks`.

## Scenes

All scenes are generated; they need no files.

| Scene | What you see |
|---|---|
| **Window to space** | A starfield, planets, a moon and a nebula behind the wall, inside a thin bright frame. |
| **Hole / tunnel** | The wall opens into a deep ribbed tunnel, with rings of light travelling inward. |
| **Pop-out cubes** | Cubes floating in front of the wall, slowly turning and casting soft shadows on it. |
| **Room extension** | A glowing grid room continuing behind the wall, fading into fog. |
| **Breaking wall** | Bricks pull out of the wall and fall, showing space behind it; then the wall comes back. |

## Practising in the 3D room

When a projector has a Scene surface, the Room view draws a viewer marker: a head at the eye position, sight lines to the surface corners, and a ring on the floor where the viewer should stand. The marker is measured from where the surface's corners land on the room's walls. If they do not all land on the walls, the room explains that the viewer is not shown.

Click **View from viewer** at the top left of the Room view to put the room camera at the eye. Click **Free view** (the same button while on) to orbit freely again.

![The viewer marker in the 3D room](../../design/screenshots/20_room_viewer.png)

![The room seen from the viewer](../../design/screenshots/21_room_from_viewer.png)

## Illusions that hold up from wider angles

Only one position is exactly right. Pick illusions that degrade gracefully when the audience is spread out:

- **Shallow depth** reads well from wide angles. A window that goes back one metre survives; a tunnel that goes back ten metres tears apart.
- **Add detail near the wall plane,** such as a frame, ledge or sill. Features on the wall surface stay correct from everywhere.
- **Put the sweet spot where most of the audience will be,** and make it a short walk from the entrance.
- **Keep depth moderate and movement slow.** Fast movement makes the error obvious.
- **Use Contrast** on a cheap projector whose black looks grey.

## Masking objects in front of the wall

Objects in front of the wall, such as a speaker, a table or a person's chair, break the illusion because the wall behind them is lit as if they were not there. Draw a **mask** over each one: press **M** (the Mask tool) and drag a rectangle over the object or click round it. A mask lights nothing and stays black over everything on its projector, whatever its place in the list. See [Surfaces](04-surfaces.md#masks).

![A mask over an object in front of the wall](../../design/screenshots/19_canvas_mask.png)

## Head-coupled viewer

In the **Viewer** block choose **Follow viewer** (command: `follow-viewer 1 on`). The illusion is then drawn for the head of the tracked person nearest the sweet spot, smoothed and predicted about 80 ms ahead, and the surface uses its measured size in the room. While nobody is tracked, the fixed viewer values are used.

It needs to know where the surface is in the room (a calibrated projector, or the wall's real size measured) and where heads are (a calibrated camera, the sensors, or the simulation). Until then Look says "Calibrate the room to follow viewers" and the fixed viewer is used. Try it without anyone in the room: measure the wall, turn on **Simulate people** in the Cameras panel and watch the illusion move. It works for one viewer at a time; everyone else sees a distorted picture. See [Following people](07-following-people.md).

## Risks to plan for

- **Real geometry.** Wrong wall size gives wrong depth, rarely something that looks broken.
- **Brightness.** Test on the real projector, in the real room light.
- **Several viewers.** There is one sweet spot. Choose illusions that fail softly.
- **Video content from other tools** (for example from a 3D program, rendered from the sweet spot) can be played with the [Video source](05-looks.md#video).

Next: [The 3D practice room](09-3d-practice-room.md).
