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
`docs/logo.svg` into the icon, copies `docs/guide` into `Contents/Resources/guide` (Help ▸ User
Guide opens it from there; outside a bundle it looks beside the binary, then in the source tree)
and signs the bundle ad hoc. It assembles the bundle in a temporary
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
- `lumencast-render`: wgpu passes. Every view reads the per-projector output textures produced by `Engine`. `media.rs` loads image files and takes camera frames from the host (`Engine::live`); the renderer never talks to a camera itself. `guides.rs` draws the projector guides the host hands over as plain data (`Engine::guides`) on top of the output; `Engine::clean_output` is the same frame without them. Nothing but the editor sets guides, so `lumencast-cli render`, the player and offline snapshots never show them. Guides must stay legible on any content: every line, ring and crosshair is a bright core inside a dark halo, labels sit on a solid dark pill and are drawn last, and sizes are reference pixels scaled by the raster height / 1080 times the Guide size (`unit`). `guide_shapes.rs` has the text and fill geometry, `guide_pass.rs` the GPU pass. `tests/gpu_guides.rs` measures the core / surroundings contrast (at least 3:1) over white, black, grey, saturated colours, the test card, noise, stripes and plasma, and writes `design/screenshots/guides/` for a visual check.
- Trompe-l'œil (`design/TROMPE_LOEIL.md`): `lumencast-core/src/scene.rs` holds the Scene presets and Quick placement (a surface's real size and the viewer, `Surface::world`); `command_scene.rs` the `scene`, `viewer`, `size` and `role` commands. `lumencast-render/src/trompe.rs` and `shaders/trompe.wgsl` draw a Scene into the surface's content texture by tracing a ray from the viewer's eye through every wall point (surface frame in metres: x right, y up, wall at z = 0, viewer at z = +distance). There is one pipeline per preset (the `PRESET` override); what is the same for every pixel (cubes, bricks in flight) is computed on the CPU each frame and passed in the uniforms. Keep each preset at or under about 2 ms per 1024 x 576 frame on an M2: `cargo run --release -p lumencast-render --example scene_timing`. `tests/gpu_scenes.rs` checks every preset (lit, finite, repeatable), parallax direction, masks and React. Masks (`Role::Mask`) are drawn black after all content of their projector, whatever the list order; `Projector::draw_order` and `hit_test` follow that.
- Scan & calibration (`design/INTERACTIVE_SPACE.md`, guide page 13): `lumencast-core/src/space.rs` holds the room frame (metres: x along the main wall, y up, z out of it), `Space` (scan, wall size, camera and projector calibrations, surfaces drawn on the scan) and the projector calibration; `space_camera.rs` the camera calibration (rays, floor homography), `space_placement.rs` placements as pinholes and the dot layout. `calib.rs` is the solver: DLT with normalisation, RQ decomposition, PnP for a known lens, N-point homographies, plane fits and degeneracy checks (fewer than 6 points, collinear, coplanar for the lens); `calib_refine.rs` the Levenberg–Marquardt refinement with lens priors and the reported uncertainty. `align.rs` turns the alignment clicks into the room-from-scan transform, `tap.rs` is the hold-still detector, `command_space.rs` the `calibrate projector` and `camera-calibration` commands. Synthetic cameras and projectors in `calib_tests.rs` check the accuracy targets (0.5 px noise: light lands within 1 cm, rotation within 0.5°, a known lens within 1 cm). Only plain point correspondences, global solves and floor homographies: no structured-light local homographies (see the patent note below). In `lumencast-render`, `scan.rs` loads GLB/glTF and OBJ (`scan_formats.rs`) and PLY (`ply.rs`, written by hand), decimates big scans and keeps colours and textures; `bvh.rs` picks triangles and points and fits flat regions; `scan_gpu.rs` and `shaders/scan.wgsl` draw the scan lit in the Room view; `scan_fixture.rs` generates the small GLB room the tests use. In `lumencast-camera`, `detect.rs` finds a projected dot (difference from a dark picture, blob centroid) and `tags.rs` wraps the `apriltag` crate (36h11; `examples/apriltag_sheet.rs` writes the print sheet). In `lumencast-app`, `space_ui.rs` has the tools' state, scan import and alignment, drawing on the scan and the projected targets; `space_panel.rs` the Room view's panel, the tool window, the overlay and the guides; `calib_wizard.rs` the projector wizard (and its tap mode); `camera_wizard.rs` and `camera_wizard_ui.rs` the camera wizard; `tap_source.rs` tap mode (pose wrists and feet, AprilTags, Capture; when the people pipeline already runs a pose model on the camera, tap mode and the live check use its results through `PeopleHub::shared_pose` and `TapSource::share` instead of starting a second one). `ui_space.rs` drives the whole flow on the GPU and writes the `32`–`38` screenshots.
- `lumencast-camera`: webcam capture (nokhwa: AVFoundation, Media Foundation, V4L2) on background threads, keeping only the newest frame, plus the movement meter used by React to movement. `network.rs` and `mjpeg.rs` add network cameras: a camera name starting with `http://` is an MJPEG stream or still-picture address (ESP32-CAM, phone apps), with the same `Camera` API and statuses. `phone.rs` adds phone cameras: `phone:<name>` is a phone sending JPEG pictures to the editor's phone camera page (feeds by name, stopped after 2 s of silence). No GPU or UI code.
- `lumencast-sensors`: the sensor bus. JSON lines on UDP 9100, a WebSocket on 9101 and OSC on UDP 9000 feed a device registry (Live / Silent / Error, mounts) that the host reads with `SensorBus::snapshot()` each frame; `PeopleMerger` merges people from every source in room metres. The wire format is `crates/lumencast-sensors/PROTOCOL.md`: change it there first, and keep it backwards compatible.
- `firmware/`: PlatformIO projects for the ESP32 sensors (LD2450 radar, ESP32-CAM, generic sensor node) sharing `firmware/lib/Lumencast`. See `firmware/README.md`.
- `lumencast-video`: video file playback (macOS: AVFoundation, hardware decoding; other platforms build a stub that reports "unsupported"). `VideoPlayer` decodes on its own thread and `latest_frame()` hands over the frame due on its playback clock (loop, once, ping-pong, 0.1 to 4x), the same RGBA layout as camera frames; `frame_at` decodes one exact frame for offline renders. Bundled looping sample clips live in `crates/lumencast-video/assets/videos/`. No GPU or UI code; see `crates/lumencast-video/README.md`.
- `lumencast-pose`: multi-person pose keypoints (COCO-17) from RGBA pictures with ONNX Runtime (`ort`), a per-camera tracker with stable ids, and a worker thread per camera. No camera, GPU or UI code. The models are not in git: run `scripts/fetch-models.sh` once (it checks pinned SHA-256s and writes `models/LICENSES.md`). Without them the model tests skip; everything else still runs. See `crates/lumencast-pose/README.md`.
- `lumencast-seg`: per-pixel person masks (soft alpha: body, hair, hands) from RGBA pictures with the same `ort` setup as `lumencast-pose`, whose ONNX Runtime environment it shares (`lumencast_pose::ort_environment`; ONNX Runtime allows one per process, so any new ONNX crate must use it too). Robust Video Matting (GPL-3.0, fp16 on CoreML) is the default and MediaPipe Selfie Segmentation (Apache-2.0, CPU) the fast option. `src/onnx.rs` makes RVM's export static in memory so CoreML runs it whole; `src/post.rs` holds the cleanup, smoothing and upsampling. `SegWorker` takes the same frames as `PoseWorker`. Models come from `scripts/fetch-models.sh seg`; without them the model tests skip. Benchmarks: `cargo run --release -p lumencast-seg --example bench_seg`. See `crates/lumencast-seg/README.md`.
- `lumencast-app`: egui editor, laid out as in `design/DESIGN_SPEC.md` §4.
  - `app.rs` holds the app state, the window regions and the frame loop; `main.rs` only starts it.
  - `theme.rs` has every colour, size and radius token and the egui style; `widgets.rs` the small shared widgets. Do not use colour literals elsewhere. Fonts (Inter, Geist Mono, Unbounded, a Phosphor icon subset) and their licences are in `assets/` (see `assets/README-fonts.txt`).
  - Regions: `topbar.rs` (the in-window menu bar on Windows and Linux, project menu, Save, Map | Room | Show, Guides on projector, the `?` button, Advanced, Blackout), `outputs_strip.rs` and `output_popover.rs` (projector chips, Health), `left_panel.rs` (Surfaces), `look.rs` (Look; `source_ui.rs` holds its source and React controls), `room_panel.rs`, `hint.rs` (hint row and the first-light path), `stage.rs` (raster, empty state, drops, output windows), `bottombar.rs` and `console.rs`, `bars.rs` (the bar under the strip), `toasts.rs`, `windows.rs` (Backups, Settings), `show_view.rs` (the locked Show screen), `first_run.rs`.
  - The **action registry** (`actions.rs`) is the one table of every command: id, label, keys, group, when its key works, whether the locked Show view allows it and where it sits in the menu bar. The keyboard (`keys.rs`), the menu bar (`menubar.rs`; the native macOS menu, built with muda, in `native_menu.rs`), the right-click menus (`menu_items.rs`) and the `?` overlay (`shortcuts.rs`) all read it, and `App::run_action` (`actions_run.rs`) carries every action out. Add a command there, never as a separate key check. `menubar_tests.rs` checks unique ids and keys in every situation, that every key reaches its action and that Show keeps only its actions; `ui_menus.rs` drives the menus, the overlay, the side handles and the transform box on the whole editor (GPU). `help.rs` has User Guide, Report a Problem, About, Import Image and Export Snapshot.
  - `guides.rs` turns the editor state (selection, the point being dragged or under the mouse or picked with Tab, the pen) into the projector guides: outlines, point rings, labels and a full-raster crosshair. What lights up for each interaction (hover, press, surface drag tint, edges, transform drag, nudge flash, list pick pulse) is in the table at the top of the file; the timed ones live in `guide_fx.rs` and honour Reduce motion. The `X … Y …` readout picks the quadrant around the point that stays on the raster and off the point labels and rings. Unit tests are in `guides_tests.rs`. They are editor state only (`EditorState::guides`, never saved) and never shown in Show, during Blackout or in a snapshot that did not ask for them (`snapshot … guides`). `ui_guides.rs` checks on the GPU that the crosshair lands on the output pixel under the canvas handle.
  - Selection: `selection.rs` holds the selection set (surfaces in the order picked, the last one is the primary; points of the single selected surface) and the hit tests (locked surfaces are skipped; the marquee). It is runtime state, never saved; each undo step stores the selection it was made with, so undo brings it back. `edit.rs` has every operation on the selection (delete, duplicate, copy/paste of surfaces or just their look, hide, lock, order) and `edit_shape.rs` the shape ones (move, nudge, Fit to raster, Convert to polygon, point operations), each exactly one undo step. menu items (`menu_items.rs`), keys and the menu bar all give one registry `Action` to `App::run_action`, so a menu item and its key can never differ; `ui_selection.rs` checks clicks, the marquee, the menus and the shortcuts on the whole editor (GPU, skips without one).
  - Scenes and masks in the editor: `scene_ui.rs` (the Scene controls and the Viewer block with its top-down sketch), `masks.rs` (hatched masks on the canvas, the Mask tool button, the painted mask and scene icons), `canvas/mask.rs` (the Mask tool; its key M is `tool.mask` and Make Mask / Make Content is `surface.mask` in the registry), `room_viewer.rs` (the viewer marker and View from viewer in the 3D room).
  - `canvas.rs` is the 2D editor (`canvas_paint.rs` paints it, `canvas_tools.rs` has Rectangle and Draw shape, `canvas_handles.rs` the side handles and the transform box, whose math is in `transform.rs`), `room.rs` the 3D room editor, `testcard.rs` the raster test card (Identify, empty projectors), `cameras.rs` starts and stops cameras, `dropfiles.rs` handles images dropped on the canvas.
  - `autosave.rs` (autosave, backups, recovery, revert calibration) and `prefs.rs` have no UI code and are unit-tested; `project_io.rs` wires them into the editor. `control.rs` answers the control socket and refuses changes while the show is locked (`gate`).
  - The **stability rule** (spec §3.4): Advanced may only fill a reserved slot or append at the end of a panel. `ui_checks.rs` fails if toggling Advanced moves any control or the stage, and fuzzes the Show lock; both need a GPU and skip without one.
  - People (`design/INTERACTIVE_SPACE.md`): `people/` is the pipeline (per camera a tracker, pose and segmentation worker in `workers.rs`, movie files as cameras, the simulation, room conversion and triangulation through `lumencast_core::people`, the sensor merger, `record.rs` for Record test clip); it hands the renderer a `PeopleFrame` in `Engine::live.people` every frame. `cameras_panel.rs` is the Cameras panel, `people_ui.rs` the People controls in Look, `video_ui.rs` the Video controls, `people_live.rs` the live `people` / `learn-background` / `clear` commands, `room_people.rs` the people and virtual cameras in the Room view. `ui_people.rs` drives all of it on the whole editor with simulated people (GPU) and writes the `39`–`45` screenshots. People share the room frame and the camera calibrations with Scan & calibration: `CameraCalibration` rays and floor points (a floor-only calibration places feet through its homography), `ProjectorCalibration::ray` for where a surface lies, `space::world_from_room` in the Room view.
