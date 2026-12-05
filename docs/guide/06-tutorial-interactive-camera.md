# Tutorial: react to the audience with the camera

Goal: make a surface on your wall get brighter, faster or bigger when people move in front of a webcam, then show the webcam itself as a "magic mirror".

You need: the wall from [Tutorial: your first wall](02-tutorial-first-wall.md) (or any project with one surface), and a webcam (the built-in one works for a first try). On macOS, run Lumencast from the app bundle (see [Install and first run](01-install-and-first-run.md#macos-use-the-app-bundle-for-shows-and-cameras)), or the camera prompt may never appear.

Contents: [1 Turn it on](#1-turn-on-react-to-movement) · [2 Choose what changes](#2-choose-what-movement-changes) · [3 Tune](#3-tune-sensitivity-and-rest-level) · [4 Place the camera](#4-place-the-camera) · [5 Latency](#5-latency) · [6 Magic mirror](#6-a-live-camera-magic-mirror) · [Limits](#what-this-does-not-do)

How it works: Lumencast shrinks each camera picture to a tiny grey thumbnail and measures how much it changed since the last one. That one number, from 0 (nothing moves) to 1 (a lot moves), is the **movement level**. It rises fast and falls more slowly, so effects feel smooth, and it ignores the steady graininess of a cheap webcam, so a still room reads as zero. It does not track individual people. For that, see [Following people](07-following-people.md), now in the app.

## 1. Turn on React to movement

1. Select a surface and keep **Source** on **Pattern**. Pick an animated pattern such as **Plasma** or **Rings**.
2. Scroll the Look section to **React to movement** and switch it on.
3. Lumencast asks for camera access now. Accept the macOS prompt (do not choose "Don't Allow"). If you see "Lumencast needs to use the camera.", click **Allow camera**. Other messages are explained in [Looks](05-looks.md#camera).
4. Under **Camera**, choose your webcam. **Default camera** is the first one found.
5. Wave your hand in front of the camera. A bar (the **meter**) fills as it sees movement. Hover over it to read "Movement right now: N %".

The bottom bar shows the camera and its frame rate, for example `camera FaceTime HD Camera · 30 fps`.

## 2. Choose what movement changes

In **Movement changes**, choose:

- **Brightness**: the surface fades up when there is movement.
- **Speed**: the pattern animates faster (patterns only).
- **Size**: the pattern gets bigger (patterns only).

The movement level scales the value you set. With nothing moving, the surface sits at its **rest level**; with strong movement it reaches the full value of the slider (Brightness, Speed or Size). So set the Brightness, Speed and Size sliders to what you want at full movement.

If the surface shows the camera itself, only **Brightness** is available (Speed and Size are greyed out with "Speed and size change patterns only").

React to movement is not offered for **Image** surfaces.

## 3. Tune: Sensitivity and Rest level

- **Sensitivity** (0 to 1, default 0.5) sets how little movement gives the full effect. Roughly: at 0 you need about a tenth of the picture to change completely, around 0.5 a waving hand is enough, at 1 even a slight twitch is. Use the meter: if it hits the end of the bar with just a small movement, lower the sensitivity. If a crowd barely moves it, raise it.
- **Rest level** (Advanced only, default 0.2) is how much of the effect is left when nothing moves: 0 is dark or still, 1 is always at full. To make a wall that sleeps until someone comes near, use 0. To make one that never goes fully dark, use 0.2 to 0.4.

Turn **Advanced** on in the top bar to see Rest level.

## 4. Place the camera

The movement level measures any change in the picture, including your own projection. Place the camera with this in mind.

1. **Point the camera at the people, not at the projection.** If the camera sees the lit wall, the moving pattern itself changes the picture, and the surface reacts to its own light. You get flicker or a feedback loop instead of reacting to people.
2. Put the camera beside or above the projector, looking towards the audience or the space they walk through.
3. Keep other moving things out of view: curtains, fans, screens, a second projector.
4. Keep the light steady. Switching room lights changes the whole picture, and counts as movement.
5. Fix the camera so it cannot be bumped, and use a USB cable you trust. If the camera is unplugged, the surface holds its last picture and the level falls to the rest level. Lumencast retries the camera every two seconds. The Health pill warns `Camera "NAME" is not available.`

A webcam in a dark room gives a grainy picture. More light on the audience (not on the wall) gives a cleaner reading.

## 5. Latency

You will see a short delay between a movement and the wall's reaction. It adds up from the camera (30 frames per second), Lumencast's smoothing (it rises in about a twentieth of a second and falls in about a third), the projector's own processing, and the cable. A cable is the best; wireless display links such as AirPlay add noticeable delay (see [Projectors and outputs](03-projectors-and-outputs.md#cable-versus-airplay)). Test on the real projector, with real people, before the show. Soft effects (brightness swells, speed changes) hide latency better than sharp ones.

## 6. A live camera "magic mirror"

1. Add a second surface (a Rectangle over a flat area).
2. Select it, and click **Camera** in **Source**.
3. Choose the camera. Leave **Mirror** ticked so people see themselves as in a mirror.
4. Adjust **Brightness**, and optionally turn on **React to movement** with **Brightness** so the mirror fades up when people step in.

Remember step 4 of placement: a camera that sees its own mirror makes an endless tunnel. If you do not want that, keep the camera out of the mirror's light. If you do, it is a nice effect: try it.

## What this does not do

- React to movement does not know where a person is. For effects that follow each person (silhouettes, follow spots, footprints, a drawable wall) see [Following people](07-following-people.md); `react-input 1 people` or `react-input 1 nearest` makes React follow the number of people or the nearest one.
- It does not read gestures.
- It only runs while the editor is open. `lumencast-cli render` shows a camera surface as a dim test card and holds a reacting surface at its rest level; the live player (`lumencast-cli run`) supports cameras.

Next: [Following people](07-following-people.md), or [Show day](10-show-day.md).
