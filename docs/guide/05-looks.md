# Looks

The **Look** section on the left decides what the selected surface shows. Its heading reads "Look · NAME". With nothing selected it says "Select a surface to choose what it shows."

At the top is a live preview of the surface's content. Below it is **Source**, in two rows: **Pattern**, **Image**, **Video** and **Camera**, **Scene**, **People**.

Contents: [Pattern](#pattern) · [Image](#image) · [Video](#video) · [Camera](#camera) · [Scene](#scene) · [People](#people) · [Brightness](#brightness) · [React to movement](#react-to-movement) · [Advanced](#advanced)

## Pattern

A pattern is a built-in generator: no files needed. Choose one in the **Pattern** list.

| Pattern | What it is | Colours | Speed and Size |
|---|---|---|---|
| **Test card** | Grid, centre ring and cross, scrolling colour bars, a sweep line, a frame counter, an orange border and coloured corner blocks. Use it to line up. | none | no |
| **Solid colour** | One flat colour. | 1 | no |
| **Plasma** | Slow flowing blobs that blend the two colours. | 2 | yes |
| **Rings** | Thin rings spreading outward from the centre, alternating between the two colours. | 2 | yes |
| **Stripes** | Diagonal stripes in the two colours. | 2 | yes |
| **Pulse** | A glow that pulses between the two colours, brighter in the middle than at the edges. | 2 | yes |
| **Outline grid** | A border, a grid and diagonals in one colour, with a sweep line. | 1 | yes |

Controls:

- **Colours:** one or two swatches. Click a swatch to open the colour picker. The first is the main colour, the second the secondary colour. Switching away from a pattern and back keeps your settings.
- **Brightness:** 0 to 1. See [Brightness](#brightness).
- **Speed:** the slider covers 0 (frozen) to 5. Its numeric field accepts the full command range, 0 to 10. The default 1 is normal speed.
- **Size:** the slider covers 0.2 to 4. Its numeric field accepts the full command range, 0.05 to 10. The default 1 is normal size.

Speed and Size appear only for animated patterns (everything except Test card and Solid colour). Values outside the slider's part of the range are never clamped merely by opening Look, so agent- or command-set values stay intact. See [Command line](11-command-line.md).

## Image

Show a PNG or JPEG picture on a surface. Other file types are refused with "Can't show that file: images must be PNG or JPEG files".

Three ways to put a picture on a surface:

1. **Drop** a PNG or JPG file from your file manager onto the canvas.
   - Dropped on a surface: it goes on that surface (an outline and the label "Show on NAME" show where it will land).
   - Dropped on empty canvas: it makes a new full-size surface named after the file ("Drop to add a full-size surface with this image").
   - Dropped elsewhere in the window (for example over the Look section): it goes on the selected surface.
2. Click **Image** in **Source**, then **Choose file…** ("Drop a PNG or JPG on the surface, or choose a file.").
3. Use the text command `source 1 image poster.png` (see [Command line](11-command-line.md)).

When a picture is set, the Look section shows its file name and size (for example `poster.png · 1920×1080`) and two buttons: **Replace…** and **Remove** (shows the pattern again).

How the picture is fitted to the shape (cropped, stretched, or with bars) is not set by any control. Check it in the app with your own picture.

**Where the file is stored.** If the picture is in the project's folder (or below it), Lumencast stores a relative path, so you can copy the whole show folder to another computer. Otherwise it stores the full path. An untitled project has no folder yet, so save the project first, then add pictures from the same folder. **Save as…** to another folder keeps paths pointing at the same files.

**Missing files.** If the file cannot be found, the Look section says "NAME can't be found." in amber and offers **Locate…**. The surface shows a dim test card until you locate the file. If the file is damaged you see "NAME can't be read (PNG or JPG only)." Always test on the show computer.

![Image look](../../design/screenshots/09_look_image.png)

## Video

Show an MP4 or MOV movie on a surface (H.264, HEVC and ProRes are decoded in hardware on macOS; Windows and Linux builds say video is not supported yet). Sound is ignored.

Ways to put a movie on a surface:

1. **Drop** an `.mp4`, `.mov` or `.m4v` file on a surface or on empty canvas, exactly like an image.
2. Click **Video** in **Source**, then **Choose file…**.
3. Click one of the **Samples** (**Waves**, **Plasma**, **Aurora**): looping abstract clips that come with Lumencast.
4. **File > Import Image or Video…**.

Controls:

- The file name, its size and its play position (`0:03.2 / 0:10.0`). A missing file reads "NAME can't be found." and offers **Locate…**; the surface shows the dim test card meanwhile.
- **Play / Pause**, **Restart** and the position slider: live only, never saved and never an undo step.
- **At the end:** **Loop** (no gap), **Play once** (stops on the last frame) or **Back and forth**.
- **Speed:** the slider covers 0.1 to 2; the field accepts 0.1 to 4.
- **Replace…**, **Remove** (back to the pattern).

A cue records a video look like any other and can crossfade to or from it. Two surfaces showing the same file share one player (and its speed). Text commands: `source 1 video clips/waves.mp4`, `video 1 speed 0.5`, `video 1 loop pingpong`, `play 1`, `pause 1`, `restart 1`, `seek 1 4.5`.

## Camera

Show a live webcam picture on a surface.

1. Select the surface and click **Camera** in **Source**. Lumencast asks for camera access straight away, from this click, never later behind a projector window.
2. Under **Camera**, pick the device from the list. **Default camera** means the first camera found. If a camera you used earlier is unplugged, its name shows with "(not connected)".
3. **Mirror** flips the picture left to right, like a mirror. It is on by default.

Messages you may see under the controls:

| Message | What to do |
|---|---|
| "Lumencast needs to use the camera." with **Allow camera** | Click it. macOS shows its prompt. |
| "Asking macOS…" | Wait a few seconds. |
| "macOS didn't show the camera prompt. Open Lumencast from its app icon, or allow it in System Settings → Privacy & Security → Camera." with **Open system settings** and **Try again** | Start Lumencast from the app bundle. See [Troubleshooting](troubleshooting.md#the-camera-prompt-never-appears). |
| "Camera access is turned off for Lumencast." with **Open system settings** | Turn it on in System Settings, Privacy & Security, Camera. |
| "Starting camera…" | Wait. |
| "No camera found. Plug one in or pick another source." | Connect a camera. |
| "Camera disconnected. Showing the last picture." | Replug it. Lumencast retries every two seconds. |
| "Camera problem: …" | The text explains the problem. |

When a camera is running, the bottom bar shows its name and frame rate, for example `camera FaceTime HD Camera · 30 fps`. Lumencast asks the camera for 1280×720 at 30 frames per second.

The camera starts only when a surface needs it, and stops when none does.

![Camera look](../../design/screenshots/08_look_camera.png)

## Scene

**Scene** is the trompe-l'œil source: the surface becomes a window into a generated 3D scene, correct from one viewer position. Choose **Scene** in **Source**, then pick the scene and adjust **Depth**, **Contrast**, **Light** (when the scene uses it), **Speed** and **Colours**. The **Viewer** block below sets the surface's real **Wall size** and where the viewer stands. Full explanation and setup: [Trompe-l'œil](08-trompe-loeil.md).

![Scene controls with the Viewer block](../../design/screenshots/18_look_scene.png)

## People

Effects that follow the people a camera sees. Click **People**, then pick the **Effect**: **Silhouette**, **Follow spot**, **Footsteps** or **Drawable wall**. Lumencast asks for camera access at that click. Everything outside the effect is black, so only the effect is lit. Full guide: [Following people](07-following-people.md).

**Silhouette** (the headline effect) colours the people's bodies. Pick a **Style**, a **Palette** (Neon, Aurora, Lava, Ocean, Rainbow, Mono, or the surface's own two colours) and the style's sliders:

| Style | What you see | Sliders |
|---|---|---|
| **Liquid colour** | Flowing colour inside the body; moving makes it flow faster. | Speed, Scale, Motion boost |
| **Rainbow echoes** | Past silhouettes trail behind the person, each in another colour, fading. | Hue shift, Fade, Trail |
| **Neon outline** | A glowing edge, with 1 to 3 offset lines. | Thickness, Glow, Colour cycle, Lines |
| **Ripples** | Water over the whole surface; people send waves across it. Optionally bends a backdrop instead. | Wave speed, Damping, Strength |
| **Reveal / cut-out** | A backdrop (the pattern, an image or a video) shows only inside the people, or everywhere except them. | Edge glow |
| **Particles** | Glowing sparks thrown off moving edges, drifting away. | Amount, Size, Drift |

**Echo trail** and **Outline** add the trail and the neon edge to any style. **Mask level** and **Feather** set where the body's edge is and how soft.

**Follow spot**: a soft light on each person (**Size** in metres, **Softness**, **Intensity**, **On the** body, feet or head). **Footsteps**: prints every **Every** metres walked, left foot colour A, right colour B, fading over **Fade** seconds. **Drawable wall**: a hand held still over the surface for **Hold** seconds (or, with a calibrated room, within **Reach** of the wall) paints in the surface's colours; **Clear drawing** wipes it, **Save as PNG…** keeps a copy (strokes are never saved with the project).

Under every effect: the **Camera** it watches (a webcam, a network camera, a video played as a camera, or a simulated camera), **Mirror** (on for a camera facing the people), **Flip**, **Fill** or **Stretch**, the **Crop** of the camera picture and **Placement**: **Auto** uses the room when the camera is calibrated, **Camera picture** always maps the picture onto the surface. A status line says which is in use and how many people are seen. **Open Cameras panel** shows what the camera sees.

## Brightness

**Brightness** (0 to 1, default 1) is how strongly the surface shows. It works on patterns, images and the camera. A surface at 0 shows nothing. A lower value lets the surfaces below it show through (see [Order](04-surfaces.md#order-whats-on-top)).

Brightness and the **eye** icon are different: the eye hides the whole surface, Brightness fades it. The text command `opacity` sets the same thing.

## React to movement

Available for every source except Image. Turn on **React to movement** and what the camera sees moving changes the surface. The text command `react-input <surface> people|nearest` makes the number of people (three or more is the full effect) or how close the nearest person is drive it instead of movement. Full walk-through: [Tutorial: react to the audience](06-tutorial-interactive-camera.md).

- **Camera:** shown when the surface is not itself showing the camera.
- A **meter** shows the movement the camera sees right now.
- **Sensitivity:** 0 to 1, default 0.5. How little movement gives the full effect.
- **Movement changes:** **Brightness**, **Speed** or **Size**. Speed and Size work on patterns only.
- **Rest level** (Advanced): the level when nothing moves.

## Soft edges

Turn on **Soft edges** and the surface fades to black towards its outline, so its content melts into the dark room and no rectangle shows on the wall. It is off for every surface until you switch it on, so existing shows look exactly as before.

- **Width:** 0 to 400 projector pixels (measured on a 1080-line image, so it looks the same at any resolution), default 80. How far in from the outline the fade reaches. It is measured on the projector's image, so a quad you stretched across a wall fades by the same amount on every side, and its corners come out round. A fade wider than the surface is narrowed so its middle still reaches full light.
- **Shape:** **Smooth** (an even S-curve) or **Long fade** (stays dim for longer, so the fade looks wider and gentler).
- **Edges:** **All**, **Top and bottom** or **Left and right** (for example, only the top and bottom of a banner fade).

![Soft edges in the Look section, and the wall fading on the map](../../design/screenshots/48_look_soft_edges.png)

Off and on, side by side: [soft edges off](../../design/renders/soft_edges_off.png), [soft edges on](../../design/renders/soft_edges_on.png), [a drawn shape with the long fade](../../design/renders/soft_edges_drawn_shape.png), [projector edge fade](../../design/renders/projector_edge_fade.png).

Soft edges work on rectangles and on drawn shapes, dents included. A mask has no soft edges (it has its own **Feather**). With several surfaces selected, a change applies to all of them. To switch soft edges on or off for every surface of a projector at once, use **Soft edges on all surfaces** in the projector's output popover (one undo step; see [Projectors and outputs](03-projectors-and-outputs.md)). Text command: `soft-edges <surface> on|off|width <px>|shape smooth|long|edges all|top-bottom|left-right`.

### Full immersion: no visible borders

To make the projection feel like it has no edges at all:

1. Turn on **Soft edges** for each surface (or **Soft edges on all surfaces** on the projector chip).
2. If content fills the whole projector image, turn on **Projector edge fade** on the projector chip: the whole image fades to black towards its border, which hides the faint grey frame of the image.
3. Turn **Guides on projector** off (or go to the **Show** view): the outlines, corner labels and crosshair are editing aids and disappear from the projectors.
4. Know the physical limits. A projector cannot make true black: "black" still glows faintly, so the grey rectangle of the whole image can stay visible in a very dark room. Darker room content near the edges, a projector with high contrast, or a black matte (cloth or card) around the image help.

## Advanced

Switch **Advanced** on (top bar) to add controls at the bottom of Look, without moving anything above: a **Points (projector pixels)** table and the **Rest level** slider. Advanced also fills in the command field in the bottom bar, the frame rate on chips, lens shift in the output popover, and more room settings. Turning Advanced on or off never moves a control.

Next: [Tutorial: react to the audience](06-tutorial-interactive-camera.md).
