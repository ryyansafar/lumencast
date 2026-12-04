//! Segments the default camera for a few seconds, prints the rate and the mask coverage, and
//! writes the last mask (and the camera picture) as PNGs.
//!
//! `cargo run --release -p lumencast-seg --example live_seg -- [SECONDS] [rvm|selfie|selfie-landscape|modnet] [--pose] [--out DIR]`
//!
//! `--pose` also runs pose detection (RTMO-t) on the same frames, as both would in the app.
//! Needs camera access. It never asks for it: if this terminal app has not been granted the
//! camera (System Settings > Privacy & Security > Camera), it says so and stops.

use std::time::{Duration, Instant};

use lumencast_camera::{list_devices, permission, Camera, Permission, Status};
use lumencast_pose::{PoseConfig, PoseModel, PoseWorker, TrackerConfig};
use lumencast_seg::{OutputSize, SegConfig, SegFrame, SegModel, SegWorker, WorkerStatus};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds = args.first().and_then(|s| s.parse().ok()).unwrap_or(10u64);
    let model = args.iter().find_map(|a| SegModel::from_id(a)).unwrap_or_default();
    let with_pose = args.iter().any(|a| a == "--pose");
    let out =
        args.iter().position(|a| a == "--out").and_then(|i| args.get(i + 1)).map_or("target/seg-live", String::as_str);
    match list_devices() {
        Ok(d) if d.is_empty() => return println!("skipping: no camera connected"),
        Ok(d) => println!("cameras: {}", d.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join(", ")),
        Err(e) => return println!("skipping: {e}"),
    }
    if permission() != Permission::Granted {
        return println!("skipping: camera access is not granted to this app ({:?})", permission());
    }

    let camera = Camera::start(None);
    let mut cfg = SegConfig::with_model(model);
    cfg.post.output = OutputSize::Camera;
    let seg = SegWorker::start(camera.name(), cfg);
    let pose = with_pose
        .then(|| PoseWorker::start(camera.name(), PoseConfig::with_model(PoseModel::RtmoT), TrackerConfig::default()));
    let start = Instant::now();
    let (mut last_frame, mut last_result, mut results, mut poses, mut last_pose) = (0, 0, 0u32, 0u32, 0);
    let mut last_print = Instant::now();
    let mut last_picture = None;
    while start.elapsed() < Duration::from_secs(seconds) {
        match camera.status() {
            Status::NoPermission => return println!("skipping: camera access was refused"),
            Status::Error(e) => return println!("camera error: {e}"),
            _ => {}
        }
        if let WorkerStatus::Error(e) = seg.status() {
            return println!("segmentation error: {e}");
        }
        if let Some(f) = camera.latest_frame().filter(|f| f.counter != last_frame) {
            last_frame = f.counter;
            let frame = SegFrame {
                width: f.width,
                height: f.height,
                rgba: f.rgba.clone(),
                counter: f.counter,
                timestamp: f.timestamp,
            };
            if let Some(p) = &pose {
                p.submit(frame.clone());
            }
            seg.submit(frame);
            last_picture = Some(f);
        }
        if let Some(r) = pose.as_ref().and_then(PoseWorker::latest).filter(|r| r.frame != last_pose) {
            last_pose = r.frame;
            poses += 1;
        }
        if let Some(r) = seg.latest().filter(|r| r.frame != last_result) {
            last_result = r.frame;
            results += 1;
            if last_print.elapsed() > Duration::from_millis(500) {
                last_print = Instant::now();
                let t = start.elapsed().as_secs_f32();
                println!(
                    "frame {:5} {}x{} {:5.1} ms, {:4.1} seg fps{}, coverage {:.3}, motion {:.3}, {} dropped",
                    r.frame,
                    r.width,
                    r.height,
                    r.inference_ms,
                    results as f32 / t,
                    if with_pose { format!(", {:4.1} pose fps", poses as f32 / t) } else { String::new() },
                    r.coverage,
                    r.motion.energy,
                    r.dropped
                );
            }
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    println!(
        "{results} masks in {seconds} s ({:.1} fps); camera {:?}; worker {:?}",
        results as f32 / seconds as f32,
        camera.status(),
        seg.status()
    );
    if let Some(r) = seg.latest() {
        match std::fs::create_dir_all(out) {
            Ok(()) => save(out, &r.mask, last_picture.as_deref()),
            Err(e) => println!("could not create {out}: {e}"),
        }
    }
}

fn save(out: &str, mask: &lumencast_seg::Mask, picture: Option<&lumencast_camera::Frame>) {
    let path = std::path::Path::new(out);
    if let Some(img) = image::GrayImage::from_raw(mask.width, mask.height, mask.alpha.clone()) {
        match img.save(path.join("mask.png")) {
            Ok(()) => println!("wrote {}", path.join("mask.png").display()),
            Err(e) => println!("could not write the mask: {e}"),
        }
    }
    if let Some(f) = picture {
        if let Some(img) = image::RgbaImage::from_raw(f.width, f.height, f.rgba.to_vec()) {
            let _ = img.save(path.join("camera.png"));
        }
    }
}
