//! Fake sensors for testing without hardware: a radar with up to three people walking about
//! (10 Hz, in its own frame, like the LD2450 firmware), a MediaPipe-style pose stream (30 fps,
//! COCO-17 keypoints), a ToF distance and an occasional touch, all as JSON lines over UDP.
//!
//! `cargo run -p lumencast-sensors --example simulate -- [--to 127.0.0.1:9100] [--seconds 30]`
//!
//! Watch it arrive with `cargo run -p lumencast-sensors --example listen` in another terminal.

use std::f32::consts::TAU;
use std::net::{SocketAddr, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use lumencast_sensors::protocol::{FrameSpace, Hello, PeopleMsg, PoseMsg, TouchMsg, ValueMsg, WirePerson, WirePose};
use lumencast_sensors::{KeypointLayout, Message};

struct Args {
    to: SocketAddr,
    seconds: Option<f32>,
}

fn args() -> Result<Args, String> {
    let mut a = Args { to: SocketAddr::from(([127, 0, 0, 1], lumencast_sensors::UDP_PORT)), seconds: None };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = || it.next().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--to" => a.to = value()?.parse().map_err(|e| format!("--to: {e}"))?,
            "--seconds" => a.seconds = Some(value()?.parse().map_err(|e| format!("--seconds: {e}"))?),
            "-h" | "--help" => return Err("usage: simulate [--to HOST:PORT] [--seconds N]".into()),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(a)
}

/// Where person `i` is at time `t` (seconds), in the radar's frame: x across, z ahead.
/// Person 3 leaves for a while every 20 s.
fn walker(i: usize, t: f32) -> Option<(f32, f32)> {
    let phase = i as f32 * 2.1;
    if i == 2 && (t % 20.0) > 14.0 {
        return None;
    }
    let (rx, rz, speed) = [(1.5, 0.8, 0.07), (0.8, 1.2, 0.05), (2.0, 0.5, 0.09)][i];
    let a = TAU * speed * t + phase;
    Some((rx * a.cos(), 2.5 + rz * a.sin()))
}

/// A standing person in a 640x480 picture, centred at `cx` pixels, swaying a little.
fn pose(id: u64, cx: f32, t: f32) -> WirePose {
    let sway = 8.0 * (t * 1.3 + id as f32).sin();
    let wave = 40.0 * (t * 3.0).sin();
    #[rustfmt::skip]
    let body: [(f32, f32); 17] = [
        (0.0, 90.0), (-6.0, 84.0), (6.0, 84.0), (-12.0, 88.0), (12.0, 88.0),
        (-30.0, 130.0), (30.0, 130.0), (-38.0, 190.0), (38.0, 190.0),
        (-40.0, 245.0), (60.0, 100.0 + wave),
        (-20.0, 250.0), (20.0, 250.0), (-22.0, 330.0), (22.0, 330.0), (-24.0, 410.0), (24.0, 410.0),
    ];
    let keypoints = body.iter().map(|&(x, y)| vec![cx + x + sway, y, 0.9]).collect();
    WirePose { id, keypoints, layout: KeypointLayout::Coco17 }
}

fn main() {
    let args = match args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let socket = UdpSocket::bind("0.0.0.0:0").expect("a UDP socket");
    let send = |m: &Message| {
        if let Err(e) = socket.send_to(m.to_json().as_bytes(), args.to) {
            eprintln!("send to {}: {e}", args.to);
        }
    };
    println!("simulating radar-sim, pose-sim and node-sim -> udp {}", args.to);
    let start = Instant::now();
    let tick = Duration::from_millis(1000 / 30);
    let (mut frame, mut sent, mut last_report) = (0u64, 0u64, Instant::now());
    loop {
        let t = start.elapsed().as_secs_f32();
        if args.seconds.is_some_and(|s| t >= s) {
            break;
        }
        frame += 1;
        if frame % 60 == 1 {
            for (device, kind, caps) in [
                ("radar-sim", "ld2450-sim", vec!["people"]),
                ("pose-sim", "mediapipe-sim", vec!["pose"]),
                ("node-sim", "sensor-node-sim", vec!["value:distance", "value:button", "touch"]),
            ] {
                send(&Message::Hello(Hello {
                    device: device.into(),
                    kind: Some(kind.into()),
                    fw: Some(env!("CARGO_PKG_VERSION").into()),
                    caps: caps.into_iter().map(String::from).collect(),
                    url: None,
                }));
                sent += 1;
            }
        }
        if frame.is_multiple_of(3) {
            let people = (0..3)
                .filter_map(|i| walker(i, t).map(|(x, z)| WirePerson { id: i as u64 + 1, x, z, ..Default::default() }))
                .collect();
            send(&Message::People(PeopleMsg {
                device: "radar-sim".into(),
                frame: Some(frame / 3),
                t: Some(f64::from(t)),
                frame_space: FrameSpace::Device,
                people,
            }));
            sent += 1;
        }
        send(&Message::Pose(PoseMsg {
            camera: "pose-sim".into(),
            width: 640,
            height: 480,
            frame: Some(frame),
            t: Some(f64::from(t)),
            people: vec![pose(1, 220.0 + 60.0 * (t * 0.3).sin(), t), pose(2, 460.0, t)],
        }));
        sent += 1;
        if frame.is_multiple_of(2) {
            let distance = 1.2 + 0.6 * (t * 0.5).sin();
            send(&Message::Value(ValueMsg {
                device: Some("node-sim".into()),
                name: "distance".into(),
                value: distance,
            }));
            sent += 1;
        }
        if frame.is_multiple_of(90) {
            let pressed = (frame / 90) % 2;
            send(&Message::Value(ValueMsg {
                device: Some("node-sim".into()),
                name: "button".into(),
                value: pressed as f32,
            }));
            let (u, v) = (0.5 + 0.3 * (t * 0.7).cos(), 0.5 + 0.3 * (t * 0.7).sin());
            send(&Message::Touch(TouchMsg {
                device: Some("node-sim".into()),
                surface: Some(0),
                u: Some(u),
                v: Some(v),
                ..Default::default()
            }));
            sent += 2;
        }
        if last_report.elapsed() >= Duration::from_secs(5) {
            println!("{t:6.1} s  {sent} messages sent");
            last_report = Instant::now();
        }
        let next = start + tick * frame as u32;
        thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    println!("done: {sent} messages");
}
