//! Plays a file for 10 seconds the way the renderer would (asking for a frame 60 times a
//! second) and prints what the player reports once a second.
//!
//!     cargo run --release -p lumencast-video --example play_video -- <file> [speed] [loop|once|pingpong]

use std::thread;
use std::time::{Duration, Instant};

use lumencast_video::{LoopMode, VideoOptions, VideoPlayer};

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: play_video <file> [speed] [loop|once|pingpong]");
        std::process::exit(2);
    };
    let speed = args.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let loop_mode = match args.next().as_deref() {
        Some("once") => LoopMode::Once,
        Some("pingpong") => LoopMode::PingPong,
        _ => LoopMode::Loop,
    };
    let opened = Instant::now();
    let player = match VideoPlayer::open(&path, VideoOptions { loop_mode, speed, ..Default::default() }) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let info = player.info();
    println!(
        "{}: {}x{} {} at {:.2} fps, {:.2} s, rotation {}° (opened in {:.1} ms)",
        info.path.display(),
        info.width,
        info.height,
        info.codec,
        info.fps,
        info.duration.as_secs_f64(),
        info.rotation,
        opened.elapsed().as_secs_f64() * 1e3
    );
    let start = Instant::now();
    let mut first = None;
    let mut next_report = Duration::from_secs(1);
    while start.elapsed() < Duration::from_secs(10) {
        let frame = player.latest_frame();
        if first.is_none() && frame.is_some() {
            first = Some(start.elapsed());
            println!("first frame after {:.1} ms", start.elapsed().as_secs_f64() * 1e3);
        }
        if start.elapsed() >= next_report {
            next_report += Duration::from_secs(1);
            let s = player.stats();
            println!(
                "{:4.1} s  {:?}  position {:6.3} s  frame {:6.3} s #{:<5}  decode {:.2} ms  copy {:.2} ms  dropped {}",
                start.elapsed().as_secs_f64(),
                player.status(),
                player.position().as_secs_f64(),
                frame.as_ref().map_or(-1.0, |f| f.pts.as_secs_f64()),
                frame.as_ref().map_or(0, |f| f.counter),
                s.decode_ms,
                s.convert_ms,
                s.dropped,
            );
        }
        thread::sleep(Duration::from_millis(16));
    }
}