- People in the core: `effects.rs` holds the people sources' settings, `FxMapping` (camera picture or room to surface) and the stateful Footsteps and Drawing logic; `people.rs` the room conversion, triangulation (`fuse`), surfaces in the room and the head-coupled viewer; `people_setup.rs` the saved cameras, sensors and simulation settings; `people_sim.rs` the procedural mannequins and what a virtual camera sees; `command_people.rs` the commands. Renderer: `people_fx.rs` and `shaders/people.wgsl` (512 x 288 simulation textures per Silhouette: mask, echo ring, waves, particles); `video.rs` plays movies. `tests/gpu_people.rs` renders every effect from synthetic people; `LUMENCAST_PEOPLE_RENDERS=1` writes them to `design/renders/` for a look. Keep a 1080p Silhouette at or under about 2 ms of GPU time.
- Phone camera (guide page 16): `phone_camera.rs` is the web server on port 9103 (HTTPS and plain HTTP on the same port, told apart by the first byte; `GET /camera` serves `phone_camera.html`, `POST /camera/frame` takes one JPEG at a time with the PIN, local network only), `phone_cert.rs` the self-signed certificate kept in the data folder (`phone-camera/`, remade when the computer's address is new), `phone_camera_live.rs` the server's lifecycle, adding phones to the Cameras panel, `phone-camera on|off` and the QR card. Pictures go to `lumencast_camera::phone`, so a phone is just the camera `phone:<name>`.
- Don't light people (guide page 15): `lumencast-core/src/people_mask.rs` holds the per-projector settings (`PeopleSetup::masks`), the camera alignments (`Space::alignments`: camera picture → projector image homographies solved from point pairs) and the mapping from full calibrations at the people's depth; `people_mask_fx.rs` is the per-frame processing on a 180-row camera grid (hysteresis, the leading edge pushed ahead by its speed times the latency, a 150 ms temporal maximum, Grow and Feather from an exact distance transform, the camera-lost fade and the coverage cap), unit-tested in `people_mask_fx_tests.rs`; `command_mask.rs` the `people-mask` and `align-camera` commands (`Command::allowed_in_show` lets on/off through the Show lock, `Project::keep_people_mask_switches_from` keeps them past its guard). `effects.rs` uses the same alignment for `FxSpace::Aligned` (Auto prefers it). In `lumencast-render`, `people_mask.rs` and `shaders/people_mask.wgsl` multiply each projector's output by `1 - mask · strength` (the mask warped from camera space in the shader) after compositing and before the guides; `tests/gpu_people_mask.rs` checks the warp to within 3 px. In the app, `people_mask_live.rs` runs the processors from `feed_engine` (so the mask updates whenever outputs are drawn) and feeds Health and `status`; `people_mask_ui.rs` is the People block of the output popover; `camera_align.rs` / `camera_align_ui.rs` the Align webcam to projector window (dots via `lumencast_camera::detect`, 4-click fallback); `ui_people_mask.rs` the end-to-end GPU tests with simulated people and a virtual camera at the lens (`simulate at-projector`). `scripts/background-check.py --people-mask` checks the mask keeps updating with the editor hidden.
- Ignore the projection and track persistence (guide page 15, "When the projection lands on people"): `lumencast-core/src/light_model.rs` fits how a camera sees one projector's light (ambient + a 3 × 3 colour response per block of a 32 × 18 grid, a tone-curve exponent, the camera's delay) from the black/white/red/green/blue/grey pictures; `projection_subtract.rs` predicts the empty lit wall from a projector frame and finds people as the colour difference (per-picture exposure fit, per-pixel wall detail, hysteresis, blob and flood gates, the camera-moved check), tested against a synthetic camouflage scene in `projection_testkit.rs`; `people_fusion.rs` fuses segmentation, projection-aware and tracker masks; `people_hold.rs` holds lost people with their silhouette. In `lumencast-render`, `output_tap.rs` reads small copies of the outputs back asynchronously. In the app, `projection_live.rs` (light models in `<data dir>/light/`, a per-camera thread), `camera_light.rs` (learning in the Align window), `people/fusion.rs` (fusion and hold per camera), `mask_worker.rs` + `job_thread.rs` (the mask processing on its own thread, results picked up before the outputs are drawn) and `ui_projection.rs`. `cargo test --release -p lumencast-core -- --ignored --nocapture mask_processing_cost subtraction_cost` measures both.
- Draw on the wall (guide page 16): in `lumencast-core`, `hand_tip.rs` finds the hand's tip (forearm extrapolation snapped to the segmentation mask's extremity in a cone; never the tracker's shadow-prone mask) and smooths it per person and hand (`TipTracker`, one-euro, 0.2 s hold), tested on synthetic masks in `hand_tip_tests.rs`; `touch_align.rs` is the Touch the dots state machine (dwell on the current target, provisional homography from 4 touches, refusals) and the `WallBand` a grazing camera's touches give; `draw_setup.rs` the per-projector drawing camera (`PeopleSetup::drawing`, `fx <S> draw-camera|draw-when|cursor`) and `drawing_samples`; `drawing.rs` the strokes (one per person and hand, lift on stillness, no jumps across crossed tracks). In `lumencast-render`, `people_draw.rs` drives a Drawable wall from the drawing camera and builds the hand cursors drawn in `fs_draw_show`; `tests/gpu_people.rs` checks a stroke from a steep camera lands at the aligned point and another camera cannot paint. In the app, `camera_touch.rs` is the Touch mode of the Align window (hands from the people pipeline, which runs that camera with its mask while the mode is open), `draw_camera_ui.rs` the Drawing camera block (Look and projector chip), `ui_touch.rs` the end-to-end test with simulated people touching the wall.
- Soft edges (guide page 05, Soft edges): `lumencast-core/src/soft_edge.rs` holds `SoftEdges` (per surface) and `EdgeFade` (per projector), both off by default and not written to files at their defaults; `command_soft.rs` the `soft-edges` and `projector-fade` commands (locked in Show like other look settings). In `lumencast-render`, `soft_edge.rs` builds the surface uniform: the faded edges as segments in projector pixels at 1080 lines and, for each outward corner, an inner corner and radius (the largest up to the width that stays clean); `shaders/soft_edge.wgsl` (appended to `surface.wgsl` and `crossfade.wgsl`) fades each pixel by its distance to the nearest edge, measured from the inner corner near a corner so the fade is round there, and leaves the light untouched when the curve index is 0 (pixel-identical to before). `edge_fade.rs` and `shaders/edge_fade.wgsl` draw the projector edge fade as a black frame (strips and round corner fans) last in the surface pass, before people masks and guides. `tests/gpu_soft_edges.rs` checks quads, stretched quads, drawn shapes, curves, sides, the projector fade and guides; `LUMENCAST_SOFT_RENDERS=1` writes the off / on pictures to `design/renders/`. In the app, `soft_edges_ui.rs` is the Look switch and the projector chip's Edges block; `ui_soft_edges.rs` the whole-editor tests and the `48`–`49` screenshots. Cost: one loop over the faded edges and round corners per lit pixel of a soft surface (4 + 4 for a quad; a 256-point drawn shape filling a 4K image is the worst case).
- `lumencast-cli`: the lite player.
- `lumencast-ai`: AI providers. Never store API keys in project files.

