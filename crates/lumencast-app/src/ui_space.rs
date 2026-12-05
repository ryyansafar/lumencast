//! The scan and calibration tools in the whole editor (headless, GPU): a generated GLB scan is
//! imported and aligned by clicking it in the Room view, a projector is calibrated against
//! where a "true" projector's dots land, and a camera is calibrated from floor marks and from
//! matched points. With `LUMENCAST_UI_SNAPSHOTS=1` the screens are saved to design/screenshots.

use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use glam::{Vec2, Vec3};
use lumencast_core::space::{self as sp, room_from_world, world_from_room, CameraCalibration, CameraPoint, Pose};
use lumencast_core::{Placement, Project};
use lumencast_render::projector_model::ProjectorModel;
use lumencast_render::scan_fixture::{room_point, write_room_glb};

use crate::actions::Action;
use crate::app::{App, Regions};
use crate::calib_wizard::ProjectorTap;
use crate::camera_wizard::{CameraWizard, Method, Picture};
use crate::room::RoomPick;
use crate::space_ui::SpaceTool;
use crate::state::View;
use crate::tap_source::{TapBody, TapSource};
use crate::ui_harness::*;

fn snapshot(h: &mut Harness<'static, App>, name: &str) {
    if std::env::var("LUMENCAST_UI_SNAPSHOTS").as_deref() != Ok("1") {
        return;
    }
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/screenshots");
    std::fs::create_dir_all(&dir).unwrap();
    let img = h.render().unwrap_or_else(|e| panic!("rendering {name}: {e}"));
    img.save(dir.join(name)).unwrap();
    println!("wrote {name}");
}

fn save_projector(h: &Harness<'static, App>, name: &str) {
    if std::env::var("LUMENCAST_UI_SNAPSHOTS").as_deref() != Ok("1") {
        return;
    }
    let app = h.state();
    let out = app.engine.output(app.st.projector).expect("rendered");
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/screenshots").join(name);
    lumencast_render::snapshot::save_png(&app.rs.device, &app.rs.queue, out, &path).unwrap();
}

/// The screen position of a world point in the Room view.
fn on_screen(h: &Harness<'static, App>, world: Vec3) -> egui::Pos2 {
    let stage = Regions::new(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(WIDTH, HEIGHT))).stage;
    let uv = h.state().engine.playground.world_to_view(world).expect("in front of the room camera");
    let p = stage.min + egui::vec2(uv.x * stage.width(), uv.y * stage.height());
    assert!(stage.contains(p) && p.x < WIDTH - 420.0, "{world} is at {p:?}, off the free part of the stage");
    p
}

fn temp_scan() -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("lumencast-ui-scan-{}.glb", std::process::id()));
    write_room_glb(&path).unwrap();
    path
}

