# Contributing to Lumencast

Thanks for helping! Lumencast is a GPL-3.0-or-later projection mapping app for macOS, Windows and Linux, written in Rust.

## Getting started

```bash
git clone https://github.com/ryyansafar/lumencast
cd lumencast
cargo test --workspace
cargo run -p lumencast-app
```

Rust 1.95+ is required. On Linux, install the libraries listed in the README first.

### macOS app bundle

macOS only shows the camera prompt to a real app: a `lumencast` binary started from a terminal is
attributed to the terminal app, and often gets no prompt at all. For anything that uses a camera
(and for shows), build the bundle and open it from its icon or with `open`:

```bash
scripts/bundle-macos.sh                      # release build -> target/Lumencast.app
scripts/bundle-macos.sh --debug              # debug build instead (--release is the default)
scripts/bundle-macos.sh --out /tmp/bundle    # somewhere else
open target/Lumencast.app --args show.ron
```

The script writes the Info.plist (bundle id `org.lumencast.editor`, the camera usage text), turns
`docs/logo.svg` into the icon and signs the bundle ad hoc. It assembles the bundle in a temporary
folder and moves it into place, so a copy that is running is never overwritten: the previous
bundle is moved to `target/Lumencast.app.old` (or a dated `.old-…` while a copy may still run).

## Before you open a pull request

All of these must pass (CI runs them on macOS, Windows and Linux):

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

- Add tests for new behaviour. Pure logic belongs in `lumencast-core` with unit tests; GPU behaviour can be checked headlessly with `lumencast_render::snapshot` (see `crates/lumencast-render/tests/gpu_render.rs`).
- Keep files focused (roughly under 400 lines) and functions small.
- Never panic on user input or file contents; return a clear error message instead.
- UI text should be plain and friendly — the simple mode is for people who have never mapped before.

## Where things live

