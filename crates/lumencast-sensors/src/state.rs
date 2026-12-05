//! What the bus knows, fed by the receiver threads and read by [`crate::SensorBus::snapshot`].
//! No sockets here, so every rule can be tested with made-up clocks.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::time::{Duration, Instant};

use glam::Vec3;

use crate::devices::{Bucket, Device, Origin, RateLimit, Transport};
use crate::mount::Mount;
use crate::protocol::{Attributed, FrameSpace, Message, PeopleMsg, ProtocolError};
use crate::types::{Keypoints2D, RoomPerson, SourceId, SourceKind, Touch, TouchAt, Value};

/// At most this many devices are remembered; messages naming further devices are dropped.
pub const MAX_DEVICES: usize = 256;
/// Touches kept for [`crate::SensorBus::take_touches`] and messages kept for
/// [`crate::SensorBus::take_events`]; the oldest go first when nobody takes them.
const MAX_TOUCHES: usize = 256;
const MAX_EVENTS: usize = 1024;
/// Cue triggers kept for [`crate::SensorBus::take_cues`].
const MAX_CUES: usize = 64;

/// The people one source sees, in room metres, as of its newest message.
#[derive(Clone, Debug, PartialEq)]
pub struct PeopleFrame {
    pub source: SourceId,
    /// When the message arrived.
    pub received: Instant,
    pub frame: Option<u64>,
    /// `id` is the source's own id, `velocity` is zero (the merger estimates it), `age` is how
    /// long the source has reported that id.
    pub people: Vec<RoomPerson>,
}

/// The newest poses from one camera or tool.
#[derive(Clone, Debug, PartialEq)]
pub struct PoseFrame {
    pub camera: String,
    pub received: Instant,
    pub frame: Option<u64>,
    pub people: Vec<Keypoints2D>,
}

/// The newest value of one name from one device.
#[derive(Clone, Debug, PartialEq)]
pub struct ValueReading {
    pub device: String,
    pub value: Value,
    pub received: Instant,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TouchEvent {
    pub device: String,
    pub touch: Touch,
    pub received: Instant,
}

/// A cue trigger as received. The host decides what to accept (PIN, network).
#[derive(Clone, Debug, PartialEq)]
pub struct CueEvent {
    pub device: String,
    /// Who sent it.
    pub origin: Origin,
    pub cue: crate::protocol::CueMsg,
    pub received: Instant,
}

/// A valid message as received, for logs and tools such as the `listen` example.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub device: String,
    pub origin: Origin,
    pub received: Instant,
    pub message: Message,
}

/// A socket the bus listens on.
#[derive(Clone, Debug, PartialEq)]
pub struct Listener {
    pub transport: Transport,
    /// The address asked for.
    pub wanted: std::net::SocketAddr,
    /// The address actually bound (differs from `wanted` for port 0), or `None` on error.
    pub bound: Option<std::net::SocketAddr>,
    pub error: Option<String>,
}

/// Everything the bus knows right now. Cheap enough to take every frame.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub taken: Instant,
    /// By name.
    pub devices: Vec<Device>,
    /// One frame per live people source, by name. Sources silent for longer than the live
    /// window are left out.
    pub people: Vec<PeopleFrame>,
    /// One frame per live pose source, by name.
    pub poses: Vec<PoseFrame>,
    /// The newest value per device and name (kept while the device is silent).
    pub values: Vec<ValueReading>,
    pub listeners: Vec<Listener>,
    /// Messages dropped because [`MAX_DEVICES`] devices are already known.
    pub refused_devices: u64,
}

impl Snapshot {
    pub fn device(&self, name: &str) -> Option<&Device> {
        self.devices.iter().find(|d| d.name == name)
    }

    pub fn value(&self, device: &str, name: &str) -> Option<f32> {
        self.values.iter().find(|v| v.device == device && v.value.name == name).map(|v| v.value.value)
    }

    /// Network cameras that announced a stream URL: (device name, URL).
    pub fn network_cameras(&self) -> Vec<(String, String)> {
        self.devices.iter().filter_map(|d| Some((d.name.clone(), d.url.clone()?))).collect()
    }
}

struct Entry {
    device: Device,
    bucket: Bucket,
    /// When each of its people ids was first reported.
    ids: HashMap<u64, Instant>,
}

