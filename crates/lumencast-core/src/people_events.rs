//! People events for music software: debounced entrances, exits, counts and zones, and their
//! OSC and MIDI wire forms. Everything here is pure: the app owns the sockets and ports.

use std::collections::{HashMap, HashSet};

use glam::Vec2;
use serde::{Deserialize, Serialize};

/// A person must be seen this long before PersonEntered is sent.
pub const ENTER_AFTER: f64 = 0.3;
/// A person must be missing this long before PersonLeft is sent.
pub const LEAVE_AFTER: f64 = 1.0;
/// `/lumencast/people` is sent at most this often, and only when the count changed.
pub const PEOPLE_PERIOD: f64 = 0.1;
/// Default OSC target: TouchDesigner, Max and most tools listen here or can be set to it.
pub const DEFAULT_OSC_HOST: &str = "127.0.0.1";
pub const DEFAULT_OSC_PORT: u16 = 9000;
/// Person enter / leave notes (the bottom octave of most MIDI keyboards).
pub const PERSON_ENTER_NOTE: u8 = 36;
pub const PERSON_LEAVE_NOTE: u8 = 37;
/// Zone notes start here; zone 1 gets 60, zone 2 gets 61, ... unless a zone chooses its own.
pub const FIRST_ZONE_NOTE: u8 = 60;
/// The people count goes out on this MIDI control change number.
pub const COUNT_CC: u8 = 20;
pub const NOTE_VELOCITY: u8 = 100;
/// How long the person enter / leave note pulses are held by the sender.
pub const PULSE_SECONDS: f64 = 0.08;
pub const MAX_ZONES: usize = 32;
/// Lumencast's own sensor-bus OSC input listens on this UDP port (see `lumencast-sensors`'s
/// `OSC_PORT`). It is also the default events-out target port, so events sent to a loopback host
/// here feed Lumencast's own listener instead of the music software they were meant for.
pub const SENSOR_BUS_OSC_PORT: u16 = DEFAULT_OSC_PORT;

/// True for a host name that resolves to this machine's loopback interface (`localhost`,
/// `127.0.0.1` and the rest of `127.0.0.0/8`, `::1`, `[::1]`).
fn is_loopback_host(host: &str) -> bool {
    let h = host.trim().trim_start_matches('[').trim_end_matches(']');
    h.eq_ignore_ascii_case("localhost") || h.parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback())
}

fn one() -> u8 {
    1
}

fn default_targets() -> Vec<OscTarget> {
    vec![OscTarget::default()]
}

/// One OSC receiver.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OscTarget {
    pub host: String,
    pub port: u16,
}

impl Default for OscTarget {
    fn default() -> Self {
        Self { host: DEFAULT_OSC_HOST.into(), port: DEFAULT_OSC_PORT }
    }
}

/// Where a zone lives: on the floor in room metres, or in a projector image in 0..1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ZoneArea {
    Floor { x0: f32, z0: f32, x1: f32, z1: f32 },
    Projector { projector: u32, x0: f32, y0: f32, x1: f32, y1: f32 },
}

impl Default for ZoneArea {
    fn default() -> Self {
        ZoneArea::Floor { x0: 0.0, z0: 0.0, x1: 1.0, z1: 1.0 }
    }
}

impl ZoneArea {
    /// True if the point is inside. Floor points are room metres (x along the main wall, z out
    /// of it); projector points are 0..1 image positions on the zone's projector.
    pub fn contains(&self, floor: Option<Vec2>, projector: &[(u32, Vec2)]) -> bool {
        match *self {
            ZoneArea::Floor { x0, z0, x1, z1 } => {
                floor.is_some_and(|p| p.x >= x0 && p.x <= x1 && p.y >= z0 && p.y <= z1)
            }
            ZoneArea::Projector { projector: id, x0, y0, x1, y1 } => projector
                .iter()
                .find(|(p, _)| *p == id)
                .is_some_and(|(_, uv)| uv.x >= x0 && uv.x <= x1 && uv.y >= y0 && uv.y <= y1),
        }
    }