#[test]
fn a_scan_is_imported_and_aligned_by_clicking_it() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let path = temp_scan();
    let mut h = harness(false, false);
    close_output_windows(&mut h);
    // Nothing selected, so the Room view's panel shows the scan & calibration section.
    h.state_mut().st.select_surface(None);
    h.state_mut().import_scan(&path);
    h.run_steps(4);
    {
        let app = h.state();
        assert_eq!(app.st.view, View::Room);
        assert!(app.engine.playground.scan_visible(), "{}", app.engine.playground.scan_status);
        assert!(matches!(app.space.tool, Some(SpaceTool::Align(_))), "the alignment opens by itself");
        let lowest = app.engine.playground.world_from_scan().transform_point3(room_point(Vec3::new(1.0, 0.0, 1.0)));
        assert!(lowest.y.abs() < 1e-3, "placed on the floor before aligning: {lowest}");
    }
    snapshot(&mut h, "29_scan_imported.png");
    // Three floor clicks, then two along the bottom of the main wall (right end first), then
    // the wall's top-left and a point along its top edge.
    let clicks = [
        room_point(Vec3::new(1.0, 0.0, 1.0)),
        room_point(Vec3::new(2.6, 0.0, 0.8)),
        room_point(Vec3::new(1.6, 0.0, 2.2)),
        room_point(Vec3::new(2.4, 0.02, 0.0)),
        room_point(Vec3::new(0.6, 0.02, 0.0)),
    ];
    for c in clicks {
        let world = h.state().engine.playground.world_from_scan().transform_point3(c);
        click(&h, on_screen(&h, world));
        h.run_steps(3);
    }
    for room in [Vec3::new(0.3, 2.5, 0.0), Vec3::new(1.6, 2.5, 0.0)] {
        click(&h, on_screen(&h, world_from_room(room)));
        h.run_steps(3);
    }
    h.run_steps(2);
    let app = h.state();
    let scan = app.st.project.space.scan.as_ref().unwrap();
    assert!(scan.align.is_some(), "aligned");
    let m = scan.room_from_scan();
    for room in [Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0), Vec3::new(2.0, 2.0, 0.0), Vec3::new(1.0, 0.0, 2.5)] {
        // The wall's left click (0.6 m along it) becomes the origin.
        let want = room - Vec3::new(0.6, 0.0, 0.0);
        let got = m.transform_point3(room_point(room));
        assert!(got.distance(want) < 0.03, "{room} came out at {got}, not {want}");
    }
    let wall = app.st.project.space.wall_size.expect("measured");
    assert!((wall.x - 1.3).abs() < 0.05 && (wall.y - 2.5).abs() < 0.05, "{wall}");
    assert!(app.st.can_undo());
    snapshot(&mut h, "29_scan_aligned.png");
    std::fs::remove_file(path).ok();
}

/// Where a projector with `truth` placement really sends each dot in the practice room.
fn landing(h: &Harness<'static, App>, truth: &Placement, uv: Vec2) -> Vec3 {
    let model = ProjectorModel { placement: truth, aspect: 16.0 / 9.0 };
    let (o, d) = model.image_ray(uv);
    h.state().engine.playground.hit(o, d).expect("the dot lands in the room")
}

#[test]
fn the_projector_wizard_moves_the_projector_to_where_its_dots_land() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = harness(false, false);
    close_output_windows(&mut h);
    h.state_mut().st.view = View::Room;
    let ctx = h.ctx.clone();
    h.state_mut().run_action(&ctx, Action::CalibrateProjector);
    h.run_steps(2);
    {
        let app = h.state_mut();
        let pid = app.st.projector;
        let p = app.st.current().clone();
        app.st.project.space.projectors.push(sp::ProjectorCalibration::start(&p, 8));
        if let Some(SpaceTool::Projector(w)) = &mut app.space.tool {
            w.started = true;
        }
        assert_eq!(pid, p.id);
    }
    h.run_steps(2);
    let truth = Placement {
        position: [0.25, 1.55, 2.4],
        yaw_deg: 3.0,
        pitch_deg: -9.0,
        throw_ratio: 1.3,
        lens_shift_v: 0.1,
        ..Placement::default()
    };
    let dots: Vec<Vec2> = h.state().st.project.space.projectors[0].dots.iter().map(|d| d.image).collect();
    for (i, uv) in dots.iter().enumerate() {
        let world = landing(&h, &truth, *uv);
        if i == 0 {
            // The first one by a real click in the Room view; the others straight to the tool.
            click(&h, on_screen(&h, world));
        } else {
            h.state_mut().space_room_pick(RoomPick { world, scan: None });
        }
        h.run_steps(2);
    }
    h.run_steps(2);
    let app = h.state();
    let cal = &app.st.project.space.projectors[0];
    assert_eq!(cal.measured(), 8);
    assert!(cal.pose.is_some(), "solved when the last dot was measured");
    assert!(cal.error_px.unwrap() < 8.0, "{:?}", cal.error_px);
    let got = &app.st.current().placement;
    assert!(Vec3::from(got.position).distance(Vec3::from(truth.position)) < 0.2, "{got:?}");
    assert!((got.yaw_deg - truth.yaw_deg).abs() < 1.5 && (got.pitch_deg - truth.pitch_deg).abs() < 1.5, "{got:?}");
    assert!((got.throw_ratio - truth.throw_ratio).abs() < 0.08, "{got:?}");
    // The projector shows the dots on black.
    let set = app.engine.guides.get(&app.st.projector).expect("the dots are projected");
    assert!(matches!(set.guides[0], lumencast_render::guides::Guide::Fill { .. }));
    snapshot(&mut h, "30_projector_calibration.png");
    save_projector(&h, "30_projector_dots.png");
}

