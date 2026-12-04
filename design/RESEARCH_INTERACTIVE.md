# Interactive projection mapping: research (Dec 2026)

Convention: [V] = verified from the cited page this session; [U] = unverified/from general knowledge, check before relying. Several primary sites (ort.pyke.io) returned HTTP 403, so some ort details are [U].

## 1. Pose estimation in Rust

### ort (ONNX Runtime bindings)
- Latest: 2.0.0-rc.15, updated 2026-10-19, no stable 2.0 yet; licence MIT OR Apache-2.0 [V] https://crates.io/api/v1/crates/ort
- Cargo.toml: edition 2024, MSRV Rust 1.92, default features `std, ndarray, tracing, download-binaries, tls-native, copy-dylibs, api-31`; optional `load-dynamic`, `coreml`, `directml`, `cuda`, `webgpu`, `xnnpack`, etc. [V] https://raw.githubusercontent.com/pykeio/ort/main/Cargo.toml
- README badge shows ONNX Runtime v1.31.0 [V] https://raw.githubusercontent.com/pykeio/ort/main/README.md
- Binaries: `download-binaries` (default) fetches prebuilt onnxruntime at build time; `load-dynamic` dlopens a dylib named by `ORT_DYLIB_PATH` (safer vs. version clashes) [V for load-dynamic semantics, from 1.x/2.x docs.rs source] https://docs.rs/crate/ort/latest/source/src/lib.rs
- CoreML EP: `coreml` feature; builder offers `with_static_input_shapes`, compute-units (ALL / CPUAndNeuralEngine / CPUAndGPU), ML Program vs NeuralNetwork format, per-op profiling [V] https://docs.rs/crate/ort/latest/source/src/ep/coreml.rs and https://onnxruntime.ai/docs/execution-providers/CoreML-ExecutionProvider.html
- ORT CoreML docs: dynamic input shapes accepted but may hurt perf; ANE does not do true dynamic shapes (that statement is from ExecuTorch docs, indirectly relevant) [V] https://onnxruntime.ai/docs/execution-providers/CoreML-ExecutionProvider.html
- Prebuilt macOS binaries include CoreML EP [V-ish, from search summary of ort 2.x docs]. DirectML: `directml` feature; on Windows needs DirectML-enabled binaries [U, not confirmed this session].
- Binary size: not found. [U] libonnxruntime.dylib is typically tens of MB; measure it.
- Gotchas: MSRV 1.92 (new toolchain required); pin the dylib/ORT version to what the crate expects when using load-dynamic; no stable 2.0 so API may shift between rc's (pin exact `=2.0.0-rc.15`); CoreML with dynamic shapes silently falls back to CPU, so export static shapes and profile.

