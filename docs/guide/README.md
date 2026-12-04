# Lumencast user guide

Lumencast is a free, open-source projection mapping app for macOS, Windows and Linux. You draw shapes (called surfaces) over the picture a projector sends to a wall or an object, drag their corners until the light fits the real thing, and choose what each surface shows: a pattern, an image, or a live webcam picture. A surface can also react to movement the camera sees.

This guide is for people with a projector, a laptop and a show to put on: VJs, students, theatre and installation makers. It assumes you have never mapped before.

## What is available now, and what is not

Every page marks features like this:

| Mark | Meaning |
|---|---|
| (no mark) | Works in the current build. |
| **Coming before the show** | Planned for the 15 Dec 2026 show. Not in the app yet. The wording of labels may change. |
| **Later** | On the roadmap, not planned for the show. |

**Coming before the show:** selection and right-click menus (shift-click, marquee, select all, invert selection, copy and paste, lock and hide, context menus); the Scene source for trompe-l'œil with presets (Window to space, Hole / tunnel, Pop-out cubes, Room extension); Mask surfaces (M key); effects that follow people, with camera calibration; a "?" shortcuts overlay in the app; guide highlighting while you interact.

**Later:** video playback, Spout / Syphon / NDI, OSC, installers.

## Start here

Pick the line that matches you.

- **I have a projector and want a wall mapped today.** Read [Install and first run](01-install-and-first-run.md), then do the [tutorial: your first wall](02-tutorial-first-wall.md).
- **I want the wall to react to the audience.** Do the first-wall tutorial, then [Tutorial: react to the audience with the camera](06-tutorial-interactive-camera.md). Then read [Following people](07-following-people.md) to see what is coming.
- **I want depth illusions (a hole in the wall, a window into space).** Read [Trompe-l'œil](08-trompe-loeil.md). It is a plan, not a feature yet.
- **I have no projector.** Open Lumencast, choose "This screen", and practise in a preview window or the [3D practice room](09-3d-practice-room.md).
- **It is show day.** Go straight to [Show day](10-show-day.md). Print its checklist.
- **I want to script it or connect another program.** Read [Command line](11-command-line.md) and [Agents and MCP](12-ai-agents-mcp.md).
- **Something is wrong.** Open [Troubleshooting](troubleshooting.md).

## All pages

| Page | What it covers |
|---|---|
| [01 Install and first run](01-install-and-first-run.md) | Build from source, the macOS app bundle and camera permission, the first-run screen, Linux and Windows notes. |
| [02 Tutorial: your first wall](02-tutorial-first-wall.md) | From nothing to a mapped wall in about ten minutes. |
| [03 Projectors and outputs](03-projectors-and-outputs.md) | The outputs strip, Live and Missing states, preview windows, several projectors, resolution, unplugged displays, AirPlay versus a cable. |
| [04 Surfaces](04-surfaces.md) | Rectangle, Draw shape, editing points, nudging, duplicate, hide, rename, order. Masks (coming). |
| [05 Looks](05-looks.md) | What a surface shows: patterns, images, the camera, brightness. |
| [06 Tutorial: react to the audience](06-tutorial-interactive-camera.md) | React to movement, sensitivity, rest level, camera placement, a live "magic mirror". |
| [07 Following people](07-following-people.md) | The tracking engine and the planned workflow. Coming. |
| [08 Trompe-l'œil](08-trompe-loeil.md) | How depth illusions work and the planned workflow. Coming. |
| [09 The 3D practice room](09-3d-practice-room.md) | Rehearse without a projector, place virtual projectors, edit in 3D. |
| [10 Show day](10-show-day.md) | The locked Show view, Blackout, autosave, backups, recovery, checklist and runbook. |
| [11 Command line](11-command-line.md) | `lumencast-cli`, the text command language, controlling a running editor. |
| [12 Agents and MCP](12-ai-agents-mcp.md) | The MCP server, what other programs can and cannot do. |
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