pub(crate) struct State {
    pub rate: RateLimit,
    pub live: Duration,
    pub mounts: BTreeMap<String, Mount>,
    pub listeners: Vec<Listener>,
    devices: BTreeMap<String, Entry>,
    /// The device each address last named, so its anonymous and unreadable messages count
    /// against it.
    by_origin: HashMap<Origin, String>,
    people: BTreeMap<String, PeopleFrame>,
    poses: BTreeMap<String, PoseFrame>,
    values: BTreeMap<(String, String), ValueReading>,
    touches: VecDeque<TouchEvent>,
    cues: VecDeque<CueEvent>,
    events: VecDeque<Event>,
    refused_devices: u64,
}

impl State {
    pub fn new(rate: RateLimit, live: Duration, mounts: BTreeMap<String, Mount>) -> Self {
        Self {
            rate,
            live,
            mounts,
            listeners: Vec::new(),
            devices: BTreeMap::new(),
            by_origin: HashMap::new(),
            people: BTreeMap::new(),
            poses: BTreeMap::new(),
            values: BTreeMap::new(),
            touches: VecDeque::new(),
            cues: VecDeque::new(),
            events: VecDeque::new(),
            refused_devices: 0,
        }
    }

    /// One UDP datagram or WebSocket message of JSON lines.
    #[cfg(test)]
    pub fn ingest(&mut self, origin: Origin, data: &[u8], now: Instant) {
        self.ingest_parsed(origin, crate::protocol::parse_lines_attributed(data), now);
    }

    pub fn ingest_parsed(&mut self, origin: Origin, parsed: Vec<Attributed>, now: Instant) {
        for result in parsed {
            let claimed = match &result {
                Ok(m) => m.device().map(str::to_string),
                Err((_, d)) => d.clone(),
            };
            let name = claimed.or_else(|| self.by_origin.get(&origin).cloned()).unwrap_or_else(|| origin.label());
            let rate = self.rate;
            let Some(entry) = self.entry(&name, origin, now) else { continue };
            if !entry.bucket.take(&rate, now) {
                entry.device.rate_limited += 1;
                continue;
            }
            entry.device.transport = origin.transport;
            entry.device.address = origin.addr;
            match result {
                Ok(message) => {
                    if message.device().is_some() {
                        self.by_origin.insert(origin, name.clone());
                    }
                    self.accept(&name, origin, message, now);
                }
                Err((e, _)) => {
                    log::debug!("sensor bus: refused a message from {name} ({}): {e}", origin.label());
                    entry.device.bad_messages += 1;
                    entry.device.last_error = Some(e.to_string());
                }
            }
        }
    }

    /// The device called `name`, created on first contact (unless the table is full).
    fn entry(&mut self, name: &str, origin: Origin, now: Instant) -> Option<&mut Entry> {
        if !self.devices.contains_key(name) {
            if self.devices.len() >= MAX_DEVICES {
                self.refused_devices += 1;
                return None;
            }
            log::info!("sensor bus: new device '{name}' ({})", origin.label());
            let entry = Entry {
                device: Device::new(name.to_string(), origin, now),
                bucket: Bucket::full(&self.rate, now),
                ids: HashMap::new(),
            };
            self.devices.insert(name.to_string(), entry);
        }
        self.devices.get_mut(name)
    }

