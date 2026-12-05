use super::*;
use crate::space::{Intrinsics, Pose};

/// A projector 4 m from the wall and a camera right beside its lens (15 cm to the side, 5 cm
/// lower), both looking at the wall.
fn devices(camera_offset: Vec3) -> (ProjectorCalibration, CameraCalibration) {
    let at = Vec3::new(1.5, 1.4, 4.0);
    let target = Vec3::new(1.5, 1.2, 0.0);
    let projector = ProjectorCalibration {
        projector: 1,
        intrinsics: Intrinsics::from_hfov(1920, 1080, 40.0),
        pose: Some(Pose::look_at(at, target)),
        error_px: Some(0.0),
        dots: Vec::new(),
    };
    let mut camera = CameraCalibration::new("Webcam", 1280, 720);
    camera.intrinsics = Intrinsics::from_hfov(1280, 720, 65.0);
    camera.pose = Some(Pose::look_at(at + camera_offset, target + camera_offset * 0.2));
    (projector, camera)
}

/// Where a projector image point lands on the wall and how the camera sees it.
fn seen(p: &ProjectorCalibration, c: &CameraCalibration, uv: Vec2) -> Vec2 {
    let hit = p.ray(uv).unwrap().hit_wall().unwrap();
    camera_project(c, hit).unwrap()
}

fn noise(i: usize) -> Vec2 {
    let h = |k: usize| ((k.wrapping_mul(2654435761) >> 7) % 1000) as f32 / 1000.0 - 0.5;
    Vec2::new(h(2 * i + 1), h(2 * i + 7))
}

#[test]
fn dots_found_in_the_camera_give_the_projector_mapping() {
    let (p, c) = devices(Vec3::new(0.15, -0.05, 0.0));
    let mut a = CameraAlignment::new(1, None);
    for j in 0..3 {
        for i in 0..3 {
            let uv = Vec2::new(0.15 + 0.35 * i as f32, 0.15 + 0.35 * j as f32);
            // Half a camera pixel of detection noise.
            let cam = seen(&p, &c, uv) + noise(3 * j + i) / Vec2::new(1280.0, 720.0);
            a.points.push(AlignPoint { camera: cam, projector: uv });
        }
    }
    let err = a.solve((1920, 1080)).unwrap();
    assert!(err < 2.0, "rms {err} px");
    let m = mapping(&Space { alignments: vec![a.clone()], ..Space::default() }, 1, None, None, None).unwrap();
    assert!(matches!(m.source, MappingSource::Aligned { points: 9, .. }));
    for uv in [Vec2::new(0.05, 0.05), Vec2::new(0.5, 0.5), Vec2::new(0.93, 0.8)] {
        let got = m.to_projector(seen(&p, &c, uv)).unwrap();
        let px = (got - uv) * Vec2::new(1920.0, 1080.0);
        assert!(px.length() < 2.5, "{uv}: off by {px} px");
    }
    assert!(a.describe().contains("9 points"));
}

#[test]
fn too_few_or_collinear_points_are_refused() {
    let mut a = CameraAlignment::new(1, None);
    for i in 0..3 {
        let v = Vec2::splat(0.2 + 0.2 * i as f32);
        a.points.push(AlignPoint { camera: v, projector: v });
    }
    assert!(a.solve((1920, 1080)).unwrap_err().contains("at least 4"));
    a.points.push(AlignPoint { camera: Vec2::splat(0.9), projector: Vec2::splat(0.9) });
    assert!(a.solve((1920, 1080)).unwrap_err().contains("one line"));
    assert!(a.homography.is_none() && a.matrix().is_none());
}

#[test]
fn calibrations_give_the_mapping_at_the_people_depth() {
    // A camera 1 m to the side: parallax matters, so the plane must be where people are.
    let (p, c) = devices(Vec3::new(1.0, 0.0, 0.0));
    let depth = 2.0;
    let m = calibrated_mapping(&p, &c, depth).unwrap();
    assert_eq!(m.source, MappingSource::Calibrated { depth });
    for uv in [Vec2::new(0.2, 0.3), Vec2::new(0.7, 0.6)] {
        // A point of a person standing 2 m out from the wall, in the projector's light at uv.
        let point = p.ray(uv).unwrap().intersect_plane(Vec3::Z, depth).unwrap();
        let cam = camera_project(&c, point).unwrap();
        let got = m.to_projector(cam).unwrap();
        assert!(((got - uv) * Vec2::new(1920.0, 1080.0)).length() < 0.5, "{uv} -> {got}");
    }
    // The wall plane would be wrong for them by many pixels.
    let wall = calibrated_mapping(&p, &c, 0.0).unwrap();
    let point = p.ray(Vec2::splat(0.5)).unwrap().intersect_plane(Vec3::Z, depth).unwrap();
    let off = wall.to_projector(camera_project(&c, point).unwrap()).unwrap() - Vec2::splat(0.5);
    assert!((off * 1920.0).length() > 50.0, "{off}");
    // Without both calibrations: nothing.
    let mut bare = p.clone();
    bare.pose = None;
    assert!(calibrated_mapping(&bare, &c, 0.0).is_none());
}

