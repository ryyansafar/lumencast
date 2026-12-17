//! "Ignore the projection" on the whole editor (GPU, skips without one): switched on, the People
//! block and Health ask for the alignment, then for the light; `align-camera … light` shows the
//! patterns on the projector (every other projector black). `LUMENCAST_UI_SNAPSHOTS=1` writes
//! the `50` screenshot (the People block asking for the light).

use std::path::PathBuf;

use egui_kittest::Harness;
use lumencast_render::guides::Guide;

use crate::app::App;
use crate::projection_live::AwareState;
use crate::space_ui::SpaceTool;
use crate::ui_harness::*;
use crate::ui_people::people_harness;

/// The default camera aligned to P1 by four point pairs.
fn align(h: &mut Harness<'static, App>) {
    for (c, p) in [("0.1 0.1", "0 0"), ("0.9 0.1", "1 0"), ("0.9 0.9", "1 1"), ("0.1 0.9", "0 1")] {
        command(h, &format!("align-camera 1 default point {c} {p}"));
    }
    command(h, "align-camera 1 default solve");
}

fn health(h: &Harness<'static, App>) -> Vec<String> {
    h.state().projection.warnings()
}

#[test]
fn ignoring_the_projection_asks_for_the_alignment_then_the_light() {
    if !gpu_available() {
        return;
    }
    let mut h = people_harness("stand");
    command(&mut h, "add-projector");
    let reply = control(&mut h, "people-mask 1 ignore-projection on");
    assert!(reply.starts_with("ok "), "accepted: {reply}");
    assert!(reply.contains("needs the camera aligned first: align-camera 1 default start"), "{reply}");
    h.run_steps(2);
    assert_eq!(h.state().projection.state(1), AwareState::NotAligned);
    assert!(health(&h)[0].contains("needs the camera aligned first: align-camera 1 default start"), "{:?}", health(&h));
    align(&mut h);
    let reply = control(&mut h, "people-mask 1 ignore-projection on");
    assert!(
        reply.ends_with("\nIgnore the projection needs a light calibration first: align-camera 1 default light"),
        "{reply}"
    );
    h.run_steps(2);
    let status = control(&mut h, "status");
    assert!(
        status.contains("; ignore the projection P1 needs a light calibration first: align-camera 1 default light"),
        "{status}"
    );
    assert_eq!(h.state().projection.state(1), AwareState::NeedsLight);
    assert_eq!(health(&h)[0], "Ignore the projection needs a light calibration first: align-camera 1 default light");
    // Learning shows the patterns: black first on P1, and P2 black too.
    let light = lumencast_core::Command::parse("align-camera 1 default light").unwrap();
    let reply = h.state_mut().apply_live(&light).unwrap();
    assert!(reply.contains("black, white, red, green, blue and grey"), "{reply}");
    h.run_steps(2);
    let app = h.state();
    assert_eq!(app.projection.state(1), AwareState::Learning);
    let Some(SpaceTool::CameraAlign(w)) = &app.space.tool else { panic!("the Align window is open") };
    assert!(w.progress().starts_with("Learning the light: black (1 of 6)"), "{}", w.progress());
    let black = |id: u32| {
        app.engine.guides.get(&id).is_some_and(|g| {
            g.guides.iter().any(|x| matches!(x, Guide::Fill { color: [0, 0, 0, 255], points } if points.len() == 4))
        })
    };
    assert!(black(1) && black(2), "both projectors black");
    assert!(app.projection.warnings().is_empty(), "no warning while learning");
    // Without an alignment the command refuses.
    command(&mut h, "align-camera 1 default clear");
    h.state_mut().space.tool = None;
    let reply = h.state_mut().apply_live(&light);
    assert!(reply.unwrap_err().contains("align the camera to P1 first"));
}

#[test]
fn ui_snapshots_ignore_the_projection() {
    if std::env::var("LUMENCAST_UI_SNAPSHOTS").as_deref() != Ok("1") || !gpu_available() {
        return;
    }
    let mut h = people_harness("stand");
    command(&mut h, "pattern 1 plasma");
    command(&mut h, "people-mask 1 ignore-projection on");
    align(&mut h);
    h.state_mut().ui.chip_popover = Some(1);
    h.run_steps(8);
    let img = h.render().expect("render");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/screenshots");
    img.save(dir.join("50_ignore_the_projection.png")).unwrap();
    println!("wrote 50_ignore_the_projection.png");
}
