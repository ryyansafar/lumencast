use super::*;
use crate::{Project, Shape};

fn camera() -> CameraCalibration {
    CameraCalibration {
        pose: Some(Pose::look_at(Vec3::new(1.5, 2.0, 5.0), Vec3::new(1.5, 1.0, 0.0))),
        ..CameraCalibration::new("test", 1280, 720)
    }
}

#[test]
fn project_and_ray_round_trip() {
    let cam = camera();
    for p in [Vec3::new(1.0, 1.5, 0.0), Vec3::new(2.2, 0.3, 1.0), Vec3::new(1.5, 1.0, 0.0)] {
        let uv = cam.project(p).expect("in view");
        let ray = cam.ray(uv).unwrap();
        let closest = ray.origin + ray.dir * (p - ray.origin).dot(ray.dir);
        assert!(closest.distance(p) < 1e-4, "{p:?} → {uv:?} → {closest:?}");
    }
    let centre = cam.project(Vec3::new(1.5, 1.0, 0.0)).unwrap();
    assert!(centre.distance(Vec2::splat(0.5)) < 1e-4, "look_at target is the image centre");
}

#[test]
fn image_up_is_room_up() {
    let cam = camera();
    let high = cam.project(Vec3::new(1.5, 1.8, 0.0)).unwrap();
    let low = cam.project(Vec3::new(1.5, 0.2, 0.0)).unwrap();
    assert!(high.y < low.y, "higher in the room is higher in the picture (smaller v)");
    let left = cam.project(Vec3::new(0.5, 1.0, 0.0)).unwrap();
    assert!(left.x < 0.5, "room left is image left");
}

#[test]
fn feet_on_the_floor_and_head_above_them() {
    let cam = camera();
    let feet = Vec3::new(2.0, 0.0, 2.0);
    let head = Vec3::new(2.0, 1.7, 2.0);
    let got_feet = cam.floor_point(cam.project(feet).unwrap()).unwrap();
    assert!(got_feet.distance(feet) < 1e-3);
    let got_head = cam.point_above(got_feet, cam.project(head).unwrap()).unwrap();
    assert!(got_head.distance(head) < 1e-3, "{got_head:?}");
}

#[test]
fn floor_homography_without_a_pose() {
    let cam = camera();
    let floor = [Vec2::new(0.5, 1.0), Vec2::new(2.5, 1.0), Vec2::new(2.5, 3.0), Vec2::new(0.5, 3.0)];
    let image = floor.map(|f| cam.project(Vec3::new(f.x, 0.0, f.y)).unwrap());
    let h_only = CameraCalibration { pose: None, floor_homography: floor_homography(&image, &floor), ..cam.clone() };
    let p = Vec3::new(1.7, 0.0, 2.4);
    let got = h_only.floor_point(cam.project(p).unwrap()).unwrap();
    assert!(got.distance(p) < 1e-3, "{got:?}");
    let back = h_only.project_floor(p).unwrap();
    assert!(back.distance(cam.project(p).unwrap()) < 1e-4, "the inverse homography puts it back");
}

#[test]
fn floor_homography_from_more_marks_with_noise() {
    let cam = camera();
    let floor: Vec<Vec2> = (0..9).map(|i| Vec2::new(0.4 + (i % 3) as f32, 0.8 + (i / 3) as f32)).collect();
    let jitter = |i: usize| Vec2::new(((i * 7) % 5) as f32 - 2.0, ((i * 3) % 5) as f32 - 2.0) * 0.0004;
    let image: Vec<Vec2> =
        floor.iter().enumerate().map(|(i, f)| cam.project(Vec3::new(f.x, 0.0, f.y)).unwrap() + jitter(i)).collect();
    let h = floor_homography_n(&image, &floor).unwrap();
    let only = CameraCalibration { pose: None, floor_homography: Some(h), ..cam.clone() };
    let p = Vec3::new(1.9, 0.0, 2.2);
    assert!(only.floor_point(cam.project(p).unwrap()).unwrap().distance(p) < 0.01);
    assert!(floor_homography_n(&image[..3], &floor[..3]).is_none(), "needs four marks");
}

#[test]
fn mirrored_cameras_flip_u() {
    let mut cam = camera();
    let p = Vec3::new(0.8, 1.2, 0.5);
    let uv = cam.project(p).unwrap();
    cam.mirrored = true;
    let flipped = cam.project(p).unwrap();
    assert!((flipped.x - (1.0 - uv.x)).abs() < 1e-5);
    assert!(cam.ray(flipped).unwrap().dir.distance(camera().ray(uv).unwrap().dir) < 1e-5);
}