- `lumencast-core`: the project file format (`project.rs`, `surface.rs`) and the command language (`command.rs`). If you change the file format, bump `PROJECT_FORMAT`.
- `lumencast-render`: wgpu passes. Every view reads the per-projector output textures produced by `Engine`. `media.rs` loads image files and takes camera frames from the host (`Engine::live`); the renderer never talks to a camera itself. `guides.rs` draws the projector guides the host hands over as plain data (`Engine::guides`) on top of the output; `Engine::clean_output` is the same frame without them. Nothing but the editor sets guides, so `lumencast-cli render`, the player and offline snapshots never show them.
- Trompe-l'œil (`design/TROMPE_LOEIL.md`): `lumencast-core/src/scene.rs` holds the Scene presets and Quick placement (a surface's real size and the viewer, `Surface::world`); `command_scene.rs` the `scene`, `viewer`, `size` and `role` commands. `lumencast-render/src/trompe.rs` and `shaders/trompe.wgsl` draw a Scene into the surface's content texture by tracing a ray from the viewer's eye through every wall point (surface frame in metres: x right, y up, wall at z = 0, viewer at z = +distance). There is one pipeline per preset (the `PRESET` override); what is the same for every pixel (cubes, bricks in flight) is computed on the CPU each frame and passed in the uniforms. Keep each preset at or under about 2 ms per 1024 x 576 frame on an M2: `cargo run --release -p lumencast-render --example scene_timing`. `tests/gpu_scenes.rs` checks every preset (lit, finite, repeatable), parallax direction, masks and React. Masks (`Role::Mask`) are drawn black after all content of their projector, whatever the list order; `Projector::draw_order` and `hit_test` follow that.
- `lumencast-camera`: webcam capture (nokhwa: AVFoundation, Media Foundation, V4L2) on background threads, keeping only the newest frame, plus the movement meter used by React to movement. `network.rs` and `mjpeg.rs` add network cameras: a camera name starting with `http://` is an MJPEG stream or still-picture address (ESP32-CAM, phone apps), with the same `Camera` API and statuses. No GPU or UI code.
- `lumencast-sensors`: the sensor bus. JSON lines on UDP 9100, a WebSocket on 9101 and OSC on UDP 9000 feed a device registry (Live / Silent / Error, mounts) that the host reads with `SensorBus::snapshot()` each frame; `PeopleMerger` merges people from every source in room metres. The wire format is `crates/lumencast-sensors/PROTOCOL.md`: change it there first, and keep it backwards compatible.
- `firmware/`: PlatformIO projects for the ESP32 sensors (LD2450 radar, ESP32-CAM, generic sensor node) sharing `firmware/lib/Lumencast`. See `firmware/README.md`.
- `lumencast-video`: video file playback (macOS: AVFoundation, hardware decoding; other platforms build a stub that reports "unsupported"). `VideoPlayer` decodes on its own thread and `latest_frame()` hands over the frame due on its playback clock (loop, once, ping-pong, 0.1 to 4x), the same RGBA layout as camera frames; `frame_at` decodes one exact frame for offline renders. Bundled looping sample clips live in `crates/lumencast-video/assets/videos/`. No GPU or UI code; see `crates/lumencast-video/README.md`.
- `lumencast-pose`: multi-person pose keypoints (COCO-17) from RGBA pictures with ONNX Runtime (`ort`), a per-camera tracker with stable ids, and a worker thread per camera. No camera, GPU or UI code. The models are not in git: run `scripts/fetch-models.sh` once (it checks pinned SHA-256s and writes `models/LICENSES.md`). Without them the model tests skip; everything else still runs. See `crates/lumencast-pose/README.md`.
- `lumencast-seg`: per-pixel person masks (soft alpha: body, hair, hands) from RGBA pictures with the same `ort` setup as `lumencast-pose`, whose ONNX Runtime environment it shares (`lumencast_pose::ort_environment`; ONNX Runtime allows one per process, so any new ONNX crate must use it too). Robust Video Matting (GPL-3.0, fp16 on CoreML) is the default and MediaPipe Selfie Segmentation (Apache-2.0, CPU) the fast option. `src/onnx.rs` makes RVM's export static in memory so CoreML runs it whole; `src/post.rs` holds the cleanup, smoothing and upsampling. `SegWorker` takes the same frames as `PoseWorker`. Models come from `scripts/fetch-models.sh seg`; without them the model tests skip. Benchmarks: `cargo run --release -p lumencast-seg --example bench_seg`. See `crates/lumencast-seg/README.md`.
- `lumencast-app`: egui editor, laid out as in `design/DESIGN_SPEC.md` §4.
  - `app.rs` holds the app state, the window regions and the frame loop; `main.rs` only starts it.
  - `theme.rs` has every colour, size and radius token and the egui style; `widgets.rs` the small shared widgets. Do not use colour literals elsewhere. Fonts (Space Grotesk, JetBrains Mono, a Phosphor icon subset) and their licences are in `assets/` (see `assets/README-fonts.txt`).
  - Regions: `topbar.rs` (project menu, Save, Map | Room | Show, Guides on projector, Advanced, Blackout), `outputs_strip.rs` and `output_popover.rs` (projector chips, Health), `left_panel.rs` (Surfaces), `look.rs` (Look; `source_ui.rs` holds its source and React controls), `room_panel.rs`, `hint.rs` (hint row and the first-light path), `stage.rs` (raster, empty state, drops, output windows), `bottombar.rs` and `console.rs`, `bars.rs` (the bar under the strip), `toasts.rs`, `windows.rs` (Backups, Settings), `show_view.rs` (the locked Show screen), `first_run.rs`.
  - `guides.rs` turns the editor state (selection, the point being dragged or under the mouse or picked with Tab, the pen) into the projector guides: outlines, point rings, labels and a full-raster crosshair. They are editor state only (`EditorState::guides`, never saved) and never shown in Show, during Blackout or in a snapshot that did not ask for them (`snapshot … guides`). `ui_guides.rs` checks on the GPU that the crosshair lands on the output pixel under the canvas handle.
  - Selection: `selection.rs` holds the selection set (surfaces in the order picked, the last one is the primary; points of the single selected surface) and the hit tests (locked surfaces are skipped; the marquee). It is runtime state, never saved; each undo step stores the selection it was made with, so undo brings it back. `edit.rs` has every operation on the selection (delete, duplicate, copy/paste of surfaces or just their look, hide, lock, order) and `edit_shape.rs` the shape ones (move, nudge, Fit to raster, Convert to polygon, point operations), each exactly one undo step. `menus.rs` turns menu items (`menu_items.rs`) and shortcuts into one `Action` that `App::run_action` carries out, so a menu item and its key can never differ; `ui_selection.rs` checks clicks, the marquee, the menus and the shortcuts on the whole editor (GPU, skips without one).
  - Scenes and masks in the editor: `scene_ui.rs` (the Scene controls and the Viewer block with its top-down sketch), `masks.rs` (hatched masks on the canvas, the Mask tool button, Make mask / Make content, the painted mask and scene icons), `canvas/mask.rs` (the Mask tool, M), `room_viewer.rs` (the viewer marker and View from viewer in the 3D room).
  - `canvas.rs` is the 2D editor (`canvas_paint.rs` paints it, `canvas_tools.rs` has Rectangle and Draw shape), `room.rs` the 3D room editor, `testcard.rs` the raster test card (Identify, empty projectors), `cameras.rs` starts and stops cameras, `dropfiles.rs` handles images dropped on the canvas.
  - `autosave.rs` (autosave, backups, recovery, revert calibration) and `prefs.rs` have no UI code and are unit-tested; `project_io.rs` wires them into the editor. `control.rs` answers the control socket and refuses changes while the show is locked (`gate`).
  - The **stability rule** (spec §3.4): Advanced may only fill a reserved slot or append at the end of a panel. `ui_checks.rs` fails if toggling Advanced moves any control or the stage, and fuzzes the Show lock; both need a GPU and skip without one.
