//! "Don't light people" end to end on the whole editor (GPU, skips without one): simulated
//! people seen by a virtual camera at the projector's lens must come out black on the
//! projector's output, the switch must work in Show, and with the simulation on every people
//! effect on the default camera follows the simulated people. `LUMENCAST_PEOPLE_RENDERS=1`
//! writes a before / after pair to `design/renders/`; `LUMENCAST_UI_SNAPSHOTS=1` writes the
//! `46` screenshot (the mask tinted over the editor, settings open).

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

/// Where the simulated people's bodies (chest and hips) are on projector 1's image.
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

/// People standing in front of a bright pattern on P1, a virtual camera at P1's lens.
fn mask_harness() -> Harness<'static, App> {
    let mut h = people_harness("stand");
    command(&mut h, "pattern 1 plasma");
    command(&mut h, "speed 1 0");
    command(&mut h, "simulate at-projector 1");
    h.run_steps(3);
    h
}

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

#[test]
fn simulated_people_seen_from_the_projector_are_not_lit() {
    if !gpu_available() {
        return;
    }
    let mut h = mask_harness();
    let spots = bodies(&h);
    assert!(spots.len() >= 6, "the people stand in the projector's light: {spots:?}");
    let (before, size) = output(&h);
    let lit_before = spots.iter().filter(|uv| luma(&before, size, **uv) > 60).count();
    assert!(
        lit_before * 10 >= spots.len() * 8,
        "without the mask the people are lit ({lit_before} of {})",
        spots.len()
    );
    renders("people_mask_before.png", &h);

    command(&mut h, "people-mask 1 on");
    h.run_steps(12);
    let app = h.state();
    let live = &app.pmask.masks[&1];
    assert!(live.mapping.is_some(), "the virtual camera at the lens maps onto P1");
    assert_eq!(live.warning(1), None, "{}", live.status(1, std::time::Instant::now()));
    assert!(live.camera_label.contains("At P1"), "follows the camera at the projector: {}", live.camera_label);
    let (after, size) = output(&h);
    renders("people_mask_after.png", &h);
    for uv in &spots {
        assert!(luma(&after, size, *uv) < 6, "a body at {uv} is black: {}", luma(&after, size, *uv));
    }
    // Wherever the mask is empty, the show is untouched.
    let to_camera = live.mapping.as_ref().unwrap().inverse().unwrap();
    let mask = live.processor.frame().mask.clone();
    let free: Vec<Vec2> = (0..400)
        .map(|i| Vec2::new(0.02 + 0.96 * (i % 20) as f32 / 19.0, 0.02 + 0.96 * (i / 20) as f32 / 19.0))
        .filter(|uv| {
            let cam = lumencast_core::people_mask::apply(&to_camera, uv.as_dvec2()).unwrap().as_vec2();
            mask.at(cam) == 0.0
        })
        .collect();
    assert!(free.len() > 100, "most of the image is free of people: {}", free.len());
    let same = free.iter().filter(|uv| luma(&after, size, **uv).abs_diff(luma(&before, size, **uv)) < 12).count();
    assert!(same * 100 >= free.len() * 98, "{same} of {} points without people unchanged", free.len());
    // Dim keeps a little light on them; Blackout still wins.
    command(&mut h, "people-mask 1 mode dim 0.5");
    h.run_steps(3);
    let (dim, size) = output(&h);
    let dimmed = spots.iter().filter(|uv| (1..=luma(&before, size, **uv)).contains(&luma(&dim, size, **uv))).count();
    assert!(dimmed * 10 >= spots.len() * 7, "dimmed, not black: {dimmed} of {}", spots.len());
    command(&mut h, "blackout on 1");
    h.run_steps(2);
    let (black, _) = output(&h);
    assert!(black.chunks(4).all(|p| p[..3] == [0, 0, 0]));
}

#[test]
fn the_switch_works_in_show_and_nothing_else_does() {
    if !gpu_available() {
        return;
    }
    let mut h = mask_harness();
    command(&mut h, "people-mask 1 on");
    h.state_mut().st.project.people.sim.allow_in_show = true;
    h.state_mut().st.view = crate::state::View::Show;
    h.run_steps(4);
    assert!(h.state().st.locked());
    assert!(h.state().engine.people_masks.contains_key(&1), "the mask runs in Show");
    use crate::control::{gate, Gate};
    assert_eq!(gate("people-mask 1 off", true), Gate::Allow);
    assert!(matches!(gate("people-mask 1 grow 80", true), Gate::Refuse(_)));
    assert!(h.state_mut().start_camera_align(1, None).is_err(), "no aligning during the show");
    // Switched off during the show: the lock's guard keeps the switch (and nothing else).
    let guard = Some(h.state().st.project.clone());
    command(&mut h, "people-mask 1 off");
    h.state_mut().st.project.people.mask_mut(1).grow = 99.0;
    h.state_mut().restore_lock_guard(guard);
    let m = h.state().st.project.people.mask(1).unwrap().clone();
    assert!(!m.enabled && m.grow == 40.0, "{m:?}");
    h.run_steps(3);
    assert!(!h.state().engine.people_masks.contains_key(&1));
}

#[test]
fn with_simulation_on_default_camera_effects_follow_the_simulated_people() {
    if !gpu_available() {
        return;
    }
    let mut h = people_harness("stand");
    command(&mut h, "source 1 silhouette liquid");
    h.state_mut().st.select_surface(Some(1));
    h.run_steps(30);
    let frame = h.state().people.frame().clone();
    let cam = frame.camera(None).expect("a default camera");
    assert!(cam.simulated && cam.people.len() == 3, "the default camera is the simulation");
    let status = h.state().people_status(1).unwrap();
    assert!(status.starts_with("Following: Simulation (3 people)"), "{status}");
    let (rgba, _) = output(&h);
    let lit = rgba.chunks(4).filter(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) > 60).count();
    assert!(lit > rgba.len() / 4 / 200, "the mannequins' silhouettes show: {lit} lit pixels");
    assert!(crate::people::describe(&frame).contains("(SIM)"), "people lists the virtual camera");
}

#[test]
fn ui_snapshot_people_mask_preview() {
    if std::env::var("LUMENCAST_UI_SNAPSHOTS").as_deref() != Ok("1") || !gpu_available() {
        return;
    }
    let mut h = mask_harness();
    command(&mut h, "people-mask 1 on");
    h.state_mut().pmask.preview = true;
    h.state_mut().ui.chip_popover = Some(1);
    h.run_steps(8);
    let img = h.render().expect("render");
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/screenshots");
    img.save(dir.join("46_people_mask.png")).unwrap();
    println!("wrote 46_people_mask.png");
}