### Models (all need weight-licence check; code licence != weights licence)
| Model | ONNX source | Licence | Notes |
|---|---|---|---|
| RTMO (MMPose) | Xenova/RTMO-t ONNX (Transformers.js packaging) https://huggingface.co/Xenova/RTMO-t ; also -l https://huggingface.co/Xenova/RTMO-l ; OpenMMLab provides s/m/l ONNX | Apache-2.0 per card [V]; one community repo labelled MIT, another fork warns "research use" [V] https://huggingface.co/fastforks/rtmo , so download from OpenMMLab/Xenova, not forks | One-stage, multi-person, 17 COCO keypoints (nose, eyes, ears, shoulders, elbows, wrists, hips, knees, ankles). Outputs `dets` (box+score) and `keypoints`. Faster than top-down RTMPose when >4 people [V] https://arxiv.org/abs/2312.07526 . Input size, file size, M2 speed NOT found [U]. Training data COCO/CrowdPose: dataset licence is a residual question [U]. |
| RTMPose (+detector) via rtmlib | https://github.com/Tau-J/rtmlib (Python, Apache-2.0 [V]) pulls OpenMMLab ONNX | Apache-2.0 | Top-down: needs person detector (YOLOX, Apache-2.0 [U]) + pose; body 17 / wholebody 133 (includes hand and face keypoints [U]). Wholebody gives finger keypoints, heavier. |
| MoveNet MultiPose Lightning | https://huggingface.co/Xenova/movenet-multipose-lightning (Apache-2.0 [V]) | Apache-2.0 [V for this repo] | Multi-person, 17 kpts; input size/people limit not confirmed here [U]. From general knowledge: 256x256-ish, up to 6 people, low accuracy at distance [U]. |
| BlazePose / MediaPipe pose landmarker | OpenCV Zoo ONNX https://huggingface.co/opencv/pose_estimation_mediapipe (Apache-2.0 [V]); Unity Sentis ONNX https://huggingface.co/unity/sentis-blaze-pose | Apache-2.0 | 33 keypoints incl. fingertip-ish (index, pinky, thumb) and heels; per-detected-person, detector + landmark pipeline, you must reimplement anchor/ROI logic. Commercial-use question raised on Google forum https://discuss.ai.google.dev/t/commercial-use-of-mediapipe-pose-landmarker-full/184033 (unanswered in results). |
| MediaPipe Hands as ONNX | OpenCV Zoo https://huggingface.co/opencv/handpose_estimation_mediapipe ; palm detector https://huggingface.co/opencv/opencv_zoo/blob/70423c2047b10a38a07f4549b245aa362febaf06/models/palm_detection_mediapipe/README.md | Apache-2.0 (Luxonis listing says Apache-2.0 [V, third party]) https://models.luxonis.com/luxonis/mediapipe-hand-landmarker/aim_RzL7sdeEnsZ9Kbi1XDbXqb | 21 hand landmarks incl. fingertips; palm detector + landmark, 2-stage, multi-hand. Fingertip option. |
| YOLO11/YOLOv8-pose (Ultralytics) | many | AGPL-3.0 [V] https://roboflow.com/model-licenses/yolo11 | NOT acceptable for the stated licence policy (AGPL; GPL-3.0-or-later compatibility is a legal grey zone for the weights, and Enterprise licence otherwise). Luxonis ZOO yolov8-nano-pose also AGPL-3.0 [V] https://models.luxonis.com/luxonis/yolov8-nano-pose-estimation/aim_TeupBot2UVrhK7H8yh9Coz |
| YOLOv7-pose | | GPL-3.0 [U] | Technically GPL-compatible [U]; not evaluated. |

### Alternatives to ort
- tract / candle / burn: found no evidence of pose-model benchmarks on Apple hardware [U]. Searches returned only ONNX Runtime-based Rust YOLO crates. From general knowledge: tract is CPU-only and handles many ONNX ops but is slow for these nets; candle/burn have Metal backends but you would have to port model graphs. Treat as NOT viable in 10 days.
- Reference data point: yolo-rs reports ~57 ms for YOLO11x detection on M3 Max (execution provider unspecified) [V] https://docs.rs/crate/yolo-rs . Ultralytics Rust crate shows ONNX Runtime + CoreML is the path used on Apple Silicon [V] https://docs.rs/crate/ultralytics-inference/0.0.33 (AGPL repo, use only for reference).

### Recommendation (pose)
- Runtime: `ort` 2.0.0-rc.15 pinned, `load-dynamic` or default download, CoreML EP with static input shapes, CPU EP fallback; test with `ORT` per-op profiling.
- Model: RTMO-s or -m ONNX (Apache-2.0, multi-person one-stage, nose/eyes/wrists/ankles all in the COCO-17 set). Fixed input (e.g. 640x640 letterbox), static shape. Benchmark on the M2 on day 1; fall back to MoveNet MultiPose (smaller, lower accuracy) if too slow. I could not find M2 latency numbers: [U], must measure.
- Fingertips for touch calibration: MediaPipe Hands ONNX via OpenCV Zoo (palm detector + landmarks), or simpler, use the wrist and a laser-pointer / IR LED / AprilTag-on-finger puck during calibration. Calibration doesn't need fingertips if a known marker is used.

