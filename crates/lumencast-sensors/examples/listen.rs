//! Prints what the sensor bus receives: every message (people and poses at most a few times a
//! second per device), a device table every 2 s, and the merged people. Handy with real ESP32s.
//!
//! `cargo run -p lumencast-sensors --example listen -- [--local] [--udp 9100] [--ws 9101] [--osc 9000]`
//!
//! `--local` listens on 127.0.0.1 only; without it, the whole network can send.

use std::collections::HashMap;
use std::thread;
use std::time::{Duration, Instant};

use lumencast_sensors::{BusConfig, DeviceStatus, Message, PeopleMerger, SensorBus};

fn args() -> Result<BusConfig, String> {
    let mut cfg = BusConfig::default();
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut port = || -> Result<u16, String> {
            it.next().ok_or(format!("{flag} needs a port"))?.parse().map_err(|e| format!("{flag}: {e}"))
        };
        match flag.as_str() {
            "--local" => cfg.only_this_computer = true,
            "--udp" => cfg.udp_port = port()?,
            "--ws" => cfg.websocket_port = Some(port()?).filter(|&p| p != 0),
            "--osc" => cfg.osc_port = Some(port()?).filter(|&p| p != 0),
            "-h" | "--help" => return Err("usage: listen [--local] [--udp PORT] [--ws PORT|0] [--osc PORT|0]".into()),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(cfg)
}

fn describe(m: &Message) -> String {
    match m {
        Message::Hello(h) => format!(
            "hello kind={} fw={} caps=[{}]{}",
            h.kind.as_deref().unwrap_or("?"),
            h.fw.as_deref().unwrap_or("?"),
            h.caps.join(", "),
            h.url.as_ref().map(|u| format!(" url={u}")).unwrap_or_default()
        ),
        Message::People(p) => {
            let people: Vec<String> = p.people.iter().map(|q| format!("#{} ({:.2}, {:.2})", q.id, q.x, q.z)).collect();
            format!(
                "people [{:?}] {}",
                p.frame_space,
                if people.is_empty() { "nobody".into() } else { people.join("  ") }
            )
        }
        Message::Pose(p) => format!("pose {}x{} {} people", p.width, p.height, p.people.len()),
        Message::Touch(t) => match (t.u, t.v) {
            (Some(u), Some(v)) => {
                format!("touch {:?} id {} surface {:?} uv ({u:.2}, {v:.2})", t.phase, t.id, t.surface)
            }
            _ => format!("touch {:?} id {} room ({:?}, {:?}, {:?})", t.phase, t.id, t.x, t.y, t.z),
        },
        Message::Value(v) => format!("value {} = {:.3}", v.name, v.value),
        Message::Cue(c) => format!("cue {:?} number {:?} on {:?}", c.action, c.number, c.on),
    }
}

fn main() {
    env_logger_lite();
    let cfg = match args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let bus = SensorBus::start(cfg);
    for l in bus.snapshot().listeners {
        match (l.bound, l.error) {
            (Some(addr), _) => println!("listening for {:?} on {addr}", l.transport),
            (None, e) => println!("NOT listening for {:?}: {}", l.transport, e.unwrap_or_default()),
        }
    }
    let mut merger = PeopleMerger::default();
    let mut throttle: HashMap<String, Instant> = HashMap::new();
    let start = Instant::now();
    let mut table = Instant::now();
    loop {
        thread::sleep(Duration::from_millis(16));
        for e in bus.take_events() {
            let frequent = matches!(e.message, Message::People(_) | Message::Pose(_));
            if frequent {
                let last = throttle.entry(e.device.clone()).or_insert(start);
                if e.received.duration_since(*last) < Duration::from_millis(250) {
                    continue;
                }
                *last = e.received;
            }
            println!(
                "{:8.3}  {:<16} {}",
                e.received.duration_since(start).as_secs_f32(),
                e.device,
                describe(&e.message)
            );
        }
        let snap = bus.snapshot();
        let people = merger.update(&snap.people, snap.taken).to_vec();
        if table.elapsed() >= Duration::from_secs(2) {
            table = Instant::now();
            println!("--- devices ---");
            for d in &snap.devices {
                let status = match &d.status {
                    DeviceStatus::Live => "LIVE".to_string(),
                    DeviceStatus::Silent => "silent".to_string(),
                    DeviceStatus::Error(e) => format!("ERROR {e}"),
                };
                println!(
                    "  {:<16} {:<14} {:<6} {:>6} ok {:>4} bad {:>4} limited  {}  [{}]",
                    d.name,
                    d.kind.as_deref().unwrap_or("-"),
                    d.transport.label(),
                    d.messages,
                    d.bad_messages,
                    d.rate_limited,
                    d.preview,
                    status
                );
            }
            let merged: Vec<String> = people
                .iter()
                .map(|p| format!("#{} ({:.2}, {:.2}) {:.0}%", p.id, p.feet.x, p.feet.z, p.confidence * 100.0))
                .collect();
            let primary = merger.primary_id().map(|id| format!("  primary #{id}")).unwrap_or_default();
            println!(
                "--- merged people: {}{primary}",
                if merged.is_empty() { "nobody".into() } else { merged.join("  ") }
            );
        }
    }
}

/// Bus warnings (a port in use, say) on stderr without pulling in a logger crate.
fn env_logger_lite() {
    struct Stderr;
    impl log::Log for Stderr {
        fn enabled(&self, m: &log::Metadata) -> bool {
            m.level() <= log::Level::Info
        }
        fn log(&self, r: &log::Record) {
            if self.enabled(r.metadata()) {
                eprintln!("[{}] {}", r.level(), r.args());
            }
        }
        fn flush(&self) {}
    }
    static LOGGER: Stderr = Stderr;
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}
