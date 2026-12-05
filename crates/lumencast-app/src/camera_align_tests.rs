use std::sync::Arc;

use glam::{DVec2, Vec2};
use lumencast_core::people_mask::{apply, CameraAlignment};
use lumencast_core::Homography;

use super::*;

/// The true camera ← projector mapping of a webcam beside the projector: a slight perspective.
fn truth() -> Homography {
    let proj = [DVec2::new(0.0, 0.0), DVec2::new(1.0, 0.0), DVec2::new(1.0, 1.0), DVec2::new(0.0, 1.0)];
    let cam = [DVec2::new(0.12, 0.08), DVec2::new(0.86, 0.13), DVec2::new(0.9, 0.88), DVec2::new(0.1, 0.84)];
    Homography::from_points(&proj, &cam).unwrap()
}

/// What the webcam sees: a dim, slightly noisy room with the projected dot (if one is lit) as a
/// bright blob where the true mapping puts it. `mirror`: the camera delivers a mirror image.
fn camera_picture(w: &CameraAlign, counter: u64, mirror: bool) -> Picture {
    let (width, height) = (320u32, 180u32);
    let dot = (w.running && w.lit).then(|| w.targets.get(w.i).copied()).flatten();
    let at = dot.and_then(|d| truth().apply(d.as_dvec2())).map(|c| {
        let x = if mirror { 1.0 - c.x } else { c.x };
        (x * width as f64, c.y * height as f64)
    });
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let n = ((x * 7 + y * 13 + counter as u32 * 3) % 5) as f64;
            let mut v = 30.0 + n;
            if let Some((cx, cy)) = at {
                let d = ((x as f64 + 0.5 - cx).powi(2) + (y as f64 + 0.5 - cy).powi(2)).sqrt();
                v += 200.0 * (1.0 - (d / 4.0)).clamp(0.0, 1.0);
            }
            let v = v.min(255.0) as u8;
            rgba.extend_from_slice(&[v, v, v, 255]);
        }
    }
    Picture { width, height, rgba: Arc::new(rgba), counter }
}

fn run_dots(mirror: bool) -> (CameraAlign, Vec<AlignPoint>) {
    let mut w = CameraAlign::new(1, None);
    w.start_dots(0.0);
    let flip = move |uv: Vec2| if mirror { Vec2::new(1.0 - uv.x, uv.y) } else { uv };
    for frame in 1..400u64 {
        let now = frame as f64 / 30.0;
        let pic = camera_picture(&w, frame, mirror);
        if let Some(points) = w.step(now, Some(&pic), flip) {
            return (w, points);
        }
    }
    panic!("the dots never finished: {}", w.progress());
}

#[test]
fn dots_found_in_a_synthetic_camera_give_the_homography() {
    for mirror in [false, true] {
        let (w, points) = run_dots(mirror);
        assert_eq!(points.len(), 9, "every dot found (mirror {mirror}): {:?}", w.message);
        assert_eq!(w.progress(), "Found 9 of 9 dots");
        let mut a = CameraAlignment::new(1, None);
        a.points = points;
        let err = a.solve((1920, 1080)).unwrap();
        assert!(err < 3.0, "rms {err} px");
        // Camera (tracking picture) → projector agrees with the truth across the image.
        let m = a.matrix().unwrap();
        for uv in [DVec2::new(0.05, 0.1), DVec2::new(0.5, 0.5), DVec2::new(0.95, 0.9)] {
            let cam = truth().apply(uv).unwrap();
            let got = apply(&m, cam).unwrap();
            let px = ((got - uv) * DVec2::new(1920.0, 1080.0)).length();
            assert!(px < 6.0, "mirror {mirror}: {uv} off by {px:.1} px");
        }
    }
}

#[test]
fn the_sequence_waits_for_the_projector_and_shows_one_dot_at_a_time() {
    let mut w = CameraAlign::new(1, None);
    assert!(w.guides().is_empty(), "nothing before it starts");
    w.start_dots(0.0);
    assert_eq!(w.guides().len(), 1, "first a black frame only");
    let pic = camera_picture(&w, 1, false);
    assert!(w.step(0.1, Some(&pic), |uv| uv).is_none());
    assert!(!w.lit, "too early: waits for the projector and camera to settle");
    w.step(0.6, Some(&pic), |uv| uv);
    assert!(w.lit, "the black frame was taken");
    assert_eq!(w.guides().len(), 2, "black and one dot");
    w.step(0.7, Some(&pic), |uv| uv);
    assert_eq!(w.i, 0, "the same picture again is not a new one");
    assert!(w.progress().starts_with("Dot 1 of 9"));
}

#[test]
fn a_camera_that_sees_nothing_reports_it() {
    let mut w = CameraAlign::new(1, None);
    w.start_dots(0.0);
    let blank = |c: u64| Picture { width: 64, height: 36, rgba: Arc::new(vec![20; 64 * 36 * 4]), counter: c };
    let mut done = None;
    for frame in 1..400u64 {
        if let Some(p) = w.step(frame as f64 / 30.0, Some(&blank(frame)), |uv| uv) {
            done = Some(p);
            break;
        }
    }
    assert!(done.unwrap().is_empty());
    assert!(w.message.unwrap().1.contains("does not see the dot"));
}

#[test]
fn click_mode_shows_four_numbered_targets() {
    let mut w = CameraAlign::new(1, None);
    w.start_clicks();
    assert_eq!(w.progress(), "Click target 1 of 4 in the picture");
    let labels = w.guides().iter().filter(|g| matches!(g, Guide::Label { .. })).count();
    assert_eq!(labels, 4);
}
