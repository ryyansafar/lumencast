//! Whole-editor checks of the menu bar, the shortcuts overlay, the side handles and the
//! transform box (they need a GPU and skip without one).

use eframe::egui::{self, Event, Key, Modifiers, PointerButton};
use egui_kittest::Harness;
use glam::Vec2;
use lumencast_core::sample;

use crate::actions::Action;
use crate::app::App;
use crate::menubar::MenuStyle;
use crate::state::View;
use crate::ui_harness::*;

fn editor(style: MenuStyle) -> Harness<'static, App> {
    let mut h = harness(false, false);
    h.state_mut().menu_style = style;
    h.state_mut().open_sample(sample::boxes_and_wall(), None, false);
    close_output_windows(&mut h);
    h.state_mut().st.select_surface(Some(1));
    h.run_steps(3);
    h
}

fn key(h: &mut Harness<'static, App>, key: Key, modifiers: Modifiers) {
    h.event(Event::ModifiersChanged(modifiers));
    for pressed in [true, false] {
        h.event(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
    }
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
}

fn at(h: &Harness<'static, App>, p: Vec2) -> egui::Pos2 {
    let r = h.state().raster.expect("the map shows the raster");
    r.min + egui::vec2(p.x * r.width(), p.y * r.height())
}

fn drag(h: &mut Harness<'static, App>, from: egui::Pos2, to: egui::Pos2, modifiers: Modifiers) {
    h.event(Event::ModifiersChanged(modifiers));
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers });
    for t in [0.25, 0.5, 0.75, 1.0] {
        h.event(Event::PointerMoved(from + (to - from) * t));
        h.run_steps(1);
    }
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers });
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(3);
}

fn widget(h: &Harness<'static, App>, prefix: &str) -> Option<egui::Rect> {
    widget_rects(h).into_iter().find(|(l, _)| l.starts_with(prefix)).map(|(_, r)| r)
}

fn points(h: &Harness<'static, App>, id: u32) -> Vec<Vec2> {
    h.state().st.project.surface(id).unwrap().shape.points().to_vec()
}

#[test]
fn question_mark_opens_the_shortcuts_overlay_and_esc_closes_it() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor(MenuStyle::Native);
    key(&mut h, Key::Questionmark, Modifiers::SHIFT);
    assert!(h.state().ui.shortcuts_open, "? opens it");
    h.run_steps(2);
    let before = h.state().st.project.clone();
    key(&mut h, Key::H, Modifiers::NONE);
    assert_eq!(h.state().st.project, before, "keys do not reach the editor while it is open");
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert!(!h.state().ui.shortcuts_open, "Esc closes it");
    assert_eq!(h.state().st.selection.ids(), [1], "and only closes it");

    h.state_mut().enter_show(0.0);
    h.run_steps(2);
    key(&mut h, Key::Questionmark, Modifiers::SHIFT);
    assert!(!h.state().ui.shortcuts_open, "the bare ? never opens it in Show by accident");
    h.state_mut().menu_queue.push((Action::Shortcuts, None));
    h.run_steps(2);
    assert!(h.state().ui.shortcuts_open, "Help > Keyboard Shortcuts does, read-only");
    assert_eq!(h.state().st.view, View::Show);
}

#[test]
fn menu_paste_goes_to_the_text_field_that_has_the_keyboard() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor(MenuStyle::Native);
    h.state_mut().st.copy_selected();
    h.state_mut().ui.renaming = Some((1, "Wall".into()));
    h.run_steps(3);
    let surfaces = h.state().st.project.surface_count();
    h.state_mut().menu_queue.push((Action::Paste, Some(" B".into())));
    h.run_steps(2);
    h.state_mut().menu_queue.push((Action::Duplicate, None));
    h.run_steps(2);
    key(&mut h, Key::Enter, Modifiers::NONE);
    h.run_steps(2);
    let st = &h.state().st;
    assert_eq!(st.project.surface_count(), surfaces, "no surface was pasted or duplicated while typing");
    assert!(
        st.project.surface(1).unwrap().name.contains('B'),
        "the text was pasted: {}",
        st.project.surface(1).unwrap().name
    );
    h.state_mut().menu_queue.push((Action::Paste, None));
    h.run_steps(2);
    assert_eq!(h.state().st.project.surface_count(), surfaces + 1, "not typing: Paste pastes the surface");
}