### Mouse and keyboard in the editor

Cmd on macOS, Ctrl on Windows and Linux. No shortcut fires while a text field (rename, the console) has the keyboard or while a menu is open; Show refuses every one of them except Blackout and Unlock (and Save, Quit, Help and the window keys).

Locked surfaces ignore clicks, drags, nudges, the marquee, side handles and the transform box on the stage (clicks go through to what is below); select them from the list, or right-click them, to unlock. Masks are drawn over every content surface, so they are hit first and the marquee picks them like any surface; a locked mask lets clicks through to the content below. Make Mask / Make Content is in the surface menu and Surface menu (and Look shows Make content for a mask); duplicate, copy and paste keep the role, the scene placement and the lock. In the Room view, Shift/Cmd/Ctrl-click adds or removes and right-click works on surfaces, projector lenses and empty space. In Show, right-click offers only Blackout and Unlock. A mask's Feather and Grow (`MaskEdge`, projector pixels) are geometry: `lumencast-render/src/mask_edge.rs` offsets the outline and adds a strip whose vertex opacity fades to 0, drawn by `shaders/mask.wgsl` in the surface pass; `tests/gpu_render.rs` checks the edge position and the ramp.

The tables below are generated from the registry (`shortcuts::markdown`); `docs/guide/shortcuts.md` has the same ones. After changing the registry run `LUMENCAST_WRITE_DOCS=1 cargo test -p lumencast-app shortcuts` to rewrite both (the test fails until they match). The command-language reference in `crates/lumencast-cli/README.md` and `docs/guide/11-command-line.md` is generated the same way from the help texts: after changing a command, run `LUMENCAST_UPDATE_README=1 cargo test -p lumencast-cli readme`.

