//! "Shadow outline" end to end on the whole editor (GPU, skips without one): simulated people
//! seen by a virtual camera at the projector's lens must get an outline on the projector's
//! output, around their bodies and never on them, with or without the people mask; the switch
//! works in Show. `LUMENCAST_UI_SNAPSHOTS=1` writes the `47` screenshot (the People block with
//! the outline's settings open).

use std::path::PathBuf;

use egui_kittest::Harness;
use glam::{Vec2, Vec3};
use lumencast_core::space::placement_pinhole;

use crate::app::App;
use crate::ui_harness::*;
use crate::ui_people::people_harness;

fn output(h: &Harness<'static, App>) -> (Vec<u8>, [u32; 2]) {
    let app = h.state();
    let out = app.engine.clean_output(1).expect("projector 1 renders");
    (lumencast_render::snapshot::read_rgba(&app.rs.device, &app.rs.queue, out).unwrap(), out.size)
}

fn luma(rgba: &[u8], size: [u32; 2], uv: Vec2) -> u32 {
    let x = ((uv.x * size[0] as f32) as u32).min(size[0] - 1);
    let y = ((uv.y * size[1] as f32) as u32).min(size[1] - 1);
    let i = ((y * size[0] + x) * 4) as usize;
    u32::from(rgba[i]) + u32::from(rgba[i + 1]) + u32::from(rgba[i + 2])
}

/// Where the simulated people's chests and hips are on projector 1's image.
fn bodies(h: &Harness<'static, App>) -> Vec<Vec2> {
    let app = h.state();
    let p = app.st.project.projector(1).unwrap();
    let (k, pose) = placement_pinhole(&p.placement, p.width, p.height);
    let mut out = Vec::new();
    for person in &app.people.crowd {
        let j = &person.joints;
        let chest: Vec3 = (j[5] + j[6]) * 0.5;
        let hips: Vec3 = (j[11] + j[12]) * 0.5;
        for at in [chest, chest.lerp(hips, 0.5), hips] {
            if let Some(uv) =
                k.project(pose.to_device(at)).filter(|uv| uv.x > 0.02 && uv.x < 0.98 && uv.y > 0.02 && uv.y < 0.98)
            {
                out.push(uv);
            }
        }
    }
    out
}

/// People standing in front of P1 showing black, a virtual camera at P1's lens.
fn outline_harness() -> Harness<'static, App> {
    let mut h = people_harness("stand");
    command(&mut h, "pattern 1 solid");
    command(&mut h, "color 1 0 0 0");
    command(&mut h, "simulate at-projector 1");
    h.run_steps(3);
    h
}

fn lit_pixels(rgba: &[u8]) -> usize {
    rgba.chunks(4).filter(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) > 90).count()
}

#[test]
fn simulated_people_at_the_projector_get_an_outline_around_them() {
    if !gpu_available() {
        return;
    }
    let mut h = outline_harness();
    let spots = bodies(&h);
    assert!(spots.len() >= 6, "the people stand in the projector's light: {spots:?}");
    let (before, _) = output(&h);
    assert_eq!(lit_pixels(&before), 0, "a black picture");

    command(&mut h, "shadow-outline 1 on");
    command(&mut h, "shadow-outline 1 neon");
    h.run_steps(12);
    let app = h.state();
    assert!(app.engine.shadow_outlines.contains_key(&1), "the outline reaches the renderer");
    assert!(!app.engine.people_masks.contains_key(&1), "the people mask stays off");
    let live = &app.pmask.masks[&1];
    assert_eq!(live.warning(1), None, "{}", live.status(1, std::time::Instant::now()));
    let status = app.pmask.status_suffix(std::time::Instant::now());
    assert!(status.contains("shadow outline P1 working (") && status.contains("neon"), "{status}");
    assert!(!status.contains("people mask P1"), "the mask is off: {status}");
    let (after, size) = output(&h);
    let lit = lit_pixels(&after);
    assert!(lit > 2000, "an outline is drawn: {lit} lit pixels");
    for uv in &spots {
        assert!(luma(&after, size, *uv) < 30, "the outline is not on a body at {uv}: {}", luma(&after, size, *uv));
    }
    // Every style draws; with the people mask on too, the bodies stay dark.
    command(&mut h, "people-mask 1 on");
    for style in ["glow", "contours", "sparks", "echo"] {
        command(&mut h, &format!("shadow-outline 1 style {style}"));
        h.run_steps(8);
        let (rgba, size) = output(&h);
        assert!(lit_pixels(&rgba) > 500, "{style}: drawn ({} lit)", lit_pixels(&rgba));
        for uv in &spots {
            assert!(luma(&rgba, size, *uv) < 30, "{style}: dark on the body at {uv}");
        }
    }
    command(&mut h, "blackout on 1");
    h.run_steps(2);
    let (black, _) = output(&h);
    assert!(black.chunks(4).all(|p| p[..3] == [0, 0, 0]), "blackout overrides the outline");
}

#[test]
fn the_outline_switch_works_in_show_and_nothing_else_does() {
    if !gpu_available() {
        return;
    }
    let mut h = outline_harness();
    command(&mut h, "shadow-outline 1 on");
    h.state_mut().st.project.people.sim.allow_in_show = true;
    h.state_mut().st.view = crate::state::View::Show;
    h.run_steps(6);
    assert!(h.state().st.locked());
    assert!(h.state().engine.shadow_outlines.contains_key(&1), "the outline runs in Show");
    use crate::control::{gate, Gate};
    assert_eq!(gate("shadow-outline 1 off", true), Gate::Allow);
    assert!(matches!(gate("shadow-outline 1 style neon", true), Gate::Refuse(_)));
    let guard = Some(h.state().st.project.clone());
    command(&mut h, "shadow-outline 1 off");
    h.state_mut().st.project.people.outline_mut(1).thickness = 40.0;
    h.state_mut().restore_lock_guard(guard);
    let o = h.state().st.project.people.outline(1).unwrap().clone();
    assert!(!o.enabled && o.thickness == 8.0, "the guard keeps the switch and nothing else: {o:?}");
    h.run_steps(3);
    assert!(!h.state().engine.shadow_outlines.contains_key(&1));
    assert!(h.state().pmask.masks.is_empty(), "nothing runs with both off");
}

#[test]
fn ui_snapshots_shadow_outline() {
    if std::env::var("LUMENCAST_UI_SNAPSHOTS").as_deref() != Ok("1") || !gpu_available() {
        return;
    }
    let mut h = people_harness("stand");
    command(&mut h, "pattern 1 plasma");
    command(&mut h, "opacity 1 0.5");
    command(&mut h, "simulate at-projector 1");
    command(&mut h, "shadow-outline 1 on");
    command(&mut h, "shadow-outline 1 contours");
    h.state_mut().ui.chip_popover = Some(1);
    h.run_steps(10);
    let img = h.render().expect("render");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/screenshots");
    img.save(dir.join("49_shadow_outline.png")).unwrap();
    println!("wrote 49_shadow_outline.png");
}
