# render-spike: report

> **Status: code written, NOT yet compiled or run.** Every shell command in this session
> (`rustc --version`, `cargo build`, crates.io lookups) was rejected. So there is no
> `Cargo.lock` yet. The build, clippy, test and run results below are still **pending**
> and nothing here should be read as verified. Run the commands in "How to verify" first.

## How to verify (run these first)

```sh
rustc --version && cargo --version
cargo build --release
cargo clippy --all-targets
cargo test
(./target/release/render-spike & PID=$!; sleep 6; kill $PID)
grep -A1 -E '^name = "(eframe|egui|egui-wgpu|wgpu|wgpu-core|naga|winit|glam|bytemuck|gltf)"$' Cargo.lock
```

## Crate versions

| crate | requested | locked |
|---|---|---|
| eframe (features `wgpu`) | `0.33` | _fill in from Cargo.lock_ |
| egui / egui-wgpu | via `eframe::egui`, `eframe::egui_wgpu` | _Cargo.lock_ |
| wgpu | via `eframe::wgpu` (eframe 0.33 = wgpu 27) | _Cargo.lock_ |
| glam (feature `bytemuck`) | `0.30` | _Cargo.lock_ |
| bytemuck (feature `derive`) | `1.24` | _Cargo.lock_ |
| gltf | `1.4` | _Cargo.lock_ |
| Rust | none (edition 2021) | _`rustc --version`_ |

I couldn't reach crates.io, so I picked these from the newest eframe/wgpu pairing whose API I
know in detail (eframe 0.33 ↔ wgpu 27). As of 2026-12 there are probably newer releases. To
move up, bump `eframe` to the newest version and keep using the re-exports. Check whether
`glam` needs a bump for compatibility. The API spots most likely to break on a version bump
are listed under "Problems / risks".

The project uses egui, egui-wgpu and wgpu **only through eframe's re-exports**, so it can never
end up with two wgpu versions in the tree. If you need them pinned explicitly in `Cargo.toml`,
add them with the exact versions from `Cargo.lock`.

## Layout

| file | role |
|---|---|
| `src/main.rs` | eframe app, editor UI, projector viewport, frame ordering |
| `src/homography.rs` | 4-point → 3x3 homography (f64 DLT + Gauss-Jordan), tests |
| `src/gpu.rs` | `RenderTarget` (offscreen texture registered with egui), pipeline/bind-group helpers |
| `src/content.rs` + `shaders/content.wgsl` | procedural test pattern (grid, scrolling bars, sweep, corner markers, 7-segment frame counter) |
| `src/warp.rs` + `shaders/warp.wgsl` | corner-pin warp pass and draggable handles |
| `src/scene.rs` | room primitives, optional `.glb` import, GPU mesh |
| `src/playground.rs` + `shaders/scene.wgsl` | orbit camera, virtual projector, projective texturing, frustum lines |

Every file is under ~300 lines.

## Rendering integration: render-to-texture, not paint callbacks

Every frame, `App::update` does the following:

1. Builds the editor UI. Corner and projector parameters change here, and the 3D view's size
   is known after layout.
2. Records **one** `CommandEncoder` on eframe's own `wgpu::Device`/`Queue`
   (`cc.wgpu_render_state`, cloned and stored, which is cheap because it is all `Arc`s), then
   submits it right away:
   - content pass → `content` texture (1280×720, `Rgba8UnormSrgb`)
   - warp pass → `output` texture (1920×1080). This is the per-pixel inverse homography in the
     fragment shader.
   - 3D pass (only in 3D mode) → `scene` colour + depth texture sized to the viewport in
     physical pixels. It samples `output` with projective texturing.
3. Shows the projector viewport (`show_viewport_immediate`), which paints the `output` texture.
4. After `update` returns, eframe paints the editor, which shows `output`/`scene`/`content` as
   egui images.

Each offscreen texture is registered once with
`egui_wgpu::Renderer::register_native_texture` and gets an `egui::TextureId`. egui then draws it
like any other image (`painter.image`, `egui::Image`). Our `queue.submit` happens before egui's
own submit for the frame, so egui always sees this frame's pixels.

**Why not `egui_wgpu::CallbackTrait`?** Paint callbacks run *inside* egui's render pass, which
adds four limits:

- The pipeline must match egui's surface format, MSAA count and depth setup. By default that
  means no depth buffer, so the 3D view could not depth-test without forcing a depth buffer on
  every window.
