//! Runs pose tracking on the default camera for 10 seconds and prints who it sees.
//!
//! `cargo run --release -p lumencast-pose --example live_pose -- [SECONDS] [rtmo-s|rtmo-t|movenet]`
//!
//! Needs camera access. It never asks for it: if this terminal app has not been granted the
//! camera (System Settings > Privacy & Security > Camera), it says so and stops. Grant access
//! by running Lumencast's own camera test once, or the app bundle.

use std::time::{Duration, Instant};

use lumencast_camera::{list_devices, permission, Camera, Permission, Status};
use lumencast_pose::{PoseConfig, PoseFrame, PoseModel, PoseWorker, TrackerConfig, WorkerStatus};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds = args.first().and_then(|s| s.parse().ok()).unwrap_or(10u64);
    let model = match args.get(1).map(String::as_str) {
        Some("rtmo-t") => PoseModel::RtmoT,
        Some("movenet") => PoseModel::MoveNetMultiPose,
        _ => PoseModel::RtmoS,
    };
    match list_devices() {
        Ok(d) if d.is_empty() => return println!("skipping: no camera connected"),
        Ok(d) => println!("cameras: {}", d.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join(", ")),
        Err(e) => return println!("skipping: {e}"),
    }
    if permission() != Permission::Granted {
        return println!("skipping: camera access is not granted to this app ({:?})", permission());
    }

    let camera = Camera::start(None);
    let worker = PoseWorker::start(camera.name(), PoseConfig::with_model(model), TrackerConfig::default());
    let start = Instant::now();
    let (mut last_frame, mut last_result, mut results, mut last_print) = (0, 0, 0u32, Instant::now());
    while start.elapsed() < Duration::from_secs(seconds) {
        match camera.status() {
            Status::NoPermission => return println!("skipping: camera access was refused"),
            Status::Error(e) => return println!("camera error: {e}"),
            _ => {}
        }
        if let WorkerStatus::Error(e) = worker.status() {
            return println!("pose error: {e}");
        }
        if let Some(f) = camera.latest_frame().filter(|f| f.counter != last_frame) {
            last_frame = f.counter;
            worker.submit(PoseFrame {
                width: f.width,
                height: f.height,
                rgba: f.rgba.clone(),
                counter: f.counter,
                timestamp: f.timestamp,
            });
        }
        if let Some(r) = worker.latest().filter(|r| r.frame != last_result) {
            last_result = r.frame;
            results += 1;
            if last_print.elapsed() > Duration::from_millis(500) {
                last_print = Instant::now();
                let who: Vec<String> = r
                    .people
                    .iter()
                    .map(|p| {
                        let head = p.pose.head_point().map_or("-".into(), |k| format!("{:.2},{:.2}", k.x, k.y));
                        let feet = p.pose.feet_point().map_or("-".into(), |k| format!("{:.2},{:.2}", k.x, k.y));
                        format!("#{} head {head} feet {feet}", p.id)
                    })
                    .collect();
                println!(
                    "frame {:5} {}x{} {:5.1} ms, {:4.1} pose fps, {} dropped | {}",
                    r.frame,
                    r.width,
                    r.height,
                    r.inference_ms,
                    results as f32 / start.elapsed().as_secs_f32(),
                    r.dropped,
                    if who.is_empty() { "nobody".into() } else { who.join("  ") }
                );
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    println!(
        "{results} pose results in {seconds} s ({:.1} fps); camera {:?}; worker {:?}",
        results as f32 / seconds as f32,
        camera.status(),
        worker.status()
    );
}
