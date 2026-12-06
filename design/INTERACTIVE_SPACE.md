# Interactive space: calibration, 3D people tracking, sensors, effects

Goal for Space Carnival (15 Dec 2026): Lumencast knows where people are in the real room, in metres. It uses that for:
- **Head-coupled trompe-l'œil:** the illusion stays correct for the person looking at it.
- **Drawable walls:** touch the wall and paint appears.
- **Footsteps:** prints follow people across the floor.
- **Silhouettes:** shapes and trails that move with people across the wall.

It works with whatever camera is available and can add microcontroller sensors (ESP32) over Wi-Fi.

## The model: one room, in metres
Everything is expressed in **room coordinates**: x to the right along the wall, y up, z out of the wall towards the audience. The origin is the bottom-left of the main wall, on the floor. The wall is the plane z = 0 and the floor is the plane y = 0.

The three devices are calibrated against this one frame:
- **Projector:** maps projector pixels to points on the wall or floor. It comes from the surface mapping already done in the editor, plus the wall's real size.
- **Camera:** maps camera pixels to rays in the room. Calibration recovers the camera's pose and focal length.
- **Sensors:** ESP32 radar or time-of-flight sensors report positions in their own frame, plus a mounting transform.

## Scan-first workflow (primary path)
The projector stays put, any number of cameras watch live, and the space is scanned with an iPhone/iPad LiDAR before the event.

1. **Scan the venue.** Use Polycam, Scaniverse or 3D Scanner App in LiDAR mode, or a RoomPlan-based app for clean, flat walls. Export GLB/glTF (preferred), OBJ or PLY, in metres. USDZ can be converted with Reality Converter or Blender (in-app USDZ import comes later).
2. **Import the scan** into the Room view as the room model. Lumencast reads its scale in metres, lets you set the floor and the main wall (click three points on the wall, or pick a RoomPlan wall), and aligns the room frame to them (origin, axes).
3. **Calibrate the projector against the scan:**
   - Lumencast projects 6–12 numbered dots.
   - For each dot, you click where it lands on the scan in the 3D view, or tap it physically with the camera watching (see below).
   - This solves the projector's pose and lens (PnP with a throw-ratio prior and lens-shift estimate) and shows the error per dot.
   - From then on, any surface drawn on the scan (a wall face, a box, a pillar) is mapped automatically from the projector's real viewpoint, with true 3D projective mapping. Flat corner-pin surfaces keep working too.
4. **Calibrate each camera against the scan:** click 6+ matching points between the camera's live image and the scan, or use tap calibration. This solves each camera's pose and focal length.
5. **Track people in 3D with several cameras:**
   - Pose keypoints from each camera become rays in the room.
   - When two or more cameras see a person, rays are triangulated, giving true 3D head and hands.
   - With one camera, the floor assumption below still applies.
   - A **Cameras** panel shows every live feed in a grid, with detected people and calibration overlays.
6. **Better cameras later:** depth cameras (OAK-D, RealSense) and live iPhone LiDAR streaming plug in as sources that already give 3D points.

## Calibration wizard ("Teach Lumencast the room")
Used when there is no scan, and for the tap check on top of a scan.

A guided, step-by-step flow. Each step projects targets and tells you what to do.

1. **Wall size:** enter the real width and height of the mapped wall area, or measure two projected marks with a tape.
2. **Camera sees the projection (automatic):**
   - Lumencast projects a sequence of bright dots, or a coarse binary/Gray pattern, on the wall.
   - The camera finds them, giving pairs of camera pixels and wall points.
   - Those pairs give the wall homography plus a camera pose estimate (PnP on wall points).
   - This needs the camera to see the wall. If it can't, step 3 does the job instead.
3. **Tap calibration (you walk there):**
   - Lumencast projects a numbered target: 9 on the wall (3×3), plus 4 on the floor if the projection reaches it.
   - You walk to it and touch it with a finger (wall) or stand on it (floor).
   - Pose detection finds your fingertip or wrist (wall) or ankles (floor) in the camera image. When it stays still on the target for 1 s, it records the point and plays a chime.
   - Each tap gives a pair of camera pixel and known 3D room point. 6 or more points give a full camera pose and focal length (PnP / DLT). Floor points also give a floor homography.
   - The wizard shows the error per point and lets you redo bad taps.
4. **Check:**
   - Lumencast projects a marker that follows your detected hand and feet live.
   - If it sits on your hand and under your feet, you're done.
   - It saves the result to the project (`space.ron`), with a "re-check" button for show day.

**Without pose detection**, the blob tracker's extremity points stand in, at lower accuracy. **Without the camera seeing the wall**, tap calibration alone is enough.

