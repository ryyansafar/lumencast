# Lumencast user guide

Lumencast is a free, open-source projection mapping app for macOS, Windows and Linux. You draw shapes (called surfaces) over the picture a projector sends to a wall or an object, drag their corners until the light fits the real thing, and choose what each surface shows: a pattern, an image, a video, a live webcam picture, or effects that follow the people a camera sees. A surface can also react to movement the camera sees.

This guide is for people with a projector, a laptop and a show to put on: VJs, students, theatre and installation makers. It assumes you have never mapped before.

## What is available now, and what is not

Every page marks features like this:

| Mark | Meaning |
|---|---|
| (no mark) | Works in the current build. |
| **Coming before the show** | Planned for the 15 Dec 2026 show. Not in the app yet. The wording of labels may change. |
| **Later** | On the roadmap, not planned for the show. |

**Coming before the show:** nothing big is left: effects that follow people ([Following people](07-following-people.md)) and camera and projector calibration ([Calibration](13-calibration.md)) are both in, and people effects use the calibration as soon as a camera is calibrated.

**Later:** Spout / Syphon / NDI, installers.

## Start here

Pick the line that matches you.

- **I have a projector and want a wall mapped today.** Read [Install and first run](01-install-and-first-run.md), then do the [tutorial: your first wall](02-tutorial-first-wall.md).
- **I want the wall to react to the audience.** Do the first-wall tutorial, then [Tutorial: react to the audience with the camera](06-tutorial-interactive-camera.md). Then read [Following people](07-following-people.md) for silhouettes, follow spots, footprints and the drawable wall.
- **I want depth illusions (a hole in the wall, a window into space).** Read [Trompe-l'œil](08-trompe-loeil.md).
- **I have no projector.** Open Lumencast, choose "This screen", and practise in a preview window or the [3D practice room](09-3d-practice-room.md).
- **I want Lumencast to know where things are in the room** (a scan of the venue, where the projector and camera really are). Read [Calibration](13-calibration.md).
- **It is show day.** Go straight to [Show day](10-show-day.md). Print its checklist.
- **My show has several moments.** Record them as [cues](14-cues.md) and step through them with GO.
- **I have no webcam, but an Android phone.** [Use your phone as a camera](18-phone-camera.md).
- **People walk through the projection and get dazzled.** Turn on [Don't light people](15-keep-light-off-people.md).
- **The camera loses people where the projection lands on them.** Turn on [Ignore the projection](15-keep-light-off-people.md#when-the-projection-lands-on-people).
- **You want people's shadows to be part of the show.** Turn on [Shadow outline](15-keep-light-off-people.md#shadow-outline).
- **I am running a drawing workshop.** Read [Draw on the wall](16-draw-on-the-wall.md): a drawing camera, Touch the dots, bare hands.
- **I want the audience to control music.** Read [Events out](17-events-out-music.md): people and zones send OSC messages and MIDI notes to Ableton or TouchDesigner.
- **I want to script it or connect another program.** Read [Command line](11-command-line.md) and [Agents and MCP](12-ai-agents-mcp.md).
- **Something is wrong.** Open [Troubleshooting](troubleshooting.md).

## All pages

| Page | What it covers |
|---|---|
| [01 Install and first run](01-install-and-first-run.md) | Build from source, the macOS app bundle and camera permission, the first-run screen, Linux and Windows notes. |
| [02 Tutorial: your first wall](02-tutorial-first-wall.md) | From nothing to a mapped wall in about ten minutes. |
| [03 Projectors and outputs](03-projectors-and-outputs.md) | The outputs strip, Live and Missing states, preview windows, several projectors, resolution, unplugged displays, AirPlay versus a cable. |
| [04 Surfaces](04-surfaces.md) | Rectangle, Draw shape, Mask, editing points and edges, the transform box, nudging, what the projector shows while you work (guide highlights, Guide size), selection and menus, duplicate, hide, lock, rename, order. |
| [05 Looks](05-looks.md) | What a surface shows: patterns, images, videos, the camera, scenes, people effects, brightness, soft edges (no visible borders). |
| [06 Tutorial: react to the audience](06-tutorial-interactive-camera.md) | React to movement, sensitivity, rest level, camera placement, a live "magic mirror". |
| [07 Following people](07-following-people.md) | The Cameras panel, Silhouette, Follow spot, Footsteps, Drawable wall, simulated people and testing with one webcam. |
| [08 Trompe-l'œil](08-trompe-loeil.md) | Scene sources, the viewer and wall size, presets, masks and checking the sweet spot in the room. |
| [09 The 3D practice room](09-3d-practice-room.md) | Rehearse without a projector, place virtual projectors, edit in 3D. |
| [10 Show day](10-show-day.md) | The locked Show view, Blackout, autosave, backups, recovery, checklist and runbook. |
| [11 Command line](11-command-line.md) | `lumencast-cli`, the text command language, controlling a running editor. |
| [12 Agents and MCP](12-ai-agents-mcp.md) | The MCP server, what other programs can and cannot do. |
| [13 Calibration](13-calibration.md) | Teach Lumencast the room: a MacBook-webcam walkthrough, importing and aligning a LiDAR scan, projector and camera calibration, tap mode and the live check. |
| [14 Cues](14-cues.md) | Making cues, fades, running a show with GO, OSC / WebSocket, MIDI and the phone remote. |
| [15 Keep light off people](15-keep-light-off-people.md) | Don't light people: a camera next to the lens, Align webcam to projector, Grow, Feather, Black or Dim, Ignore the projection (people lit by the projection stay found), Hold people for, Shadow outline (glow, neon, contours, sparks, echo around people's shadows), the quick webcam setup that puts people effects exactly on people. |
| [16 Draw on the wall](16-draw-on-the-wall.md) | A smart-board wall with bare hands: the drawing camera, Touch the dots, Touching wall or Pointer held, several people drawing at once, hand cursors. |
| [17 Events out](17-events-out-music.md) | Send audience entrances, exits, counts and zones to music software over OSC and MIDI. |
| [18 Use your phone as a camera](18-phone-camera.md) | Add phone camera: an Android phone's camera over Wi-Fi from a QR code, no app; mounting, power and network troubles. |
| [Shortcuts](shortcuts.md) | One printable keyboard and mouse reference. |
| [Troubleshooting](troubleshooting.md) | Fixes for the problems people hit most. |
| [Glossary](glossary.md) | Words used in this guide. |

## Conventions

- `⌘` means the Command key on macOS and `Ctrl` on Windows and Linux.
- Button and menu names are written exactly as the app shows them, for example **Draw shape** or **Hold to unlock**.
- Coordinates inside the app are shown in projector pixels. Project files keep them as fractions of the image (0 to 1).

## Screenshots

Screenshots live in the repository under `design/screenshots/`. This guide links to a few of them.

![The editor with the sample project](../../design/screenshots/01_default.png)

## Support and socials

- Portfolio: <https://ryyansafar.site>
- GitHub: <https://github.com/ryyansafar>
- Buy me a coffee: <https://buymeacoffee.com/ryyansafar>
- PayPal: <https://www.paypal.com/paypalme/ryyansafar>
- Razorpay: <https://razorpay.me/@ryyansafar>
