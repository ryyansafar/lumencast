//! Touch the dots on the whole editor (GPU, skips without one): simulated people touching the
//! wall, seen by a virtual camera at the projector's lens, give hand cursors on the projector
//! once a mapping exists, next to the big current target. `LUMENCAST_UI_SNAPSHOTS=1` writes the
//! `47` screenshot (the Align window in Touch mode) and `design/renders/touch_the_dots.png`
//! (what the projector shows).

use std::path::PathBuf;

use egui_kittest::Harness;
use glam::Vec2;
use lumencast_core::people_mask::{AlignPoint, CameraAlignment};

use crate::app::App;
use crate::camera_touch::HAND;
use crate::space_ui::SpaceTool;
use crate::ui_harness::*;
use crate::ui_people::people_harness;

const CAM: &str = "sim:At P1";

/// People touching the wall, a virtual camera at P1's lens, Touch the dots open on it.
fn touch_harness(saved: bool) -> Harness<'static, App> {
    let mut h = people_harness("touch");
    command(&mut h, "simulate at-projector 1");
    if saved {
        // At the lens the camera sees what the projector shows: an identity alignment.
        let mut a = CameraAlignment::new(1, Some(CAM.into()));
        a.points = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
            .map(|(x, y)| AlignPoint { camera: Vec2::new(x, y), projector: Vec2::new(x, y) })
            .to_vec();
        a.solve((1920, 1080)).unwrap();
        h.state_mut().st.project.space.alignments.push(a);
    }
    h.state_mut().start_touch_align(1, Some(CAM.into()), 9).unwrap();
    h.run_steps(10);
    h
}

fn hand_cursors(h: &Harness<'static, App>) -> usize {
    let app = h.state();
    let Some(SpaceTool::CameraAlign(w)) = &app.space.tool else { return 0 };
    w.guides()
        .iter()
        .filter(|g| matches!(g, lumencast_render::guides::Guide::Ring { color, .. } if *color == HAND))
        .count()
}

#[test]
fn hands_get_cursors_on_the_projector_only_with_a_mapping() {
    if !gpu_available() {
        return;
    }
    let h = touch_harness(false);
    let app = h.state();
    let Some(SpaceTool::CameraAlign(w)) = &app.space.tool else { panic!("the Align window is open") };
    let t = w.touch.as_ref().expect("Touch the dots");
    assert!(!t.hands.is_empty(), "the people touching the wall show their hands: {}", t.progress());
    assert_eq!(hand_cursors(&h), 0, "no mapping yet: cursors only in the camera picture");
    assert!(app.engine.guides.contains_key(&1), "the targets are on the projector");
    let h = touch_harness(true);
    assert!(hand_cursors(&h) >= 1, "a saved alignment: every hand gets a cursor");
}

#[test]
fn ui_snapshots_touch_the_dots() {
    if std::env::var("LUMENCAST_UI_SNAPSHOTS").as_deref() != Ok("1") || !gpu_available() {
        return;
    }
    let mut h = touch_harness(true);
    h.run_steps(4);
    let img = h.render().expect("render");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design");
    img.save(dir.join("screenshots/47_touch_the_dots.png")).unwrap();
    let app = h.state();
    let out = app.engine.output(1).expect("projector 1 renders");
    let rgba = lumencast_render::snapshot::read_rgba(&app.rs.device, &app.rs.queue, out).unwrap();
    lumencast_render::snapshot::write_png(&dir.join("renders/touch_the_dots.png"), out.size, &rgba).unwrap();
    println!("wrote 47_touch_the_dots.png and renders/touch_the_dots.png");
}