#[test]
fn space_serde_round_trip_and_default() {
    let mut space = Space { cameras: vec![camera()], wall_size: Some(Vec2::new(3.0, 2.0)), ..Space::default() };
    space.cameras[0].points.push(CameraPoint { image: Vec2::new(0.2, 0.7), room: Vec3::new(1.0, 0.0, 2.0) });
    space.cameras[0].method = Some(CameraMethod::Floor);
    space.projectors.push(ProjectorCalibration::start(&Project::default().projectors[0], 8));
    space.scan = Some(ScanRef::new("room.glb".into()));
    space.anchors.push(SurfaceAnchor { surface: 1, points: vec![Vec3::ZERO, Vec3::X, Vec3::Y] });
    let text = ron::to_string(&space).unwrap();
    assert_eq!(ron::from_str::<Space>(&text).unwrap(), space);
    assert_eq!(ron::from_str::<Space>("()").unwrap(), Space::default());
    // A scan saved before the scale and the alignment clicks existed.
    let old: ScanRef = ron::from_str("(path: \"a.glb\", transform: (1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1))").unwrap();
    assert_eq!((old.scale, old.align), (1.0, None));
}

#[test]
fn room_and_world_frames_differ_by_the_room_origin_only() {
    for p in [Vec3::ZERO, Vec3::new(1.5, 1.6, 4.0), Vec3::new(-3.0, 2.0, 7.5)] {
        assert_eq!(room_from_world(world_from_room(p)), p);
    }
    assert_eq!(world_from_room(Vec3::ZERO).z, -3.0, "the main wall is the practice room's back wall");
    assert_eq!(world_from_room(Vec3::new(1.5, 0.0, 0.0)).x, 0.0, "a 3 m wall is centred in it");
}

/// Placements describe pinhole projectors exactly, in both directions.
#[test]
fn placements_and_pinholes_convert_both_ways() {
    let cases = [
        Placement::default(),
        Placement { yaw_deg: 25.0, pitch_deg: -12.0, roll_deg: 3.0, lens_shift_v: 0.42, ..Placement::default() },
        Placement {
            position: [1.0, 2.6, 4.0],
            yaw_deg: -40.0,
            pitch_deg: -30.0,
            lens_shift_h: -0.08,
            ..Placement::default()
        },
        Placement { throw_ratio: 0.45, pitch_deg: 20.0, roll_deg: -7.0, ..Placement::default() },
    ];
    for pl in cases {
        let (k, pose) = placement_pinhole(&pl, 1920, 1080);
        assert!((k.fx - pl.throw_ratio).abs() < 1e-6, "throw ratio is the normalised focal length");
        assert!((k.cy - (0.5 + pl.lens_shift_v)).abs() < 1e-6);
        let mut back = Placement { brightness: 0.7, ..Placement::default() };
        set_placement_from_pinhole(&mut back, &k, &pose);
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(Vec3::from(back.position).distance(Vec3::from(pl.position)) < 1e-4, "{back:?}");
        assert!(close(back.yaw_deg, pl.yaw_deg) && close(back.pitch_deg, pl.pitch_deg), "{back:?} vs {pl:?}");
        assert!(close(back.roll_deg, pl.roll_deg) && close(back.throw_ratio, pl.throw_ratio), "{back:?}");
        assert!(close(back.lens_shift_v, pl.lens_shift_v) && close(back.lens_shift_h, pl.lens_shift_h));
        assert_eq!(back.brightness, 0.7, "brightness is not part of the lens");
    }
}

/// The whole projector path: dots measured in the room, solved, and the placement moved to
/// where the projector really is.
#[test]
fn a_projector_calibration_moves_the_placement_to_the_truth() {
    let mut project = Project::default();
    let truth = Placement {
        position: world_from_room(Vec3::new(1.6, 1.8, 4.1)).to_array(),
        yaw_deg: -3.0,
        pitch_deg: -24.0,
        roll_deg: 1.0,
        throw_ratio: 1.35,
        lens_shift_v: 0.25,
        ..Placement::default()
    };
    let (k, pose) = placement_pinhole(&truth, 1920, 1080);
    let p = &project.projectors[0];
    let mut cal = ProjectorCalibration::start(p, 10);
    assert_eq!(cal.dots.len(), 10);
    // Each dot lands on the wall (z = 0) or the floor (y = 0), whichever its ray meets first.
    for d in &mut cal.dots {
        let dir = (pose.rotation * k.unproject(d.image)).normalize();
        let ray = Ray { origin: pose.position, dir };
        let hit = [ray.hit_wall(), ray.hit_floor()].into_iter().flatten().filter(|h| h.y >= 0.0 && h.z >= 0.0);
        d.room = hit.min_by(|a, b| a.distance(pose.position).total_cmp(&b.distance(pose.position)));
    }
    assert!(cal.dots.iter().all(|d| d.room.is_some()));
    let on_floor = cal.dots.iter().filter(|d| d.room.unwrap().y.abs() < 1e-4 && d.room.unwrap().z > 1e-3).count();
    assert!(on_floor >= 2, "some dots land on the floor, so the lens is measured ({on_floor})");
    let s = cal.solve(&project.projectors[0].placement).unwrap();
    assert_eq!(s.unknowns, calib::Unknowns::Lens);
    assert!(cal.error_px.unwrap() < 0.05);
    assert!(cal.dot_errors_px().iter().all(|e| e.unwrap() < 0.2));
    set_placement_from_pinhole(&mut project.projectors[0].placement, &cal.intrinsics, cal.pose.as_ref().unwrap());
    let got = &project.projectors[0].placement;
    assert!(Vec3::from(got.position).distance(Vec3::from(truth.position)) < 0.005, "{got:?}");
    assert!(
        (got.throw_ratio - truth.throw_ratio).abs() < 0.005 && (got.lens_shift_v - truth.lens_shift_v).abs() < 0.005
    );
    assert!((got.pitch_deg - truth.pitch_deg).abs() < 0.1 && (got.roll_deg - truth.roll_deg).abs() < 0.1);
}

