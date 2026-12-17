//! The output side of "Events out (music)": the detector is fed with the people frame, OSC
//! packets go to a helper thread (so a DNS lookup can never stall the UI) and MIDI notes go to
//! the chosen output port. Problems become plain status text; nothing here may panic or stop a
//! frame.

use std::collections::VecDeque;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use glam::{Vec2, Vec3};
use lumencast_core::people::PeopleFrame;
use lumencast_core::people_events::{
    encode_osc, midi_messages, osc_messages, people_count_message, test_events, EventDetector, EventPerson,
    EventsConfig, PeopleEvent, ZoneArea, PEOPLE_PERIOD, PULSE_SECONDS,
};
use lumencast_core::people_mask::mapping;
use lumencast_core::Project;
use midir::{MidiOutput, MidiOutputConnection};

/// MIDI outputs are rescanned this often (a device can be plugged in during a show).
const MIDI_SCAN_SECONDS: f64 = 2.0;
/// MIDI reconnect attempts are this far apart.
const MIDI_RETRY_SECONDS: f64 = 2.0;
/// The live log in Settings shows this many events.
pub const EVENT_LOG_LINES: usize = 8;
/// Queued OSC packets; a full queue drops instead of blocking the UI.
const OSC_QUEUE: usize = 256;

type SharedError = Arc<Mutex<Option<String>>>;

struct OscPacket {
    host: String,
    port: u16,
    bytes: Vec<u8>,
}

/// The UDP sender thread. The socket itself is non-blocking; even it never waits.
struct OscThread {
    tx: SyncSender<OscPacket>,
    error: SharedError,
    _thread: JoinHandle<()>,
}

impl OscThread {
    fn start() -> Result<Self, String> {
        let (tx, rx) = sync_channel::<OscPacket>(OSC_QUEUE);
        let error: SharedError = Arc::new(Mutex::new(None));
        let thread_error = error.clone();
        let spawned = std::thread::Builder::new().name("events-osc".into()).spawn(move || osc_thread(rx, thread_error));
        match spawned {
            Ok(thread) => Ok(Self { tx, error, _thread: thread }),
            Err(e) => Err(format!("could not start the OSC sender: {e}")),
        }
    }
}

fn set_error(slot: &SharedError, text: Option<String>) {
    if let Ok(mut e) = slot.lock() {
        *e = text;
    }
}