<!-- shortcuts:begin (generated from crates/lumencast-app/src/actions.rs) -->
#### Global

| macOS | Windows / Linux | Action |
|---|---|---|
| `⌘N` | `Ctrl+N` | New |
| `⌘O` | `Ctrl+O` | Open… |
| `⌘S` | `Ctrl+S` | Save |
| `⇧⌘S` | `Ctrl+Shift+S` | Save As… |
| `⌘W` | `Ctrl+W` | Close Window |
| `⌘Q` | `Ctrl+Q` | Quit Lumencast (Windows / Linux: Exit) |
| `⌘,` | `Ctrl+,` | Settings… |
| `⌘Z` | `Ctrl+Z` | Undo |
| `⇧⌘Z` | `Ctrl+Shift+Z` | Redo |
| `1` | same | Map |
| `2` | same | Room |
| `3` | same | Show (locks the show) |
| `⌘0` | `Ctrl+0` | Zoom to Fit |
| `⌃⌘F` | `F11` | Enter Full Screen |
| `⌘M` | `Ctrl+M` | Minimize |
| `?` `⌘?` | `?` | Keyboard Shortcuts |
| `Esc` | same | Close the shortcuts overlay |

#### Map view

| macOS | Windows / Linux | Action |
|---|---|---|
| `V` | same | Adjust tool |
| `R` | same | New Rectangle |
| `P` | same | Draw Shape |
| `M` | same | New Mask |
| Click a surface | same | Select it (click empty canvas: select nothing) |
| Double-click a surface | same | Edit its points |
| Drag inside a surface | same | Move the selected surfaces |
| Drag a coloured corner | same | Move that point (Shift-click picks several) |
| Drag an edge's middle handle | same | Move that side (Shift: straight out) |
| Drag a corner of the dashed box | same | Scale (Shift: keep the aspect, Alt: from the centre) |
| Drag a side of the dashed box | same | Scale one way |
| Drag the round handle above the box | same | Rotate (Shift: 15° steps) |
| Right-click | same | Menu for what is under the mouse |
| Drop a PNG or JPG | same | Show it on the surface under the mouse |

