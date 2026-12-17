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
    save(&mut h, "39_cameras_panel.png");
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

/// Selects S1 and gives it `source` (a `source 1 ...` command tail).
fn show_source(h: &mut Harness<'static, App>, source: &str) {
    command(h, &format!("source 1 {source}"));
    let app = h.state_mut();
    app.st.select_surface(Some(1));
}

/// Runs `steps` frames, moving the simulation's clock on by `dt` each frame.
fn animate(h: &mut Harness<'static, App>, steps: usize, dt: f64) {
    for _ in 0..steps {
        let t = h.state().people.frozen_time.unwrap_or(0.0) + dt;
        h.state_mut().people.frozen_time = Some(t);
        h.run_steps(1);
    }
}

#[test]
fn the_look_shows_each_people_source_with_its_settings() {
    if !gpu_available() {
        return;
    }
    let mut h = people_harness("walk");
    // Painted labels are not in the accessibility tree; buttons, check boxes and combo boxes are.
    for (source, labels) in [
        ("silhouette liquid", &["People", "Echo trail", "Outline", "Mirror", "Flip", "Open Cameras panel"][..]),
        ("silhouette ripples", &["Bend the backdrop instead of drawing light"][..]),
        ("silhouette reveal", &["Cut-out: show it everywhere except the people"][..]),
        ("follow-spot", &["Mirror", "Open Cameras panel"][..]),
        ("footsteps", &["Mirror", "Open Cameras panel"][..]),
        ("drawing", &["Marker", "Spray", "Colour palette on the wall", "Clear drawing", "Save as PNG…"][..]),
    ] {
        show_source(&mut h, source);
        h.run_steps(3);
        let shown: Vec<String> = widget_rects(&h).into_iter().map(|(l, _)| l).collect();
        for label in labels {
            assert!(shown.iter().any(|l| l == label), "{source}: '{label}' is shown: {shown:?}");
        }
    }
    // Spray adds Spread and Drips; the palette adds its colour editors.
    show_source(&mut h, "drawing");
    command(&mut h, "fx 1 brush-style spray");
    command(&mut h, "fx 1 palette on");
    h.run_steps(3);
    let shown: Vec<String> = widget_rects(&h).into_iter().map(|(l, _)| l).collect();
    // Painted labels (Spread, Strip) are not in the accessibility tree; check the queryable
    // controls Spray and the palette add.
    for label in ["Let heavy paint drip", "Add colour", "Remove last", "Top"] {
        assert!(shown.iter().any(|l| l == label), "spray/palette: '{label}' is shown: {shown:?}");
    }
}

#[test]
fn ui_snapshots_people() {
    if !snapshots() || !gpu_available() {
        return;
    }
    let shots = [
        ("40_silhouette_liquid.png", "silhouette liquid", "walk", vec![]),
        ("41_silhouette_echoes.png", "silhouette echoes", "walk", vec!["silhouette 1 palette rainbow"]),
        ("42_follow_spot.png", "follow-spot", "stand", vec!["fx 1 size 0.6"]),
        ("43_footsteps.png", "footsteps", "walk", vec!["fx 1 spacing 0.45", "color 1 1 0.5 0.1"]),
        ("44_drawable_wall.png", "drawing", "touch", vec!["fx 1 brush 0.06"]),
    ];
    {
        let mut h = people_harness("mixed");
        h.state_mut().st.view = crate::state::View::Room;
        command(&mut h, "simulate on 4 mixed");
        animate(&mut h, 20, 1.0 / 30.0);
        save(&mut h, "45_room_simulated_people.png");
    }
    for (name, source, motion, extra) in shots {
        let mut h = people_harness(motion);
        show_source(&mut h, source);
        for line in extra {
            command(&mut h, line);
        }
        animate(&mut h, 90, 1.0 / 30.0);
        save(&mut h, name);
    }
    // The Look section of a spray-graffiti wall with the colour palette on.
    {
        let mut h = people_harness("touch");
        show_source(&mut h, "drawing");
        for line in ["fx 1 brush-style spray", "fx 1 spread 0.6", "fx 1 drips on", "fx 1 palette on"] {
            command(&mut h, line);
        }
        animate(&mut h, 20, 1.0 / 30.0);
        save(&mut h, "54_spray_graffiti.png");
    }
}

#[test]
fn two_cameras_on_the_same_people_count_each_person_once_in_the_room_and_events() {
    if !gpu_available() {
        return;
    }
    // "Cam 1 (SIM)" at the back of the room and "At P1 (SIM)" at the projector's lens, low,
    // so it cuts off the feet of people near it: the room (and events-out) still counts each
    // person once.
    for (n, motion) in [(4, "mixed"), (6, "mixed"), (4, "walk"), (6, "stand")] {
        let mut h = people_harness(motion);
        command(&mut h, "simulate at-projector 1");
        command(&mut h, &format!("simulate on {n} {motion}"));
        let mut counts = Vec::new();
        for _ in 0..12 {
            animate(&mut h, 1, 1.0 / 30.0);
            let app = h.state();
            let frame = app.people.frame();
            assert_eq!(frame.cameras.iter().filter(|c| c.simulated).count(), 2, "both virtual cameras");
            counts.push((frame.room.len(), crate::events_out::event_people(&app.st.project, frame).len()));
        }
        // Once the room tracker confirmed them (a few frames), every frame counts each once.
        for (room, events) in &counts[6..] {
            assert_eq!((*room, *events), (n, n), "{n} {motion} people: {counts:?}");
        }
    }
}
