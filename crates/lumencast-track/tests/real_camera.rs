//! Tracks people in front of the first real camera for about 10 seconds and prints them.
//! Needs a camera and camera access, so it only runs when asked:
//!
//! `cargo test -p lumencast-track --test real_camera -- --ignored --nocapture`
//!
//! Step out of view for the first second (the empty scene is learned), then walk around.
//! On macOS the permission prompt is attributed to the terminal app.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use lumencast_camera::{list_devices, permission, request_permission, Camera, Permission, Status};
use lumencast_track::{PeopleTracker, TrackConfig};

#[test]
#[ignore = "needs a real camera and camera access"]
fn tracks_people_in_front_of_the_first_camera() {
    let devices = list_devices().expect("list cameras");
    assert!(!devices.is_empty(), "no camera connected");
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
            assert!(rx.recv_timeout(Duration::from_secs(120)).unwrap_or(false), "camera access was not granted");
        }
    }

    let camera = Camera::start(None);
    let mut tracker = PeopleTracker::new(TrackConfig::default()).unwrap();
    let (start, mut last, mut frames, mut busy) = (Instant::now(), 0, 0, Duration::ZERO);
    while start.elapsed() < Duration::from_secs(12) {
        match camera.status() {
            Status::NoPermission => panic!("no camera access"),
            Status::Error(e) => panic!("camera error: {e}"),
            _ => {}
        }
        let Some(f) = camera.latest_frame().filter(|f| f.counter != last) else {
            std::thread::sleep(Duration::from_millis(2));
            continue;
        };
        last = f.counter;
        let t0 = Instant::now();
        let out = tracker.process(&f.rgba, f.width, f.height, f.timestamp).expect("process");
        busy += t0.elapsed();
        frames += 1;
        let who: Vec<String> = out
            .people
            .iter()
            .map(|p| format!("#{} ({:.2}, {:.2}) {:.0}%", p.id, p.feet.x, p.feet.y, p.confidence * 100.0))
            .collect();
        println!(
            "frame {:4} {}x{} {}motion {:.3}  {}",
            out.frame,
            f.width,
            f.height,
            if out.learning { "learning  " } else { "" },
            out.motion_amount,
            who.join("  ")
        );
    }
    assert!(frames > 30, "only {frames} frames in 12 s (status {:?})", camera.status());
    println!("{frames} frames, {:.2} ms per frame", busy.as_secs_f64() * 1000.0 / frames as f64);
}
