//! How many cameras one machine can run: N engines, each on its own thread as one
//! `PoseWorker` per camera would be, all running flat out on a 1280x720 frame for a while.
//!
//! `cargo run --release -p lumencast-pose --example bench_cameras -- [rtmo-s|rtmo-t|movenet] [coreml|cpu] [MAX_N] [SECONDS] [THREADS]`
//!
//! THREADS = ONNX Runtime threads per engine (0 = its default, all cores).

use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use lumencast_pose::{find_model, PoseConfig, PoseEngine, PoseModel, Provider};

fn frame() -> (Vec<u8>, u32, u32) {
    let (w, h) = (1280u32, 720u32);
    let mut out = image::RgbaImage::from_pixel(w, h, image::Rgba([90, 90, 90, 255]));
    if let Some(img) = find_model("test/people-walking.jpg").ok().and_then(|p| image::open(p).ok()) {
        let img = image::imageops::resize(&img.to_rgba8(), 474, 720, image::imageops::FilterType::Triangle);
        image::imageops::overlay(&mut out, &img, 403, 0);
    }
    (out.into_raw(), w, h)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let model = match args.first().map(String::as_str) {
        Some("rtmo-t") => PoseModel::RtmoT,
        Some("movenet") => PoseModel::MoveNetMultiPose,
        _ => PoseModel::RtmoS,
    };
    let provider = if args.get(1).map(String::as_str) == Some("cpu") { Provider::Cpu } else { Provider::CoreMl };
    let max_n: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(4);
    let seconds: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(8);
    let threads: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
    let (rgba, w, h) = frame();
    let rgba = Arc::new(rgba);
    println!("{} on {provider:?}, {threads} threads per engine, {seconds} s per run", model.name());
    for n in 1..=max_n {
        let barrier = Arc::new(Barrier::new(n));
        let handles: Vec<_> = (0..n)
            .map(|_| {
                let (rgba, barrier) = (rgba.clone(), barrier.clone());
                std::thread::spawn(move || {
                    let cfg = PoseConfig { provider, threads, ..PoseConfig::with_model(model) };
                    let mut engine = PoseEngine::new(cfg).expect("load");
                    let mut out = Vec::new();
                    barrier.wait();
                    let (start, mut times) = (Instant::now(), Vec::new());
                    while start.elapsed() < Duration::from_secs(seconds) {
                        let t = Instant::now();
                        engine.detect_into(&rgba, w, h, &mut out).expect("detect");
                        times.push(t.elapsed().as_secs_f32() * 1000.0);
                    }
                    let fps = times.len() as f32 / start.elapsed().as_secs_f32();
                    times.sort_by(f32::total_cmp);
                    (fps, times[times.len() / 2], times[times.len() * 95 / 100])
                })
            })
            .collect();
        let results: Vec<(f32, f32, f32)> = handles.into_iter().map(|h| h.join().expect("thread")).collect();
        let min_fps = results.iter().map(|r| r.0).fold(f32::MAX, f32::min);
        let total: f32 = results.iter().map(|r| r.0).sum();
        let median = results.iter().map(|r| r.1).fold(0.0, f32::max);
        let p95 = results.iter().map(|r| r.2).fold(0.0, f32::max);
        println!(
            "{n} camera(s): {min_fps:5.1} fps each (slowest), {total:5.1} fps total, worst median {median:5.1} ms, worst p95 {p95:5.1} ms"
        );
    }
}