#[test]
fn a_measured_alignment_wins_over_calibrations() {
    let (p, c) = devices(Vec3::new(0.1, 0.0, 0.0));
    let mut space = Space { projectors: vec![p], ..Space::default() };
    let m = mapping(&space, 1, Some("Webcam"), Some(&c), Some(1.5)).unwrap();
    assert_eq!(m.source, MappingSource::Calibrated { depth: 1.5 });
    assert!(m.source.describe().contains("1.5 m"));
    let mut a = CameraAlignment::new(1, Some("Webcam".into()));
    a.points = [(0.1, 0.1), (0.9, 0.1), (0.9, 0.9), (0.1, 0.9)]
        .iter()
        .map(|&(x, y)| AlignPoint { camera: Vec2::new(x, y), projector: Vec2::new(x, y) })
        .collect();
    a.solve((1920, 1080)).unwrap();
    space.alignments.push(a);
    let m = mapping(&space, 1, Some("Webcam"), Some(&c), Some(1.5)).unwrap();
    assert!(matches!(m.source, MappingSource::Aligned { points: 4, .. }));
    assert!(mapping(&space, 2, Some("Webcam"), Some(&c), None).is_none(), "another projector");
}

#[test]
fn the_default_camera_and_the_webcam_by_name_share_an_alignment() {
    let mut a = CameraAlignment::new(1, None);
    a.homography = Some(DMat3::IDENTITY.to_cols_array_2d());
    let space = Space { alignments: vec![a.clone()], ..Space::default() };
    assert!(alignment_for(&space, 1, None).is_some());
    assert!(alignment_for(&space, 1, Some("FaceTime HD Camera")).is_some(), "the only real camera alignment");
    assert!(alignment_for(&space, 1, Some("sim:Cam 1")).is_none(), "never for a virtual camera");
    let mut b = a.clone();
    b.camera = Some("USB Camera".into());
    let two = Space { alignments: vec![a, b], ..Space::default() };
    assert!(alignment_for(&two, 1, Some("FaceTime HD Camera")).is_none(), "ambiguous");
    assert_eq!(alignment_for(&two, 1, Some("USB Camera")).unwrap().camera.as_deref(), Some("USB Camera"));
}

#[test]
fn settings_check_describe_and_strength() {
    let mut m = PeopleMask::new(2);
    assert!(m.check().is_ok() && !m.enabled && m.grow == 40.0);
    assert_eq!(m.strength(), 1.0);
    m.mode = MaskMode::Dim;
    m.level = 0.25;
    assert!((m.strength() - 0.75).abs() < 1e-6);
    assert!(m.describe().contains("P2 people mask off") && m.describe().contains("dim to 0.25"));
    m.grow = 500.0;
    assert!(m.check().unwrap_err().contains("grow"));
}

#[test]
fn older_files_load_and_new_ones_round_trip() {
    use crate::people_setup::PeopleSetup;
    assert_eq!(ron::from_str::<Space>("(cameras: [], projectors: [])").unwrap().alignments, Vec::new());
    assert!(ron::from_str::<PeopleSetup>("(sensors: true)").unwrap().masks.is_empty());
    let mut setup = PeopleSetup::default();
    setup.masks.push(PeopleMask { enabled: true, camera: Some("Webcam".into()), ..PeopleMask::new(1) });
    let text = ron::to_string(&setup).unwrap();
    assert_eq!(ron::from_str::<PeopleSetup>(&text).unwrap(), setup);
    assert_eq!(ron::from_str::<PeopleMask>("(projector: 3, enabled: true)").unwrap().grow, 40.0, "defaults fill in");
    let mut space = Space::default();
    let mut a = CameraAlignment::new(1, None);
    a.points.push(AlignPoint { camera: Vec2::new(0.1, 0.2), projector: Vec2::new(0.3, 0.4) });
    space.alignments.push(a);
    let text = ron::to_string(&space).unwrap();
    assert_eq!(ron::from_str::<Space>(&text).unwrap(), space);
    assert!(!ron::to_string(&Space::default()).unwrap().contains("alignments"), "not written when empty");
}

#[test]
fn grow_converts_to_camera_cells() {
    // The projector image covers the camera picture exactly: a 1920 px wide image on a grid of
    // 213 x 120 cells is 0.111 cells per pixel.
    let k = cells_per_projector_px(&DMat3::IDENTITY, (1920, 1080), (213, 120));
    assert!((k - 0.111).abs() < 0.002, "{k}");
    // Covering half the picture: half as many cells per pixel.
    let half = DMat3::from_diagonal(DVec3::new(0.5, 0.5, 1.0));
    let k2 = cells_per_projector_px(&half, (1920, 1080), (213, 120));
    assert!((k2 - k / 2.0).abs() < 0.002, "{k2}");
}