    fn accept(&mut self, name: &str, origin: Origin, message: Message, now: Instant) {
        let mount = self.mounts.get(name).copied();
        let Some(entry) = self.devices.get_mut(name) else { return };
        let d = &mut entry.device;
        d.messages += 1;
        d.last_message = Some(now);
        d.last_error = None;
        match &message {
            Message::Hello(h) => {
                if let Some(kind) = &h.kind {
                    d.source = SourceKind::from_device_kind(kind);
                }
                (d.kind, d.firmware, d.caps, d.url) = (h.kind.clone(), h.fw.clone(), h.caps.clone(), h.url.clone());
                if d.preview.is_empty() {
                    d.preview = format!("hello{}", h.kind.as_ref().map(|k| format!(" ({k})")).unwrap_or_default());
                }
            }
            Message::People(p) => {
                d.preview = match p.people.len() {
                    0 => "nobody".into(),
                    1 => "1 person".into(),
                    n => format!("{n} people"),
                };
                let source = SourceId::new(d.source, name);
                let people = room_people(p, mount.unwrap_or_default(), &source, &mut entry.ids, now);
                self.people.insert(name.to_string(), PeopleFrame { source, received: now, frame: p.frame, people });
            }
            Message::Pose(p) => {
                if d.source == SourceKind::External {
                    d.source = SourceKind::Pose;
                }
                d.preview = format!("{} pose{}", p.people.len(), if p.people.len() == 1 { "" } else { "s" });
                let frame =
                    PoseFrame { camera: name.to_string(), received: now, frame: p.frame, people: p.keypoints() };
                self.poses.insert(name.to_string(), frame);
            }
            Message::Touch(t) => {
                let at = match (t.u, t.v, t.x, t.y, t.z) {
                    (Some(u), Some(v), ..) => TouchAt::Uv(glam::Vec2::new(u, v)),
                    (_, _, Some(x), Some(y), Some(z)) => TouchAt::Room(Vec3::new(x, y, z)),
                    _ => return,
                };
                let touch =
                    Touch { id: t.id, surface: t.surface, at, pressure: t.pressure.unwrap_or(1.0), phase: t.phase };
                d.preview = match at {
                    TouchAt::Uv(uv) => format!("touch {:?} at ({:.2}, {:.2})", t.phase, uv.x, uv.y),
                    TouchAt::Room(p) => format!("touch {:?} at ({:.2}, {:.2}, {:.2}) m", t.phase, p.x, p.y, p.z),
                };
                push_bounded(
                    &mut self.touches,
                    TouchEvent { device: name.to_string(), touch, received: now },
                    MAX_TOUCHES,
                );
            }
            Message::Value(v) => {
                d.preview = format!("{} {}", v.name, trim_float(v.value));
                let value = Value { name: v.name.clone(), value: v.value };
                let reading = ValueReading { device: name.to_string(), value, received: now };
                self.values.insert((name.to_string(), v.name.clone()), reading);
            }
            Message::Cue(c) => {
                d.preview = format!("cue {:?}", c.action).to_lowercase();
                let event = CueEvent { device: name.to_string(), origin, cue: c.clone(), received: now };
                push_bounded(&mut self.cues, event, MAX_CUES);
            }
        }
        // Logs never see a PIN.
        let message = match message {
            Message::Cue(c) => Message::Cue(crate::protocol::CueMsg { pin: None, ..c }),
            m => m,
        };
        push_bounded(&mut self.events, Event { device: name.to_string(), origin, received: now, message }, MAX_EVENTS);
    }

    pub fn take_touches(&mut self) -> Vec<TouchEvent> {
        self.touches.drain(..).collect()
    }

    pub fn take_cues(&mut self) -> Vec<CueEvent> {
        self.cues.drain(..).collect()
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        self.events.drain(..).collect()
    }

    /// Records a bad OSC packet or similar that could not even be split into messages.
    pub fn refuse(&mut self, origin: Origin, error: ProtocolError, now: Instant) {
        self.ingest_parsed(origin, vec![Err((error, None))], now);
    }

    pub fn snapshot(&self, now: Instant) -> Snapshot {
        let fresh = |t: Instant| now.saturating_duration_since(t) <= self.live;
        Snapshot {
            taken: now,
            devices: self
                .devices
                .values()
                .map(|e| Device {
                    status: e.device.status_at(now, self.live),
                    mount: self.mounts.get(&e.device.name).copied(),
                    ..e.device.clone()
                })
                .collect(),
            people: self.people.values().filter(|f| fresh(f.received)).cloned().collect(),
            poses: self.poses.values().filter(|f| fresh(f.received)).cloned().collect(),
            values: self.values.values().cloned().collect(),
            listeners: self.listeners.clone(),
            refused_devices: self.refused_devices,
        }
    }
}

/// A people message in room metres.
fn room_people(
    p: &PeopleMsg,
    mount: Mount,
    source: &SourceId,
    ids: &mut HashMap<u64, Instant>,
    now: Instant,
) -> Vec<RoomPerson> {
    ids.retain(|id, _| p.people.iter().any(|q| q.id == *id));
    let device = p.frame_space == FrameSpace::Device;
    let point = |v: Vec3| if device { mount.to_room(v) } else { v };
    p.people
        .iter()
        .map(|q| {
            let feet = match (device, q.y) {
                (true, None) => mount.floor_point(q.x, q.z),
                (_, y) => point(Vec3::new(q.x, y.unwrap_or(0.0), q.z)),
            };
            let hand = |i: usize| q.hands.get(i).copied().flatten().map(|h| point(Vec3::from_array(h)));
            let first = *ids.entry(q.id).or_insert(now);
            RoomPerson {
                id: q.id,
                source: source.clone(),
                feet,
                head: q.head_y.map(|h| Vec3::new(feet.x, h, feet.z)),
                hands: [hand(0), hand(1)],
                velocity: Vec3::ZERO,
                confidence: q.confidence.unwrap_or(1.0),
                age: now.saturating_duration_since(first),
            }
        })
        .collect()
}