#### Selection

| macOS | Windows / Linux | Action |
|---|---|---|
| `⌘X` | `Ctrl+X` | Cut |
| `⌘C` | `Ctrl+C` | Copy |
| `⌘V` | `Ctrl+V` | Paste |
| `⌘D` | `Ctrl+D` | Duplicate |
| `Delete` | `Delete` `Backspace` | Delete |
| `⌘A` | `Ctrl+A` | Select All |
| `⇧⌘A` | `Ctrl+Shift+A` | Deselect |
| `⇧⌘I` | `Ctrl+Shift+I` | Invert Selection |
| `Esc` | same | Let go of the picked points, then the selection |
| `⌥⌘C` | `Ctrl+Alt+C` | Copy Look |
| `⌥⌘V` | `Ctrl+Alt+V` | Paste Look |
| `H` | same | Hide / Show |
| `L` | same | Lock / Unlock |
| `]` | same | Bring Forward |
| `[` | same | Send Backward |
| `⇧]` | `Shift+]` | Bring to Front |
| `⇧[` | `Shift+[` | Send to Back |
| Shift-click, Cmd/Ctrl-click | same | Add a surface to the selection, or remove it |
| Drag on empty canvas | same | Select what the box touches (Alt: only inside, Shift: add) |
| Click, Cmd/Ctrl-click, Shift-click in the list | same | Select, add or remove, select a range |
| Double-click a name in the list | same | Rename (Enter keeps it, Esc cancels) |
| Click the eye in the list | same | Hide or show the surface |