#[test]
fn dots_spread_over_the_image_and_keep_off_masks() {
    let free = dot_layout(8, &[], 16.0 / 9.0);
    assert_eq!(free.len(), 8);
    let near = |c: Vec2| free.iter().map(|d| d.distance(c)).fold(f32::MAX, f32::min);
    for corner in [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y] {
        assert!(near(corner) < 0.15, "a dot near every corner ({corner})");
    }
    let mut closest = f32::MAX;
    for (i, a) in free.iter().enumerate() {
        for b in &free[i + 1..] {
            closest = closest.min(a.distance(*b));
        }
    }
    assert!(closest > 0.15, "no two dots crowd together ({closest})");
    assert!(free.windows(2).all(|w| (w[0].y, w[0].x) <= (w[1].y, w[1].x)), "numbered in reading order");
    let mask =
        Shape::Quad { corners: [Vec2::new(0.0, 0.5), Vec2::new(0.6, 0.5), Vec2::new(0.6, 1.0), Vec2::new(0.0, 1.0)] };
    let around = dot_layout(12, std::slice::from_ref(&mask), 16.0 / 9.0);
    assert_eq!(around.len(), 12);
    assert!(around.iter().all(|d| !mask.contains(*d)), "{around:?}");
    assert_eq!(dot_layout(40, &[], 1.0).len(), 12, "at most 12");
    assert_eq!(dot_layout(2, &[], 1.0).len(), 6, "at least 6");
}

#[test]
fn surfaces_drawn_on_the_scan_follow_the_projector() {
    let mut project = Project::default();
    let id = project.projectors[0].surfaces[0].id;
    let corners =
        [Vec3::new(0.5, 0.6, 0.0), Vec3::new(2.5, 0.6, 0.0), Vec3::new(2.5, 1.8, 0.0), Vec3::new(0.5, 1.8, 0.0)];
    project.space.anchors.push(SurfaceAnchor { surface: id, points: corners.to_vec() });
    assert_eq!(Space::sync_anchors(&mut project), vec![id]);
    let p = &project.projectors[0];
    let (k, pose) = placement_pinhole(&p.placement, p.width, p.height);
    for (uv, room) in project.surface(id).unwrap().shape.points().iter().zip(corners) {
        assert!(uv.distance(k.project(pose.to_device(room)).unwrap()) < 1e-5);
    }
    assert!(Space::sync_anchors(&mut project).is_empty(), "nothing moved");
    project.projectors[0].placement.position[0] += 0.3;
    assert_eq!(Space::sync_anchors(&mut project), vec![id], "the projector moved: the surface follows");
    project.remove_surface(id);
    Space::sync_anchors(&mut project);
    assert!(project.space.anchors.is_empty(), "anchors of deleted surfaces go");
}

#[test]
fn summary_lines_say_what_is_calibrated() {
    let mut space = Space { wall_size: Some(Vec2::new(3.2, 2.1)), ..Space::default() };
    space.scan = Some(ScanRef { scale: 0.01, ..ScanRef::new("scans/room.obj".into()) });
    let mut cam = camera();
    cam.method = Some(CameraMethod::MatchScan);
    cam.error_px = Some(1.24);
    space.cameras.push(cam);
    let text = space.summary().join("\n");
    assert!(text.contains("scan room.obj (not aligned yet, scale 0.01)"), "{text}");
    assert!(text.contains("main wall 3.20 x 2.10 m"), "{text}");
    assert!(text.contains("camera 'test': pose (matched to the scan, 0 points, 1.2 px rms)"), "{text}");
    assert!(Space::default().summary().is_empty());
}