- A callback cannot chain passes, and the warp needs the content texture and the 3D view needs
  the warped output.
- The output would be rendered at UI resolution instead of projector resolution.
- The warp would run once per viewport that shows it.

Render-to-texture gives one canonical `output` texture at the projector's resolution. That
texture is also what the 3D playground projects, and what a future NDI/Syphon/Spout sender or
recorder would read. The cost is one extra textured-quad draw per window, which is negligible.

**How the second window shares the GPU.** eframe's wgpu integration uses one
`egui_wgpu::winit::Painter` for all viewports. That means one `RenderState` (one device, one
queue, one `Renderer`) and one `wgpu::Surface` per OS window. Because the `Renderer` is shared,
a `TextureId` registered once is valid in every viewport. Nothing is copied: the projector
window samples the same `wgpu::Texture` the editor shows. The viewport is *immediate*, so it
renders inside `update` and can mutate `App` state directly. A deferred viewport would need
`Arc<Mutex<..>>` state and would render a frame late.

## Homography

- **What gets solved:** `Homography::from_points(src, dst)` solves the standard 8×8 DLT system
  (h22 = 1) with partial-pivot Gauss-Jordan in f64. It rejects quads that have any three
  collinear corners.
- **What the shader gets:** the warp uses the inverse (output uv → content uv), packed as the
  upper-left of a `mat4x4` to avoid WGSL `mat3x3` padding.
- **Per-pixel mapping:** every fragment computes `q = H⁻¹·(u, v, 1)` and samples at `q.xy / q.z`.
  This is exactly perspective-correct, with no affine triangle split and no seam along the
  diagonal.
- **Sign handling:** H is only defined up to scale, so it is sign-normalised (`oriented_at`) so
  that `w > 0` inside the quad. The shader then rejects `w <= 0`, which removes the mirrored
  "anti-image" you otherwise get beyond the horizon of extreme keystones.
- **Tests (written, not run yet):**
  - identity
  - known affine mapping (exact matrix)
  - known perspective mapping: the square centre lands on the diagonal intersection (0.5, 2/3),
    not the affine 0.5
  - all corners exact
  - 11×11-grid round trip through the inverse
  - reverse solve equals the inverse
  - degenerate quad rejected
  - orientation sign
  - the f32 GPU matrix matches the f64 CPU mapping

## 3D playground

- **Scene:** an 8×6 m floor, a back wall, a left wall and a 1 m box, built from quads. An
  optional `.glb` (text field + Load) is imported with `gltf::import`: node transforms and
  normals are applied, base colour is used, and the model is auto-scaled to about 1.6 m and
  placed on the floor.
- **Camera:** drag to orbit, scroll to zoom.
- **Projector:** sliders for position, yaw/pitch, throw ratio and brightness. Horizontal FOV =
  `2·atan(0.5 / throw_ratio)`, and the aspect comes from the output texture.
- **Fragment shader:**
  - projects the world position with the projector's view-projection matrix
  - lights the fragment only if it is in front of the projector (`w > 0`), inside the frustum
    (uv and depth in range) and facing the projector (`n · l > 0`)
  - scales that light by `min(1, d₀² / d²)` falloff, with `d₀ = 3 m`
  - everywhere else shows only dim ambient light
- **Frustum lines:** a `LineList` pipeline in the same pass, with the same depth buffer: 4 rays,
  the far rectangle, a near rectangle and an "up" tick.

## Problems / risks (expected; confirm once it builds)

API spots most likely to fail compilation on the chosen or a newer version:

- **wgpu 27 vs 28+:** `RenderPipelineDescriptor::multiview` (`multiview_mask` in newer wgpu),
  `PipelineLayoutDescriptor::push_constant_ranges` (renamed for immediates in newer wgpu),
  `SamplerDescriptor::mipmap_filter` type, and `RenderPassColorAttachment::depth_slice`. All
  of these live in `gpu.rs` only.
- **egui-wgpu:** `Renderer::register_native_texture(device, &view, FilterMode)` and
  `free_texture(&id)` are in `gpu.rs` only.
- **eframe/egui:** `App::update(ctx, frame)`. Newer eframe may move UI into `App::ui`.
  `SidePanel`/`CentralPanel`, `Frame::NONE`, `rect_stroke(.., StrokeKind)`,
  `InputState::smooth_scroll_delta` and `ViewportInfo::close_requested()` are also used.
- **gltf:** the default features pull in the `image` crate (PNG/JPEG decoding) even though
  textures are ignored.

