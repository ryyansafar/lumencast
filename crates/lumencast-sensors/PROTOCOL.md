# Lumencast sensor protocol (v1)

Anything can send people, poses, touches and values to Lumencast: an ESP32, a phone browser, MediaPipe, TouchDesigner, Max, a Python script. Lumencast listens on three endpoints:

| Endpoint | Default | Use it from |
|---|---|---|
| JSON lines over UDP | `udp://<lumencast-computer>:9100` | ESP32s, scripts, most tools |
| JSON over WebSocket | `ws://<lumencast-computer>:9101` | browsers and phones |
| OSC over UDP | `udp://<lumencast-computer>:9000` | TouchDesigner, Max, Pure Data, OSC apps |

By default Lumencast listens on every network (`0.0.0.0`), so devices on the same Wi-Fi can send. **Only this computer** (`BusConfig::only_this_computer`) listens on `127.0.0.1` instead. The ports can be changed, and the WebSocket and OSC endpoints can be turned off.

Lumencast never sends anything back except WebSocket pongs. There is no authentication: anyone on your network can send. Use *Only this computer* on networks you don't trust.

## Framing

- **UDP:** one datagram holds one or more JSON objects, separated by newlines (`\n`; `\r\n` is fine). Keep datagrams under about 1400 bytes so Wi-Fi doesn't fragment them. macOS won't *send* datagrams over 9216 bytes by default.
- **WebSocket:** each text (or binary) message holds one or more JSON objects separated by newlines.
- Each message is limited to **64 KB**. Longer messages are refused, and a WebSocket that sends one is closed.
- Unknown fields are ignored, so you can add your own (`"speed"`, `"ip"`, ...).

## Coordinates

Room coordinates are in **metres**:

- **x** runs to the right along the main wall.
- **y** points up.
- **z** comes out of the wall towards the audience.

The origin is the bottom-left of the main wall, on the floor.

A device can also report in its **own frame**: x to its right, y up, z straight out of its front. Set `"frame_space": "device"` on those messages. Lumencast then turns the positions into room metres with the device's **mount**: its position in metres, its *yaw* (degrees, positive turns its front towards +x), and its *pitch* (degrees, positive tilts it down towards the floor). If a device has no mount yet, its frame is taken as the room frame.

Pose keypoints are in **camera pixels**: x to the right, y down, origin at the top-left. Calibration maps them into the room later.

## Messages

Every message is a JSON object with a `"type"`. Field names are lowercase.

### `hello`: a device introduces itself

```json
{"type":"hello","device":"radar-1","kind":"ld2450","fw":"0.1.0","caps":["people"]}
{"type":"hello","device":"cam-1","kind":"esp32-cam","fw":"0.1.0","caps":["mjpeg","snapshot"],"url":"http://192.168.1.40:81/stream"}
```

| Field | | |
|---|---|---|
| `device` | required | A unique name, 1 to 64 bytes of printable text. Every other message from this device uses the same name. |
| `kind` | optional | What the device is. This decides how its people are weighted when they are merged. Names containing `ld2450`, `radar` or `mmwave` count as **radar**. `depth`, `lidar`, `kinect` or `realsense` count as **depth**. `pose`, `mediapipe`, `movenet` or `yolo` count as **pose**. Anything else counts as **external**. |
| `fw` | optional | Firmware or tool version. |
| `caps` | optional | What the device sends, up to 16 entries: `people`, `pose`, `touch`, `value:distance`, `mjpeg`, ... |
| `url` | optional | A camera's MJPEG stream (`http://...`, at most 256 characters). Lumencast lists the device as a network camera. |

Send `hello` every 2 seconds so the device stays listed while it's idle. A device also appears on its first message of any type.

### `people`: where people are

```json
{"type":"people","device":"radar-1","frame":812,"t":81.2,"frame_space":"device",
 "people":[{"id":1,"x":-0.42,"z":2.31},{"id":2,"x":0.9,"z":3.05}]}

{"type":"people","device":"touchdesigner","frame_space":"room",
 "people":[{"id":7,"x":2.1,"y":0,"z":1.8,"head_y":1.72,"hands":[[1.8,1.2,0.05],null],"confidence":0.9}]}
```