- `lumencast-cli`: the lite player.
- `lumencast-ai`: AI providers. Never store API keys in project files.

### Mouse and keyboard in the editor

Cmd on macOS, Ctrl on Windows and Linux. No shortcut fires while a text field (rename, the console) has the keyboard or while a menu is open; Show refuses every one of them except Blackout and Unlock.

| Mouse | Map view (Adjust tool) |
|---|---|
| Click a surface | select only it |
| Shift-click, Cmd/Ctrl-click a surface | add it to the selection or remove it |
| Click empty raster | select nothing |
| Drag on empty raster | marquee: selects surfaces whose outline it touches; Alt: only those fully inside; Shift: adds |
| Drag a selected surface | moves every selected surface together |
| Double-click a surface | select only it and edit its points |
| Click / Shift-click a handle | pick that point / add or remove points; dragging moves all picked points |
| Right-click | menu for the surface, the point or the empty raster under the mouse (selects it first) |
| List: click, Cmd/Ctrl-click, Shift-click, double-click | select, add or remove, select a range, rename |

Locked surfaces ignore clicks, drags, nudges and the marquee on the stage (clicks go through to what is below); select them from the list, or right-click them, to unlock. Masks are drawn over every content surface, so they are hit first and the marquee picks them like any surface; a locked mask lets clicks through to the content below. Make mask / Make content is in the surface menu (and Look shows Make content for a mask). In the Room view, Shift/Cmd/Ctrl-click adds or removes and right-click works on surfaces, projector lenses and empty space. In Show, right-click offers only Blackout and Unlock.

| Key | Action |
|---|---|
| Cmd+A | select all surfaces of the projector being edited |
| Cmd+Shift+A, Esc | select none (Esc first lets go of picked points) |
| Cmd+Shift+I | invert the selection |
| Cmd+D | duplicate the selection (10 px right and down) |
| Delete, Backspace | delete the selection (Undo in the toast) |
| Cmd+C, Cmd+X, Cmd+V | copy, cut, paste surfaces with their look; each paste lands 10 px further. The copy is also put on the system clipboard as RON text, so it pastes into another Lumencast window |
| Cmd+Alt+C, Cmd+Alt+V | copy the primary's look, paste it onto every selected surface |
| H | hide / show the selection |
| L | lock / unlock the selection (Cmd+L unlocks the show) |
| `]`, `[` | bring forward, send backward |
| Shift+`]`, Shift+`[` | bring to front, send to back |
| Arrows, Shift+arrows | nudge the picked points, or else the selection, by 1 / 10 projector pixels |
| Tab, Shift+Tab | pick the next / previous point of the selected surface |
| V, R, P, M | Adjust, Rectangle, Draw shape, Mask (drag a rectangle or click points; the new surface is a mask) |
| G | guides on projector |
| B, Cmd+B | blackout |
| 1, 2, 3 | Map, Room, Show |