#### Points & guides

| macOS | Windows / Linux | Action |
|---|---|---|
| `Tab` | same | Pick the next corner, then edge |
| `⇧Tab` | `Shift+Tab` | Pick the previous corner or edge |
| `←` `→` `↑` `↓` | same | Nudge the picked point, edge or selection 1 px |
| `⇧←` `⇧→` `⇧↑` `⇧↓` | `Shift+←` `Shift+→` `Shift+↑` `Shift+↓` | Nudge by 10 px |
| `G` | same | Guides on Projector |
| Mouse over the canvas | same | The projector's crosshair follows it |

#### Pen / Rectangle / Mask

| macOS | Windows / Linux | Action |
|---|---|---|
| `Enter` | same | Finish the shape |
| `Delete` | `Backspace` | Remove the last point |
| `Esc` | same | Cancel the shape |
| Click with Draw shape | same | Add a point (click the first point or double-click to finish) |
| Drag with Rectangle | same | Draw a four-corner surface |
| Drag or click with Mask | same | Draw a mask: black over everything on its projector |

#### Show view

| macOS | Windows / Linux | Action |
|---|---|---|
| `B` `⌘B` | `B` `Ctrl+B` | Blackout on / off |
| `⌘L` | `Ctrl+L` | Unlock the show (press twice, or hold 1 s) |
| Press and hold "Hold to unlock" | same | Unlock and go back to the Map view (0.8 s) |