    pub(crate) fn check(&self, what: &str) -> Result<(), String> {
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32, lo: f32, hi: f32| {
            if ![x0, y0, x1, y1].iter().all(|v| v.is_finite() && *v >= lo && *v <= hi) {
                return Err(format!("{what} must stay between {lo} and {hi}"));
            }
            if x1 <= x0 || y1 <= y0 {
                return Err(format!("{what} is empty; the second corner must be past the first"));
            }
            Ok(())
        };
        match *self {
            ZoneArea::Floor { x0, z0, x1, z1 } => rect(x0, z0, x1, z1, -50.0, 50.0),
            ZoneArea::Projector { x0, y0, x1, y1, .. } => rect(x0, y0, x1, y1, 0.0, 1.0),
        }
    }
}

/// A named rectangle that sends events while people are inside.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EventZone {
    pub name: String,
    pub area: ZoneArea,
    /// MIDI note for this zone (`None`: 60 + its place in the zone list).
    pub midi_note: Option<u8>,
}

impl Default for EventZone {
    fn default() -> Self {
        Self { name: String::new(), area: ZoneArea::Floor { x0: 0.0, z0: 0.0, x1: 1.0, z1: 1.0 }, midi_note: None }
    }
}

impl EventZone {
    pub fn floor(name: &str, x0: f32, z0: f32, x1: f32, z1: f32) -> Self {
        Self { name: name.into(), area: ZoneArea::Floor { x0, z0, x1, z1 }, midi_note: None }
    }

    pub fn projector(name: &str, projector: u32, x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self { name: name.into(), area: ZoneArea::Projector { projector, x0, y0, x1, y1 }, midi_note: None }
    }

    /// The zone's OSC path part: lowercase letters and digits, everything else a dash.
    pub fn slug(&self) -> String {
        slug(&self.name)
    }
}

/// The part of an OSC address a zone or person name may use.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in name.trim().chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "zone".into()
    } else {
        out
    }
}

/// The project settings for events sent to music software.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EventsConfig {
    pub enabled: bool,
    #[serde(default = "default_targets")]
    pub osc_targets: Vec<OscTarget>,
    /// The MIDI output port's name (`None` with `midi_virtual` off: MIDI off).
    pub midi_port: Option<String>,
    /// macOS: a virtual output named "Lumencast" other music software can listen to.
    pub midi_virtual: bool,
    #[serde(default = "one")]
    pub midi_channel: u8,
    pub zones: Vec<EventZone>,
}

impl Default for EventsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            osc_targets: default_targets(),
            midi_port: None,
            // On macOS the virtual "Lumencast" port is the zero-setup default; elsewhere MIDI
            // starts off because there is no cross-platform virtual-port API.
            midi_virtual: cfg!(target_os = "macos"),
            midi_channel: 1,
            zones: Vec::new(),
        }
    }
}