/// A synthetic camera picture: a grey room with a brighter floor.
fn picture() -> Picture {
    let (w, h) = (640u32, 360u32);
    let rgba: Vec<u8> = (0..w * h)
        .flat_map(|i| {
            let (x, y) = (i % w, i / w);
            let v = if y > h / 2 { 90 + (x / 16) as u8 } else { 60 + (y / 4) as u8 };
            [v, v, v.saturating_add(10), 255]
        })
        .collect();
    Picture { width: w, height: h, rgba: std::sync::Arc::new(rgba), counter: 1 }
}

/// A webcam on a table at the side of the room, looking down across the floor.
fn webcam() -> CameraCalibration {
    CameraCalibration {
        pose: Some(Pose::look_at(Vec3::new(3.6, 1.1, 4.2), Vec3::new(1.4, 0.0, 1.6))),
        ..CameraCalibration::new("FaceTime HD Camera", 640, 360)
    }
}

#[test]
fn a_webcam_is_calibrated_from_floor_marks_and_checked() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let truth = webcam();
    let mut h = harness(false, false);
    close_output_windows(&mut h);
    h.state_mut().st.view = View::Room;
    let mut w = CameraWizard::new(&Project::default(), "FaceTime HD Camera");
    assert!(w.mirror, "a built-in camera faces you: shown mirrored");
    w.test_picture = Some(picture());
    for m in &mut w.marks {
        m.1 = truth.project_floor(Vec3::new(m.0.x, 0.0, m.0.y));
    }
    h.state_mut().space.tool = Some(SpaceTool::Camera(Box::new(w)));
    h.run_steps(3);
    let solve = h.get_by_label("Solve");
    solve.click();
    h.run_steps(3);
    let app = h.state();
    let cal = app.st.project.space.camera("FaceTime HD Camera").expect("saved").clone();
    assert!(cal.floor_homography.is_some() && cal.error_px.unwrap() < 0.5, "{:?}", cal.error_px);
    let feet = Vec3::new(1.9, 0.0, 2.1);
    let got = cal.floor_point(truth.project(feet).unwrap()).unwrap();
    assert!(got.distance(feet) < 0.01, "{got}");
    assert!(cal.pose.is_some(), "the oblique floor view gives a pose too");
    snapshot(&mut h, "31_camera_floor_check.png");
}

