//! MIDI input for the cue list (Settings ▸ MIDI): pick a device, then "Learn" a note or
//! controller for GO, Back, Release, Blackout and cue numbers. Mappings are app preferences, not
//! part of the project, so a show file works with any controller.
//!
//! A press is a note-on with velocity, or a controller rising past 64 (buttons send 127, then 0
//! when let go; a knob turned up fires once). An unplugged device is noticed within two seconds
//! and reconnected as soon as it is back. The device layer ([`MidiPorts`]) is a trait so the
//! mapping and the reconnect logic are tested with a fake device.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use serde::{Deserialize, Serialize};

/// Seconds between looks at the device list.
pub const SCAN_SECONDS: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MidiKind {
    Note,
    Cc,
}

/// A key or button on the controller: a note or a controller number on a channel (1-16).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MidiTrigger {
    pub kind: MidiKind,
    pub channel: u8,
    pub number: u8,
}

impl MidiTrigger {
    /// `Note 60 · ch 1`, `CC 20 · ch 10`.
    pub fn label(&self) -> String {
        let kind = match self.kind {
            MidiKind::Note => "Note",
            MidiKind::Cc => "CC",
        };
        format!("{kind} {} · ch {}", self.number, self.channel)
    }
}

/// What a MIDI key does.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum MidiTarget {
    Go,
    Back,
    Release,
    /// Blackout on or off (each press switches it).
    Blackout,
    /// Jump to this cue number.
    Cue(f32),
}