Agents and the console: `select 1 2 3`, `select all|none|invert` (editor only, never saved, not an undo step) and `lock S1 on|off` (saved in the project).

### Editor screenshots and data folder

- `LUMENCAST_UI_SNAPSHOTS=1 cargo test -p lumencast-app ui_snapshots -- --nocapture` writes the editor screenshots to `design/screenshots/` (needs a GPU). Look at every PNG after a UI change.
- The editor keeps per-machine preferences and untitled autosaves in the OS data folder (`~/Library/Application Support/Lumencast` on macOS). Set `LUMENCAST_DATA_DIR` to use another folder, e.g. for a clean first run.

### Cameras

- Unit tests never open a camera. The real-camera test is ignored by default: `cargo test -p lumencast-camera --test real_camera -- --ignored --nocapture` (run it from a normal terminal; on macOS the permission prompt is attributed to the terminal app).
- Never open a camera before access was granted: the OS prompt must come from a click in the editor (or before the player opens its windows), never over a fullscreen projector output.
- "Allow camera" never fails silently: the Look section shows "Asking macOS…" while waiting, and if macOS says no without a prompt or does not answer within 5 s it explains what to do and offers "Open system settings". Details go to the log (`RUST_LOG=info`). Camera errors are shown as they are; "No camera found" only means no camera is connected.
- Linux builds need clang and the kernel headers (`libclang-dev`, `linux-libc-dev`): nokhwa's V4L2 bindings are generated with bindgen.
- Network cameras are tested against a small MJPEG server in `crates/lumencast-camera/tests/network_camera.rs`, which also prints the measured delay and frame rate (`-- --nocapture`).

### Sensors

- No hardware needed: `cargo run -p lumencast-sensors --example simulate` sends fake radar people, poses, distances and touches to 127.0.0.1:9100, and `--example listen` prints what the bus receives (also handy with real ESP32s).
- Bus tests use ephemeral ports on 127.0.0.1 (`BusConfig::local_ephemeral()`); never bind the default ports in tests.
- Firmware: `pio run` in each `firmware/*` project. The LD2450 parser and the JSON writer have host tests (`firmware/README.md`).

### Video

- `cargo test -p lumencast-video` runs the scheduling tests everywhere and the real decoding tests (`tests/playback.rs`) on macOS; they write their small fixture clips to `target/tmp`.
- The sample clips are generated, never downloaded: `cargo run --release -p lumencast-video --example make_samples`. Keep each under 3 MB.
- `cargo run --release -p lumencast-video --example bench_video` measures how many 1080p30 streams the machine sustains.

## Licences

- Code contributions are accepted under GPL-3.0-or-later.
- Only add dependencies with GPL-3.0-compatible licences (MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0, …).
- Do not copy code from AGPL projects or from repositories without a licence.
- 3D models, HDRIs and videos must be CC0, CC-BY or CC-BY-SA (no NC/ND). Record each in `ASSETS_LICENSES.md`.
- Machine-learning weights need a GPL-3.0-compatible licence of their own (the code licence is not enough): Apache-2.0, MIT, BSD or GPL-3.0 (Robust Video Matting is GPL-3.0, which makes a bundle that ships it GPL-3.0). No Ultralytics/YOLO weights (AGPL), no non-commercial or "research use only" weights or re-uploads. Add new models to `scripts/fetch-models.sh` with their official URL, licence and a pinned SHA-256.
- Some projector-camera calibration methods are patented (for example US10008007B2); talk to the maintainers before implementing calibration algorithms.

## Commit messages

Use conventional commits: `feat: …`, `fix: …`, `docs: …`, `refactor: …`, `test: …`, `chore: …`.

## Support the project

- Portfolio: <https://ryyansafar.site>
- GitHub: <https://github.com/ryyansafar>
- Buy me a coffee: <https://buymeacoffee.com/ryyansafar>
- PayPal: <https://www.paypal.com/paypalme/ryyansafar>
- Razorpay: <https://razorpay.me/@ryyansafar>