#[test]
fn a_camera_is_calibrated_by_matching_points_to_the_room() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let truth = CameraCalibration {
        pose: Some(Pose::look_at(Vec3::new(1.6, 2.0, 4.8), Vec3::new(1.5, 0.8, 0.4))),
        ..CameraCalibration::new("USB Camera", 640, 360)
    };
    let mut h = harness(false, false);
    close_output_windows(&mut h);
    h.state_mut().st.view = View::Room;
    let mut w = CameraWizard::new(&Project::default(), "USB Camera");
    w.method = Method::Match;
    w.test_picture = Some(picture());
    let room = [
        Vec3::new(0.2, 0.3, 0.0),
        Vec3::new(2.8, 0.4, 0.0),
        Vec3::new(2.6, 2.2, 0.0),
        Vec3::new(0.4, 2.1, 0.0),
        Vec3::new(0.6, 0.0, 1.8),
        Vec3::new(2.4, 0.0, 2.2),
        Vec3::new(1.5, 0.0, 1.0),
        Vec3::new(1.4, 1.2, 0.0),
    ];
    // The first pair through the picture and a room click, the rest given directly.
    w.pending = truth.project(room[0]);
    w.pairs = room[1..].iter().map(|r| CameraPoint { image: truth.project(*r).unwrap(), room: *r }).collect();
    h.state_mut().space.tool = Some(SpaceTool::Camera(Box::new(w)));
    h.run_steps(2);
    assert!(h.state().space.wants_room_pick(), "waiting for the room point");
    h.state_mut().space_room_pick(RoomPick { world: world_from_room(room[0]), scan: None });
    h.run_steps(2);
    h.get_by_label("Solve").click();
    h.run_steps(3);
    let cal = h.state().st.project.space.camera("USB Camera").expect("saved").clone();
    let pose = cal.pose.expect("a full pose");
    assert!(pose.position.distance(truth.pose.unwrap().position) < 0.02, "{pose:?}");
    assert!(cal.error_px.unwrap() < 0.5);
    assert_eq!(cal.points.len(), 8);
    assert!(room_from_world(world_from_room(room[0])).distance(cal.points.last().unwrap().room) < 1e-5);
    snapshot(&mut h, "32_camera_matching.png");
}

#[test]
fn projector_dots_are_measured_by_touching_them_with_a_camera_watching() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let camera = CameraCalibration {
        pose: Some(Pose::look_at(Vec3::new(1.6, 2.0, 4.8), Vec3::new(1.5, 0.8, 0.4))),
        ..CameraCalibration::new("USB Camera", 640, 360)
    };
    let mut h = harness(false, false);
    close_output_windows(&mut h);
    h.state_mut().st.view = View::Room;
    h.state_mut().st.project.space.set_camera(camera.clone());
    let ctx = h.ctx.clone();
    h.state_mut().run_action(&ctx, Action::CalibrateProjector);
    h.run_steps(2);
    {
        let app = h.state_mut();
        let p = app.st.current().clone();
        app.st.project.space.projectors.push(sp::ProjectorCalibration::start(&p, 8));
        let Some(SpaceTool::Projector(w)) = &mut app.space.tool else { panic!("the wizard is open") };
        w.started = true;
        w.tap = Some(ProjectorTap { camera: "USB Camera".into(), source: TapSource::new(TapBody::Hand) });
    }
    h.run_steps(2);
    let truth = Placement { position: [0.0, 1.4, 2.2], pitch_deg: -6.0, throw_ratio: 1.2, ..Placement::default() };
    let dots: Vec<Vec2> = h.state().st.project.space.projectors[0].dots.iter().map(|d| d.image).collect();
    let mut wanted = Vec::new();
    for uv in &dots {
        let room = room_from_world(landing(&h, &truth, *uv));
        // The hand on the dot, as the camera sees it; Space takes it.
        let seen = camera.project(room).expect("the camera sees the dot");
        if let Some(SpaceTool::Projector(w)) = &mut h.state_mut().space.tool {
            w.tap.as_mut().unwrap().source.feed(&[(1, seen)]);
        }
        h.key_press(egui::Key::Space);
        h.run_steps(2);
        wanted.push(room);
    }
    let app = h.state();
    let cal = &app.st.project.space.projectors[0];
    assert_eq!(cal.measured(), 8, "every dot measured by a tap");
    for (d, want) in cal.dots.iter().zip(&wanted) {
        assert!(d.room.unwrap().distance(*want) < 0.01, "{:?} vs {want}", d.room);
    }
    assert!(cal.pose.is_some() && cal.error_px.unwrap() < 8.0, "solved: {:?}", cal.error_px);
    snapshot(&mut h, "30_projector_tap_mode.png");
}