## 2. MediaPipe Python helper
- PyPI `mediapipe`: latest 1.3.0 in metadata; 1.1.1 released 2026-10-14 has `py3-none-macosx_11_0_arm64` wheel, plus win_amd64, win_arm64, manylinux x86_64/aarch64; Apache-2.0; classifiers py3.9 to 3.14 [V] https://pypi.org/pypi/mediapipe/json . 1.3.0 wheel list not seen [U].
- Straightforward `pip install` on arm64 macOS; pose landmarker (Tasks API) is single-image/multi-person via `num_poses` [U general knowledge].
- Latency/fps on M-series: no source found [U]. From general experience, Hands+Pose at 720p on M-series is commonly reported ~30 fps on CPU/GPU delegate, but verify.
- Licence: Apache-2.0 [V]; model bundles' licence scope questioned https://discuss.ai.google.dev/t/mediapipe-face-landmarker-license-coverage-and-third-party-hosting-clarification/197824
- Integration: Python subprocess sending UDP/OSC to the Rust app. Low-risk fallback path since it avoids ONNX conversion work.

## 3. ESP32 sensors
### HLK-LD2450 (24 GHz mmWave)
- Output: up to 3 targets with x, y (mm), speed, resolution; 30-byte frame = 4B header + 3x8B targets + 2B footer; ~10 Hz; sign in bit 15 (1=positive); header AA FF 03 00; 256000 baud 8N1 [V from third-party parsers] https://docs.rs/crate/ld2450-proto/0.2.0 , https://github.com/RBEGamer/HLK-LD2450 . Official PDF not read: verify signs against datasheet.
- Coordinate range per ESPHome: X +/-4860 mm, Y 0..7560 mm [V] https://esphome.io/components/sensor/ld2450/ . Vendor FOV/range (about 6 m, 120 deg) [U].
- ESPHome notes: frame rate 10 Hz, X and Y sensors can come from different frames, use the combined xy text sensor; need firmware >= V2.02.23090617; hardware UART recommended; presence timeout; "multi-target tracking off keeps only one target" [V].
- Stationary: ESPHome exposes still-target flags; the radar tends to lose very still people or drift; not documented [U].
- Libraries: RBEGamer/HLK-LD2450 Arduino, MIT per arduinolibraries.info [V-ish] https://www.arduinolibraries.info/libraries/hlk-ld2450 ; darkjumpy/HLK-LD2450_Arduino_Library (licence unknown); ESPHome component (ESPHome licence: GPL/MIT mix [U]). Writing your own parser from the frame format is ~30 lines and avoids licence questions.
- Mounting: indoor, sensor-relative coordinates; place at about waist height pointing across the space [U]. Metal and moving objects cause ghosts [U].

### Other sensors
- LD2410: presence/distance gates only (no X/Y); [U, search returned nothing]. Useful for "someone is here".
- VL53L5CX 8x8 ToF: 8x8 max 15 Hz (60 Hz only 4x4), up to 4 m [V] https://www.st.com/content/st_com/en/technical-documents/UM3109.html ; ESP-IDF: https://github.com/RJRP44/VL53L5CX-Library (not Arduino compatible [V]); Arduino: https://github.com/sparkfun/SparkFun_VL53L5CX_Arduino_Library . Good for "hand near wall / touch zones" at short range. VL53L1X, ultrasonic, PIR: single point, [U]. Piezo/capacitive touch pads (ESP32 touch pins) are the cheapest, most reliable "wall touched" signal [U general knowledge].
- ESP32 camera MJPEG: Espressif estimates 480x320 JPEG ~30-50 KB at 20 fps = 600-1000 KB/s feasible on S3; esp-rtsp example about 20 fps at 720p; QVGA/QQVGA 30-40 fps; VGA OV2640 typically <25 fps; no measured latency found [V as above] https://docs.espressif.com/projects/esp-faq/en/latest/application-solution/camera-application.html , https://forum.seeedstudio.com/t/xiao-s3-sense-with-ov5640-framerate/295717 . Verdict [U]: usable as a cheap IR/low-res presence blob camera but not for pose; a USB webcam or phone is better.
- Firmware: Arduino core (fastest in 10 days) vs ESP-IDF vs ESPHome (ESPHome can run LD2450 out of the box but speaks native API/MQTT, not UDP/OSC): recommend Arduino + WiFiUDP, fixed-size binary or OSC packets. OSC (rosc crate [U]) is easy on the desktop; a 20-byte binary struct is simpler/faster. Send sensor-side millis() and a sequence number; do clock sync by echo ping (NTP-lite) only if you need sub-50 ms alignment; with 10 Hz radar, Wi-Fi jitter of 5-30 ms is irrelevant. Use a dedicated router, not venue Wi-Fi, and 2.4 GHz channel away from the venue's.