impl MidiTarget {
    pub fn label(&self) -> String {
        match self {
            MidiTarget::Go => "GO".into(),
            MidiTarget::Back => "Back".into(),
            MidiTarget::Release => "Release".into(),
            MidiTarget::Blackout => "Blackout".into(),
            MidiTarget::Cue(n) => format!("Cue {}", lumencast_core::cue::format_number(*n)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MidiMapping {
    pub target: MidiTarget,
    pub trigger: MidiTrigger,
}

/// Saved in the app preferences.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MidiPrefs {
    /// The input device's name (`None`: MIDI off).
    pub device: Option<String>,
    pub mappings: Vec<MidiMapping>,
}

impl MidiPrefs {
    /// The key mapped to `target`.
    pub fn trigger_of(&self, target: MidiTarget) -> Option<MidiTrigger> {
        self.mappings.iter().find(|m| m.target == target).map(|m| m.trigger)
    }

    /// Maps `trigger` to `target`, replacing what either was mapped to before.
    pub fn map(&mut self, target: MidiTarget, trigger: MidiTrigger) {
        self.mappings.retain(|m| m.target != target && m.trigger != trigger);
        self.mappings.push(MidiMapping { target, trigger });
    }

    pub fn unmap(&mut self, target: MidiTarget) {
        self.mappings.retain(|m| m.target != target);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MidiEvent {
    /// A mapped key was pressed.
    Fire(MidiTarget),
    /// Learn mode bound this key to this target.
    Learned(MidiTarget, MidiTrigger),
}

/// Turns raw MIDI bytes into presses and presses into targets (or learns them).
#[derive(Default)]
pub struct Mapper {
    /// The last value of each controller, to fire once when it rises past 64.
    cc: HashMap<(u8, u8), u8>,
    /// The next press is bound to this target.
    pub learning: Option<MidiTarget>,
}

impl Mapper {
    /// The key pressed by this message, if it is a press.
    pub fn press(&mut self, bytes: &[u8]) -> Option<MidiTrigger> {
        let [status, number, value, ..] = *bytes else { return None };
        let channel = (status & 0x0f) + 1;
        match status & 0xf0 {
            0x90 if value > 0 => Some(MidiTrigger { kind: MidiKind::Note, channel, number: number & 0x7f }),
            0xb0 => {
                let before = self.cc.insert((channel, number), value).unwrap_or(0);
                (before < 64 && value >= 64).then_some(MidiTrigger {
                    kind: MidiKind::Cc,
                    channel,
                    number: number & 0x7f,
                })
            }
            _ => None,
        }
    }

    /// What one message does with these mappings (learning binds the key first).
    pub fn handle(&mut self, prefs: &mut MidiPrefs, bytes: &[u8]) -> Option<MidiEvent> {
        let trigger = self.press(bytes)?;
        if let Some(target) = self.learning.take() {
            prefs.map(target, trigger);
            return Some(MidiEvent::Learned(target, trigger));
        }
        prefs.mappings.iter().find(|m| m.trigger == trigger).map(|m| MidiEvent::Fire(m.target))
    }
}

/// MIDI input devices: their names, and a stream of messages from one of them.
pub trait MidiPorts {
    fn names(&mut self) -> Vec<String>;
    /// Opens the device called `name`; its messages arrive on the receiver until it is closed
    /// or unplugged.
    fn open(&mut self, name: &str) -> Result<Receiver<Vec<u8>>, String>;
    fn close(&mut self);
}

/// The real devices, through midir (CoreMIDI, Windows MIDI, ALSA).
#[derive(Default)]
pub struct MidirPorts {
    list: Option<midir::MidiInput>,
    conn: Option<midir::MidiInputConnection<()>>,
}

impl MidiPorts for MidirPorts {
    fn names(&mut self) -> Vec<String> {
        if self.list.is_none() {
            self.list = midir::MidiInput::new("Lumencast").ok();
        }
        let Some(input) = &self.list else { return Vec::new() };
        input.ports().iter().filter_map(|p| input.port_name(p).ok()).collect()
    }

    fn open(&mut self, name: &str) -> Result<Receiver<Vec<u8>>, String> {
        self.close();
        let input = midir::MidiInput::new("Lumencast input").map_err(|e| format!("MIDI is not available: {e}"))?;
        let port = input
            .ports()
            .into_iter()
            .find(|p| input.port_name(p).is_ok_and(|n| n == name))
            .ok_or_else(|| format!("{name} is not connected"))?;
        let (tx, rx) = mpsc::channel();
        let conn = input
            .connect(
                &port,
                "lumencast-cues",
                move |_, bytes, _| {
                    let _ = tx.send(bytes.to_vec());
                },
                (),
            )
            .map_err(|e| format!("could not open {name}: {e}"))?;
        self.conn = Some(conn);
        Ok(rx)
    }

    fn close(&mut self) {
        if let Some(c) = self.conn.take() {
            c.close();
        }
    }
}

/// The chosen MIDI device: connects, notices unplugging, reconnects, and maps its messages.
pub struct Midi<P: MidiPorts = MidirPorts> {
    ports: P,
    rx: Option<Receiver<Vec<u8>>>,
    /// The device connected now.
    connected: Option<String>,
    last_scan: Option<f64>,
    /// Device names from the last look (for the picker).
    pub available: Vec<String>,
    /// The device list was read at least once.
    pub listed: bool,
    /// In words, for Settings and the Show view.
    pub status: String,
    pub mapper: Mapper,
}

impl Default for Midi<MidirPorts> {
    fn default() -> Self {
        Self::with_ports(MidirPorts::default())
    }
}

impl<P: MidiPorts> Midi<P> {
    pub fn with_ports(ports: P) -> Self {
        Self {
            ports,
            rx: None,
            connected: None,
            last_scan: None,
            available: Vec::new(),
            listed: false,
            status: "MIDI off".into(),
            mapper: Mapper::default(),
        }
    }

    /// Looks at the device list now (Settings' Refresh).
    pub fn scan(&mut self) {
        self.available = self.ports.names();
        self.listed = true;
    }

    pub fn connected(&self) -> Option<&str> {
        self.connected.as_deref()
    }

    fn disconnect(&mut self) {
        self.ports.close();
        self.rx = None;
        self.connected = None;
    }

    /// Call every frame: keeps the chosen device connected and returns what its keys did.
    pub fn tick(&mut self, prefs: &mut MidiPrefs, now: f64) -> Vec<MidiEvent> {
        let Some(wanted) = prefs.device.clone() else {
            if self.connected.is_some() {
                self.disconnect();
            }
            self.status = "MIDI off".into();
            return Vec::new();
        };
        if self.connected.as_deref().is_some_and(|c| c != wanted) {
            self.disconnect();
            self.last_scan = None;
        }
        if self.last_scan.is_none_or(|t| now - t >= SCAN_SECONDS) {
            self.last_scan = Some(now);
            self.scan();
            let present = self.available.contains(&wanted);
            if self.connected.is_some() && !present {
                self.disconnect();
                self.status = format!("{wanted} was unplugged; waiting for it to come back");
                log::warn!("MIDI: {}", self.status);
            }
            if self.connected.is_none() && present {
                match self.ports.open(&wanted) {
                    Ok(rx) => {
                        self.rx = Some(rx);
                        self.connected = Some(wanted.clone());
                        self.status = format!("{wanted} connected");
                        log::info!("MIDI: {}", self.status);
                    }
                    Err(e) => self.status = e,
                }
            } else if self.connected.is_none() && !self.status.contains("unplugged") {
                self.status = format!("{wanted} is not connected; waiting for it");
            }
        }
        let mut messages = Vec::new();
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(m) => messages.push(m),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.disconnect();
                        self.status = format!("{wanted} was unplugged; waiting for it to come back");
                        break;
                    }
                }
            }
        }
        messages.iter().filter_map(|m| self.mapper.handle(prefs, m)).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::Sender;
    use std::sync::{Arc, Mutex};

    use super::*;

    /// A fake controller that can be plugged in and out.
    #[derive(Clone, Default)]
    struct Fake {
        plugged: Arc<Mutex<Vec<String>>>,
        tx: Arc<Mutex<Option<Sender<Vec<u8>>>>>,
        opens: Arc<Mutex<u32>>,
    }

    impl Fake {
        fn plug(&self, name: &str, on: bool) {
            let mut p = self.plugged.lock().unwrap();
            p.retain(|n| n != name);
            if on {
                p.push(name.into());
            } else {
                *self.tx.lock().unwrap() = None;
            }
        }

        fn send(&self, bytes: &[u8]) {
            if let Some(tx) = &*self.tx.lock().unwrap() {
                tx.send(bytes.to_vec()).unwrap();
            }
        }
    }

    impl MidiPorts for Fake {
        fn names(&mut self) -> Vec<String> {
            self.plugged.lock().unwrap().clone()
        }
        fn open(&mut self, name: &str) -> Result<Receiver<Vec<u8>>, String> {
            if !self.plugged.lock().unwrap().iter().any(|n| n == name) {
                return Err("gone".into());
            }
            let (tx, rx) = mpsc::channel();
            *self.tx.lock().unwrap() = Some(tx);
            *self.opens.lock().unwrap() += 1;
            Ok(rx)
        }
        fn close(&mut self) {
            *self.tx.lock().unwrap() = None;
        }
    }

    const NOTE_ON_60: [u8; 3] = [0x90, 60, 100];
    const NOTE_OFF_60: [u8; 3] = [0x80, 60, 0];

    #[test]
    fn notes_and_controllers_become_presses() {
        let mut m = Mapper::default();
        let note = MidiTrigger { kind: MidiKind::Note, channel: 1, number: 60 };
        assert_eq!(m.press(&NOTE_ON_60), Some(note));
        assert_eq!(m.press(&NOTE_OFF_60), None);
        assert_eq!(m.press(&[0x90, 60, 0]), None, "note-on with velocity 0 is a release");
        assert_eq!(m.press(&[0x9a, 36, 1]).map(|t| t.channel), Some(11));
        let cc = MidiTrigger { kind: MidiKind::Cc, channel: 2, number: 20 };
        assert_eq!(m.press(&[0xb1, 20, 127]), Some(cc));
        assert_eq!(m.press(&[0xb1, 20, 127]), None, "held: no repeat");
        assert_eq!(m.press(&[0xb1, 20, 0]), None);
        assert_eq!(m.press(&[0xb1, 20, 90]), Some(cc), "pressed again");
        assert_eq!(m.press(&[0xb1, 20, 100]), None, "a knob turned further fires once");
        assert_eq!(m.press(&[0xf8]), None, "clock and other short messages are ignored");
        assert_eq!(m.press(&[0xe0, 0, 64]), None, "pitch bend is ignored");
    }

    #[test]
    fn learn_binds_the_next_press_and_mappings_fire() {
        let mut prefs = MidiPrefs::default();
        let mut m = Mapper { learning: Some(MidiTarget::Go), ..Mapper::default() };
        let note = MidiTrigger { kind: MidiKind::Note, channel: 1, number: 60 };
        assert_eq!(m.handle(&mut prefs, &NOTE_OFF_60), None, "a release does not learn");
        assert_eq!(m.handle(&mut prefs, &NOTE_ON_60), Some(MidiEvent::Learned(MidiTarget::Go, note)));
        assert_eq!(m.handle(&mut prefs, &NOTE_ON_60), Some(MidiEvent::Fire(MidiTarget::Go)));
        m.learning = Some(MidiTarget::Cue(2.5));
        m.handle(&mut prefs, &[0xb0, 7, 127]);
        assert_eq!(m.handle(&mut prefs, &[0xb0, 7, 0]), None);
        assert_eq!(m.handle(&mut prefs, &[0xb0, 7, 127]), Some(MidiEvent::Fire(MidiTarget::Cue(2.5))));
        // Learning a key that already does something moves it.
        m.learning = Some(MidiTarget::Back);
        m.handle(&mut prefs, &NOTE_ON_60);
        assert_eq!(prefs.trigger_of(MidiTarget::Go), None);
        assert_eq!(prefs.trigger_of(MidiTarget::Back), Some(note));
        assert_eq!(prefs.mappings.len(), 2);
        prefs.unmap(MidiTarget::Back);
        assert_eq!(m.handle(&mut prefs, &NOTE_ON_60), None);
        // Mappings are preferences: they round-trip through RON.
        let text = ron::to_string(&prefs).unwrap();
        assert_eq!(ron::from_str::<MidiPrefs>(&text).unwrap(), prefs);
        assert_eq!(note.label(), "Note 60 · ch 1");
    }

    #[test]
    fn unplugging_and_replugging_the_device() {
        let fake = Fake::default();
        let mut midi = Midi::with_ports(fake.clone());
        let mut prefs = MidiPrefs { device: Some("nanoPAD".into()), ..MidiPrefs::default() };
        prefs.map(MidiTarget::Go, MidiTrigger { kind: MidiKind::Note, channel: 1, number: 60 });
        assert!(midi.tick(&mut prefs, 0.0).is_empty());
        assert!(midi.status.contains("not connected"), "{}", midi.status);
        fake.plug("nanoPAD", true);
        midi.tick(&mut prefs, 1.0);
        assert_eq!(midi.connected(), None, "the next look is after two seconds");
        midi.tick(&mut prefs, 2.0);
        assert_eq!(midi.connected(), Some("nanoPAD"));
        fake.send(&NOTE_ON_60);
        assert_eq!(midi.tick(&mut prefs, 2.1), vec![MidiEvent::Fire(MidiTarget::Go)]);
        fake.plug("nanoPAD", false);
        midi.tick(&mut prefs, 2.2);
        assert_eq!(midi.connected(), None, "a closed stream is noticed straight away");
        assert!(midi.status.contains("unplugged"), "{}", midi.status);
        fake.plug("nanoPAD", true);
        midi.tick(&mut prefs, 4.3);
        assert_eq!(midi.connected(), Some("nanoPAD"), "back when it is plugged in again");
        assert_eq!(*fake.opens.lock().unwrap(), 2);
        fake.send(&NOTE_ON_60);
        assert_eq!(midi.tick(&mut prefs, 4.4).len(), 1);
        prefs.device = None;
        midi.tick(&mut prefs, 4.5);
        assert_eq!((midi.connected(), midi.status.as_str()), (None, "MIDI off"));
    }
}