fn push_bounded<T>(q: &mut VecDeque<T>, item: T, max: usize) {
    if q.len() >= max {
        q.pop_front();
    }
    q.push_back(item);
}

/// `1.23` rather than `1.2300000190734863`.
fn trim_float(v: f32) -> String {
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::DeviceStatus;

    fn origin(port: u16) -> Origin {
        Origin::new(Transport::Udp, format!("192.168.1.20:{port}").parse().unwrap())
    }

    fn state() -> State {
        State::new(RateLimit::default(), Duration::from_secs(1), BTreeMap::new())
    }

    fn ms(t0: Instant, ms: u64) -> Instant {
        t0 + Duration::from_millis(ms)
    }

    #[test]
    fn devices_appear_on_hello_or_first_message_and_go_silent() {
        let mut s = state();
        let t0 = Instant::now();
        s.ingest(origin(1), br#"{"type":"hello","device":"radar-1","kind":"ld2450","fw":"0.1"}"#, t0);
        s.ingest(origin(2), br#"{"type":"value","device":"node-1","name":"distance","value":1.25}"#, t0);
        let snap = s.snapshot(ms(t0, 500));
        assert_eq!(snap.devices.len(), 2);
        let radar = snap.device("radar-1").unwrap();
        assert_eq!(
            (radar.source, radar.firmware.as_deref(), &radar.status),
            (SourceKind::Radar, Some("0.1"), &DeviceStatus::Live)
        );
        assert_eq!(snap.device("node-1").unwrap().preview, "distance 1.25");
        assert_eq!(snap.value("node-1", "distance"), Some(1.25));
        let later = s.snapshot(ms(t0, 1500));
        assert!(later.devices.iter().all(|d| d.status == DeviceStatus::Silent));
        assert_eq!(later.value("node-1", "distance"), Some(1.25), "values outlive silence");
    }

    #[test]
    fn bad_messages_are_counted_against_the_right_device() {
        let mut s = state();
        let t0 = Instant::now();
        s.ingest(origin(1), br#"{"type":"hello","device":"node-1"}"#, t0);
        s.ingest(origin(1), b"\xff garbage", t0);
        s.ingest(origin(1), br#"{"type":"value","device":"node-1","name":"d","value":1e30}"#, t0);
        s.ingest(origin(9), b"{not json", t0);
        let snap = s.snapshot(t0);
        let node = snap.device("node-1").unwrap();
        assert_eq!((node.messages, node.bad_messages), (1, 2));
        assert!(matches!(&node.status, DeviceStatus::Error(e) if e.contains("value")), "{:?}", node.status);
        let stranger = snap.device("udp 192.168.1.20:9").unwrap();
        assert_eq!((stranger.messages, stranger.bad_messages), (0, 1));
        // The next valid message clears the error; anonymous values go to the device of that address.
        s.ingest(origin(1), br#"{"type":"value","name":"button","value":1}"#, ms(t0, 10));
        let snap = s.snapshot(ms(t0, 10));
        assert_eq!(snap.device("node-1").unwrap().status, DeviceStatus::Live);
        assert_eq!(snap.value("node-1", "button"), Some(1.0));
    }

    #[test]
    fn devices_are_rate_limited_and_the_table_is_bounded() {
        let mut s = State::new(RateLimit { per_second: 10.0, burst: 10.0 }, Duration::from_secs(1), BTreeMap::new());
        let t0 = Instant::now();
        for _ in 0..50 {
            s.ingest(origin(1), br#"{"type":"value","device":"spam","name":"x","value":1}"#, t0);
        }
        let d = s.snapshot(t0).device("spam").cloned().unwrap();
        assert_eq!((d.messages, d.rate_limited), (10, 40));
        for i in 0..MAX_DEVICES + 10 {
            s.ingest(origin(2), format!(r#"{{"type":"hello","device":"d{i}"}}"#).as_bytes(), t0);
        }
        let snap = s.snapshot(t0);
        assert_eq!(snap.devices.len(), MAX_DEVICES);
        assert_eq!(snap.refused_devices, 11);
    }

    #[test]
    fn device_frame_people_go_through_the_mount() {
        let mut mounts = BTreeMap::new();
        mounts.insert("radar-1".to_string(), Mount::new(Vec3::new(2.0, 1.0, 0.0), 90.0, 0.0));
        let mut s = State::new(RateLimit::default(), Duration::from_secs(1), mounts);
        let t0 = Instant::now();
        s.ingest(origin(1), br#"{"type":"hello","device":"radar-1","kind":"ld2450"}"#, t0);
        let msg = br#"{"type":"people","device":"radar-1","frame_space":"device","people":[{"id":1,"x":0,"z":1.5,"head_y":1.7},{"id":2,"x":0.5,"y":0.5,"z":1}]}"#;
        s.ingest(origin(1), msg, t0);
        s.ingest(origin(1), msg, ms(t0, 300));
        let snap = s.snapshot(ms(t0, 300));
        let frame = &snap.people[0];
        assert_eq!(frame.source, SourceId::new(SourceKind::Radar, "radar-1"));
        let a = &frame.people[0];
        assert!((a.feet - Vec3::new(3.5, 0.0, 0.0)).length() < 1e-5, "{}", a.feet);
        assert!((a.head.unwrap() - Vec3::new(3.5, 1.7, 0.0)).length() < 1e-5);
        assert_eq!(a.age, Duration::from_millis(300));
        let b = &frame.people[1];
        assert!((b.feet - Vec3::new(3.0, 1.5, -0.5)).length() < 1e-5, "{}", b.feet);
        // Room-space people are taken as they are, and stale sources drop out.
        s.ingest(origin(3), br#"{"type":"people","device":"td","people":[{"id":7,"x":1,"z":2}]}"#, t0);
        let snap = s.snapshot(ms(t0, 1400));
        assert!(snap.people.is_empty(), "both sources are silent");
    }

    #[test]
    fn touches_and_events_queue_up_until_taken() {
        let mut s = state();
        let t0 = Instant::now();
        s.ingest(origin(1), br#"{"type":"touch","device":"wall","surface":2,"u":0.5,"v":0.25}"#, t0);
        s.ingest(origin(1), br#"{"type":"touch","device":"wall","x":1,"y":1.2,"z":0,"phase":"up","pressure":0.5}"#, t0);
        let touches = s.take_touches();
        assert_eq!(touches.len(), 2);
        assert_eq!(touches[0].touch.at, TouchAt::Uv(glam::Vec2::new(0.5, 0.25)));
        assert_eq!((touches[1].touch.pressure, touches[1].touch.phase), (0.5, crate::TouchPhase::Up));
        assert!(s.take_touches().is_empty());
        assert_eq!(s.take_events().len(), 2);
        for _ in 0..MAX_TOUCHES + 5 {
            s.ingest(origin(1), br#"{"type":"touch","u":0.5,"v":0.5}"#, ms(t0, 2000));
        }
        assert_eq!(s.take_touches().len(), MAX_TOUCHES);
    }

    #[test]
    fn cue_triggers_queue_up_and_logs_never_see_the_pin() {
        use crate::protocol::CueAction;
        let mut s = state();
        let t0 = Instant::now();
        s.ingest(origin(1), br#"{"type":"cue","action":"go"}"#, t0);
        s.ingest(origin(2), br#"{"type":"cue","action":"jump","number":2.5,"pin":"1234","device":"phone"}"#, t0);
        s.ingest(origin(2), br#"{"type":"cue","action":"blackout","on":true}"#, t0);
        s.ingest(origin(2), br#"{"type":"cue","action":"jump"}"#, t0);
        s.ingest(origin(2), br#"{"type":"cue","action":"blackout"}"#, t0);
        s.ingest(origin(2), br#"{"type":"cue","action":"go","pin":"12ab"}"#, t0);
        s.ingest(origin(2), br#"{"type":"cue","action":"dance"}"#, t0);
        let cues = s.take_cues();
        assert_eq!(cues.len(), 3, "three valid triggers");
        assert_eq!(cues[0].cue.action, CueAction::Go);
        assert_eq!(
            (cues[1].cue.number, cues[1].cue.pin.as_deref(), cues[1].device.as_str()),
            (Some(2.5), Some("1234"), "phone")
        );
        assert_eq!(cues[2].cue.on, Some(true));
        assert_eq!(cues[1].origin, origin(2));
        assert!(s.take_cues().is_empty());
        let events = s.take_events();
        assert!(events.iter().all(|e| !matches!(&e.message, Message::Cue(c) if c.pin.is_some())), "{events:?}");
        assert_eq!(s.snapshot(t0).device("phone").unwrap().bad_messages, 4, "invalid triggers are counted");
    }
}