#### Cues

| macOS | Windows / Linux | Action |
|---|---|---|
| `Space` | same | GO: the next cue |
| `⇧Space` | `Shift+Space` | Back: the cue before |
| Type a cue number, then Enter (Show view) | same | Jump to that cue (Backspace removes a digit, Esc cancels) |
| Click a cue in the Cues list | same | Fire it on the outputs (LIVE; with Blind it is only picked) |
| Drag a cue in the Cues list | same | Reorder it (it is renumbered to fit) |
| Shift-click Record or Update | same | Use only the selected surfaces |

#### Output windows

| macOS | Windows / Linux | Action |
|---|---|---|
| `B` `⌘B` | `B` `Ctrl+B` | Blackout on / off |
| `⌘L` | `Ctrl+L` | Unlock the show (press twice, or hold 1 s) |
| `Esc` | same | Leave the projector's full-screen output |

#### Room view

| macOS | Windows / Linux | Action |
|---|---|---|
| Drag on empty space | same | Orbit |
| Scroll | same | Zoom |
| Click a lit surface | same | Select it |
| Click a lens | same | Select that projector |
| Shift-drag a lens | same | Move the projector across the room |
| Drag a point of the selected surface | same | Move it across the walls |

#### Scan & calibration

| macOS | Windows / Linux | Action |
|---|---|---|
| `Space` | same | Capture the tap point now (tap mode) |
| Click the scan or the room | same | Put the point a calibration step asks for there |
| Drag, scroll | same | Orbit and zoom to find the spot, also while picking |
| Click the camera picture | same | Mark a feature, a floor mark or your feet |

#### Menu bar

On macOS the menus are in the menu bar at the top of the screen; on Windows and Linux at the top left of the window (Alt and the underlined letter opens one: Alt+F is File).

| Menu | macOS | Windows / Linux |
|---|---|---|
| Lumencast | About Lumencast, Settings… `⌘,`, Hide Lumencast, Hide Others, Show All, Quit Lumencast `⌘Q` | — |
| File | New `⌘N`, Open… `⌘O`, Open Recent ▸, Open Sample ▸, Save `⌘S`, Save As… `⇧⌘S`, Revert to Saved, Backups…, Import Image or Video…, Import Scan…, Export Snapshot…, Close Window `⌘W` | New `Ctrl+N`, Open… `Ctrl+O`, Open Recent ▸, Open Sample ▸, Save `Ctrl+S`, Save As… `Ctrl+Shift+S`, Revert to Saved, Backups…, Import Image or Video…, Import Scan…, Export Snapshot…, Close Window `Ctrl+W`, Exit `Ctrl+Q` |
| Edit | Undo `⌘Z`, Redo `⇧⌘Z`, Cut `⌘X`, Copy `⌘C`, Paste `⌘V`, Duplicate `⌘D`, Delete `Delete`, Select All `⌘A`, Deselect `⇧⌘A`, Invert Selection `⇧⌘I`, Select Same Source, Copy Look `⌥⌘C`, Paste Look `⌥⌘V` | Undo `Ctrl+Z`, Redo `Ctrl+Shift+Z`, Cut `Ctrl+X`, Copy `Ctrl+C`, Paste `Ctrl+V`, Duplicate `Ctrl+D`, Delete `Delete`, Select All `Ctrl+A`, Deselect `Ctrl+Shift+A`, Invert Selection `Ctrl+Shift+I`, Select Same Source, Copy Look `Ctrl+Alt+C`, Paste Look `Ctrl+Alt+V`, Settings… `Ctrl+,` |
| Surface | Adjust tool `V`, New Rectangle `R`, Draw Shape `P`, New Mask `M`, Rename, Hide / Show `H`, Lock / Unlock `L`, Make Mask / Make Normal Surface, Bring Forward `]`, Send Backward `[`, Bring to Front `⇧]`, Send to Back `⇧[`, Fill the Output, Convert to Polygon, Draw Surface on Scan… | Adjust tool `V`, New Rectangle `R`, Draw Shape `P`, New Mask `M`, Rename, Hide / Show `H`, Lock / Unlock `L`, Make Mask / Make Normal Surface, Bring Forward `]`, Send Backward `[`, Bring to Front `Shift+]`, Send to Back `Shift+[`, Fill the Output, Convert to Polygon, Draw Surface on Scan… |
| View | Map `1`, Room `2`, Show (locks the show) `3`, Unlock the Show, Advanced, Cues Panel, Cameras Panel, Guides on Projector `G`, Guide Size ▸, Reduce Motion, Zoom to Fit `⌘0`, Enter Full Screen `⌃⌘F` | Map `1`, Room `2`, Show (locks the show) `3`, Unlock the Show, Advanced, Cues Panel, Cameras Panel, Guides on Projector `G`, Guide Size ▸, Reduce Motion, Zoom to Fit `Ctrl+0`, Enter Full Screen `F11` |
| Output | Add Projector, Identify, Blackout on / off `⌘B`, Revert Calibration…, Displays…, GO: the next cue `Space`, Back: the cue before `⇧Space`, Release Follow Timers, Align Scan…, Calibrate Projector…, Calibrate Camera…, Check Calibration, Align Webcam to Projector…, Record Cue, Record Cue from Selected Surfaces, Update Cue | Add Projector, Identify, Blackout on / off `Ctrl+B`, Revert Calibration…, Displays…, GO: the next cue `Space`, Back: the cue before `Shift+Space`, Release Follow Timers, Align Scan…, Calibrate Projector…, Calibrate Camera…, Check Calibration, Align Webcam to Projector…, Record Cue, Record Cue from Selected Surfaces, Update Cue |
| Window | Minimize `⌘M`, Zoom, Output windows ▸ | Minimize `Ctrl+M`, Zoom, Output windows ▸ |
| Help | Keyboard Shortcuts `⌘?`, User Guide, Report a Problem | Keyboard Shortcuts, User Guide, Report a Problem, About Lumencast |
<!-- shortcuts:end -->

