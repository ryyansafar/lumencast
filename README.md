<p align="center">
  <img src="docs/logo.svg" width="120" alt="Lumencast logo">
</p>

<h1 align="center">Lumencast</h1>

<p align="center">
  Free, open-source projection mapping for macOS, Windows and Linux.<br>
  Draw surfaces on your wall, choose what they show, send it to one or many projectors —
  or practise in a 3D room without any projector at all.
</p>


## What it does

- **Map surfaces by dragging and drawing.** Draw rectangles or any shape around the objects you want to light up, then drag the coloured corners until the image fits. Perspective is corrected automatically.
- **Multiple projectors.** Each projector has its own resolution, surfaces and output. Add as many as you need (up to 16).
- **Real or virtual projector, your choice.** Every projector can output to:
  - a **real projector** (a borderless full-screen window on the display you pick),
  - a **virtual window** on your own screen that shows exactly what the projector would show,
  - or **only the 3D room**.
- **Videos.** Drop an MP4 or MOV on a surface (hardware decoded on macOS), loop it, play it back and forth, change its speed, or start from the bundled sample clips.
- **Effects that follow people.** A webcam (or several, network cameras and ESP32 sensors) sees the audience: their **silhouettes** in liquid colour, rainbow echoes, neon outlines, ripples, reveals or particles; a **follow spot** on each person; **footsteps** where they walk; a **drawable wall** they paint with their hands; and trompe-l'œil scenes that follow the viewer's head. A Cameras panel shows what every camera sees, and simulated people or a recorded clip let you rehearse without anyone in the room.
- **Your phone as a camera.** Click **Add phone camera**, scan the QR code with an Android phone, tap Start camera in Chrome: the phone's camera works like a webcam everywhere in Lumencast, with no app to install (HTTPS with Lumencast's own certificate, PIN, local network only). See [docs/guide/18-phone-camera.md](docs/guide/18-phone-camera.md).
- **Masks and show-day safety.** Masks keep light off objects in front of the wall, with a soft **Feather** and a **Grow** to fit them. The locked Show view names every problem (Blackout, an output that is not on a projector, an unsaved project) instead of saying "All good", Blackout is never saved, and after a crash one click restores your work and locks the show again.
- **Soft edges for full immersion.** Switch on **Soft edges** and a surface fades to black towards its outline, so content melts into the dark room with no visible border, on rectangles and drawn shapes alike (width in projector pixels, a smooth or long fade, all edges or only top and bottom or left and right). One switch on the projector chip does every surface at once, and **Projector edge fade** fades the whole image towards its border. Off by default. See [docs/guide/05-looks.md](docs/guide/05-looks.md#soft-edges).
- **3D practice room.** Place virtual projectors in a room (or load your own `.glb` model of a building or stage), see their beams, and **edit surfaces directly in 3D** — drag points across the walls and the image follows.
- **Don't light people.** A camera next to the projector's lens sees people walking through the light, and the projector shows black (or dim) exactly on their bodies, so nobody is dazzled and shadows become clean cut-outs. One click aligns the webcam to the projector (dots found automatically), and the same alignment puts every people effect exactly on people. See [docs/guide/15-keep-light-off-people.md](docs/guide/15-keep-light-off-people.md).
- **Ignore the projection.** People lit by the projection wear its colours and melt into the wall for a normal camera. Lumencast learns in three seconds how the camera sees each projector's light, predicts the picture of the empty lit wall from what the projector shows, and finds people as whatever does not match, so the people mask keeps holding on them where busy content lands on them. People the camera loses for a moment are held where they were heading (Hold people for, 1 s by default). See [When the projection lands on people](docs/guide/15-keep-light-off-people.md#when-the-projection-lands-on-people).
- **Shadow outline.** The same camera draws around the shadows people cast on the wall, live and just outside their bodies: a glow, a neon line, rippling contours, sparks thrown off as they move, or an echo trail of where they just were, in cycling colours, a fixed colour or colours taken from the picture. One switch in the projector's People settings, with or without Don't light people. See [Shadow outline](docs/guide/15-keep-light-off-people.md#shadow-outline).
- **Draw on the wall with bare hands.** Like a smart board: choose a drawing camera (one close to the wall works best), **Touch the dots** (touch 4 or 9 projected targets and hold still) and people paint exactly under their fingertips from any camera angle, several at once, with a cursor ring for every hand. Fingertips come from the body keypoints and outline, so shadows never paint. Switch the brush to **Spray** for a digital graffiti wall — a soft airbrush that builds up as you hold it, with optional drips — and show a **colour palette** on the wall that people hover over to pick a colour, each hand its own. See [docs/guide/16-draw-on-the-wall.md](docs/guide/16-draw-on-the-wall.md).
- **Events out for music.** Entrances, exits, audience count and named zones go to music software as OSC messages and MIDI notes (with a virtual “Lumencast” MIDI output on macOS), so Ableton Live, TouchDesigner or a sample player can react when people move. See [docs/guide/17-events-out-music.md](docs/guide/17-events-out-music.md).
- **Scan & calibration.** Import a LiDAR scan of the venue (GLB, glTF, OBJ or PLY from Polycam, Scaniverse, 3D Scanner App or RoomPlan apps), align it with three floor clicks and two wall clicks, then calibrate each projector (6 to 12 projected dots, per-dot error) and each camera (four floor marks with a laptop webcam, points matched to the scan, or projected dots the camera finds), with a tap mode (a hand or feet held on the target, or a printed AprilTag) and a live check. Surfaces drawn on the scan are mapped from where the projector really is. See [docs/guide/13-calibration.md](docs/guide/13-calibration.md).
- **Simple by default, Advanced when you need it.** Advanced mode adds exact numbers, resolutions, lens shift, room lighting and a command console.
- **AI agents (MCP).** Run `lumencast-cli mcp` and connect Claude, Cursor or any MCP client: agents can list projectors, draw surfaces, change looks and get a rendered snapshot back to check their work. Local only; agent edits land on the editor's undo stack. See [crates/lumencast-mcp/README.md](crates/lumencast-mcp/README.md).
- **Command language and CLI.** Everything can be controlled with plain text commands, from the editor's console or the `lumencast-cli` lite player.
- **Bring your own AI** *(in progress)*. Connect any provider (Anthropic, OpenAI, Gemini, OpenRouter, Ollama, LM Studio, fal, …) to generate shaders and visuals. Keys stay in your OS keychain.

User guide and tutorials: [docs/guide/README.md](docs/guide/README.md)

## Install and run

You need [Rust](https://rustup.rs) 1.95 or newer.

```bash
git clone https://github.com/ryyansafar/lumencast
cd lumencast
cargo run --release -p lumencast-app
```

On Linux install the windowing libraries first (Debian/Ubuntu):

```bash
sudo apt install pkg-config libx11-dev libxcb1-dev libxcb-randr0-dev libxrandr-dev libxkbcommon-dev libwayland-dev libdbus-1-dev
```

Useful flags: `lumencast show.ron` opens a project, `--room` starts in the 3D room, `--advanced` starts in Advanced mode.

### Lite / command-line player

```bash
cargo run --release -p lumencast-cli -- --help
```

See [crates/lumencast-cli/README.md](crates/lumencast-cli/README.md) for the full command list and the control protocol.

## Quick start

1. Press **▭ Rectangle** or **✎ Draw shape** and draw around the thing you want to light.
2. In **Projectors**, choose where the image goes: *Virtual window*, *3D room only*, or your real projector.
3. Drag the corners until the image fits. Arrow keys nudge (Shift = bigger steps).
4. Pick a look (pattern, colours, speed) for each surface.
5. **Save** (⌘/Ctrl+S). Projects are readable `.ron` text files.

### Keyboard

| Key | Action |
|---|---|
| ⌘/Ctrl+Z, ⌘/Ctrl+Shift+Z | Undo, redo |
| ⌘/Ctrl+S, ⌘/Ctrl+O | Save, open |
| Delete / Backspace | Delete the selected surface |
| Arrows (+Shift) | Nudge the selected surface |
| Enter / double-click | Finish a drawn shape |
| Esc | Cancel drawing · leave a projector's full-screen output for this session |

## Project layout

| Crate | What it is |
|---|---|
| `lumencast-core` | Project model (projectors, surfaces, room), geometry, and the text command language. No GPU or UI. |
| `lumencast-render` | wgpu renderer shared by the editor and the CLI: surface compositor, 3D room, displays, headless PNG snapshots. |
| `lumencast-app` | The editor (egui). |
| `lumencast-cli` | `lumencast-cli`, the lite player you control from the terminal or over a local socket. |
| `lumencast-control` | The local control protocol (one text command per line over TCP, 127.0.0.1 only) shared by the editor and the player. |
| `lumencast-mcp` | MCP server (`lumencast-cli mcp`) so AI agents can read, edit and screenshot projects live or offline. |
| `lumencast-ai` | Bring-your-own AI provider layer (chat + job providers, keychain keys, GLSL→WGSL shader generation with automatic repair). |
| `lumencast-camera` | Webcam capture and the movement meter, plus network cameras (MJPEG over HTTP from an ESP32-CAM or a phone app) and phone cameras (pictures a phone sends to the editor's phone camera page). |
| `lumencast-track` | People tracking from camera pictures (silhouettes, stable ids). |
| `lumencast-sensors` | The sensor bus: people, poses, touches and values from ESP32s, phones and tools (MediaPipe, TouchDesigner) over UDP, WebSocket and OSC, merged into one list of people in room metres. Protocol: [crates/lumencast-sensors/PROTOCOL.md](crates/lumencast-sensors/PROTOCOL.md). |
| `firmware/` | ESP32 firmware (PlatformIO): LD2450 radar, ESP32-CAM camera, distance/button/touch node. See [firmware/README.md](firmware/README.md). |
| `lumencast-pose` | Multi-person body keypoints from camera pictures (RTMO / MoveNet via ONNX Runtime, CoreML on macOS), with stable ids per camera. Models are downloaded by `scripts/fetch-models.sh`. See [crates/lumencast-pose/README.md](crates/lumencast-pose/README.md). |
| `lumencast-seg` | Per-pixel person masks (body, hair, hands) from camera pictures for silhouette effects: Robust Video Matting by default, MediaPipe Selfie Segmentation as the fast CPU option, via ONNX Runtime (CoreML on macOS), with temporal smoothing, cleanup, guided upsampling, mirroring and a motion field. Models are downloaded by `scripts/fetch-models.sh seg`. See [crates/lumencast-seg/README.md](crates/lumencast-seg/README.md). |

## Roadmap

- **v0.1 (Dec 2026):** surfaces, multiple projectors, virtual/real outputs, 3D practice room with 3D editing, CLI player, webcam interaction, video files, effects that follow people (with multi-camera triangulation), scan & calibration.
- **Next:** automatic surface detection, visuals made by your own AI provider inside the editor, mesh warp, edge blending.
- **v1.6 / v2:** iOS and Android apps.

## Contributing

Contributions are very welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

## Support and socials

- Portfolio: <https://ryyansafar.site>
- GitHub: <https://github.com/ryyansafar>
- Buy me a coffee: <https://buymeacoffee.com/ryyansafar>
- PayPal: <https://www.paypal.com/paypalme/ryyansafar>
- Razorpay: <https://razorpay.me/@ryyansafar>

## License

[GPL-3.0-or-later](LICENSE). Bundled third-party assets keep their own licences (listed in `ASSETS_LICENSES.md` once assets are added).