impl EventsConfig {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// A warning if events are being sent to a port Lumencast's own sensor-bus OSC input is
    /// actually listening on, on this machine — the bus rejects those packets, so the music
    /// software they were meant for never hears them. `bus_osc_port` is the port the bus's OSC
    /// input is bound to right now, or `None` when the bus is not running or its OSC input is
    /// off: so there is no warning for the common case of sending to TouchDesigner on
    /// 127.0.0.1:9000 without running the bus. Pure, so callers (editor Health, the `status`
    /// reply) decide how to surface it. [`SENSOR_BUS_OSC_PORT`] is the bus's default port.
    pub fn loopback_warning(&self, bus_osc_port: Option<u16>) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let bus_port = bus_osc_port?;
        let clashes = self.osc_targets.iter().any(|t| t.port == bus_port && is_loopback_host(&t.host));
        clashes.then(|| {
            format!(
                "Music events are being sent to port {bus_port}, which Lumencast's own sensor input is also \
                 using — your music app won't receive them. Change the events port or the sensor port."
            )
        })
    }

    /// One line for `list` and `status`: `events on → osc 127.0.0.1:9000, midi Lumencast
    /// (virtual), zones: dancefloor, stage` (or `events off → …`: what would be sent).
    pub fn summary(&self) -> String {
        let osc: Vec<String> = self.osc_targets.iter().map(|t| format!("{}:{}", t.host, t.port)).collect();
        let osc = if osc.is_empty() { "osc none".to_string() } else { format!("osc {}", osc.join(" ")) };
        let zones: Vec<&str> = self.zones.iter().map(|z| z.name.as_str()).collect();
        let zones = if zones.is_empty() { "no zones".to_string() } else { format!("zones: {}", zones.join(", ")) };
        let state = if self.enabled { "on" } else { "off" };
        format!("events {state} → {osc}, midi {}, {zones}", self.midi_label())
    }

    /// The MIDI output in words, for menus and replies.
    pub fn midi_label(&self) -> String {
        if self.midi_virtual {
            "Lumencast (virtual)".into()
        } else {
            self.midi_port.clone().unwrap_or_else(|| "off".into())
        }
    }

    /// The zone's MIDI note (its own, or 60 + index).
    pub fn zone_note(&self, zone: &str) -> u8 {
        self.zones
            .iter()
            .position(|z| z.name == zone)
            .map(|i| self.zones[i].midi_note.unwrap_or(FIRST_ZONE_NOTE.saturating_add(i as u8)))
            .unwrap_or(FIRST_ZONE_NOTE)
    }

    pub fn check(&self, projectors: &[u32]) -> Result<(), String> {
        if !(1..=16).contains(&self.midi_channel) {
            return Err(format!("the events MIDI channel must be 1 to 16, got {}", self.midi_channel));
        }
        if self.zones.len() > MAX_ZONES {
            return Err(format!("at most {MAX_ZONES} event zones, got {}", self.zones.len()));
        }
        for t in &self.osc_targets {
            if t.host.trim().is_empty() || t.host.chars().any(char::is_control) {
                return Err("an OSC target needs a host name on one line".into());
            }
            if t.port == 0 {
                return Err("an OSC target port must be 1 to 65535".into());
            }
        }
        for (i, z) in self.zones.iter().enumerate() {
            if z.name.trim().is_empty() || z.name.chars().any(char::is_control) {
                return Err("an event zone needs a name on one line".into());
            }
            if self.zones[..i].iter().any(|o| o.name == z.name) {
                return Err(format!("two event zones are called '{}'", z.name));
            }
            z.area.check(&format!("event zone '{}'", z.name))?;
            if let ZoneArea::Projector { projector, .. } = z.area {
                if !projectors.contains(&projector) {
                    return Err(format!(
                        "event zone '{}' points at projector {projector}, which is not in the project",
                        z.name
                    ));
                }
            }
            if z.midi_note.is_some_and(|n| n > 127) {
                return Err(format!("event zone '{}' MIDI note must be 0 to 127", z.name));
            }
        }
        Ok(())
    }
}

/// One person as the detector sees them this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventPerson {
    pub id: u64,
    /// Feet on the floor in room metres, if the room is calibrated.
    pub floor: Option<Vec2>,
    /// Where the person appears in projector images that know that mapping (projector id, 0..1).
    pub projector: Vec<(u32, Vec2)>,
}

/// What happened, in the order it happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PeopleEvent {
    PersonEntered { id: u64 },
    PersonLeft { id: u64 },
    CountChanged { count: usize },
    ZoneEntered { zone: String, id: u64 },
    ZoneLeft { zone: String, id: u64 },
    ZoneCount { zone: String, count: usize },
    Empty,
    FirstArrived,
}

