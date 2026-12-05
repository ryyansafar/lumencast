# lumencast-pose

Multi-person 2D body keypoints from camera pictures, natively in Rust, with stable ids per
camera. It is the per-camera half of the 3D people tracking in
[design/INTERACTIVE_SPACE.md](../../design/INTERACTIVE_SPACE.md): heads, hands and feet in pixels,
ready to become rays in the room and be triangulated across calibrated cameras.

- **Models:** RTMO-s (default), RTMO-t, MoveNet MultiPose Lightning. All multi-person, one pass
  per picture, COCO-17 keypoints, Apache-2.0.
- **Runtime:** [`ort`](https://crates.io/crates/ort) `=2.0.0-rc.15` (ONNX Runtime 1.31). It runs on
  CoreML on macOS, falling back to the CPU, and on the CPU elsewhere. DirectML and CUDA sit
  behind the `directml` and `cuda` features, both off by default.
- **No camera, GPU or UI code.** Pictures go in as tightly packed RGBA8, the same as
  `lumencast_camera::Frame`.

## Getting the models

The models are not in git. Download them once:

```bash
scripts/fetch-models.sh            # all pose and segmentation models and the test photo (~132 MB) into models/
scripts/fetch-models.sh pose       # only the pose models and the test photo (~86 MB)
scripts/fetch-models.sh rtmo-s     # only what you need
```

The script checks every file against a pinned SHA-256 and writes `models/LICENSES.md`.
`models/` is in `.gitignore`.

| File | Licence | Official source | SHA-256 |
|---|---|---|---|
| `rtmo-s-640.onnx` (39.6 MB) | Apache-2.0 | OpenMMLab: `https://download.openmmlab.com/mmpose/v1/projects/rtmo/onnx_sdk/rtmo-s_8xb32-600e_body7-640x640-dac2bf74_20231211.zip` → `end2end.onnx` | `d0703d40d19f3921da51ae725402d5fdae4d2478c7442072d3101bd396f370d8` (zip `3da7ad88b209f9da8be87ba5c325610639af04de3b5c8a96649b98cd9e2848a2`) |
| `rtmo-t-416.onnx` (27.3 MB) | Apache-2.0 | OpenMMLab: `…/rtmo-t_8xb32-600e_body7-416x416-f48f75cb_20231219.zip` → `end2end.onnx` | `20aad6e2e42359cac1c5b4a0b2da00e29bfe91a72a782fdcf287d273a04c1b24` (zip `6c71dea1d9d948917f2c562d58c881e4a11d7c8ce335d2920bcaa73d75e7c898`) |
| `movenet-multipose-lightning.onnx` (19.0 MB) | Apache-2.0 | Hugging Face `Xenova/movenet-multipose-lightning`, pinned to commit `8506174d…` | `60f724a56f0119d22d2afcf530019db307c77d4ea598eb5bd53bb65afe93930d` |
| `test/people-walking.jpg` (0.5 MB) | CC0 | Wikimedia Commons, "Young people walking in the street, Hungary 2011" (Keymeulen) | `33d3c85ed340ac0756012c4ca0b0356078fe835cd8843e21e7c2dc06d9e77708` |

The RTMO body7 weights were trained on seven public pose datasets (COCO, AI Challenger,
CrowdPose, MPII, sub-JHMDB, Halpe, PoseTrack18), each with its own terms; the weights
themselves are released under Apache-2.0. None of these models is a "research use only"
re-upload or an Ultralytics/YOLO model (AGPL).

The models are found in this order. The first folder that has the file wins:

1. `$LUMENCAST_MODELS_DIR`
2. `<executable>/../Resources/models` (inside `Lumencast.app`)
3. `<repository>/models`

`PoseConfig::model_path` overrides the search. A missing model is
`PoseError::ModelNotFound`, whose message lists the folders searched and says to run the
script. It never panics.

## Using it

```rust
use lumencast_pose::{PoseConfig, PoseEngine, PoseFrame, PoseWorker, TrackerConfig, WorkerStatus};

// One worker per camera: its own thread, never blocks the caller.
let worker = PoseWorker::start("FaceTime HD Camera", PoseConfig::default(), TrackerConfig::default());

// Every frame (e.g. from lumencast_camera::Camera::latest_frame): the pixels are shared, not copied.
worker.submit(PoseFrame { width: f.width, height: f.height, rgba: f.rgba.clone(), counter: f.counter, timestamp: f.timestamp });

// Whenever you like: the newest result.
if let Some(r) = worker.latest() {
    for p in &r.people {                     // TrackedPose { id, pose, age, missed, velocity }
        let head = p.pose.head_point();      // Option<Keypoint { x, y, score }>, normalized 0..1
        let feet = p.pose.feet_point();
        let [left_hand, right_hand] = p.pose.hands();
    }
    let line = r.to_protocol_json("FaceTime HD Camera"); // the sensor bus `pose` message
}
match worker.status() {
    WorkerStatus::Loading => {}             // CoreML compiles the model: 1–5 s
    WorkerStatus::Ready { ms } => {}        // average time per picture
    WorkerStatus::Error(msg) => {}          // e.g. model not downloaded
}

// Or directly, on your own thread:
let mut engine = PoseEngine::new(PoseConfig::default())?;
let people = engine.detect(&rgba, width, height)?;  // Vec<PersonPose>, best first
```

- **`PoseConfig`** sets the model, its file, the input size (only MoveNet takes other sizes), the
  person and keypoint score thresholds, the NMS IoU, the maximum number of people, the provider
  (`Auto` / `Cpu` / `CoreMl` / `DirectMl` / `Cuda`), the CoreML units, format and cache
  folder, the threads and the warm-up. `Auto` falls back to the CPU when the accelerator fails.
  An explicit provider fails instead.
- **`PersonPose { bbox, score, keypoints: [Keypoint; 17] }`.** Keypoints are in COCO-17 order
  (`Joint`, `COCO17_NAMES`, `COCO17_SKELETON`). Left and right are the person's own sides.
  Coordinates are normalized 0..1 in the input picture, as the camera sees it, unmirrored. A
  score of 0 means "not seen": scores below `keypoint_threshold` are zeroed.
- **Named accessors:** `nose()`, `left_eye()`, … `right_ankle()`.
  - `head_point()` uses the midpoint of the ears when both are seen (the skull centre, from any
    side, including from behind). Otherwise it takes the score-weighted mean of the nose, eyes
    and ear. With no face keypoint at all it guesses from the torso, at half confidence.
  - `feet_point()` is the midpoint of the ankles, or the one ankle that is seen.
  - `hands()` gives the wrists. `hand_roi(side, aspect)` is the square crop a hand-landmark
    model would run on (see below).
- **`PoseTracker::update(&poses, aspect, dt)`** keeps ids stable across frames:
  - It predicts each person from their torso velocity.
  - It matches tracks to detections greedily, by the mean keypoint distance in person sizes,
    measured from either the prediction or the last position. With fewer than 3 shared
    keypoints it uses the box centre.
  - Ids start at 1 and are never reused. A person needs `confirm` hits in a row (3) to get one.
  - A person who disappears coasts for `linger` frames (15), with their scores fading.
  - Keypoints are one-euro smoothed (`OneEuro`). A keypoint hidden for more than 3 frames
    starts afresh when it comes back.
  - Once the number of people stops growing, it allocates nothing.
- **`PoseWorker`** takes only the newest frame (older ones are dropped and counted in
  `PoseResult::dropped`). Each result carries the frame counter, the capture timestamp, the
  wall-clock time and the measured `inference_ms`. `PoseEngine::timings()` splits that time
  into preprocessing, network and post-processing.
- **Allocations.** `PoseEngine::detect_into` reuses the letterbox buffers and the output
  vector. What still allocates per frame is ONNX Runtime's output tensors and a few small
  vectors.

### The `pose` message

`PoseResult::to_protocol_json(source)` writes one JSON line for the sensor bus. All coordinates
are normalized; `t` is Unix seconds at capture, and `id` is 0 for untracked detections:

```json
{"type":"pose","layout":"coco17","source":"FaceTime HD Camera","frame":120,"t":1765000000.123,
 "width":1280,"height":720,
 "people":[{"id":1,"score":0.93,"bbox":[0.1,0.2,0.3,0.9],"keypoints":[[0.21,0.25,0.98], …17…]}]}
```

`design/INTERACTIVE_SPACE.md` only names the `pose` type, so this shape is a proposal. Align it
with `lumencast-sensors` when that crate lands.

### Adding a hand model later

MediaPipe Hands (OpenCV Zoo ONNX, Apache-2.0) is a two-stage model: a palm detector, then
landmarks on a crop. The intended path:

1. Crop at `PersonPose::hand_roi(side, aspect)`, a square past the wrist, sized from the forearm.
2. Run the landmark model on that crop.
3. Report `Hand { side, landmarks: [Keypoint; 21] }` next to the body pose. This needs a new
   `layout` such as `"hand21"` in the protocol.

`PoseModel` gains variants without changing `PersonPose`. This is not built yet.

## Benchmarks (Apple M2, 8 cores, 16 GB, macOS 27)

Run with `cargo run --release -p lumencast-pose --example bench_pose`. Each row times 200
pictures after 10 warm-up runs, at the model's native input. The test photo is placed on a
1280x720 frame (camera size), and the time covers letterboxing, inference and decoding.

The machine was not idle: other builds were running (load average about 9 to 11 on 8 cores).
Treat these numbers as upper bounds and re-measure on the show machine.

| Model | Provider | Input | Median ms | p95 ms | pre / net / post ms |
|---|---|---|---|---|---|
| RTMO-s | CoreML (all units) | 640x640 | **21.8** | 24.3 | 2.4 / 17.1 / 1.8 |
| RTMO-s | CoreML (CPU+GPU) | 640x640 | 22.4 | 25.8 | 2.3 / 17.5 / 1.9 |
| RTMO-s | CoreML (CPU+ANE) | 640x640 | 88.6 | 113.7 | 2.1 / 84.3 / 1.9 |
| RTMO-s | CPU | 640x640 | 130.0 | 222.3 | 2.4 / 127.6 / – |
| RTMO-t | CoreML (all units) | 416x416 | 17.5 | 36.4 | 2.1 / 12.9 / 1.7 |
| RTMO-t | CoreML (CPU+GPU) | 416x416 | 15.8 | 22.7 | 2.2 / 12.0 / 1.5 |
| RTMO-t | CPU | 416x416 | 38.2 | 46.3 | 2.1 / 36.0 / – |
| MoveNet MultiPose | CoreML (all units) | 256x256 | 15.2 | 17.8 | 1.3 / 13.8 / – |
| MoveNet MultiPose | CPU | 256x256 | 17.1 | 23.1 | 1.3 / 15.6 / – |

What the benchmarks show:

- **Neural Engine.** CoreML hands RTMO to the GPU when allowed (`All`). Forcing the Neural
  Engine is about 4x slower, so keep `CoreMlUnits::All`.
- **Load time.** CoreML compiles the model when it loads: 1.5–5 s. With
  `CoreMlSettings::cache_dir` set, later starts take 0.4 s for RTMO-s (`examples/load_time.rs`).
- **Accuracy.** On the test photo, RTMO-s and RTMO-t find both people in front and the three
  people behind them (score ≥ 0.5). MoveNet finds only the two in front, and from behind it
  puts the face keypoints on the back of the head.

### Several cameras at once

Run with `examples/bench_cameras.rs`. Each engine runs on its own thread, flat out, under the
same machine load as above:

| Model (CoreML) | 1 camera | 2 cameras | 3 cameras | 4 cameras |
|---|---|---|---|---|
| RTMO-s | 41 fps | 31 fps each | 17 fps each | 13 fps each |
| RTMO-t | 47 fps | 70 fps each | 49 fps each | 41 fps each |

The GPU is the shared limit: about 60 RTMO-s or about 170 RTMO-t inferences per second in total.
For 1–2 cameras at 30 fps use RTMO-s; for 3–4 cameras use RTMO-t. Capping each worker's rate
(e.g. 20 fps) leaves room for the renderer, which shares the GPU.

## How it runs on CoreML

ONNX Runtime's CoreML provider only takes layers with static shapes. Some details matter:

- **Fixed dimensions.** The symbolic input dimensions are fixed (`batch` = 1, and MoveNet's
  height and width), so every network layer has static shapes.
- **RTMO is split in memory** (`src/split.rs`, a small protobuf editor with no ONNX
  dependency).
  - Why: the official RTMO export ends in NMS and per-person keypoint decoding, whose sizes
    depend on how many people were found. Given to CoreML whole, the model is carved into many
    pieces. On a picture with nobody in it, it fails with "has a dynamic shape but the runtime
    shape has zero elements".
  - So the engine cuts the graph after the head's last convolutions. The static network runs
    on CoreML and the small dynamic tail on the CPU.
  - The export's baked-in NMS thresholds (score 0.05, IoU 0.5) are replaced by the configured
    ones, so the tail only decodes keypoints for people that are kept.
- **One ONNX Runtime environment per process.** ONNX Runtime (and `ort`) allow only one, so
  `PoseEngine` creates it once and keeps it; `lumencast_pose::ort_environment()` hands it to
  other crates in the same process (`lumencast-seg` uses it).
- **No silent CoreML.** `ort` asks ONNX Runtime to pick an accelerator by itself
  (`MaxEfficiency`), which on macOS quietly puts CoreML under a "CPU" session. The engine sets
  `PreferCPU` so only the providers it registers are used.
- **MoveNet's format.** CoreML's ML Program compiler rejects MoveNet's separable convolutions,
  so MoveNet uses the NeuralNetwork format (`CoreMlFormat::Auto`).

## Packaging

- **Development: the default build.** `ort`'s `download-binaries` fetches a static ONNX
  Runtime 1.31 with CoreML built in (`libonnxruntime.a`, 84 MB) at build time and links it in.
  - It adds about 27 MB to an unstripped release binary (19 MB stripped).
  - The process links against `CoreML.framework` and `Foundation.framework` (system
    frameworks); there is no extra dylib to ship.
  - For Apple Silicon, `ort` only publishes builds that include CoreML, so the crate always
    enables the `coreml` feature on macOS.
- **Packaging option: `--features load-dynamic`.** ONNX Runtime is then loaded at run time from
  the first of these that exists:
  1. `$ORT_DYLIB_PATH`
  2. `<exe>/../Frameworks/libonnxruntime.dylib`
  3. `<exe>/libonnxruntime.dylib`

  If none is found, `PoseEngine::new` returns a clear error. The library must be ONNX Runtime
  1.31 or newer, built with CoreML (for example Microsoft's `onnxruntime-osx-arm64-1.31.x`
  release). Its size was not measured.
- **Bundle.** `scripts/bundle-macos.sh` is not changed here. To ship pose detection in
  `Lumencast.app` it needs to:
  1. Copy the models: `mkdir -p "$app/Contents/Resources/models"` and
     `cp "$root"/models/*.onnx "$root/models/LICENSES.md" "$app/Contents/Resources/models/"`,
     or only `rtmo-s-640.onnx` (39.6 MB) plus `rtmo-t-416.onnx` (27.3 MB) for multi-camera
     shows. Stop with a clear message if `models/` is missing ("run scripts/fetch-models.sh").
  2. With `load-dynamic` only: copy `libonnxruntime.dylib` to `Contents/Frameworks/` and sign
     it before the bundle (`codesign --force -s - …`).

  With the default static build, step 1 is all it needs.

## Tests

```bash
cargo test -p lumencast-pose                    # unit, tracker and model tests
cargo run --release -p lumencast-pose --example bench_pose
cargo run --release -p lumencast-pose --example draw_pose -- IN.jpg out.png   # skeletons drawn on a picture
cargo run --release -p lumencast-pose --example live_pose                     # default camera, 10 s
```

- **Without models:** the unit tests (letterboxing both ways, resampling, keypoint
  un-letterboxing, NMS, decoding of both output layouts, the ONNX editor, config) and the
  tracker tests (a walking person, two people crossing, blips, linger, smoothing) always run.
  The model tests print `skipping: … (run scripts/fetch-models.sh)` and pass when the models are
  missing.
- **With models:** the model tests check that:
  - the two people in the test photo are found, with the head above the hips above the ankles;
  - results are deterministic;
  - empty pictures give nobody;
  - CoreML agrees with the CPU;
  - the worker reports results without blocking.
- **`live_pose`** never asks for camera access. It stops with a note if access has not been
  granted to the app it runs from.

## Support

- Portfolio: <https://ryyansafar.site>
- GitHub: <https://github.com/ryyansafar>
- Buy me a coffee: <https://buymeacoffee.com/ryyansafar>
- PayPal: <https://www.paypal.com/paypalme/ryyansafar>
- Razorpay: <https://razorpay.me/@ryyansafar>