## 4. Depth options
- Record3D: repo licence LGPL-2.1; USB streaming via Python `pip install record3d` and C++ CMake lib `record3d_cpp`; needs iTunes (mac/win) or libusbmuxd (Linux); depth+RGB (+confidence since app 1.10 in 2024); Wi-Fi not documented in repo [V] https://github.com/marek-simonik/record3d . App cost [U]. Realistic: Python helper over USB + UDP to Rust; LiDAR range ~5 m, 256x192 depth [U].
- RealSense: SDK now under realsenseai org, latest seen v2.58.3, Homebrew bottles for Apple Silicon [V] https://github.com/realsenseai/librealsense/releases , https://formulae.brew.sh/formula/librealsense ; company spun out of Intel 2025 [V] https://www.tomshardware.com/tech-industry/realsense-completes-spin-out-from-intel-gets-usd50-million-in-funding-from-intel-capital-and-mediatek . macOS had historically limited support (no Viewer/IMU) [V, old docs]. Rust bindings `realsense-rust`: status/licence not verified [U]. Hardware lead time rules out buying now unless in hand.
- OAK-D / DepthAI v3: C++ with Python bindings, MIT; 3.12.0 released 2026-11-04; Rust bindings not found; Luxonis model ZOO pose models include AGPL YOLOv8 (avoid) [V] https://docs.luxonis.com/software-v3/depthai/ , https://docs.luxonis.com/software-v3/depthai/release-notes
- Azure Kinect: production ended Aug 2023; Orbbec Femto Bolt is the successor, depth engine binary-only [V] https://redmondmag.com/articles/2023/08/17/microsoft-ending-azure-kinect.aspx , https://techcommunity.microsoft.com/t5/mixed-reality-blog/microsoft-s-azure-kinect-developer-kit-technology-transfers-to/ba-p/3899122 . Kinect v2 on Apple Silicon: not verified, assume poor [U].
- Stereo from 2 webcams: needs calibration + sync; not for 7 days.
- Verdict: if an iPhone Pro with LiDAR is available, Record3D over USB via Python helper is the only realistic depth source in a week; otherwise skip depth.

## 5. Calibration in Rust without OpenCV
- AprilTag: `apriltag` (high-level) over `apriltag-sys`, BSD-2-Clause, statically links the C lib [V] https://docs.rs/crate/apriltag/0.4.0 ; pure Rust `aprilgrid` (MIT/Apache, tests are TODO, unstable releases) [V] https://lib.rs/crates/aprilgrid ; `kornia-apriltag` in kornia-rs (Apache-2.0) [V] https://docs.rs/kornia-apriltag/latest/src/kornia_apriltag/lib.rs.html . Recommend `apriltag` (mature C core, BSD-2).
- Homography/PnP: `homography` crate (DLT, 0.2.0) https://lib.rs/crates/homography ; `vision-calibration-linear` (DLT homography, RANSAC, PnP DLT/P3P/EPnP; new/unvetted) https://lib.rs/crates/vision-calibration-linear ; rust-cv lists PnP as incomplete [V] . Safest: write a 4-point/N-point DLT homography yourself with nalgebra SVD (about 60 lines) and verify it with a test; for PnP, use `apriltag`'s built-in pose estimation if you tag-based.
- Camera intrinsics: no verified pure-Rust Zhang calibrator [U]. Use a phone/webcam factory FOV guess, or run a one-off Python OpenCV calibration offline and ship the JSON.
- opencv crate: needs libclang + OpenCV install, experimental per its docs, rustc >= 1.88 [V] https://docs.rs/crate/opencv/0.88.3 ; build pain on macOS (`@rpath/libclang.dylib`) [V]. Avoid for the show.
- Gray-code structured light in Rust: none found; only OpenCV binding classes and Python/C++ projects [V] https://www.github.com/guillaume-charron/3DScanner-GrayCode , https://arxiv.org/pdf/1406.6595 . Gray-code is simple (~100 lines) to implement yourself for projector-to-camera pixel maps; but see patent below.

