# Looks

The **Look** section on the left decides what the selected surface shows. Its heading reads "Look · NAME". With nothing selected it says "Select a surface to choose what it shows."

At the top is a live preview of the surface's content. Below it is **Source**, with four choices: **Pattern**, **Image**, **Camera**, **Scene**.

Contents: [Pattern](#pattern) · [Image](#image) · [Camera](#camera) · [Scene](#scene) · [Brightness](#brightness) · [React to movement](#react-to-movement) · [Advanced](#advanced) · [Video (later)](#video-later)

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

**Scene** is the trompe-l'œil source: the surface becomes a window into a generated 3D scene, correct from one viewer position. Choose **Scene** in **Source**, then pick the scene and adjust **Depth**, **Punch**, **Light** (when the scene uses it), **Speed** and **Colours**. The **Viewer** block below sets the surface's real **Wall size** and where the viewer stands. Full explanation and setup: [Trompe-l'œil](08-trompe-loeil.md).

![Scene controls with the Viewer block](../../design/screenshots/18_look_scene.png)

## Brightness

**Brightness** (0 to 1, default 1) is how strongly the surface shows. It works on patterns, images and the camera. A surface at 0 shows nothing. A lower value lets the surfaces below it show through (see [Order](04-surfaces.md#order-whats-on-top)).

Brightness and the **eye** icon are different: the eye hides the whole surface, Brightness fades it. The text command `opacity` sets the same thing.

## React to movement

Available for Pattern and Camera sources, not Image. Turn on **React to movement** and what the camera sees moving changes the surface. Full walk-through: [Tutorial: react to the audience](06-tutorial-interactive-camera.md).

- **Camera:** shown when the surface is not itself showing the camera.
- A **meter** shows the movement the camera sees right now.
- **Sensitivity:** 0 to 1, default 0.5. How little movement gives the full effect.
- **Movement changes:** **Brightness**, **Speed** or **Size**. Speed and Size work on patterns only.
- **Rest level** (Advanced): the level when nothing moves.

## Advanced

Switch **Advanced** on (top bar) to add controls at the bottom of Look, without moving anything above: a **Points (projector pixels)** table and the **Rest level** slider. Advanced also fills in the command field in the bottom bar, the frame rate on chips, lens shift in the output popover, and more room settings. Turning Advanced on or off never moves a control.

## Video (later)

**Later.** Video playback is not in the app. A video source is planned after the show.

Next: [Tutorial: react to the audience](06-tutorial-interactive-camera.md).