#[test]
fn the_in_window_menu_bar_opens_with_a_click_or_alt_and_runs_actions() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor(MenuStyle::InWindow);
    let edit = widget(&h, "Edit").expect("the menu bar is in the top bar");
    assert!(edit.top() < crate::theme::TOP_BAR_H && edit.left() < 200.0, "top left: {edit:?}");
    h.event(Event::PointerMoved(edit.center()));
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: edit.center(),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.run_steps(3);
    let dup = widget(&h, "Duplicate").expect("Edit lists Duplicate");
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: dup.center(),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.event(Event::PointerMoved(dup.center()));
    h.run_steps(4);
    assert_eq!(h.state().st.project.surface_count(), 4, "Edit > Duplicate duplicated the wall");
    key(&mut h, Key::F, Modifiers::ALT);
    h.run_steps(2);
    assert!(widget(&h, "Open…").is_some(), "Alt+F opens File");
    key(&mut h, Key::Escape, Modifiers::NONE);

    // Advanced moves nothing in the top bar.
    let before: Vec<(String, egui::Rect)> = widget_rects(&h).into_iter().filter(|(_, r)| r.top() < 48.0).collect();
    h.state_mut().st.advanced = true;
    h.run_steps(3);
    let after = widget_rects(&h);
    for (label, rect) in &before {
        assert!(after.iter().any(|(l, r)| l == label && (r.min - rect.min).length() < 0.5), "'{label}' moved");
    }
}

#[test]
fn dragging_an_edge_moves_exactly_its_two_points_in_one_undo_step() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor(MenuStyle::Native);
    let before = points(&h, 1);
    let mid = (before[1] + before[2]) / 2.0;
    let from = at(&h, mid);
    drag(&mut h, from, from + egui::vec2(40.0, 12.0), Modifiers::NONE);
    let after = points(&h, 1);
    assert!((after[1] - before[1]).length() > 0.01, "the right edge moved");
    assert!(((after[1] - before[1]) - (after[2] - before[2])).length() < 1e-5, "both ends together");
    assert_eq!((after[0], after[3]), (before[0], before[3]), "nothing else moved");
    assert_eq!(h.state().st.picked_edge(), Some(1), "the edge is picked for the arrows");

    // Shift: straight out along the normal (the right edge is vertical: x only).
    let from = at(&h, (after[1] + after[2]) / 2.0);
    drag(&mut h, from, from + egui::vec2(20.0, 30.0), Modifiers::SHIFT);
    let shifted = points(&h, 1);
    assert!((shifted[1].x - after[1].x).abs() > 0.005 && (shifted[1].y - after[1].y).abs() < 1e-3, "{shifted:?}");

    // The arrows nudge the picked edge; Tab goes on to the next one.
    key(&mut h, Key::ArrowRight, Modifiers::NONE);
    let nudged = points(&h, 1);
    let px = |a: Vec2, b: Vec2| (b - a) * Vec2::new(1920.0, 1080.0);
    assert!(
        (px(shifted[1], nudged[1]) - Vec2::new(1.0, 0.0)).length() < 1e-2
            && nudged[2] - shifted[2] == nudged[1] - shifted[1]
    );
    h.state_mut().st.undo();
    h.state_mut().st.undo();
    h.state_mut().st.undo();
    assert_eq!(points(&h, 1), before, "three undo steps: nudge, Shift-drag, drag");
}

#[test]
fn the_transform_box_scales_and_rotates_a_multi_selection() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor(MenuStyle::Native);
    h.state_mut().st.selection.set([2, 3]);
    h.run_steps(2);
    let before = [points(&h, 2), points(&h, 3)];
    let (lo, hi) = crate::guides::selection_bounds(&h.state().st).unwrap();
    let raster = h.state().raster.unwrap();
    // The bottom-right handle sits BOX_PAD outside the selection.
    let br = at(&h, hi) + egui::Vec2::splat(crate::canvas_handles::BOX_PAD);
    drag(&mut h, br, br + egui::vec2(-0.1 * raster.width(), 0.0), Modifiers::NONE);
    let (lo2, hi2) = crate::guides::selection_bounds(&h.state().st).unwrap();
    assert!((lo2 - lo).length() < 1e-4, "the opposite corner stays put");
    assert!(hi2.x < hi.x - 0.05 && (hi2.y - hi.y).abs() < 1e-4, "narrower, same height");
    h.state_mut().st.undo();
    assert_eq!([points(&h, 2), points(&h, 3)], before, "one undo step for the whole drag");

    // The rotate handle above the box: a quarter turn keeps the selection's centre.
    let centre = (lo + hi) / 2.0;
    let top = at(&h, Vec2::new(centre.x, lo.y)) - egui::vec2(0.0, crate::canvas_handles::BOX_PAD + 28.0);
    let c = at(&h, centre);
    let to = c + egui::vec2((c.y - top.y) * 1.0, 0.0);
    drag(&mut h, top, to, Modifiers::SHIFT);
    let (lo3, hi3) = crate::guides::selection_bounds(&h.state().st).unwrap();
    assert!((((lo3 + hi3) / 2.0) - centre).length() < 0.02, "turned about its centre");
    let turned = points(&h, 2);
    assert!(turned.iter().zip(&before[0]).any(|(a, b)| (*a - *b).length() > 0.01), "it turned");
    assert!(turned.iter().all(|p| p.cmpge(Vec2::splat(-0.5)).all() && p.cmple(Vec2::splat(1.5)).all()));
}

