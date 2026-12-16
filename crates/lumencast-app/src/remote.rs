//! Remote triggers for the cue list: OSC and WebSocket cue messages from the sensor bus, the
//! phone remote (its page in `phone.rs`, its buttons over the bus's WebSocket) and MIDI
//! (`midi.rs`). Everything is off until Settings ▸ Remote control or MIDI turns it on.
//!
//! Who may trigger: with **OSC and WebSocket cues** on, any cue message (show control desks on a
//! trusted network, no PIN). With only the **phone remote** on, a message must carry the PIN and
//! come from the local network; five wrong PINs from one address lock it out for a minute.

use std::collections::HashMap;
use std::net::IpAddr;
use std::path::Path;
use std::time::{Duration, Instant};

use lumencast_sensors::{BusConfig, CueAction, CueEvent, SensorBus, Transport};

use crate::midi::{Midi, MidiEvent, MidiTarget};
use crate::phone::{PhoneServer, PhoneState, PHONE_PORT};
use crate::prefs::Prefs;

/// What a remote asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trigger {
    Go,
    Back,
    Release,
    Jump(f32),
    /// Blackout on or off.
    Blackout(bool),
    /// Blackout on if off, off if on (a MIDI button).
    ToggleBlackout,
}

/// Wrong PINs from one address before it is locked out, and for how long.
pub const MAX_PIN_FAILS: u32 = 5;
pub const PIN_LOCKOUT: Duration = Duration::from_secs(60);
const MAX_TRACKED: usize = 256;

/// Why a PIN was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinError {
    Wrong,
    /// Too many wrong PINs from this address; try again in a minute.
    LockedOut,
}

/// Counts wrong PINs per address.
#[derive(Default)]
pub struct PinGuard {
    fails: HashMap<IpAddr, (u32, Instant)>,
}

impl PinGuard {
    /// Checks `pin` from `ip` against `expected`.
    pub fn check(&mut self, ip: IpAddr, pin: Option<&str>, expected: &str, now: Instant) -> Result<(), PinError> {
        if let Some((n, since)) = self.fails.get(&ip).copied() {
            if n >= MAX_PIN_FAILS {
                if now.saturating_duration_since(since) < PIN_LOCKOUT {
                    return Err(PinError::LockedOut);
                }
                self.fails.remove(&ip);
            }
        }
        if !expected.is_empty() && pin.is_some_and(|p| same(p, expected)) {
            self.fails.remove(&ip);
            return Ok(());
        }
        if self.fails.len() >= MAX_TRACKED && !self.fails.contains_key(&ip) {
            let oldest = self.fails.iter().min_by_key(|(_, (_, t))| *t).map(|(ip, _)| *ip);
            oldest.map(|o| self.fails.remove(&o));
        }
        let entry = self.fails.entry(ip).or_insert((0, now));
        entry.0 += 1;
        entry.1 = now;
        Err(PinError::Wrong)
    }
}

/// Compares in time independent of where the first difference is.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// A new random 4-digit PIN.
pub fn new_pin() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
    format!("{:04}", h.finish() % 10_000)
}

/// True for this computer and private networks (home and venue Wi-Fi, link-local), never the
/// internet.
pub fn is_local_network(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => {
            let first = v6.segments()[0];
            v6.is_loopback()
                || (first & 0xfe00) == 0xfc00
                || (first & 0xffc0) == 0xfe80
                || v6.to_ipv4_mapped().is_some_and(|v4| is_local_network(IpAddr::V4(v4)))
        }
    }
}

/// Decides whether a cue message from the bus may act, and what it asks for.
pub fn accept(ev: &CueEvent, prefs: &Prefs, guard: &mut PinGuard, now: Instant) -> Result<Trigger, String> {
    let trigger = match ev.cue.action {
        CueAction::Go => Trigger::Go,
        CueAction::Back => Trigger::Back,
        CueAction::Release => Trigger::Release,
        CueAction::Jump => Trigger::Jump(ev.cue.number.unwrap_or_default()),
        CueAction::Blackout => Trigger::Blackout(ev.cue.on.unwrap_or(false)),
    };
    if prefs.remote_cues {
        return Ok(trigger);
    }
    if !prefs.phone_remote {
        return Err("remote cues are off (Settings ▸ Remote control)".into());
    }
    let ip = ev.origin.addr.ip();
    if !is_local_network(ip) {
        return Err(format!("{ip} is not on the local network"));
    }
    match guard.check(ip, ev.cue.pin.as_deref(), &prefs.phone_pin, now) {
        Ok(()) => Ok(trigger),
        Err(PinError::Wrong) => Err(format!("wrong PIN from {ip}")),
        Err(PinError::LockedOut) => Err(format!("{ip} sent too many wrong PINs; locked out for a minute")),
    }
}

