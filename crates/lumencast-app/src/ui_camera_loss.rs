//! Camera loss with "Don't light people" on (GPU, skips without one): when the camera
//! disappears, the mask must stay drawn (held, then fading) on the output — never re-light the
//! people at once — and `status` must say what is drawn. `LUMENCAST_PEOPLE_RENDERS=1` writes
//! the held / faded pair to `design/renders/`.

use std::path::PathBuf;

use egui_kittest::Harness;

use crate::app::App;
use crate::ui_harness::*;
use crate::ui_people_mask::{bodies, luma, mask_harness, output};

fn renders(name: &str, h: &Harness<'static, App>) {
    if std::env::var("LUMENCAST_PEOPLE_RENDERS").as_deref() != Ok("1") {
        return;
    }
    let (rgba, size) = output(h);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/renders");
    std::fs::create_dir_all(&dir).unwrap();
    lumencast_render::snapshot::write_png(&dir.join(name), size, &rgba).unwrap();
    println!("wrote {name}");
}

fn mask_line(status: &str) -> &str {
    status.split("; ").find(|l| l.starts_with("people mask P1")).unwrap_or("")
}

#[test]
fn a_lost_camera_holds_the_mask_on_the_output_then_fades_it() {
    if !gpu_available() {
        return;
    }
    let mut h = mask_harness();
    command(&mut h, "people-mask 1 on");
    h.run_steps(12);
    let spots = bodies(&h);
    assert!(spots.len() >= 6, "the people stand in the projector's light: {spots:?}");
    let (masked, size) = output(&h);
    assert!(spots.iter().all(|uv| luma(&masked, size, *uv) < 6), "the people are blacked out");
    let status = control(&mut h, "status");
    assert!(mask_line(&status).contains("working"), "{status}");

    // The camera disappears. Each harness step is 0.25 s.
    command(&mut h, "simulate off");
    h.run_steps(1);
    let (held, size) = output(&h);
    let dark = spots.iter().filter(|uv| luma(&held, size, **uv) < 6).count();
    assert_eq!(dark, spots.len(), "0.25 s after the camera went the people are still not lit");
    let drawn = h.state().engine.people_masks.get(&1).map(|m| m.strength);
    assert!(drawn.is_some_and(|s| s > 0.99), "the held mask is drawn at full strength: {drawn:?}");
    let status = control(&mut h, "status");
    let line = mask_line(&status);
    assert!(line.contains("camera lost") && line.contains("holding"), "{status}");
    assert!(!line.contains("working"), "{status}");
    println!("held: {line}");
    renders("camera_loss_hold.png", &h);

    // Held for 1.2 s in all, faded over 1 s more: by 2.5 s the wall is lit again.
    let mut fading_seen = false;
    for _ in 0..9 {
        h.run_steps(1);
        let line = mask_line(&control(&mut h, "status")).to_string();
        if line.contains("fading (strength 0.") && !fading_seen {
            println!("fading: {line}");
        }
        fading_seen |= line.contains("fading (strength 0.");
    }
    assert!(fading_seen, "status said it was fading on the way out");
    let (faded, size) = output(&h);
    let lit = spots.iter().filter(|uv| luma(&faded, size, **uv) > 60).count();
    assert!(lit * 10 >= spots.len() * 8, "the wall is lit again ({lit} of {})", spots.len());
    assert!(!h.state().engine.people_masks.contains_key(&1), "the mask is gone once faded");
    let status = control(&mut h, "status");
    let line = mask_line(&status);
    assert!(line.contains("not drawn"), "{status}");
    println!("faded: {line}");
    renders("camera_loss_faded.png", &h);
}
