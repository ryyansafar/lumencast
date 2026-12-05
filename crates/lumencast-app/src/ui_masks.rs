//! Whole-editor checks of masks with the selection (they need a GPU and skip without one):
//! right-click on a mask offers Make normal surface, clicks and drags hit a mask before the content
//! under it unless the mask is locked, and the marquee picks masks.

use eframe::egui::{self, Event, Modifiers, PointerButton};
use egui_kittest::Harness;
use lumencast_core::sample;

use crate::app::App;
use crate::ui_harness::*;

/// Boxes and wall with the wall (S1, the bottom of the list) turned into a mask over the box
/// front (S2).
fn editor() -> Harness<'static, App> {
    let mut h = harness(false, false);
    h.state_mut().open_sample(sample::boxes_and_wall(), None, false);
    close_output_windows(&mut h);
    command(&mut h, "role 1 mask");
    command(&mut h, "points 1 0.70 0.60 0.90 0.60 0.90 0.80 0.70 0.80");
    h.state_mut().st.selection.clear();
    h.run_steps(3);
    h
}

fn at(h: &Harness<'static, App>, x: f32, y: f32) -> egui::Pos2 {
    let r = h.state().raster.expect("the map shows the raster");
    r.min + egui::vec2(x * r.width(), y * r.height())
}

fn press(h: &mut Harness<'static, App>, pos: egui::Pos2, button: PointerButton) {
    h.event(Event::PointerMoved(pos));
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(30);
}

fn drag(h: &mut Harness<'static, App>, from: egui::Pos2, to: egui::Pos2) {
    let modifiers = Modifiers::NONE;
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers });
    for t in [0.25, 0.5, 0.75, 1.0] {
        h.event(Event::PointerMoved(from + (to - from) * t));
    }
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers });
    h.run_steps(4);
}

fn widget(h: &Harness<'static, App>, prefix: &str) -> Option<egui::Rect> {
    widget_rects(h).into_iter().find(|(l, _)| l.starts_with(prefix)).map(|(_, r)| r)
}

#[test]
fn right_click_on_a_mask_offers_make_content() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let pos = at(&h, 0.8, 0.7);
    press(&mut h, pos, PointerButton::Secondary);
    assert_eq!(h.state().st.selection.ids(), [1], "the mask, drawn on top, is what the right-click lands on");
    assert!(widget(&h, "Make mask").is_none());
    let item = widget(&h, "Make normal surface").expect("the menu of a mask offers Make normal surface");
    press(&mut h, item.center(), PointerButton::Primary);
    assert!(!h.state().st.project.surface(1).unwrap().is_mask(), "Make normal surface turned it back");
    press(&mut h, pos, PointerButton::Secondary);
    assert!(widget(&h, "Make mask").is_some(), "and the menu of content offers Make mask");
}

#[test]
fn drags_move_the_mask_first_unless_it_is_locked() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let shape = |h: &Harness<'static, App>, id: u32| h.state().st.project.surface(id).unwrap().shape.clone();
    let (mask, front) = (shape(&h, 1), shape(&h, 2));
    let (from, to) = (at(&h, 0.8, 0.7), at(&h, 0.75, 0.7));
    drag(&mut h, from, to);
    assert_ne!(shape(&h, 1), mask, "the mask is on top: the drag moves it");
    assert_eq!(shape(&h, 2), front, "and not the box front under it");
    h.state_mut().st.undo();
    command(&mut h, "lock 1 on");
    h.state_mut().st.selection.clear();
    h.run_steps(2);
    drag(&mut h, from, to);
    assert_eq!(shape(&h, 1), mask, "a locked mask is never moved by a drag");
    assert_ne!(shape(&h, 2), front, "the drag goes through it to the box front");
    assert_eq!(h.state().st.selection.ids(), [2]);
}

#[test]
fn the_marquee_picks_masks() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let (from, to) = (at(&h, 0.66, 0.97), at(&h, 0.74, 0.62));
    drag(&mut h, from, to);
    let mut ids = h.state().st.selection.ids().to_vec();
    ids.sort();
    assert_eq!(ids, [1, 2], "the box touching the mask and the box front picks both");
}
