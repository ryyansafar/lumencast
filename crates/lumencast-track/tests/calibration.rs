//! Camera to projector calibration.

use lumencast_track::{CameraToProjector, TrackError, Vec2};

fn camera() -> [Vec2; 4] {
    [Vec2::new(0.21, 0.08), Vec2::new(0.83, 0.17), Vec2::new(0.95, 0.88), Vec2::new(0.04, 0.97)]
}

fn projector() -> [Vec2; 4] {
    [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)]
}

fn close(a: Vec2, b: Vec2) -> bool {
    (a - b).abs().max_element() < 1e-6
}

#[test]
fn maps_the_calibration_points_both_ways() {
    let c = CameraToProjector::new(camera(), projector()).unwrap();
    for (cam, proj) in camera().into_iter().zip(projector()) {
        assert!(close(c.map(cam).unwrap(), proj), "{cam} -> {:?}", c.map(cam));
        assert!(close(c.unmap(proj).unwrap(), cam), "{proj} -> {:?}", c.unmap(proj));
    }
}

#[test]
fn round_trips_points_inside_and_matches_a_known_mapping() {
    let c = CameraToProjector::new(camera(), projector()).unwrap();
    for i in 0..=10 {
        for j in 0..=10 {
            let p = Vec2::new(i as f32 / 10.0, j as f32 / 10.0);
            assert!(close(c.map(c.unmap(p).unwrap()).unwrap(), p), "{p}");
        }
    }
    // An affine case with a known answer: projector = camera * 2 + (0.1, -0.2).
    let cam = projector().map(|p| p * 0.5);
    let proj = cam.map(|p| p * 2.0 + Vec2::new(0.1, -0.2));
    let affine = CameraToProjector::new(cam, proj).unwrap();
    assert!(close(affine.map(Vec2::new(0.3, 0.1)).unwrap(), Vec2::new(0.7, 0.0)));
    assert!(close(affine.unmap(Vec2::new(0.7, 0.0)).unwrap(), Vec2::new(0.3, 0.1)));
}

#[test]
fn points_beyond_the_horizon_map_to_none() {
    // A strong perspective: the camera's top edge converges.
    let cam = [Vec2::new(0.45, 0.4), Vec2::new(0.55, 0.4), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
    let c = CameraToProjector::new(cam, projector()).unwrap();
    assert!(c.map(Vec2::new(0.5, 0.7)).is_some());
    assert!(c.map(Vec2::new(0.5, 0.0)).is_none(), "{:?}", c.map(Vec2::new(0.5, 0.0)));
}

#[test]
fn serializes_as_points_and_rebuilds() {
    let c = CameraToProjector::new(camera(), projector()).unwrap();
    let text = ron::to_string(&c).unwrap();
    assert!(text.contains("camera") && text.contains("projector"), "{text}");
    let back: CameraToProjector = ron::from_str(&text).unwrap();
    assert_eq!(back, c);
    assert_eq!(back.camera_points(), camera());
    let p = Vec2::new(0.4, 0.6);
    assert_eq!(back.map(p), c.map(p));
}

#[test]
fn degenerate_points_are_rejected() {
    let line = [Vec2::new(0.0, 0.0), Vec2::new(0.5, 0.5), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
    assert!(matches!(CameraToProjector::new(line, projector()), Err(TrackError::InvalidCalibration(_))));
    assert!(CameraToProjector::new(projector(), line).is_err());
    let nan = [Vec2::NAN, Vec2::X, Vec2::ONE, Vec2::Y];
    assert!(CameraToProjector::new(nan, projector()).is_err());
    let text = "(camera: [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (0.0, 1.0)], projector: [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])";
    assert!(ron::from_str::<CameraToProjector>(text).is_err());
}