fn osc_thread(rx: Receiver<OscPacket>, error: SharedError) {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| {
        s.set_nonblocking(true)?;
        Ok(s)
    });
    let socket = match socket {
        Ok(s) => s,
        Err(e) => {
            set_error(&error, Some(format!("could not open the OSC socket: {e}")));
            // Keep draining so the UI never sees a full queue; there is nowhere to send to.
            while rx.recv().is_ok() {}
            return;
        }
    };
    while let Ok(packet) = rx.recv() {
        match socket.send_to(&packet.bytes, (packet.host.as_str(), packet.port)) {
            Ok(_) => set_error(&error, None),
            Err(e) => set_error(&error, Some(format!("OSC to {}:{} failed: {e}", packet.host, packet.port))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MidiChoice {
    Off,
    Virtual,
    Port(String),
}

impl MidiChoice {
    fn of(config: &EventsConfig) -> Self {
        if config.midi_virtual {
            MidiChoice::Virtual
        } else if let Some(port) = &config.midi_port {
            MidiChoice::Port(port.clone())
        } else {
            MidiChoice::Off
        }
    }
}

#[cfg(target_os = "macos")]
fn connect_virtual() -> Result<MidiOutputConnection, String> {
    use midir::os::unix::VirtualOutput;
    MidiOutput::new("Lumencast events")
        .map_err(|e| format!("MIDI is not available: {e}"))?
        .create_virtual("Lumencast")
        .map_err(|e| format!("could not create the virtual MIDI port: {e}"))
}

#[cfg(not(target_os = "macos"))]
fn connect_virtual() -> Result<MidiOutputConnection, String> {
    Err("virtual MIDI output ports are only available on macOS; choose a MIDI port instead".into())
}

/// People events at work.
pub struct EventsOut {
    detector: EventDetector,
    osc: Option<OscThread>,
    osc_start_problem: Option<String>,
    midi: Option<(MidiChoice, MidiOutputConnection)>,
    /// The MIDI output ports found in the latest scan.
    pub midi_ports: Vec<String>,
    midi_scan_at: f64,
    midi_retry_at: f64,
    /// Why MIDI is not connected, in plain words (`None`: connected or off).
    pub midi_problem: Option<String>,
    /// The last events, newest last, for Settings.
    pub log: VecDeque<String>,
    note_offs: Vec<(f64, [u8; 3])>,
    continuous_count: Option<usize>,
    continuous_at: f64,
}

impl Default for EventsOut {
    fn default() -> Self {
        Self {
            detector: EventDetector::default(),
            osc: None,
            osc_start_problem: None,
            midi: None,
            midi_ports: Vec::new(),
            midi_scan_at: f64::NEG_INFINITY,
            midi_retry_at: f64::NEG_INFINITY,
            midi_problem: None,
            log: VecDeque::new(),
            note_offs: Vec::new(),
            continuous_count: None,
            continuous_at: f64::NEG_INFINITY,
        }
    }
}

/// Converts the people frame into detector observations. Calibrated setups use the fused room
/// people (stable across cameras); uncalibrated setups use the camera trackers' own people with
/// the camera number in the high id bits, so two cameras can never collide.
pub fn event_people(project: &Project, frame: &PeopleFrame) -> Vec<EventPerson> {
    let projector_zones: Vec<u32> = project
        .events
        .zones
        .iter()
        .filter_map(|z| match z.area {
            ZoneArea::Projector { projector, .. } => Some(projector),
            _ => None,
        })
        .collect();
    let calibrated = frame.cameras.iter().any(|c| c.calibration.as_ref().is_some_and(|c| c.is_calibrated()));
    if calibrated {
        return frame
            .room
            .iter()
            .map(|p| {
                let head = p.head.unwrap_or(p.feet + Vec3::Y * 1.6);
                let middle = (p.feet + head) * 0.5;
                let projector = projector_zones
                    .iter()
                    .filter_map(|id| {
                        project
                            .space
                            .projector(*id)
                            .and_then(|cal| cal.project(middle))
                            .filter(|uv| uv.is_finite())
                            .map(|uv| (*id, uv))
                    })
                    .collect();
                EventPerson { id: p.id, floor: Some(Vec2::new(p.feet.x, p.feet.z)), projector }
            })
            .collect();
    }
    let mut out = Vec::new();
    for (camera_index, camera) in frame.cameras.iter().enumerate() {
        let base = ((camera_index as u64) + 1) << 32;
        for p in &camera.people {
            let projector = projector_zones
                .iter()
                .filter_map(|id| {
                    mapping(&project.space, *id, camera.key.as_deref(), camera.calibration.as_ref(), None)
                        .and_then(|m| m.to_projector(p.centroid))
                        .filter(|uv| uv.is_finite())
                        .map(|uv| (*id, uv))
                })
                .collect();
            out.push(EventPerson { id: base + u64::from(p.id), floor: None, projector });
        }
    }
    out
}

impl EventsOut {
    /// Feed one frame. Called from the editor's UI frame; all network waiting happens elsewhere.
    pub fn tick(&mut self, project: &Project, frame: &PeopleFrame, now: f64) {
        self.scan_midi(now);
        self.send_due_note_offs(now);
        let config = &project.events;
        if !config.enabled {
            self.detector.reset();
            self.continuous_count = None;
            self.close_midi();
            return;
        }
        self.sync_midi(config, now);
        let people = event_people(project, frame);
        let events = self.detector.update(&people, now, &config.zones);
        for event in &events {
            self.send_event(event, config, now);
        }
        self.send_count(config, now);
    }

    /// `events test` / the Test button: one of every message, without touching the detector.
    pub fn test(&mut self, config: &EventsConfig, now: f64) {
        self.sync_midi(config, now);
        for event in test_events(config) {
            self.send_event(&event, config, now);
        }
    }

    /// One problem line for Health, if there is one.
    pub fn problem(&self, config: &EventsConfig) -> Option<String> {
        if !config.enabled {
            return None;
        }
        if let Some(e) = self.osc_error() {
            return Some(format!("Music events: {e}"));
        }
        self.midi_problem.clone().map(|e| format!("Music events: {e}"))
    }

    /// What the outputs are, for Settings.
    pub fn output_status(&self, config: &EventsConfig) -> String {
        let mut parts = Vec::new();
        for target in &config.osc_targets {
            parts.push(format!("OSC {}:{}", target.host, target.port));
        }
        if config.midi_virtual {
            parts.push("MIDI Lumencast (virtual)".into());
        } else if let Some(port) = &config.midi_port {
            parts.push(format!("MIDI {port}"));
        } else {
            parts.push("MIDI off".into());
        }
        parts.join(" · ")
    }

    fn osc_error(&self) -> Option<String> {
        if let Some(e) = &self.osc_start_problem {
            return Some(e.clone());
        }
        self.osc.as_ref().and_then(|o| o.error.lock().ok().and_then(|e| e.clone()))
    }

    fn osc(&mut self) -> Option<&OscThread> {
        if self.osc.is_none() && self.osc_start_problem.is_none() {
            match OscThread::start() {
                Ok(thread) => self.osc = Some(thread),
                Err(e) => self.osc_start_problem = Some(e),
            }
        }
        self.osc.as_ref()
    }

    fn send_osc(&mut self, msg: lumencast_core::people_events::OscOut, config: &EventsConfig) {
        let Some(bytes) = encode_osc(&msg) else { return };
        for target in &config.osc_targets {
            let packet = OscPacket { host: target.host.clone(), port: target.port, bytes: bytes.clone() };
            let failed = self.osc().is_none_or(|osc| osc.tx.try_send(packet).is_err());
            if failed {
                if let Some(osc) = &self.osc {
                    set_error(&osc.error, Some("OSC events are being dropped: the sender cannot keep up".into()));
                }
            }
        }
    }

    fn send_event(&mut self, event: &PeopleEvent, config: &EventsConfig, now: f64) {
        for msg in osc_messages(event, &config.zones) {
            self.send_osc(msg, config);
        }
        for msg in midi_messages(event, config) {
            self.send_midi(msg.bytes);
            if msg.pulse {
                let channel = msg.bytes[0] & 0x0f;
                self.note_offs.push((now + PULSE_SECONDS, [0x80 | channel, msg.bytes[1], 0]));
            }
        }
        self.remember(event.label());
    }

    fn send_count(&mut self, config: &EventsConfig, now: f64) {
        let count = self.detector.count();
        let changed = self.continuous_count != Some(count);
        if changed && now - self.continuous_at >= PEOPLE_PERIOD {
            self.continuous_count = Some(count);
            self.continuous_at = now;
            self.send_osc(people_count_message(count), config);
        }
    }

    fn remember(&mut self, text: String) {
        self.log.push_back(text);
        while self.log.len() > EVENT_LOG_LINES {
            self.log.pop_front();
        }
    }

    fn send_midi(&mut self, bytes: [u8; 3]) {
        if let Some((_, conn)) = &mut self.midi {
            if let Err(e) = conn.send(&bytes) {
                self.midi_problem = Some(format!("MIDI send failed: {e}"));
                self.midi = None;
            }
        }
    }

    fn send_due_note_offs(&mut self, now: f64) {
        let (due, later): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.note_offs).into_iter().partition(|(at, _)| *at <= now);
        self.note_offs = later;
        for (_, bytes) in due {
            self.send_midi(bytes);
        }
    }

    fn close_midi(&mut self) {
        self.midi = None;
        self.midi_problem = None;
        self.note_offs.clear();
    }

    fn scan_midi(&mut self, now: f64) {
        if now - self.midi_scan_at < MIDI_SCAN_SECONDS {
            return;
        }
        self.midi_scan_at = now;
        self.midi_ports = MidiOutput::new("Lumencast events scan")
            .map(|out| out.ports().iter().filter_map(|p| out.port_name(p).ok()).collect())
            .unwrap_or_default();
        // A named output that disappeared is disconnected now, so a replug gets a fresh port.
        let disappeared = match &self.midi {
            Some((MidiChoice::Port(name), _)) if !self.midi_ports.contains(name) => Some(name.clone()),
            _ => None,
        };
        if let Some(name) = disappeared {
            self.midi = None;
            self.midi_problem = Some(format!("MIDI port '{name}' is not connected"));
        }
    }

    fn sync_midi(&mut self, config: &EventsConfig, now: f64) {
        let wanted = MidiChoice::of(config);
        if wanted == MidiChoice::Off {
            self.close_midi();
            return;
        }
        if self.midi.as_ref().is_some_and(|(choice, _)| *choice == wanted) {
            self.midi_problem = None;
            return;
        }
        if now - self.midi_retry_at < MIDI_RETRY_SECONDS {
            return;
        }
        self.midi_retry_at = now;
        self.midi = None;
        let result = match &wanted {
            MidiChoice::Off => Err("MIDI is off".into()),
            MidiChoice::Virtual => connect_virtual(),
            MidiChoice::Port(name) => connect_named(name, &self.midi_ports),
        };
        match result {
            Ok(conn) => {
                self.midi = Some((wanted, conn));
                self.midi_problem = None;
            }
            Err(e) => self.midi_problem = Some(e),
        }
    }
}

fn connect_named(name: &str, ports: &[String]) -> Result<MidiOutputConnection, String> {
    if !ports.iter().any(|p| p == name) {
        return Err(format!("MIDI port '{name}' is not connected"));
    }
    let out = MidiOutput::new("Lumencast events").map_err(|e| format!("MIDI is not available: {e}"))?;
    let port = out
        .ports()
        .into_iter()
        .find(|p| out.port_name(p).is_ok_and(|n| n == name))
        .ok_or_else(|| format!("MIDI port '{name}' is not connected"))?;
    out.connect(&port, "lumencast-events").map_err(|e| format!("could not open MIDI port '{name}': {e}"))
}

#[cfg(test)]
mod tests {
    use lumencast_core::people::{CameraPeople, Person2D, RoomPerson};
    use lumencast_core::people_events::EventZone;

    use super::*;

    #[test]
    fn uncalibrated_people_use_camera_namespaced_tracker_ids() {
        let project = Project::default();
        let person = |id| Person2D {
            id,
            centroid: Vec2::new(0.5, 0.5),
            feet: Vec2::new(0.5, 0.8),
            bbox: [Vec2::new(0.4, 0.2), Vec2::new(0.6, 0.8)],
            velocity: Vec2::ZERO,
            keypoints: None,
            confidence: 1.0,
        };
        let cam = |key, people| CameraPeople {
            key,
            label: "cam".into(),
            aspect: 16.0 / 9.0,
            people,
            mask: None,
            mask_is_fallback: false,
            motion: 0.0,
            simulated: false,
            calibration: None,
        };
        let frame = PeopleFrame {
            time: 0.0,
            cameras: vec![cam(None, vec![person(1)]), cam(Some("usb".into()), vec![person(1)])],
            room: Vec::new(),
            primary_viewer: None,
            default_camera: None,
        };
        let people = event_people(&project, &frame);
        assert_eq!(people.len(), 2);
        assert_ne!(people[0].id, people[1].id, "the same tracker id on two cameras is not the same event person");
        assert_eq!(people[0].id, (1u64 << 32) + 1);
    }

    #[test]
    fn calibrated_people_use_room_positions() {
        let mut project = Project::default();
        project.events.zones.push(EventZone::floor("floor", 0.0, 0.0, 1.0, 1.0));
        let mut frame = PeopleFrame::default();
        frame.cameras.push(CameraPeople {
            key: None,
            label: "cam".into(),
            aspect: 1.0,
            people: Vec::new(),
            mask: None,
            mask_is_fallback: false,
            motion: 0.0,
            simulated: false,
            calibration: Some({
                let mut c = lumencast_core::space::CameraCalibration::new("", 640, 480);
                c.floor_homography = Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
                c
            }),
        });
        frame.room.push(RoomPerson {
            id: 9,
            feet: Vec3::new(1.0, 0.0, 2.0),
            head: None,
            hands: [None, None],
            velocity: Vec3::ZERO,
            confidence: 1.0,
            simulated: false,
            source: "test".into(),
        });
        let people = event_people(&project, &frame);
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].id, 9);
        assert_eq!(people[0].floor, Some(Vec2::new(1.0, 2.0)));
    }

    #[test]
    fn osc_packets_arrive_in_order() {
        let receiver = std::net::UdpSocket::bind("127.0.0.1:0").expect("UDP test socket");
        receiver.set_read_timeout(Some(std::time::Duration::from_millis(800))).expect("timeout");
        let port = receiver.local_addr().expect("local address").port();

        let mut project = Project::default();
        project.events.enabled = true;
        project.events.midi_virtual = false;
        project.events.osc_targets = vec![lumencast_core::people_events::OscTarget { host: "127.0.0.1".into(), port }];
        project.events.zones.push(EventZone::floor("door", 0.0, 0.0, 1.0, 2.0));

        let frame = |x: Option<f32>| {
            let mut frame = PeopleFrame::default();
            let mut calibration = lumencast_core::space::CameraCalibration::new("", 640, 480);
            calibration.floor_homography = Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
            frame.cameras.push(CameraPeople {
                key: None,
                label: "cam".into(),
                aspect: 1.0,
                people: Vec::new(),
                mask: None,
                mask_is_fallback: false,
                motion: 0.0,
                simulated: false,
                calibration: Some(calibration),
            });
            if let Some(x) = x {
                frame.room.push(RoomPerson {
                    id: 3,
                    feet: Vec3::new(x, 0.0, 1.0),
                    head: None,
                    hands: [None, None],
                    velocity: Vec3::ZERO,
                    confidence: 1.0,
                    simulated: false,
                    source: "test".into(),
                });
            }
            frame
        };

        let mut out = EventsOut::default();
        out.tick(&project, &frame(Some(0.5)), 0.0);
        out.tick(&project, &frame(Some(0.5)), 0.31);
        out.tick(&project, &frame(Some(2.0)), 0.4);
        out.tick(&project, &frame(None), 0.5);
        out.tick(&project, &frame(None), 1.51);

        let mut addrs = Vec::new();
        let mut counts = Vec::new();
        while addrs.len() < 10 {
            let mut buf = [0u8; 2048];
            let (n, _) = receiver.recv_from(&mut buf).expect("an OSC packet");
            let (_, packet) = rosc::decoder::decode_udp(&buf[..n]).expect("valid OSC");
            let rosc::OscPacket::Message(msg) = packet else { continue };
            // Every count carries its value as an int on the wire (the continuous
            // /lumencast/people as a float).
            if msg.addr.ends_with("/count") {
                assert!(
                    matches!(msg.args[..], [rosc::OscType::Int(_)]),
                    "{} without its count: {:?}",
                    msg.addr,
                    msg.args
                );
                counts.push((msg.addr.clone(), msg.args[0].clone().int().unwrap()));
            }
            if msg.addr != "/lumencast/people" {
                addrs.push(msg.addr);
            } else {
                assert!(matches!(msg.args[..], [rosc::OscType::Float(_)]), "/lumencast/people: {:?}", msg.args);
            }
        }
        assert_eq!(
            addrs,
            [
                "/lumencast/person/enter",
                "/lumencast/count",
                "/lumencast/first",
                "/lumencast/zone/door/enter",
                "/lumencast/zone/door/count",
                "/lumencast/zone/door/leave",
                "/lumencast/zone/door/count",
                "/lumencast/person/leave",
                "/lumencast/count",
                "/lumencast/empty",
            ]
        );
        let count = |a: &str| counts.iter().filter(|(addr, _)| addr == a).map(|(_, n)| *n).collect::<Vec<i32>>();
        assert_eq!(count("/lumencast/count"), [1, 0]);
        assert_eq!(count("/lumencast/zone/door/count"), [1, 0]);
    }
}