#[test]
fn masks_come_from_the_menus_and_keys_and_locked_surfaces_keep_their_shape() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor(MenuStyle::InWindow);
    key(&mut h, Key::M, Modifiers::NONE);
    assert_eq!(h.state().st.tool, crate::state::Tool::Mask, "M picks the Mask tool");
    key(&mut h, Key::V, Modifiers::NONE);
    let surface = widget(&h, "Surface").expect("the Surface menu");
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: surface.center(),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.run_steps(3);
    assert!(widget(&h, "New Mask").is_some(), "Surface > New Mask");
    let make = widget(&h, "Make Mask").expect("Surface > Make Mask");
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: make.center(),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.run_steps(3);
    assert!(h.state().st.project.surface(1).unwrap().is_mask(), "the wall is a mask");
    key(&mut h, Key::Escape, Modifiers::NONE);
    h.state_mut().st.select_surface(Some(1));
    h.run_steps(2);

    // A mask's side handles work like any surface's.
    let before = points(&h, 1);
    let from = at(&h, (before[1] + before[2]) / 2.0);
    drag(&mut h, from, from + egui::vec2(30.0, 0.0), Modifiers::NONE);
    let after = points(&h, 1);
    assert!((after[1] - before[1]).length() > 0.005 && (after[0], after[3]) == (before[0], before[3]), "{after:?}");

    // A locked surface has no side handles, and the transform box leaves it alone.
    h.state_mut().st.project.surface_mut(1).unwrap().locked = true;
    h.state_mut().st.select_surface(Some(1));
    h.run_steps(2);
    let from = at(&h, (after[1] + after[2]) / 2.0);
    drag(&mut h, from, from + egui::vec2(30.0, 0.0), Modifiers::NONE);
    assert_eq!(points(&h, 1), after, "a locked mask keeps its shape");
    h.state_mut().st.project.surface_mut(3).unwrap().locked = true;
    h.state_mut().st.selection.set([2, 3]);
    h.run_steps(2);
    let locked = points(&h, 3);
    let (lo, hi) = crate::guides::selection_bounds(&h.state().st).unwrap();
    let two = points(&h, 2);
    let frame = two.iter().fold((two[0], two[0]), |(a, b), p| (a.min(*p), b.max(*p)));
    assert_eq!((lo, hi), frame, "the box only frames what can move");
    let br = at(&h, hi) + egui::Vec2::splat(crate::canvas_handles::BOX_PAD);
    drag(&mut h, br, br + egui::vec2(-40.0, 0.0), Modifiers::NONE);
    assert_eq!(points(&h, 3), locked, "the locked surface was not scaled");
    assert!(crate::guides::selection_bounds(&h.state().st).unwrap().1.x < hi.x, "the other one was");
}

#[test]
fn the_mask_tool_finishes_an_outline_with_enter_as_a_mask() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor(MenuStyle::Native);
    key(&mut h, Key::M, Modifiers::NONE);
    for p in [Vec2::new(0.62, 0.05), Vec2::new(0.66, 0.05), Vec2::new(0.66, 0.25), Vec2::new(0.62, 0.3)] {
        let pos = at(&h, p);
        click(&h, pos);
        h.run_steps(24);
    }
    assert_eq!(h.state().canvas.pen_points(), 4);
    key(&mut h, Key::Backspace, Modifiers::NONE);
    assert_eq!(h.state().canvas.pen_points(), 3, "Backspace removes the last point");
    let before = h.state().st.project.surface_count();
    key(&mut h, Key::Enter, Modifiers::NONE);
    let st = &h.state().st;
    assert_eq!(st.project.surface_count(), before + 1, "Enter finished the outline");
    let id = st.selection.primary().unwrap();
    assert!(st.project.surface(id).unwrap().is_mask(), "a mask, not a content surface");
    assert_eq!(st.tool, crate::state::Tool::Select);
}
