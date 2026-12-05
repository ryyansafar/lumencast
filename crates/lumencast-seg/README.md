# lumencast-seg

Per-pixel person masks from camera pictures, natively in Rust: a soft alpha matte of each
person's body, hair and hands, in real time on an M2. It feeds the Silhouette effects in
[design/INTERACTIVE_SPACE.md](../../design/INTERACTIVE_SPACE.md) ("silhouette with flowing
colours"), next to the pose keypoints from [`lumencast-pose`](../lumencast-pose/README.md).

- **Models:** Robust Video Matting (MobileNetV3, the default), MediaPipe Selfie Segmentation
  (general 256x256 and landscape 256x144), MODNet (a slow fallback). See [Models](#models).
- **Runtime:** [`ort`](https://crates.io/crates/ort) `=2.0.0-rc.15` (ONNX Runtime 1.31), the same
  version and setup as `lumencast-pose`, sharing its ONNX Runtime environment (ONNX Runtime allows
  one per process): CoreML on macOS, the CPU elsewhere.
- **No camera, GPU or UI code.** Pictures go in as tightly packed RGBA8, the same as
  `lumencast_camera::Frame`; masks come out as `Vec<u8>` alpha.

## Getting the models

```bash
scripts/fetch-models.sh seg        # RVM (fp16 + fp32), both MediaPipe models, MODNet, test photo
scripts/fetch-models.sh rvm selfie # only what you need
```

The script checks every file against a pinned SHA-256 and writes `models/LICENSES.md`. The
models are found like the pose models: `$LUMENCAST_MODELS_DIR`, then
`<executable>/../Resources/models` (app bundle), then `<repository>/models`.
`SegConfig::model_path` overrides the search. A missing model is `SegError::ModelNotFound`,
whose message says to run the script. It never panics.

## Models

| Model | File | Licence | Source | SHA-256 |
|---|---|---|---|---|
| **RVM MobileNetV3 fp16** (default, CoreML) | `rvm-mobilenetv3-fp16.onnx` (7.5 MB) | GPL-3.0 | official release: `github.com/PeterL1n/RobustVideoMatting/releases/download/v1.0.0/rvm_mobilenetv3_fp16.onnx` | `6a0d5ce6cc17702613be548559879b4521ed424cfe14ddc48d1acaa44d616f64` |
| RVM MobileNetV3 fp32 (CPU) | `rvm-mobilenetv3-fp32.onnx` (15.0 MB) | GPL-3.0 | same release, `rvm_mobilenetv3_fp32.onnx` | `88d4531297118f595bf2fd60f6f566aec2e559393802d1f436c380f0cbbd2828` |
| MediaPipe Selfie Segmentation, general | `mediapipe-selfie-256.onnx` (0.46 MB) | Apache-2.0 | Hugging Face `onnx-community/mediapipe_selfie_segmentation` at `be49485c` | `3241ac4ad8aa35bdaf33946776db29f7c283a413aa0b0dacb9483594b4531aad` |
| MediaPipe Selfie Segmentation, landscape | `mediapipe-selfie-landscape-144x256.onnx` (0.46 MB) | Apache-2.0 | Hugging Face `onnx-community/mediapipe_selfie_segmentation_landscape` at `2497d5be` | `7a0adcfdb1715d3b0ff0f61486d8a181c33f4a208343a5abfccbc6540e872d24` |
| MODNet photographic portrait | `modnet-portrait.onnx` (25.9 MB) | Apache-2.0 | Hugging Face `Xenova/modnet` at `fa2fa546` | `07c308cf0fc7e6e8b2065a12ed7fc07e1de8febb7dc7839d7b7f15dd66584df9` |

Licences, as checked:

- **RVM:** the repository's `LICENSE` is the GNU GPL v3, and its README says "Code is re-released
  under GPL-3.0 license" (Sep 2021). The models are released in the same repository with no
  separate licence. Lumencast is GPL-3.0-or-later, so it can load and ship them; a build that
  bundles them is distributed under GPL-3.0. They are data files loaded at run time, never linked.
- **MediaPipe Selfie Segmentation:** Google's model card ("Model Card MediaPipe Selfie
  Segmentation", May 2021) says "Licensed under Apache License, Version 2.0". It covers both the
  general and the landscape model. The ONNX files come from the Hugging Face `onnx-community`
  organisation (the Transformers.js maintainers): unchanged weights, cards marked Apache-2.0.
- **MODNet:** the repository's README says "The code, models, and demos in this repository … are
  released under the Apache License 2.0". The ONNX file is Xenova's conversion (card: Apache-2.0).
- **Rejected:**
  - MediaPipe Selfie **Multiclass** (Apache-2.0). Only individuals' ONNX conversions exist. It is
    a heavier network: 70 ms on CoreML (NeuralNetwork; ML Program refuses it) and about 580 ms on
    a loaded CPU.
  - Ultralytics YOLO-seg (AGPL), as required.

## Using it

```rust
use lumencast_seg::{OutputSize, SegConfig, SegEngine, SegFrame, SegModel, SegWorker, WorkerStatus};

// One worker per camera: its own thread, never blocks the caller.
let mut cfg = SegConfig::default();          // RVM, 640x360, CoreML (fp16) on macOS
cfg.post.mirror = true;                      // a mirror image, for people facing a screen
let worker = SegWorker::start("FaceTime HD Camera", cfg);

// Every camera frame: only the Arc is cloned, never the pixels.
let frame = SegFrame { width: f.width, height: f.height, rgba: f.rgba.clone(), counter: f.counter, timestamp: f.timestamp };
worker.submit(frame.clone());
pose_worker.submit(frame);                   // the same frame type as lumencast_pose::PoseWorker

if let Some(r) = worker.latest() {           // Arc<SegResult>
    let mask = &r.mask;                      // Mask { width, height, alpha: Vec<u8> }, 0..255
    let moving = r.motion.energy;            // MotionField: coarse per-cell change, -1..1
    upload_texture(mask.width, mask.height, &mask.alpha);
}
match worker.status() {
    WorkerStatus::Loading => {}             // CoreML compiles RVM: ~12 s the first time, 0.1 s cached
    WorkerStatus::Ready { ms } => {}        // average time per picture
    WorkerStatus::Error(msg) => {}          // e.g. model not downloaded
}

// Or directly, on your own thread:
let mut engine = SegEngine::new(SegConfig { model: SegModel::MediaPipeSelfie, input_size: None, threshold: 0.5, ..Default::default() })?;
let mask = engine.segment(&rgba, width, height)?;
let motion = engine.motion();
engine.reset();                              // a scene cut: forget the recurrent state and smoothing
```

- **`SegConfig`**: the model, its file, the input size (RVM and MODNet take any size; match the
  camera's aspect ratio), the threshold (alpha from which a pixel counts as person), the fit
  (`Stretch` for MediaPipe as MediaPipe does, `Letterbox` for the others), RVM's downsample ratio
  (default: the network runs at about 320 pixels on the long side), the provider, the CoreML
  settings, threads, warm-up and `post`.
- **`PostConfig`**, changeable every frame with `SegEngine::set_post` / `SegWorker::set_post`:
  - **`smoothing`, `motion_threshold`:** temporal EMA on alpha whose rate follows the change. A
    pixel moves `1 - smoothing` of the way per frame when it barely changes (edge flicker) and all
    the way when it changes by `motion_threshold` or more (a moving arm), so fast motion does not
    trail. Defaults: 0.3 for RVM (already stable), 0.6 for the others; threshold 0.25.
  - **`min_area`, `fill_holes`:** person islands smaller than this fraction of the mask are
    removed, and enclosed background holes smaller than this are filled. Default 0.2 % each;
    4-connected, at the model's resolution.
  - **`output`:** `Model` (the picture's area at model resolution, the default: let the GPU
    scale it), `Camera` or `Fixed(w, h)`.
  - **`upsample`:** `Bilinear`, or `Guided { radius, eps }`, a fast guided filter steered by the
    camera picture's brightness, for `Camera` output only. Edges snap to picture edges. Use
    `radius: 1, eps: 0.01`: on the test photo, larger radii blur the edge and carry background
    texture (pavement stripes) into it as a halo. The gain over bilinear is small at RVM's
    640x360, so bilinear (or GPU scaling) is the default.
  - **`feather`:** a two-pass box blur at the model's resolution, with the radius given in output
    pixels.
  - **`mirror`:** flips the mask and the motion field.
  - **`motion_size`:** the motion field grid, 64x36 by default.
- **`MotionField { width, height, delta, energy }`:**
  - `delta` is the change of the smoothed alpha since the last frame, per cell: positive where the
    body arrived, negative where it left.
  - `energy` is the mean absolute change per pixel: about 0 standing still, 0.01–0.05 walking.
  - `at(x, y)` and `peak()` are for injecting waves where someone moves, and for driving the flow
    speed.
- **RVM's recurrent state** stays inside the engine: four tensors, fp16 on CoreML. It resets by
  itself when the picture size changes; call `reset()` on a scene cut. The first frames after a
  reset are less detailed, and the matte sharpens over about five frames.
- **`SegEngine::timings()`** splits the time into preprocessing, network and post-processing.

### Pose and segmentation on one camera

Both workers take the same `PoseFrame` (`SegFrame` is the same type), so the camera frame's
`Arc<Vec<u8>>` is shared: clone the frame and `submit` it to both. They run on separate threads
and both use CoreML (GPU / Neural Engine; CoreML decides per layer). The CPU only fits the
picture and post-processes. Measured with `bench_seg --combined 8` (frames fed at 30 fps,
same machine load as below):

| | results/s | ms per frame |
|---|---|---|
| RVM alone | 25.5 | 12.5 |
| RTMO-t alone | 25.8 | 21.3 |
| RVM + RTMO-t together | 27.0 + 27.0 | 9.6 + 20.2 |
| RVM + RTMO-s together | 27.6 + 27.4 | 9.7 + 24.9 |

Both keep up with a 30 fps camera together; neither slows the other measurably. (The feed loop
tops out at about 27 frames/s. Single runs are slower than combined ones because the chips clock
down when they are less busy.)

## Benchmarks (Apple M2, 8 cores, 16 GB, macOS 27)

Run with `cargo run --release -p lumencast-seg --example bench_seg`. The test photo is placed on
a 1280x720 frame (camera size), with 100 timed frames after 10 warm-up frames. The time covers
fitting, inference and post-processing (cleanup, smoothing, motion field), with masks at model
resolution. Other builds were running (load average 12 on 8 cores), so treat these as upper
bounds.

| Model | Provider | Input | Median ms | p95 ms | pre / net / post ms |
|---|---|---|---|---|---|
| **RVM** (ratio 0.5) | CoreML ML Program, fp16 | 640x360 | **7.4** | 8.9 | 1.9 / 3.6 / 1.6 |
| RVM | CoreML NeuralNetwork, fp16 | 640x360 | 33.5 | 35.4 | 2.1 / 29.9 / 1.4 |
| RVM | CPU, fp32 | 640x360 | 30.5 | 33.6 | 1.8 / 27.2 / 1.4 |
| RVM (ratio 0.25) | CoreML, fp16 | 1280x720 | 16.7 | 18.7 | 3.1 / 7.7 / 6.0 |
| MediaPipe Selfie | CoreML ML Program | 256x256 | 6.9 | 9.3 | 1.3 / 4.9 / 0.5 |
| **MediaPipe Selfie** | CPU | 256x256 | **4.5** | 6.6 | 1.2 / 2.7 / 0.5 |
| MediaPipe landscape | CoreML ML Program | 256x144 | 4.6 | 6.3 | 1.1 / 3.1 / 0.3 |
| MediaPipe landscape | CPU | 256x144 | 3.1 | 4.4 | 1.1 / 1.7 / 0.3 |
| MODNet | CoreML NeuralNetwork | 512x288 | 41.9 | 49.1 | 1.8 / 38.8 / 1.0 |
| MODNet | CPU | 512x288 | 97.9 | 117.6 | 2.0 / 94.8 / 1.0 |

- **The default is RVM on CoreML:** 7.4 ms per 720p frame, p95 under 10 ms. It runs only in fp16
  and as an ML Program. The fp32 file through CoreML takes 22 ms, and the NeuralNetwork format
  30 ms.
- **The second option is MediaPipe Selfie (general) on the CPU:** 4.5 ms per frame. With
  `Provider::Auto`, the MediaPipe models run on the CPU, which is faster for them than CoreML.
  MODNet's ML Program build fails in CoreML ("Error in building plan"), so CoreML only runs it as
  a NeuralNetwork.
- **CoreML load time:** RVM takes about 12 s to compile. Set `CoreMlSettings::cache_dir` (for
  example `~/Library/Caches/Lumencast/coreml`) and later starts take 0.1 s. The engine stamps
  each patched model with a `COREML_CACHE_KEY` (a hash of its bytes), so a new input size or ratio
  never reuses a stale compiled model. Clear the folder after updating ONNX Runtime. The cache is
  only used for RVM: ONNX Runtime 1.31 mixes up the cached pieces of models that CoreML splits
  into several partitions (the MediaPipe models), which compile in 1–3 s anyway.
- **Masks at camera size** (`OutputSize::Camera`) add the enlargement, one fused pass straight
  to `u8`. With `Guided`, the guided filter's box filters also run at model resolution. Scaling on
  the GPU (`OutputSize::Model`, the default) costs nothing. Measured in a second run (load
  average 30 to 38):

  | Model | Masks | Median ms | p95 ms | post ms |
  |---|---|---|---|---|
  | RVM, CoreML | model size (640x360) | 6.8 | 8.6 | 1.7 |
  | RVM, CoreML | 1280x720, bilinear | 7.8 | 9.5 | 2.7 |
  | RVM, CoreML | 1280x720, guided | 12.9 | 14.8 | 7.1 |
  | MediaPipe Selfie, CPU | 1280x720, bilinear | 5.1 | 6.6 | 1.4 |
  | MediaPipe Selfie, CPU | 1280x720, guided | 7.5 | 9.0 | 3.6 |

  Guided upsampling takes RVM over the 10 ms budget, so it is off by default. Its box filters are
  sliding sums, so the cost does not depend on the radius.

## Quality notes

Hair, hands and distant people were checked on the test photo, with masks written by
`examples/draw_seg.rs`. Fast motion, dark rooms and projector light could not be tested live
(this terminal has no camera access), so those notes are expectations to check at rehearsal:

- **Hair and hands:** RVM keeps flyaway hair, ponytails and fingers, with soft alpha at the hair
  edge. MediaPipe gets the head shape but blurs hair and merges fingers. MODNet, a portrait
  model, loses most of a full body (it keeps the shoes), so treat it as a last resort.
- **Several and distant people:** RVM and MediaPipe both segment the two people in front. Both
  drop the small people far behind them (under about 10 % of the picture height). For a crowd far
  from the camera, use a closer or second camera.
- **Fast motion:** RVM's recurrent state makes the matte stable and lets it track motion. The
  motion-aware smoothing passes big changes at once, so a swinging arm does not trail; small edge
  flicker is damped. Expect motion blur in the camera picture to soften the matte on very fast
  moves. Lower `smoothing` if trails show.
- **Dark rooms:** all models need the person lit and separated from the background. In dim
  light, webcam noise and auto-exposure pumping make masks flicker or shrink. Raising `smoothing`
  to 0.7 to 0.8 and `min_area` should help. An IR lamp with an IR-pass camera is the robust fix
  (the models take the grey picture as RGB).
- **Projector light on people:** projected colours and patterns on bodies and the wall behind
  them confuse every RGB model. The mask may follow projected edges or lose people who are lit
  like the wall. Mitigations:
  - keep the camera's view of the audience out of the beam where possible;
  - turn off `Guided` upsampling (it follows picture edges, including projected ones);
  - use an IR camera with IR light, which the projector does not emit.

  Test with the real show content at the 12 Dec rehearsal.
- **Mask resolution:** RVM's mask is 640x360 (its refiner brings the 320x180 network back to the
  input size). `Guided` upsampling to 720p sharpens edges further, but it costs CPU time.

## How it runs on CoreML

- **RVM's export is made static in memory** (`src/onnx.rs`, a small protobuf editor like
  `lumencast-pose`'s `split.rs`):
  - Every input of the export is symbolic, and the picture and the four recurrent states all use
    the same `height` / `width` names, so ONNX Runtime's dimension overrides cannot tell them
    apart. The editor writes fixed shapes onto each input. The state shapes are computed from the
    input size and ratio, and checked against the outputs every frame.
  - `downsample_ratio` is an input tensor, so every inner size depends on a runtime value. It
    becomes a constant, ONNX Runtime folds the shape arithmetic away, and CoreML takes the whole
    network.
  - The unused `fgr` (foreground colour) output is dropped.
- **MediaPipe / MODNet:** the batch (and MODNet's size) dimensions are fixed the same way.
- Only the providers registered are used (`PreferCPU`, as in `lumencast-pose`).

## Tests

```bash
cargo test -p lumencast-seg
cargo run --release -p lumencast-seg --example bench_seg                       # all models, CoreML and CPU
cargo run --release -p lumencast-seg --example bench_seg -- --combined 8       # with pose on the same frames
cargo run --release -p lumencast-seg --example draw_seg -- IN.jpg target/seg   # mask + cutout PNGs per model
cargo run --release -p lumencast-seg --example live_seg -- 10 rvm --pose       # default camera; writes mask.png
```

- **Without models:** the unit tests always run. They cover fitting (stretch and letterbox),
  resampling, crop and resize, island removal and hole filling, motion-aware smoothing, box blur
  and feathering, guided versus bilinear enlargement, mirroring, the ONNX editor and cache key,
  RVM state shapes, config validation and the provider plan. The model tests print `skipping: …`
  and pass.
- **With models:**
  - the two walkers in the test photo give a coverage of 0.15 to 0.45, torsos, legs and hair
    above 0.75, pavement and trees below 0.1, at model and camera size;
  - the masks are deterministic, including after `reset()`;
  - empty grey pictures give under 2 % coverage;
  - the motion field sees people arrive and settles when they stand still;
  - mirroring flips the mask;
  - CoreML agrees with the CPU (IoU above 0.9);
  - the worker reports results without blocking, and a missing model is an error.
- **`live_seg`** never asks for camera access. It stops with a note if the app it runs from has
  not been granted access.

## Integrating it (next step)

- **App:**
  - Start one `SegWorker` per camera that a Silhouette source uses, next to the `PoseWorker`, and
    hand both the same frame.
  - Set `coreml.cache_dir` to a cache folder so show-day starts are instant.
  - Expose model, mirror, smoothing and feather in the Silhouette inspector.
- **Renderer:**
  - A new `SourceKind::Silhouette` uploads `SegResult::mask` as an R8 texture (only when
    `frame` changes) and samples it with linear filtering.
  - The flowing-colours look is a shader on top: colour from a noise or flow field masked by
    alpha, the edge from the alpha gradient, and trails by blending the previous frame's output
    with decay.
  - `MotionField` (64x36) can be a second small texture or uniforms to speed up the flow, or to
    inject waves at `peak()`.
- **Camera-to-surface mapping:** the mask is in camera pixels. Map it onto the wall with the
  camera-to-wall homography from calibration, or show it unmapped for a "mirror" look.
- **Bundle:** `scripts/bundle-macos.sh` needs to copy `rvm-mobilenetv3-fp16.onnx` (and
  optionally `mediapipe-selfie-256.onnx`) plus `models/LICENSES.md` into
  `Contents/Resources/models/`. Shipping RVM makes that bundle GPL-3.0 (fine for this
  GPL-3.0-or-later project).

## Support

- Portfolio: <https://ryyansafar.site>
- GitHub: <https://github.com/ryyansafar>
- Buy me a coffee: <https://buymeacoffee.com/ryyansafar>
- PayPal: <https://www.paypal.com/paypalme/ryyansafar>
- Razorpay: <https://razorpay.me/@ryyansafar>