## 6. Prior art and patents
- Off-axis / head-coupled perspective: Kooima's generalized perspective projection (Kooima 2008, "Generalized Perspective Projection", paper/PDF; maths is textbook, no software licence issue) [U for URL, not fetched]. Johnny Lee Wii head tracking (2007) [U].
- Moreno-Taubin patent US10008007B2 (Brown University): "Method for generating an array of 3-D points": calibrates camera+projector using structured light and local homographies computed around checkerboard corners in the camera image; active with adjusted expiry per Google Patents (not legal advice) [V] https://patents.google.com/patent/US10008007 . Flag: any "projector as inverse camera via local homographies around checkerboard corners with Gray-code" approach is near this. Mitigation: for planar walls/floors, do NOT use per-corner local homographies; use a single global homography from projected AprilTags/dot grid (plane-to-plane), or manual 4-corner drag as fallback. Not legal advice.
- RoomAlive Toolkit: MIT, C#, Kinect v2 + projector auto-calibration; does not handle planar surfaces [V] https://www.microsoft.com/en-us/research/project/roomalive-toolkit/ ; related Microsoft patent US8730309B2 on projector+depth camera interaction (check before copying ideas) [V existence] https://patents.google.com/patent/US8730309B2/OSRAM
- openFloor: GPL, blob-tracking floor projection, 2010, unmaintained [V] https://www.github.com/vcazan/openFloor

## Recommended stack for the show (7 days)
1. Pose: `ort` pinned 2.0.0-rc.15 + CoreML EP, RTMO-s/m ONNX (Apache-2.0, from OpenMMLab/Xenova), static 640 input; keep a MoveNet MultiPose fallback; measure on M2 day 1. If fps < 20, move inference to its own thread and run at half rate with interpolation.
2. Wall mapping: single global homography (DLT in nalgebra) from 4+ projected markers detected by `apriltag` or a manual corner-drag UI. Camera-to-wall homography only; no intrinsics needed for a flat surface.
3. Helper fallback: Python MediaPipe pose+hands (Apache-2.0) over UDP/OSC if ONNX path stalls.
4. Optional sensors: LD2450 on ESP32 with Arduino + WiFiUDP, own 30-byte parser (or MIT RBEGamer lib), binary UDP packet with seq+timestamp, dedicated travel router. Piezo/capacitive pad for "touch" if physical walls permit.
5. Skip depth, structured light, ESP32-CAM tracking, and Rust ML frameworks.

## Avoid
- Ultralytics YOLO (v8/11/26) pose weights/code: AGPL-3.0; Luxonis YOLOv8 pose zoo models (AGPL).
- Community forks of RTMO weights with "research use" notices; confirm weights licence on the OpenMMLab release.
- Per-corner local-homography projector calibration + Gray code (patent US10008007B2 area); get legal advice if used.
- `opencv` crate (libclang/OpenCV install pain), `aprilgrid`/`vision-calibration-*`/`rust-cv` PnP (immature), tract/candle/burn for pose (unproven).
- ESP32-CAM for pose; Kinect v2/Azure Kinect (EOL, binary blobs, weak macOS); RealSense Rust bindings (unverified).
- Anything relying on a GitHub repo with no LICENSE file (e.g. darkjumpy LD2450 lib: licence unknown).
