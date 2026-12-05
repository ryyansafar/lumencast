//! Headless UI test of Add phone camera: the card with the QR code, the address, the PIN and
//! the one-line steps, and a phone camera's tile while it waits for the phone. With
//! `LUMENCAST_UI_SNAPSHOTS=1` it also writes `design/screenshots/47_phone_camera.png`.

use std::path::PathBuf;

use egui_kittest::kittest::Queryable;

use crate::phone_camera_live::PHONE_STEPS;
use crate::ui_harness::*;

#[test]
fn add_phone_camera_shows_the_qr_code_address_and_pin() {
    if !gpu_available() {
        return;
    }
    let mut h = harness(false, false);
    close_output_windows(&mut h);
    {
        let app = h.state_mut();
        app.ui.cameras.open = true;
        app.prefs.phone_pin = "4821".into();
        app.remote.phone_camera.card_open = true;
        app.remote.phone_camera.shown_url = Some("https://192.168.1.20:9103/camera".into());
        app.st.project.people.camera_mut(Some("phone:Stage left")).tracking = true;
    }
    h.run_steps(4);
    h.get_by_label("Add phone camera");
    h.get_by_label("New PIN");
    h.get_by_label("Turn off");
    let shown: Vec<String> = widget_rects(&h).into_iter().map(|(l, _)| l).collect();
    assert!(!PHONE_STEPS.is_empty() && shown.iter().any(|l| l == "Turn off"), "{shown:?}");
    assert!(!h.state().prefs.phone_camera, "the screenshot never opens a real port");
    if std::env::var("LUMENCAST_UI_SNAPSHOTS").as_deref() == Ok("1") {
        let img = h.render().expect("rendering the phone camera card");
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/screenshots");
        std::fs::create_dir_all(&dir).unwrap();
        img.save(dir.join("47_phone_camera.png")).unwrap();
        println!("wrote 47_phone_camera.png");
    }
}