Agents and the console: `select 1 2 3`, `select all|none|invert` (editor only, never saved, not an undo step) and `lock S1 on|off` (saved in the project).

### Editor screenshots and data folder

- `LUMENCAST_UI_SNAPSHOTS=1 cargo test -p lumencast-app ui_snapshots -- --nocapture` writes the editor screenshots to `design/screenshots/` (needs a GPU): `01`–`28` from `ui_snapshots.rs`, `39`–`45` from `ui_people.rs` (`39` with `cargo test -p lumencast-app ui_people`), `46` (Don't light people, mask shown) from `ui_people_mask.rs`, `47` (Touch the dots) from `ui_touch.rs` (`cargo test -p lumencast-app ui_touch`, which also writes `design/renders/touch_the_dots.png`), `48` (phone camera) from `ui_phone_camera.rs`, `49` (Shadow outline) from `ui_shadow_outline.rs`, `50` (Ignore the projection) from `ui_projection.rs` and `52`–`53` (soft edges) from `ui_soft_edges.rs` (`cargo test -p lumencast-app ui_soft_edges`). With the same variable, `cargo test -p lumencast-app ui_cues` writes `29`–`31` (cues, phone remote) and `cargo test -p lumencast-app ui_space` `32`–`38` (scan and calibration). Numbers are unique except the editor / projector pairs `14`, `23` and `25` (one moment, two views); add new ones after the last. Look at every PNG after a UI change.
- The editor keeps per-machine preferences and untitled autosaves in the OS data folder (`~/Library/Application Support/Lumencast` on macOS). Set `LUMENCAST_DATA_DIR` to use another folder, e.g. for a clean first run.

### The editor in the background

- eframe runs no `App::ui` pass for a covered or minimised editor window unless a projector output window is visible; it only calls `App::logic`. Anything that must keep working with the editor behind another app (the control port, OSC / WebSocket / phone / MIDI cue triggers, follow timers) goes through `App::background_logic` (`background.rs`) as well as the frame. Output windows ask for their own repaints so they keep their frame rate while the editor is minimised. `activity.rs` holds the macOS App Nap guard.
- `scripts/background-check.py` starts its own editor (temp data folder, port 7895 via `LUMENCAST_CONTROL_PORT`), hides its window with the test hook (`LUMENCAST_TEST_HIDE_AFTER=<seconds>`, `LUMENCAST_TEST_HIDE=minimise|hide|offscreen`) or covers it (`--mode cover`, needs `swiftc`), and measures reply times, the output's frame rate and CPU. Run it on an unlocked desktop after touching the frame loop, output windows or the control server.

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
- Bundled font credits: Inter by Rasmus Andersson, Geist Mono by the Geist Project authors, and Unbounded by the Unbounded Project authors, all SIL OFL 1.1; Phosphor Icons Regular subset, MIT. Keep each licence beside its font in `crates/lumencast-app/assets/`.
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
