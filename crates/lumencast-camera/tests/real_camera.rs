//! Grabs about 60 pictures from the first real camera and prints frame rate, delay and noise.
//! Needs a camera and camera access, so it only runs when asked:
//!
//! `cargo test -p lumencast-camera --test real_camera -- --ignored --nocapture`
//!
//! On macOS the permission prompt is attributed to the terminal app; the test asks once and
//! waits up to two minutes for the answer. One picture is saved as a PNG for a colour check
//! (`LUMENCAST_CAMERA_PNG`, default: the system temp folder).

use std::sync::mpsc;
use std::time::{Duration, Instant};

use lumencast_camera::{list_devices, permission, request_permission, Camera, Permission, Status};

const FRAMES: usize = 60;

fn ensure_permission() {
    match permission() {
        Permission::Granted => {}
        Permission::Denied => {
            panic!("camera access is turned off for this terminal app: System Settings > Privacy & Security > Camera")
        }
        Permission::NotAsked => {
            println!("asking for camera access: answer the system prompt for your terminal app");
            let (tx, rx) = mpsc::channel();
            request_permission(move |granted| {
                let _ = tx.send(granted);
            });
            let granted = rx.recv_timeout(Duration::from_secs(120)).expect("no answer to the camera prompt in 2 min");
            assert!(granted, "camera access was refused");
        }
    }
}

fn stats(mut v: Vec<f64>) -> String {
    if v.is_empty() {
        return "n/a".into();
    }
    v.sort_by(f64::total_cmp);
    format!("min {:.1} / median {:.1} / max {:.1} ms", v[0], v[v.len() / 2], v[v.len() - 1])
}

#[test]
#[ignore = "needs a real camera and camera access"]
fn grabs_frames_from_the_first_camera() {
    let devices = list_devices().expect("list cameras");
    println!("cameras: {:?}", devices.iter().map(|d| d.name.as_str()).collect::<Vec<_>>());
    assert!(!devices.is_empty(), "no camera connected");
    ensure_permission();

    let start = Instant::now();
    let camera = Camera::start(None);
    let (mut seen, mut last, mut first_at) = (Vec::new(), 0, None);
    while seen.len() < FRAMES && start.elapsed() < Duration::from_secs(30) {
        match camera.status() {
            Status::NoPermission => panic!("no camera access"),
            Status::Error(e) => panic!("camera error: {e}"),
            _ => {}
        }
        if let Some(f) = camera.latest_frame().filter(|f| f.counter != last) {
            last = f.counter;
            first_at.get_or_insert(start.elapsed());
            seen.push((f.timestamp, f.capture_age, f.width, f.height, Instant::now()));
            if seen.len() == FRAMES / 2 {
                let path = std::env::var_os("LUMENCAST_CAMERA_PNG")
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| std::env::temp_dir().join("lumencast-camera-frame.png"));
                image::RgbaImage::from_raw(f.width, f.height, f.rgba.to_vec()).unwrap().save(&path).unwrap();
                println!("saved one picture to {}", path.display());
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(seen.len() >= FRAMES, "only {} pictures in 30 s (status {:?})", seen.len(), camera.status());

    let (t0, t1) = (seen[0].0, seen[seen.len() - 1].0);
    let fps = (seen.len() - 1) as f64 / t1.duration_since(t0).as_secs_f64();
    let ages: Vec<f64> = seen.iter().filter_map(|s| s.1).map(|a| a.as_secs_f64() * 1000.0).collect();
    let pickup: Vec<f64> = seen.iter().map(|s| s.4.duration_since(s.0).as_secs_f64() * 1000.0).collect();
    println!("device: {}  size: {}x{}", camera.name(), seen[0].2, seen[0].3);
    println!("first picture after {:.0} ms (open + warm-up)", first_at.unwrap().as_secs_f64() * 1000.0);
    println!("measured {fps:.1} fps over {} pictures; camera reports {:?}", seen.len(), camera.status());
    println!("sensor -> picture ready (capture age): {}", stats(ages));
    println!("picture ready -> seen by a 1 kHz poller: {}", stats(pickup));
    println!("movement energy {:.5} (raw), level at sensitivity 0.5: {:.2}", camera.movement(), camera.level(0.5));
    assert!(fps > 20.0, "only {fps:.1} fps");
    assert!(seen.iter().all(|s| s.2 > 0 && s.3 > 0));
}