/// The remote listeners and the MIDI input.
#[derive(Default)]
pub struct Remote {
    bus: Option<SensorBus>,
    phone: Option<PhoneServer>,
    pub midi: Midi,
    guard: PinGuard,
    /// Why the phone remote could not start, if it could not.
    pub phone_error: Option<String>,
    /// The last trigger refused, for Settings.
    pub refused: Option<String>,
    /// The project listens for sensors (people from radars, phones and tools) on the bus.
    pub people_sensors: bool,
    /// Phones used as cameras (`phone_camera_live.rs`).
    pub phone_camera: crate::phone_camera_live::PhoneCamera,
}

impl Remote {
    /// Starts or stops the listeners to match the preferences. Makes a PIN on first use.
    pub fn sync(&mut self, prefs: &mut Prefs, data_dir: &Path) {
        if prefs.phone_remote && prefs.phone_pin.len() != 4 {
            prefs.phone_pin = new_pin();
            prefs.save(data_dir);
        }
        let want_bus = prefs.remote_cues || prefs.phone_remote || self.people_sensors;
        if want_bus != self.bus.is_some() {
            self.bus = want_bus.then(|| SensorBus::start(BusConfig::default()));
        }
        if prefs.phone_remote != self.phone.is_some() || (!prefs.phone_remote && self.phone_error.is_some()) {
            self.phone = None;
            self.phone_error = None;
            if prefs.phone_remote {
                match PhoneServer::start(PHONE_PORT, &prefs.phone_pin) {
                    Ok(server) => self.phone = Some(server),
                    Err(e) => {
                        self.phone_error = Some(e);
                        // Do not retry every frame: the next change in Settings tries again.
                        prefs.phone_remote = false;
                    }
                }
            }
        }
        if let Some(p) = &self.phone {
            p.set_pin(&prefs.phone_pin);
        }
    }

    /// The people the sensors on the bus report (empty when the bus is off).
    pub fn sensor_people(&self) -> Vec<lumencast_sensors::PeopleFrame> {
        if !self.people_sensors {
            return Vec::new();
        }
        self.bus.as_ref().map(|b| b.snapshot().people).unwrap_or_default()
    }

    /// Triggers received since the last frame, from the bus and MIDI. Learned MIDI keys are
    /// saved straight away.
    pub fn poll(&mut self, prefs: &mut Prefs, data_dir: &Path, now: f64) -> (Vec<Trigger>, Option<String>) {
        let mut out = Vec::new();
        let mut note = None;
        if let Some(bus) = &self.bus {
            let t = Instant::now();
            for ev in bus.take_cues() {
                match accept(&ev, prefs, &mut self.guard, t) {
                    Ok(trigger) => out.push(trigger),
                    Err(e) => {
                        log::info!("remote cue from {} ignored: {e}", ev.device);
                        self.refused = Some(e);
                    }
                }
            }
        }
        for ev in self.midi.tick(&mut prefs.midi, now) {
            match ev {
                MidiEvent::Fire(target) => out.push(match target {
                    MidiTarget::Go => Trigger::Go,
                    MidiTarget::Back => Trigger::Back,
                    MidiTarget::Release => Trigger::Release,
                    MidiTarget::Blackout => Trigger::ToggleBlackout,
                    MidiTarget::Cue(n) => Trigger::Jump(n),
                }),
                MidiEvent::Learned(target, trigger) => {
                    prefs.save(data_dir);
                    note = Some(format!("MIDI: {} now does {}", trigger.label(), target.label()));
                }
            }
        }
        (out, note)
    }

    /// Hands the phone page what to show.
    pub fn publish(&self, state: PhoneState) {
        if let Some(p) = &self.phone {
            p.publish(PhoneState { ws_port: self.websocket_port(), ..state });
        }
    }

    /// The bus's WebSocket port, while it runs.
    pub fn websocket_port(&self) -> u16 {
        self.bus.as_ref().and_then(|b| b.local_addr(Transport::WebSocket)).map_or(0, |a| a.port())
    }

    /// The port the bus's OSC input is listening on right now, or `None` when the bus is not
    /// running or its OSC input is off. Used to warn when events-out loops into our own input.
    pub fn osc_input_port(&self) -> Option<u16> {
        self.bus.as_ref().and_then(|b| b.local_addr(Transport::Osc)).map(|a| a.port())
    }

