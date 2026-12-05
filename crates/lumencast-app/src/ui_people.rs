//! Headless UI tests of the people features: the Cameras panel with simulated people (a fake
//! camera) and the Look section with each people source. With `LUMENCAST_UI_SNAPSHOTS=1` they
//! also write screenshots to `design/screenshots/`.

use std::path::PathBuf;

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

use crate::app::App;
use crate::ui_harness::*;

fn snapshots() -> bool {
    std::env::var("LUMENCAST_UI_SNAPSHOTS").as_deref() == Ok("1")
}

fn save(h: &mut Harness<'static, App>, name: &str) {
    if !snapshots() {
        return;
    }
    let img = h.render().unwrap_or_else(|e| panic!("rendering {name} failed: {e}"));
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/screenshots");
    std::fs::create_dir_all(&dir).unwrap();
    img.save(dir.join(name)).unwrap();
    println!("wrote {name}");
}

/// The editor with simulated people standing in the room (frozen clock) and surface S1 on a
/// full-size quad.
pub fn people_harness(motion: &str) -> Harness<'static, App> {
    let mut h = harness(false, false);
    close_output_windows(&mut h);
    command(&mut h, &format!("simulate on 3 {motion}"));
    command(&mut h, "points 1 0 0 1 0 1 1 0 1");
    h.state_mut().people.frozen_time = Some(2.5);
    h
}

#[test]
fn the_cameras_panel_shows_a_fake_camera_with_its_people() {
    if !gpu_available() {
        return;
    }
    let mut h = people_harness("stand");
    h.state_mut().ui.cameras.open = true;
    h.state_mut().ui.cameras.overlays.mask = true;
    h.run_steps(4);
    let frame = h.state().people.frame().clone();
    let cam = frame.cameras.iter().find(|c| c.simulated).expect("a virtual camera");
    assert_eq!(cam.people.len(), 3, "three simulated people in view");
    assert!(cam.mask.is_some() && cam.calibration.is_some());
    assert!(!frame.room.is_empty(), "simulated people reach the room through the merger");
    assert!(frame.room.iter().all(|p| p.simulated), "and are marked as simulated");
    assert!(h.state().people.picture(&cam.key).is_some(), "the panel gets the virtual camera's picture");
    h.get_by_label("Simulate people");
    save(&mut h, "32_cameras_panel.png");
}

#[test]
fn simulated_people_never_reach_the_locked_show_unless_allowed() {
    if !gpu_available() {
        return;
    }
    let mut h = people_harness("walk");
    h.run_steps(2);
    assert!(!h.state().people.frame().cameras.is_empty());
    h.state_mut().st.view = crate::state::View::Show;
    h.run_steps(2);
    assert!(h.state().people.frame().cameras.iter().all(|c| !c.simulated), "no SIM in Show");
    h.state_mut().st.project.people.sim.allow_in_show = true;
    h.run_steps(2);
    assert!(h.state().people.frame().cameras.iter().any(|c| c.simulated), "explicitly allowed");
}