## 3D people
Each frame, people come from one or more sources and are merged into one list: `Person { id, feet: Vec3, head: Vec3, hands: [Option<Vec3>; 2], confidence, source }`, in room metres.
- **Webcam + pose (native, ONNX):** keypoints per person, giving head, wrists and ankles in pixels. Ankles are intersected with the floor plane to get the feet's room position. The head is lifted along the vertical through the feet until it meets the camera ray, giving head height, so head x/y/z comes from one camera. Hands are placed on the wall plane when they're within reach of it, which is what wall touch uses.
- **Webcam + blob tracker (`lumencast-track`):** the fallback with no pose model. Feet come from the blob bottom, and head height comes from the blob top or a default of 1.6 m.
- **ESP32 mmWave radar (HLK-LD2450):** up to 3 people as x/y on the floor, unaffected by projector light or darkness. It's merged with camera tracks by nearest neighbour.
- **Depth camera / iPhone LiDAR (later):** true 3D points and the best accuracy.
- **External tools:** MediaPipe, TouchDesigner or anything else can send people over the open protocol below.

Smoothing and prediction (about 80 ms ahead) hide camera and projector latency. Each person also gets a "primary viewer" score from closeness and dwell, for single-viewer effects.

## Sensor bus and open protocol
A `lumencast-sensors` crate listens on UDP port 9100 (JSON lines, with OSC also accepted) and on a WebSocket for browsers and phones. Message types:
- `people` (positions)
- `pose` (keypoints)
- `touch` (x, y on a surface)
- `value` (a named float: distance, button, knob)
- `hello` (device name and capabilities)

Devices show up in an Inputs panel with a live status (Live / Silent / Error) and their last value. **ESP32 firmware** ships in `firmware/`: one Arduino/PlatformIO sketch each for the LD2450 radar, an ESP32-CAM MJPEG camera, and a generic sensor (time-of-flight, button, piezo touch). Each sketch takes Wi-Fi setup through a captive portal and announces itself with `hello`. **Network cameras:** any MJPEG/HTTP stream (ESP32-CAM, phone camera apps) can be used as a camera source.

## Effects that use people
| Effect | What it does |
|---|---|
| Head-coupled Scene | The trompe-l'œil viewer follows the primary viewer's head, falling back to the sweet spot when nobody is tracked. |
| Silhouette | A soft person mask as a texture (`lumencast-seg`: per-pixel body, hair and hands from Robust Video Matting; the blob tracker's mask as the fallback), in colour or glow, with optional trails that decay over N seconds, and a motion field for flow speed and waves. |
| Footsteps | Prints drawn at each person's feet, oriented by walking direction, fading over time, on floor surfaces. |
| Drawable wall | A hand within 10 cm of the wall paints strokes in the surface's colours. Strokes fade or persist, and clear with a key. |
| Follow spot | A soft light under or around each person. |

These are new `SourceKind`s, so they map onto any surface like the existing sources.

## Order of work (parallel where possible)
1. **Now, in parallel:**
   - (a) the sensor bus, protocol, ESP32 firmware and MJPEG camera source (new crate plus `firmware/`);
   - (b) native pose detection (new crate, ONNX);
   - (c) the selection job and the trompe-l'œil Scene job, already running.
2. **After those:**
   - scan import into the Room view;
   - projector and camera calibration against the scan;
   - the Cameras panel with live feeds;
   - multi-camera triangulation, the 3D people model and merging;
   - head-coupled Scene.
3. **Then:** the Silhouette, Footsteps, Drawable wall and Follow spot effects.
4. **Rehearsal by 12 Dec**, on real hardware in the real room.

## Honest limits
- With one camera, depth comes from the floor assumption, so jumping or sitting reads wrong. Two or more calibrated cameras (or a depth camera) remove that limit.
- **Patent caution:** projector-camera calibration uses only generic point correspondences and PnP. Avoid the structured-light local-homography method covered by US10008007B2 (Moreno–Taubin).
- Projector light on people confuses a normal camera. Infrared lighting, an infrared-pass camera, or the radar fixes that. In software, **Ignore the projection** (guide 15) predicts the lit wall from the projector frames and a learned light model and finds people as the difference; people the camera loses are held for a moment (Hold people for).
- **Next step: presence hints.** A radar person, or a person another calibrated camera sees, who maps into a projector's area where the fused mask has nothing should widen that camera's hold (and lower the projection-aware threshold) locally. It needs the room → camera picture mapping per camera and a per-region threshold in `projection_subtract`; not built yet.
- Head-coupled illusions work for one viewer at a time. Everyone else sees a distorted image.
- Calibration is only as good as the taps. The wizard measures and shows the error.
