# lumencast-sensors: the sensor bus

People, poses, touches and named values arrive from ESP32 sensors, phones, browsers and tools such as MediaPipe or TouchDesigner, and come out in **room metres**:

- x runs to the right along the main wall.
- y points up.
- z comes out of the wall.

The wire format is in [PROTOCOL.md](PROTOCOL.md). The ESP32 firmware is in [`firmware/`](../../firmware/README.md).

## What's in it

| Type | What it does |
|---|---|
| `SensorBus` | Listens on three endpoints in background threads: JSON lines on UDP 9100, a WebSocket on 9101 and OSC on UDP 9000. It never blocks the caller. |
| `Snapshot` | What `bus.snapshot()` returns: devices, people per source (`PeopleFrame`, already in room metres through each device's `Mount`), poses (`Keypoints2D`), values and listener errors. It's a short lock and a copy, fine to take every frame. |
| `Device` / `DeviceStatus` | A device's name, kind, firmware, stream URL, message, bad-message and rate-limited counts, a preview of its newest message, and its status: Live, Silent or Error with the reason. |
| `Mount` | Where a device sits in the room: position, yaw and pitch. It turns positions in the device's own frame into room metres. |
| `PeopleMerger` | Merges every source into one list of `RoomPerson`s with stable ids: nearest-neighbour association on the floor within a 0.5 m gate, per-source weights, one-euro smoothing, confirm and linger, constant-velocity `predict(dt)` (`predicted()` looks 80 ms ahead), and `primary_viewer()` with dwell-time hysteresis. |
| `RoomPerson`, `Touch`, `Value`, `Keypoints2D` | The shared room types, all serde. |

## Using it

```rust
use lumencast_sensors::{BusConfig, PeopleFrame, PeopleMerger, RoomPerson, SensorBus, SourceId, SourceKind, Vec3};

let bus = SensorBus::start(BusConfig::default()); // or BusConfig { only_this_computer: true, .. }
let mut merger = PeopleMerger::default();

// Every frame:
let snap = bus.snapshot();
let mut frames = snap.people.clone();
// Local sources (the webcam tracker, native pose) join as PeopleFrames too:
frames.push(PeopleFrame {
    source: SourceId::new(SourceKind::Tracker, "webcam"),
    received: camera_frame_time,
    frame: None,
    people: vec![RoomPerson::at(1, SourceId::new(SourceKind::Tracker, "webcam"), Vec3::new(2.0, 0.0, 1.5))],
});
merger.update(&frames, snap.taken);
let people = merger.predicted();             // where everyone will be when this frame is projected
let viewer = merger.primary_viewer();        // for head-coupled effects
for t in bus.take_touches() { /* paint */ }
let distance = snap.value("node-1", "distance");
```

Place a device in the room with `bus.set_mount("radar-1", Some(Mount::new(Vec3::new(3.0, 1.2, 0.0), 0.0, 10.0)))`. Mounts can also go in `BusConfig::mounts`, which is serde, so they can be saved with the project.

## Trying it

```bash
cargo run -p lumencast-sensors --example listen -- --local   # print devices, messages and merged people
cargo run -p lumencast-sensors --example simulate            # fake radar, pose stream, distance and touches
cargo test -p lumencast-sensors
```

## License

GPL-3.0-or-later, like the rest of Lumencast. It depends on `rosc` and `tungstenite`, both licensed MIT OR Apache-2.0.

## Author and support

- Portfolio: https://ryyansafar.site
- GitHub: https://github.com/ryyansafar
- Buy me a coffee: https://buymeacoffee.com/ryyansafar
- PayPal: https://www.paypal.com/paypalme/ryyansafar
- Razorpay: https://razorpay.me/@ryyansafar