| Field | | |
|---|---|---|
| `device` | required | |
| `people` | required | **Everyone the device sees right now**, at most 32 people. An empty list means nobody. |
| `frame_space` | default `"room"` | `"room"` (room metres) or `"device"` (the device's own frame, through its mount). |
| `frame` | optional | The sender's frame counter. |
| `t` | optional | The sender's clock in seconds. Informational only: Lumencast times messages by when they arrive. |
| `people[].id` | required | The sender's id for this person (a whole number, 0 or more). It should stay the same while the sender tracks them. |
| `people[].x`, `z` | required | Position in metres, each within ±100. |
| `people[].y` | optional | Height of the feet. Leave it out for someone standing on the floor (radar, ToF): their position is then dropped onto the floor. |
| `people[].head_y` | optional | Head height above the floor, 0 to 4 m, in either frame space. |
| `people[].hands` | optional | Left and right hand as `[x, y, z]` or `null`, at most 2, in the message's frame space. |
| `people[].confidence` | optional, default 1 | 0 to 1. |

Lumencast merges people from every source into one list with its own stable ids, smoothing and an 80 ms look-ahead, so don't smooth heavily on your side.

### `pose`: 2D keypoints from a camera

```json
{"type":"pose","camera":"mediapipe-0","width":640,"height":480,"frame":3301,
 "people":[{"id":1,"layout":"coco17","keypoints":[[320.5,88.0,0.98],[314.2,80.1,0.95], ...17 in all]}]}
```

| Field | | |
|---|---|---|
| `camera` | required | Names the device (like `device` elsewhere). |
| `width`, `height` | required | The picture size the pixels refer to, 1 to 16384 pixels. |
| `people` | required | Up to 16 poses. |
| `people[].layout` | required | `"coco17"` (17 COCO keypoints: YOLO-pose, MoveNet) or `"mediapipe33"` (the 33 MediaPipe Pose landmarks). |
| `people[].keypoints` | required | Exactly 17 or 33 entries of `[x, y, score]`, or `[x, y]` (score 1). Points slightly outside the picture are fine: x can be −width to 2×width and y can be −height to 2×height. Score is 0 to 1. |

MediaPipe gives normalised landmarks: multiply x by the width and y by the height before sending. Send a pose with a low score rather than leaving a keypoint out.

### `touch`: something touched a surface

```json
{"type":"touch","device":"wall-node","id":0,"surface":2,"u":0.25,"v":0.75,"pressure":0.8,"phase":"down"}
{"type":"touch","device":"phone","x":1.2,"y":1.4,"z":0.0,"phase":"move"}
```

| Field | | |
|---|---|---|
| `u`, `v` | either | A point on a surface, each 0 to 1 (u to the right, v down). |
| `x`, `y`, `z` | or | A point in room metres. |
| `surface` | optional | The surface's index in the project. |
| `id` | default 0 | Tells simultaneous touches from one device apart. |
| `pressure` | default 1 | 0 to 1. |
| `phase` | default `"down"` | `"down"`, `"move"` or `"up"`. A one-shot tap only needs `down`. |
| `device` | optional | Without it, the sender's address names the device, or the device that address last named in a `hello`. |

Lumencast queues touches until the app reads them, keeping at most 256.

### `value`: a named number

```json
{"type":"value","device":"node-1","name":"distance","value":1.23}
{"type":"value","name":"knob","value":0.5}
```

`name` is 1 to 64 bytes and `value` is a finite number within ±1e9. Conventions: `distance` (metres), `button` (1 pressed, 0 released), and knobs or sliders from 0 to 1. `device` works as it does for `touch`. Lumencast keeps the newest value per device and name.

### `cue`: run the cue list

```json
{"type":"cue","action":"go"}
{"type":"cue","action":"back"}
{"type":"cue","action":"jump","number":2.5}
{"type":"cue","action":"release"}
{"type":"cue","action":"blackout","on":true}
{"type":"cue","action":"go","pin":"4821"}
```

| Field | | |
|---|---|---|
| `action` | required | `go` (the next cue), `back` (the cue before), `jump` (the cue `number`), `release` (stop the follow timers) or `blackout` |
| `number` | for `jump` | a cue number, above 0 and at most 9999 |
| `on` | for `blackout` | `true` or `false`; never a toggle, so a repeated message is harmless |
| `pin` | optional | 1 to 12 digits: the phone remote's PIN |
| `device` | optional | as for `touch` |

The editor only acts on cue messages when **Settings ▸ Remote control** allows them: *OSC and WebSocket cues* (no PIN, for show control desks on a trusted network), or the *Phone remote* (its PIN must match, from the local network only). Anything else is counted and ignored. Lumencast queues at most 64 cue messages until the app reads them.

## OSC

| Address | Arguments | Becomes |
|---|---|---|
| `/lumencast/people` | `s device`, then groups of `i id, f x, f y, f z` | a `people` message in room metres. A device name alone means nobody. |
| `/lumencast/value/<name>` | `f value` | a `value` message. The device is named by the sender's address. |
| `/lumencast/touch` | `f u, f v[, f pressure]` | a `touch` (phase `down`) |
| `/lumencast/go` | none, or `f 1` | `cue` `go`. A button that sends 1 when pressed and 0 when let go fires once: the 0 is ignored. |
| `/lumencast/back` | none, or `f 1` | `cue` `back` (0 ignored) |
| `/lumencast/release` | none, or `f 1` | `cue` `release` (0 ignored) |
| `/lumencast/cue` | `f number` | `cue` `jump` to that number (0 ignored) |
| `/lumencast/blackout` | `i on` | `cue` `blackout`: non-zero on, 0 off |

Numbers can be int, float, double, long or bool. Bundles are unpacked, up to 8 levels deep.

## Validation, limits and status

Every message is checked before Lumencast uses it. Lumencast refuses a message that:

- is not JSON or not OSC
- has an unknown `type` or a field of the wrong kind
- has a non-finite number
- is out of range, or over 64 KB

A refused message never panics or crashes Lumencast. It's counted against the device that sent it (`bad_messages`), and that device shows **Error** with the reason until its next valid message.

Each device may send **200 messages per second on average, in bursts of up to 400**. Lumencast drops the excess and counts it (`rate_limited`). Both numbers can be changed with `BusConfig::rate_limit`. Lumencast remembers at most 256 devices.

A device is **Live** while its last valid message is under 1 second old (`BusConfig::live_seconds`). After that it shows **Silent**. A `people` or `pose` source that has gone silent drops out of the snapshot, so people don't freeze in place.

## Examples

Send from a shell (macOS/Linux):

```bash
echo '{"type":"value","device":"test","name":"distance","value":1.5}' | nc -u -w0 127.0.0.1 9100
```

Python:

```python
import json, socket
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
def send(msg): s.sendto(json.dumps(msg).encode(), ("192.168.1.10", 9100))
send({"type": "hello", "device": "py-1", "kind": "script"})
send({"type": "people", "device": "py-1", "people": [{"id": 1, "x": 2.0, "z": 1.5, "head_y": 1.7}]})
```

A browser or phone (any page served on the network):

```js
const ws = new WebSocket("ws://192.168.1.10:9101");
ws.onopen = () => ws.send(JSON.stringify({type: "hello", device: "phone-1", kind: "browser"}));
document.onpointerdown = (e) => ws.send(JSON.stringify({
  type: "touch", device: "phone-1", surface: 0,
  u: e.clientX / innerWidth, v: e.clientY / innerHeight, phase: "down"}));
```

MediaPipe Pose (Python). You don't need to convert to COCO-17: send all 33 landmarks in pixels with `"layout":"mediapipe33"`.

```python
lm = result.pose_landmarks[0]   # one person
send({"type": "pose", "camera": "mediapipe-0", "width": w, "height": h,
      "people": [{"id": 0, "layout": "mediapipe33",
                  "keypoints": [[p.x * w, p.y * h, p.visibility] for p in lm]}]})
```

## Testing without hardware

```bash
cargo run -p lumencast-sensors --example listen -- --local      # prints what arrives
cargo run -p lumencast-sensors --example simulate               # fake radar, pose, distance and touches
```
