//! Soft edges on the whole editor (GPU, skips without one): the Look switch shows its settings,
//! the projector chip's "Soft edges on all surfaces" switches every surface in one undo step,
//! soft edges and the projector edge fade are locked in Show like other look settings, and the
//! outline really goes dark on the projector. `LUMENCAST_UI_SNAPSHOTS=1` writes the `48` (Look
//! section) and `49` (the projector chip's Edges block) screenshots.

use std::path::PathBuf;

use egui_kittest::Harness;
use lumencast_core::sample;

use crate::app::App;
use crate::ui_harness::*;

fn editor() -> Harness<'static, App> {
    let mut h = harness(false, false);
    h.state_mut().open_sample(sample::boxes_and_wall(), None, false);
    close_output_windows(&mut h);
    h.state_mut().st.select_surface(Some(1));
    h.run_steps(3);
    h
}

/// Scrolls the left panel to its end (the Look section's last controls).
fn scroll_left_panel(h: &mut Harness<'static, App>) {
    use eframe::egui;
    h.event(egui::Event::PointerMoved(egui::pos2(150.0, 700.0)));
    for _ in 0..8 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -150.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(2);
    }
    h.run_steps(4);
}

fn widget(h: &Harness<'static, App>, label: &str) -> Option<eframe::egui::Rect> {
    widget_rects(h).into_iter().find(|(l, _)| l == label).map(|(_, r)| r)
}

fn press(h: &mut Harness<'static, App>, label: &str) {
    let rect = widget(h, label).unwrap_or_else(|| panic!("no '{label}' control"));
    click(h, rect.center());
    h.run_steps(4);
}

fn soft_on(h: &Harness<'static, App>) -> Vec<bool> {
    let p = &h.state().st.project.projectors[0];
    p.surfaces.iter().filter(|s| !s.is_mask()).map(|s| s.soft_edges.on).collect()
}

#[test]
fn the_look_switch_shows_the_soft_edge_settings() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    scroll_left_panel(&mut h);
    assert!(widget(&h, "Width").is_none(), "settings stay hidden while soft edges are off");
    press(&mut h, "Soft edges");
    assert!(h.state().st.project.surface(1).unwrap().soft_edges.on);
    scroll_left_panel(&mut h);
    let labels: Vec<String> = widget_rects(&h).into_iter().map(|(l, _)| l).collect();
    assert!(
        labels.iter().any(|l| l.contains("Smooth") || l.contains("120") || l.contains("80")),
        "the settings show: {labels:?}"
    );
    h.state_mut().st.undo();
    assert!(!h.state().st.project.surface(1).unwrap().soft_edges.on, "one undo step");
}

#[test]
fn soft_edges_on_all_surfaces_is_one_undo_step() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    h.state_mut().ui.chip_popover = Some(1);
    h.run_steps(4);
    assert!(soft_on(&h).iter().all(|on| !on));
    press(&mut h, "Soft edges on all surfaces");
    assert!(soft_on(&h).iter().all(|on| *on), "every surface of the projector: {:?}", soft_on(&h));
    h.state_mut().st.undo();
    assert!(soft_on(&h).iter().all(|on| !on), "and back in one undo step");
    press(&mut h, "Projector edge fade");
    assert!(h.state().st.project.projectors[0].edge_fade.on);
}

#[test]
fn soft_edges_are_locked_in_show() {
    use crate::control::{gate, Gate};
    for line in ["soft-edges 1 on", "soft-edges P1 all on", "projector-fade 1 on", "projector-fade 1 width 90"] {
        assert!(matches!(gate(line, true), Gate::Refuse(_)), "{line}");
        assert_eq!(gate(line, false), Gate::Allow, "{line}");
    }
}

#[test]
fn the_outline_goes_dark_on_the_projector() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let corners = "points 1 0.2 0.2 0.8 0.2 0.8 0.8 0.2 0.8";
    command(&mut h, corners);
    command(&mut h, "pattern 1 solid");
    command(&mut h, "color 1 1 1 1");
    let row = |h: &mut Harness<'static, App>| {
        h.run_steps(3);
        let app = h.state();
        let out = app.engine.clean_output(1).expect("projector 1 renders");
        let rgba = lumencast_render::snapshot::read_rgba(&app.rs.device, &app.rs.queue, out).unwrap();
        let [w, ht] = out.size;
        let y = (ht as f32 * 0.5) as u32;
        let x = (w as f32 * 0.2) as u32 + 2;
        (rgba[((y * w + x) * 4) as usize], rgba[((y * w + w / 2) * 4) as usize])
    };
    let (edge_off, _) = row(&mut h);
    command(&mut h, "soft-edges 1 on");
    let (edge_on, middle) = row(&mut h);
    assert!(edge_off > 200 && edge_on < 40, "the edge went dark: {edge_off} -> {edge_on}");
    assert!(middle > 200, "the middle stays lit: {middle}");
}

#[test]
fn ui_snapshots_soft_edges() {
    if std::env::var("LUMENCAST_UI_SNAPSHOTS").as_deref() != Ok("1") || !gpu_available() {
        return;
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/screenshots");
    let mut h = editor();
    command(&mut h, "soft-edges 1 on");
    command(&mut h, "soft-edges 1 width 120");
    h.run_steps(3);
    scroll_left_panel(&mut h);
    h.render().expect("render").save(dir.join("48_look_soft_edges.png")).unwrap();
    println!("wrote 48_look_soft_edges.png");
    command(&mut h, "soft-edges P1 all on");
    command(&mut h, "projector-fade 1 on");
    h.state_mut().ui.chip_popover = Some(1);
    h.run_steps(8);
    h.render().expect("render").save(dir.join("49_projector_edges.png")).unwrap();
    println!("wrote 49_projector_edges.png");
}