    /// What is listening, in words, e.g. `OSC 9000 · WebSocket 9101 · phone 9102`.
    pub fn listening(&self) -> Option<String> {
        let bus = self.bus.as_ref()?;
        let snap = bus.snapshot();
        let mut parts = Vec::new();
        for l in &snap.listeners {
            match (&l.bound, &l.error) {
                (Some(a), _) => parts.push(format!("{} {}", l.transport.label(), a.port())),
                (None, Some(e)) => parts.push(format!("{}: {e}", l.transport.label())),
                _ => {}
            }
        }
        if let Some(p) = &self.phone {
            parts.push(format!("phone page {}", p.addr.port()));
        }
        Some(parts.join(" · "))
    }

    pub fn phone_running(&self) -> bool {
        self.phone.is_some()
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, SocketAddr};

    use lumencast_sensors::{CueMsg, Origin};

    use super::*;

    fn event(ip: [u8; 4], msg: CueMsg) -> CueEvent {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::from(ip)), 5000);
        CueEvent {
            device: "phone".into(),
            origin: Origin::new(Transport::WebSocket, addr),
            cue: msg,
            received: Instant::now(),
        }
    }

    fn with_pin(action: CueAction, pin: &str) -> CueMsg {
        CueMsg { pin: Some(pin.into()), ..CueMsg::new(action) }
    }

    #[test]
    fn the_phone_remote_needs_the_pin_from_the_local_network() {
        let mut prefs = Prefs { phone_remote: true, phone_pin: "4821".into(), ..Prefs::default() };
        let mut guard = PinGuard::default();
        let now = Instant::now();
        let ok = event([192, 168, 1, 20], with_pin(CueAction::Go, "4821"));
        assert_eq!(accept(&ok, &prefs, &mut guard, now), Ok(Trigger::Go));
        let jump = CueMsg { number: Some(2.5), ..with_pin(CueAction::Jump, "4821") };
        assert_eq!(accept(&event([10, 0, 0, 7], jump), &prefs, &mut guard, now), Ok(Trigger::Jump(2.5)));
        let black = CueMsg { on: Some(true), ..with_pin(CueAction::Blackout, "4821") };
        assert_eq!(accept(&event([10, 0, 0, 7], black), &prefs, &mut guard, now), Ok(Trigger::Blackout(true)));
        assert!(accept(&event([192, 168, 1, 20], CueMsg::new(CueAction::Go)), &prefs, &mut guard, now).is_err());
        let wrong = event([192, 168, 1, 21], with_pin(CueAction::Go, "0000"));
        assert!(accept(&wrong, &prefs, &mut guard, now).unwrap_err().contains("wrong PIN"));
        let internet = event([8, 8, 8, 8], with_pin(CueAction::Go, "4821"));
        assert!(accept(&internet, &prefs, &mut guard, now).unwrap_err().contains("not on the local network"));
        // Show control desks: no PIN, when the operator allows them.
        prefs.phone_remote = false;
        assert!(accept(&ok, &prefs, &mut guard, now).unwrap_err().contains("off"));
        prefs.remote_cues = true;
        assert_eq!(
            accept(&event([8, 8, 4, 4], CueMsg::new(CueAction::Back)), &prefs, &mut guard, now),
            Ok(Trigger::Back)
        );
    }

    #[test]
    fn wrong_pins_lock_an_address_out_for_a_minute() {
        let mut guard = PinGuard::default();
        let ip: IpAddr = "192.168.1.9".parse().unwrap();
        let other: IpAddr = "192.168.1.10".parse().unwrap();
        let t0 = Instant::now();
        for _ in 0..MAX_PIN_FAILS {
            assert_eq!(guard.check(ip, Some("1111"), "4821", t0), Err(PinError::Wrong));
        }
        assert_eq!(guard.check(ip, Some("4821"), "4821", t0), Err(PinError::LockedOut), "even the right PIN");
        assert_eq!(guard.check(other, Some("4821"), "4821", t0), Ok(()), "other phones are fine");
        assert_eq!(guard.check(ip, Some("4821"), "4821", t0 + PIN_LOCKOUT), Ok(()));
        assert_eq!(guard.check(ip, None, "4821", t0), Err(PinError::Wrong));
        assert_eq!(guard.check(ip, Some(""), "", t0), Err(PinError::Wrong), "no PIN set: nothing gets in");
    }

    #[test]
    fn pins_and_networks() {
        let pin = new_pin();
        assert!(pin.len() == 4 && pin.bytes().all(|b| b.is_ascii_digit()), "{pin}");
        for ip in ["127.0.0.1", "10.1.2.3", "172.16.0.9", "192.168.0.2", "169.254.3.4", "::1", "fe80::1", "fd00::5"] {
            assert!(is_local_network(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "172.32.0.1", "2001:db8::1", "100.64.0.1"] {
            assert!(!is_local_network(ip.parse().unwrap()), "{ip}");
        }
        assert!(same("1234", "1234") && !same("1234", "1235") && !same("123", "1234"));
    }
}