impl PeopleEvent {
    /// A short line for the live log in the editor.
    pub fn label(&self) -> String {
        match self {
            PeopleEvent::PersonEntered { id } => format!("person {id} entered"),
            PeopleEvent::PersonLeft { id } => format!("person {id} left"),
            PeopleEvent::CountChanged { count } => format!("count is now {count}"),
            PeopleEvent::ZoneEntered { zone, id } => format!("person {id} entered {zone}"),
            PeopleEvent::ZoneLeft { zone, id } => format!("person {id} left {zone}"),
            PeopleEvent::ZoneCount { zone, count } => format!("{zone}: {count} inside"),
            PeopleEvent::Empty => "the room is empty".into(),
            PeopleEvent::FirstArrived => "the first person arrived".into(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Track {
    since: f64,
    /// The last time this person was seen.
    missing_since: Option<f64>,
    active: bool,
}

/// Turns noisy per-frame people into debounced events. Positions may be absent (2D-only setups
/// can still use projector zones); a brief disappearance never retracts a person.
#[derive(Default)]
pub struct EventDetector {
    tracks: HashMap<u64, Track>,
    count: usize,
    zone_members: HashMap<String, HashSet<u64>>,
}

impl EventDetector {
    /// Feed one frame. `zones` are the project's current zones, in project order.
    pub fn update(&mut self, people: &[EventPerson], now: f64, zones: &[EventZone]) -> Vec<PeopleEvent> {
        let mut out = Vec::new();
        let present: HashSet<u64> = people.iter().map(|p| p.id).collect();

        // Activate tracks in input order, so scripted and simulated frames are deterministic.
        for p in people {
            let track = self.tracks.entry(p.id).or_insert(Track { since: now, missing_since: None, active: false });
            // While present this holds the last time the person was seen, so leaving counts
            // from the last sighting rather than from the first frame they were missed.
            track.missing_since = Some(now);
            if !track.active && now - track.since >= ENTER_AFTER {
                track.active = true;
                out.push(PeopleEvent::PersonEntered { id: p.id });
            }
        }

        // Remove tracks only after they have been missing for LEAVE_AFTER.
        let mut missing: Vec<u64> = self.tracks.keys().copied().filter(|id| !present.contains(id)).collect();
        missing.sort_unstable();
        let mut left = Vec::new();
        for id in missing {
            let Some(track) = self.tracks.get_mut(&id) else { continue };
            if now - track.missing_since.unwrap_or(now) >= LEAVE_AFTER {
                left.push(id);
            }
        }
        for id in left {
            if self.tracks.remove(&id).is_some_and(|t| t.active) {
                out.push(PeopleEvent::PersonLeft { id });
                for zone in zones {
                    if let Some(members) = self.zone_members.get_mut(&zone.name) {
                        if members.remove(&id) {
                            out.push(PeopleEvent::ZoneLeft { zone: zone.name.clone(), id });
                            out.push(PeopleEvent::ZoneCount { zone: zone.name.clone(), count: members.len() });
                        }
                    }
                }
            }
        }

        let count = self.tracks.values().filter(|t| t.active).count();
        if count != self.count {
            let was_empty = self.count == 0;
            self.count = count;
            out.push(PeopleEvent::CountChanged { count });
            if was_empty && count > 0 {
                out.push(PeopleEvent::FirstArrived);
            }
            if count == 0 {
                out.push(PeopleEvent::Empty);
            }
        }

        // Zone membership follows current positions. A person briefly missing from the frame
        // keeps their membership until PersonLeft, so flicker does not retrigger notes.
        for zone in zones {
            let members = self.zone_members.entry(zone.name.clone()).or_default();
            let mut changes = Vec::new();
            for p in people {
                if !self.tracks.get(&p.id).is_some_and(|t| t.active) {
                    continue;
                }
                let inside = zone.area.contains(p.floor, &p.projector);
                let was = members.contains(&p.id);
                match (inside, was) {
                    (true, false) => {
                        members.insert(p.id);
                        changes.push((true, p.id));
                    }
                    (false, true) => {
                        members.remove(&p.id);
                        changes.push((false, p.id));
                    }
                    _ => {}
                }
            }
            if changes.is_empty() {
                continue;
            }
            for (entered, id) in changes {
                out.push(if entered {
                    PeopleEvent::ZoneEntered { zone: zone.name.clone(), id }
                } else {
                    PeopleEvent::ZoneLeft { zone: zone.name.clone(), id }
                });
            }
            out.push(PeopleEvent::ZoneCount { zone: zone.name.clone(), count: members.len() });
        }
        out
    }

    /// Forget everyone (when events are switched off or the project changes hands).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn count(&self) -> usize {
        self.count
    }
}

/// One OSC message, before encoding.
#[derive(Clone, Debug, PartialEq)]
pub struct OscOut {
    pub addr: String,
    pub args: Vec<rosc::OscType>,
}

fn zone_slug(zones: &[EventZone], name: &str) -> String {
    zones.iter().find(|z| z.name == name).map(EventZone::slug).unwrap_or_else(|| slug(name))
}

/// The OSC messages for one event (usually one; zone paths use the zone's slug).
pub fn osc_messages(event: &PeopleEvent, zones: &[EventZone]) -> Vec<OscOut> {
    let int = |id: u64| rosc::OscType::Int(id.min(i32::MAX as u64) as i32);
    let count = |n: usize| rosc::OscType::Int(n.min(i32::MAX as usize) as i32);
    let one = |addr: String, args: Vec<rosc::OscType>| vec![OscOut { addr, args }];
    match event {
        PeopleEvent::PersonEntered { id } => one("/lumencast/person/enter".into(), vec![int(*id)]),
        PeopleEvent::PersonLeft { id } => one("/lumencast/person/leave".into(), vec![int(*id)]),
        PeopleEvent::CountChanged { count: n } => one("/lumencast/count".into(), vec![count(*n)]),
        PeopleEvent::ZoneEntered { zone, id } => {
            one(format!("/lumencast/zone/{}/enter", zone_slug(zones, zone)), vec![int(*id)])
        }
        PeopleEvent::ZoneLeft { zone, id } => {
            one(format!("/lumencast/zone/{}/leave", zone_slug(zones, zone)), vec![int(*id)])
        }
        PeopleEvent::ZoneCount { zone, count: n } => {
            one(format!("/lumencast/zone/{}/count", zone_slug(zones, zone)), vec![count(*n)])
        }
        PeopleEvent::Empty => one("/lumencast/empty".into(), Vec::new()),
        PeopleEvent::FirstArrived => one("/lumencast/first".into(), Vec::new()),
    }
}

/// The continuous count message (`/lumencast/people f:count`).
pub fn people_count_message(count: usize) -> OscOut {
    OscOut { addr: "/lumencast/people".into(), args: vec![rosc::OscType::Float(count as f32)] }
}

/// Encodes one OSC message as a UDP packet. Returns `None` rather than failing loudly: bad
/// input must never stop a show.
pub fn encode_osc(msg: &OscOut) -> Option<Vec<u8>> {
    rosc::encoder::encode(&rosc::OscPacket::Message(rosc::OscMessage {
        addr: msg.addr.clone(),
        args: msg.args.clone(),
    }))
    .ok()
}

/// One MIDI message; `pulse` notes get a note-off from the sender after [`PULSE_SECONDS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiOut {
    pub bytes: [u8; 3],
    pub pulse: bool,
}

fn note_on(channel: u8, note: u8, velocity: u8) -> MidiOut {
    MidiOut { bytes: [0x90 | (channel - 1).min(15), note.min(127), velocity.min(127)], pulse: false }
}

fn note_off(channel: u8, note: u8) -> MidiOut {
    MidiOut { bytes: [0x80 | (channel - 1).min(15), note.min(127), 0], pulse: false }
}

fn cc(channel: u8, control: u8, value: u8) -> MidiOut {
    MidiOut { bytes: [0xB0 | (channel - 1).min(15), control.min(127), value.min(127)], pulse: false }
}

/// The MIDI messages for one event. Person notes are short pulses; zone notes stay on while at
/// least one person is inside; the count is control change 20.
pub fn midi_messages(event: &PeopleEvent, config: &EventsConfig) -> Vec<MidiOut> {
    let ch = config.midi_channel.clamp(1, 16);
    match event {
        PeopleEvent::PersonEntered { .. } => {
            vec![MidiOut { pulse: true, ..note_on(ch, PERSON_ENTER_NOTE, NOTE_VELOCITY) }]
        }
        PeopleEvent::PersonLeft { .. } => {
            vec![MidiOut { pulse: true, ..note_on(ch, PERSON_LEAVE_NOTE, NOTE_VELOCITY) }]
        }
        PeopleEvent::CountChanged { count } => vec![cc(ch, COUNT_CC, count.saturating_mul(16).min(127) as u8)],
        PeopleEvent::ZoneEntered { zone, .. } => vec![note_on(ch, config.zone_note(zone), NOTE_VELOCITY)],
        PeopleEvent::ZoneCount { zone, count: 0 } => vec![note_off(ch, config.zone_note(zone))],
        _ => Vec::new(),
    }
}

/// One of every message, for the Test button / `events test`.
pub fn test_events(config: &EventsConfig) -> Vec<PeopleEvent> {
    let zone = config.zones.first().map(|z| z.name.clone()).unwrap_or_else(|| "test".into());
    vec![
        PeopleEvent::PersonEntered { id: 1 },
        PeopleEvent::CountChanged { count: 1 },
        PeopleEvent::FirstArrived,
        PeopleEvent::ZoneEntered { zone: zone.clone(), id: 1 },
        PeopleEvent::ZoneCount { zone: zone.clone(), count: 1 },
        PeopleEvent::ZoneLeft { zone: zone.clone(), id: 1 },
        PeopleEvent::ZoneCount { zone, count: 0 },
        PeopleEvent::PersonLeft { id: 1 },
        PeopleEvent::CountChanged { count: 0 },
        PeopleEvent::Empty,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: u64, x: f32, z: f32) -> EventPerson {
        EventPerson { id, floor: Some(Vec2::new(x, z)), projector: Vec::new() }
    }

    fn kinds(events: &[PeopleEvent]) -> Vec<String> {
        events.iter().map(PeopleEvent::label).collect()
    }

    #[test]
    fn flicker_never_becomes_enter_or_leave() {
        let mut d = EventDetector::default();
        assert!(d.update(&[person(7, 0.0, 0.0)], 0.0, &[]).is_empty());
        assert!(d.update(&[], 0.1, &[]).is_empty());
        assert!(d.update(&[person(7, 0.0, 0.0)], 0.2, &[]).is_empty());
        let events = d.update(&[person(7, 0.0, 0.0)], 0.31, &[]);
        assert!(events.contains(&PeopleEvent::PersonEntered { id: 7 }), "{events:?}");
        let before = kinds(&events);
        assert!(d.update(&[], 0.8, &[]).is_empty(), "a short dropout stays quiet");
        assert!(d.update(&[person(7, 0.0, 0.0)], 0.9, &[]).is_empty(), "reappearing inside a second is quiet");
        assert!(!before.iter().any(|l| l.contains("left")));
    }

    #[test]
    fn enter_count_first_leave_empty_in_order() {
        let mut d = EventDetector::default();
        assert!(d.update(&[person(1, 0.0, 0.0)], 0.7, &[]).is_empty());
        let in_events = d.update(&[person(1, 0.0, 0.0)], 1.0, &[]);
        assert_eq!(
            in_events,
            vec![
                PeopleEvent::PersonEntered { id: 1 },
                PeopleEvent::CountChanged { count: 1 },
                PeopleEvent::FirstArrived
            ]
        );
        assert!(d.update(&[], 1.5, &[]).is_empty());
        let out = d.update(&[], 2.0, &[]);
        assert_eq!(
            out,
            vec![PeopleEvent::PersonLeft { id: 1 }, PeopleEvent::CountChanged { count: 0 }, PeopleEvent::Empty]
        );
    }

    #[test]
    fn zones_enter_count_leave_and_projector_rects() {
        let floor_zone = EventZone::floor("Door side", 0.0, 0.0, 1.0, 1.0);
        let mut pz = EventZone::projector("Screen left", 2, 0.0, 0.0, 0.5, 1.0);
        pz.midi_note = Some(64);
        let zones = vec![floor_zone, pz];
        let mut d = EventDetector::default();
        let mut p = person(3, 0.5, 0.5);
        p.projector = vec![(2, Vec2::new(0.25, 0.5))];
        assert!(d.update(std::slice::from_ref(&p), 0.0, &zones).is_empty());
        let events = d.update(std::slice::from_ref(&p), 0.3, &zones);
        assert!(events.contains(&PeopleEvent::ZoneEntered { zone: "Door side".into(), id: 3 }), "{events:?}");
        assert!(events.contains(&PeopleEvent::ZoneEntered { zone: "Screen left".into(), id: 3 }), "{events:?}");
        assert!(events.contains(&PeopleEvent::ZoneCount { zone: "Door side".into(), count: 1 }));
        let mut outside = p;
        outside.floor = Some(Vec2::new(2.0, 0.5));
        outside.projector = vec![(2, Vec2::new(0.8, 0.5))];
        let events = d.update(&[outside], 0.4, &zones);
        assert!(events.contains(&PeopleEvent::ZoneLeft { zone: "Door side".into(), id: 3 }));
        assert!(events.contains(&PeopleEvent::ZoneCount { zone: "Screen left".into(), count: 0 }), "{events:?}");
    }

    #[test]
    fn the_summary_says_where_events_go() {
        let mut c = EventsConfig { midi_virtual: false, ..Default::default() };
        assert_eq!(c.summary(), "events off → osc 127.0.0.1:9000, midi off, no zones");
        c.enabled = true;
        c.midi_virtual = true;
        c.zones =
            vec![EventZone::floor("dancefloor", 0.0, 0.0, 1.0, 1.0), EventZone::floor("stage", 1.0, 0.0, 2.0, 1.0)];
        assert_eq!(c.summary(), "events on → osc 127.0.0.1:9000, midi Lumencast (virtual), zones: dancefloor, stage");
        c.midi_virtual = false;
        c.midi_port = Some("IAC Bus 1".into());
        c.osc_targets.push(OscTarget { host: "10.0.0.5".into(), port: 8000 });
        assert_eq!(
            c.summary(),
            "events on → osc 127.0.0.1:9000 10.0.0.5:8000, midi IAC Bus 1, zones: dancefloor, stage"
        );
    }

    #[test]
    fn osc_addresses_and_encoding() {
        let zones = vec![EventZone::floor("Door side!", 0.0, 0.0, 1.0, 1.0)];
        let msg = osc_messages(&PeopleEvent::ZoneEntered { zone: "Door side!".into(), id: 4 }, &zones);
        assert_eq!(msg[0].addr, "/lumencast/zone/door-side/enter");
        assert_eq!(msg[0].args, vec![rosc::OscType::Int(4)]);
        assert_eq!(osc_messages(&PeopleEvent::Empty, &[])[0].addr, "/lumencast/empty");
        assert_eq!(people_count_message(2).args, vec![rosc::OscType::Float(2.0)]);
        let bytes = encode_osc(&osc_messages(&PeopleEvent::PersonEntered { id: 9 }, &[])[0]).unwrap();
        let (_, packet) = rosc::decoder::decode_udp(&bytes).unwrap();
        let rosc::OscPacket::Message(decoded) = packet else { panic!("message") };
        assert_eq!(decoded.addr, "/lumencast/person/enter");
        assert_eq!(decoded.args, vec![rosc::OscType::Int(9)]);
    }

    #[test]
    fn midi_byte_mapping_and_zone_notes() {
        let mut config = EventsConfig {
            midi_channel: 2,
            zones: vec![EventZone::floor("a", 0.0, 0.0, 1.0, 1.0), EventZone::floor("b", 0.0, 0.0, 1.0, 1.0)],
            ..EventsConfig::default()
        };
        config.zones[1].midi_note = Some(70);
        let enter = midi_messages(&PeopleEvent::PersonEntered { id: 1 }, &config)[0];
        assert_eq!(enter.bytes, [0x91, PERSON_ENTER_NOTE, NOTE_VELOCITY]);
        assert!(enter.pulse);
        let zone = midi_messages(&PeopleEvent::ZoneEntered { zone: "b".into(), id: 1 }, &config)[0];
        assert_eq!(zone.bytes, [0x91, 70, NOTE_VELOCITY]);
        let off = midi_messages(&PeopleEvent::ZoneCount { zone: "b".into(), count: 0 }, &config)[0];
        assert_eq!(off.bytes, [0x81, 70, 0]);
        let count = midi_messages(&PeopleEvent::CountChanged { count: 12 }, &config)[0];
        assert_eq!(count.bytes, [0xB1, COUNT_CC, 127]);
    }

    #[test]
    fn config_defaults_check_and_old_projects_load() {
        let config = EventsConfig::default();
        assert!(config.check(&[1]).is_ok() && config.is_default());
        assert_eq!(config.osc_targets[0].port, DEFAULT_OSC_PORT);
        let text = ron::to_string(&config).unwrap();
        assert_eq!(ron::from_str::<EventsConfig>(&text).unwrap(), config);
        assert_eq!(ron::from_str::<EventsConfig>("()").unwrap(), EventsConfig::default());
        let mut bad = config.clone();
        bad.midi_channel = 0;
        assert!(bad.check(&[1]).unwrap_err().contains("1 to 16"));
        let mut dup = config.clone();
        dup.zones = vec![EventZone::floor("a", 0.0, 0.0, 1.0, 1.0), EventZone::floor("a", 0.0, 0.0, 1.0, 1.0)];
        assert!(dup.check(&[1]).unwrap_err().contains("two event zones"));
        let mut missing = config;
        missing.zones = vec![EventZone::projector("p", 3, 0.0, 0.0, 1.0, 1.0)];
        assert!(missing.check(&[1]).unwrap_err().contains("projector 3"));
    }

    #[test]
    fn loopback_warning_fires_only_on_a_real_overlap() {
        assert_eq!(SENSOR_BUS_OSC_PORT, DEFAULT_OSC_PORT);
        // Off by default, so nothing until events are turned on.
        let mut config = EventsConfig::default();
        assert!(config.loopback_warning(Some(SENSOR_BUS_OSC_PORT)).is_none(), "events off: no warning");
        config.enabled = true;
        // The default target is this machine on the bus's default port, but it only warns when
        // the bus is actually listening there.
        assert_eq!(config.osc_targets[0], OscTarget::default());
        assert!(config.loopback_warning(None).is_none(), "bus not running: no warning on the default target");
        assert!(
            config.loopback_warning(Some(SENSOR_BUS_OSC_PORT)).is_some(),
            "events loop into the bus when it listens on the same port"
        );
        let on = |host: &str, port: u16| EventsConfig {
            enabled: true,
            osc_targets: vec![OscTarget { host: host.into(), port }],
            ..EventsConfig::default()
        };
        for host in ["127.0.0.1", "127.0.0.5", "localhost", "LocalHost", "::1", "[::1]"] {
            assert!(on(host, 9000).loopback_warning(Some(9000)).is_some(), "{host} loops when the bus is on 9000");
        }
        // Sending to the convention port while the bus listens elsewhere (or not at all) is fine.
        assert!(on("127.0.0.1", 9000).loopback_warning(Some(9100)).is_none(), "a different bus port is fine");
        assert!(on("127.0.0.1", 9000).loopback_warning(None).is_none(), "no bus is running: fine");
        // Another machine never loops into this machine's bus.
        assert!(on("192.168.1.50", 9000).loopback_warning(Some(9000)).is_none(), "a remote host is fine");
        // Any one looping target warns, even beside a safe one.
        let mixed = EventsConfig {
            enabled: true,
            osc_targets: vec![
                OscTarget { host: "192.168.1.50".into(), port: 9000 },
                OscTarget { host: "localhost".into(), port: 9000 },
            ],
            ..EventsConfig::default()
        };
        assert!(mixed.loopback_warning(Some(9000)).is_some(), "any looping target warns");
    }

    #[test]
    fn test_events_cover_every_message_kind() {
        let config = EventsConfig::default();
        let events = test_events(&config);
        assert!(events.len() >= 8);
        assert!(events.iter().all(|e| !osc_messages(e, &config.zones).is_empty()));
        assert!(midi_messages(&PeopleEvent::Empty, &config).is_empty(), "empty has no direct MIDI byte");
    }

    #[test]
    fn simulated_people_walk_through_a_zone() {
        use crate::people_setup::{SimMotion, SimSetup};

        let setup = SimSetup {
            enabled: true,
            people: 1,
            motion: SimMotion::Walk,
            cameras: Vec::new(),
            through_models: false,
            allow_in_show: false,
        };
        let crowd = crate::people_sim::Crowd::new(&setup, 3.0);
        let zones = vec![EventZone::floor("middle", 1.2, 0.0, 1.8, 4.0)];
        let mut detector = EventDetector::default();
        let mut entered = false;
        let mut left = false;
        for step in 0..240 {
            let t = step as f64 * 0.1;
            let people: Vec<EventPerson> = crowd
                .at(t as f32)
                .iter()
                .map(|p| {
                    let feet = p.feet();
                    EventPerson { id: p.id, floor: Some(Vec2::new(feet.x, feet.z)), projector: Vec::new() }
                })
                .collect();
            for event in detector.update(&people, t, &zones) {
                match event {
                    PeopleEvent::ZoneEntered { .. } => entered = true,
                    PeopleEvent::ZoneLeft { .. } if entered => left = true,
                    _ => {}
                }
            }
            if left {
                break;
            }
        }
        assert!(entered && left, "a walking simulated person enters and then leaves the zone");
    }
}