Expected behavioural quirks (from knowledge of winit/eframe, not observed here):

- **Fullscreen:** `ViewportCommand::Fullscreen(true)` maps to winit
  `Fullscreen::Borderless(None)`, meaning "the monitor the window is currently on". On macOS
  that is a *native* fullscreen Space, with a slide animation and the window moved to its own
  Space. A real show needs `simple_fullscreen` (winit macOS extension, which eframe doesn't
  expose) or a borderless window sized to the monitor.
- **Multi-monitor:** egui does not expose a monitor list, only `monitor_size` for the window's
  current monitor. The "next/prev display" buttons step `OuterPosition` by one monitor width,
  which assumes displays are side by side and the same size. The manual `x/y` "Move to" field
  covers other layouts. On macOS a fullscreen window can't be moved, so the button exits
  fullscreen first. Because exiting is animated, the move may be dropped and you may need to
  press it twice. Proper fix: enumerate monitors through winit (`ActiveEventLoop::available_monitors`)
  in a custom winit app, or through a small platform crate, then position and fullscreen on a
  chosen `MonitorHandle`.
- **Frame rate:** an immediate viewport presents synchronously inside the editor's frame.
  With vsync on two windows (especially two displays at different refresh rates) the editor
  frame rate may halve. If it does, try `PresentMode::AutoNoVsync` for the projector or a
  deferred viewport.
- **Colour:** the offscreen textures are `Rgba8UnormSrgb` so they match egui's texture
  convention. If colours look washed out or too dark in the editor, the surface format egui
  picked needs checking (`rs.target_format`).

## Porting notes

- **Windows:** this should work unchanged on DX12 or Vulkan. Multi-monitor fullscreen is
  easier there: borderless fullscreen is instant, with no Spaces. Watch DPI-per-monitor
  scaling when moving the window between displays, and exclusive fullscreen vs borderless for
  projectors.
- **Linux:** this should work unchanged. On Wayland, apps cannot set window position, so
  `OuterPosition` and "move to display" do nothing; use fullscreen-on-output instead, which
  needs winit monitor handles. X11 works as on Windows.
- **iOS:**
  - eframe's native backend does not target iOS.
  - The renderer (content/warp/scene passes, `gpu.rs`, shaders, `homography.rs`) is portable
    as-is because it only needs a `wgpu::Device`.
  - The shell needs a winit + egui-winit + egui-wgpu app, or a Swift host that embeds a
    `CAMetalLayer` surface.
  - External displays come through `UIScene`/`UIWindowScene` for the second screen (AirPlay or
    HDMI adapter), which winit only partly supports.
  - Touch-friendly handles are needed, and file access needs the document picker.
- **Android:**
  - Same story: winit `android-activity` + egui-winit + egui-wgpu on Vulkan (GLES fallback).
  - Second displays come through the `Presentation` API / `DisplayManager` via JNI.
  - The surface is lost and recreated on suspend/resume.
- **What to do now:** keep the render core free of eframe types. Today only `RenderTarget`
  touches `egui_wgpu`. A later split into `core` (wgpu-only) and `app` (eframe) crates is
  straightforward.

## What does NOT work yet (honest list)

- **Unverified:** I have not compiled, run clippy or tests on, or run any of this. See the
  status note at the top.
- **No shadows:** there is no occlusion in projective texturing (no shadow map), so the image
  also lands on the wall *behind* the box.
- **No lens shift:** the projector has a symmetric frustum with no vertical lens offset, while
  real projectors usually have ~100% offset. There is also no lens distortion.
- **Fixed output resolution:** the output is fixed at 1920×1080 and letterboxed in the
  projector window. It doesn't follow the actual projector resolution.
- **No monitor selection:** you move the window by coordinates instead (see above), and
  fullscreen uses macOS native Spaces.
- **No persistence:** corner positions, projector settings and window placement are not saved.
- **Single-precision limits:** there is no subpixel-accurate handle snapping, and handles are
  clamped to [-0.5, 1.5] of the output.
- **Limited .glb import:** no textures, vertex colours, skinning or morph targets. Only
  triangle primitives, and the model is auto-scaled and placed rather than kept at its
  authored transform.
- **No real media:** no video or image layers, no blending, no edge blending, no mesh warp
  beyond 4-point corner pin, and no multiple outputs.
- **3D view only while visible:** the 3D pass renders only in 3D mode, and its texture keeps
  the last frame while you are in 2D.
