//! Whole-editor checks of selection and the right-click menus (they need a GPU and skip
//! without one): right-click opens the menu with every item and never covers the clicked point,
//! Shift-click adds, a drag on empty raster is a marquee, Cmd+Shift+I inverts, the list selects
//! like a file list, and keys typed while renaming never reach the shortcuts.

use eframe::egui::{self, Event, Key, Modifiers, PointerButton};
use egui_kittest::Harness;
use glam::Vec2;
use lumencast_core::sample;

use crate::app::App;
use crate::state::View;
use crate::ui_harness::*;

fn editor() -> Harness<'static, App> {
    let mut h = harness(false, false);
    h.state_mut().open_sample(sample::boxes_and_wall(), None, false);
    close_output_windows(&mut h);
    h.run_steps(3);
    h
}

/// Screen position of a 0..1 raster point.
fn at(h: &Harness<'static, App>, x: f32, y: f32) -> egui::Pos2 {
    let r = h.state().raster.expect("the map shows the raster");
    r.min + egui::vec2(x * r.width(), y * r.height())
}

fn centre_of(h: &Harness<'static, App>, id: u32) -> egui::Pos2 {
    let c = h.state().st.project.surface(id).unwrap().shape.centroid();
    at(h, c.x, c.y)
}

/// A click with `button` while `modifiers` are held, then a pause so the next click is not a
/// double-click.
fn click_with(h: &mut Harness<'static, App>, pos: egui::Pos2, button: PointerButton, modifiers: Modifiers) {
    h.event(Event::ModifiersChanged(modifiers));
    h.event(Event::PointerMoved(pos));
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button, pressed, modifiers });
    }
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(30);
}

fn drag(h: &mut Harness<'static, App>, from: egui::Pos2, to: egui::Pos2, modifiers: Modifiers) {
    h.event(Event::ModifiersChanged(modifiers));
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers });
    for t in [0.25, 0.5, 0.75, 1.0] {
        h.event(Event::PointerMoved(from + (to - from) * t));
    }
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers });
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(4);
}

fn key(h: &mut Harness<'static, App>, key: Key, modifiers: Modifiers) {
    h.event(Event::ModifiersChanged(modifiers));
    for pressed in [true, false] {
        h.event(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
    }
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
}

fn selection(h: &Harness<'static, App>) -> Vec<u32> {
    h.state().st.selection.ids().to_vec()
}

/// Labelled widgets whose label starts with `prefix` (menu items carry their shortcut after it).
fn widget(h: &Harness<'static, App>, prefix: &str) -> Option<egui::Rect> {
    widget_rects(h).into_iter().find(|(l, _)| l.starts_with(prefix)).map(|(_, r)| r)
}

/// The surface menu's top level: the everyday actions, then the submenus.
const SURFACE_MENU: [&str; 11] =
    ["Rename", "Duplicate", "Delete", "Copy", "Paste", "Hide", "Lock", "Make mask", "Edit", "Arrange", "Shape"];

/// What each submenu holds.
const SUBMENUS: [(&str, &[&str]); 3] = [
    ("Edit", &["Copy look", "Paste look", "Select same source", "Select all", "Invert selection"]),
    ("Arrange", &["Bring forward", "Send backward", "Bring to front", "Send to back"]),
    ("Shape", &["Fill the output", "Convert to polygon"]),
];

#[test]
fn right_click_selects_and_opens_the_surface_menu_beside_the_pointer() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    assert_eq!(selection(&h), [1]);
    let pos = centre_of(&h, 2);
    click_with(&mut h, pos, PointerButton::Secondary, Modifiers::NONE);
    assert_eq!(selection(&h), [2], "right-click selects the surface it lands on");
    let mut menu = egui::Rect::NOTHING;
    for label in SURFACE_MENU {
        let r = widget(&h, label).unwrap_or_else(|| panic!("the menu has no '{label}'"));
        menu = menu.union(r);
    }
    assert!(!menu.contains(pos), "the menu {menu:?} covers the clicked point {pos:?}");
    for (title, items) in SUBMENUS {
        let at = widget(&h, title).unwrap_or_else(|| panic!("the menu has no '{title}' submenu")).center();
        h.event(egui::Event::PointerMoved(at));
        h.run_steps(3);
        for label in items {
            assert!(widget(&h, label).is_some(), "{title} ▸ has no '{label}'");
        }
    }

    // Back on a plain item the submenu closes; then Esc closes the menu.
    h.event(egui::Event::PointerMoved(widget(&h, "Rename").unwrap().center()));
    h.run_steps(3);
    assert!(widget(&h, "Fill the output").is_none(), "the submenu closed");
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert!(widget(&h, "Duplicate").is_none(), "Esc closes the menu");
    assert_eq!(selection(&h), [2], "and only closes it: the selection stays");

    // Right-click on a selected surface keeps the whole selection.
    h.state_mut().st.selection.set([1, 2]);
    click_with(&mut h, pos, PointerButton::Secondary, Modifiers::NONE);
    assert_eq!(selection(&h), [1, 2]);
    let lock = widget(&h, "Lock").unwrap();
    click_with(&mut h, lock.center(), PointerButton::Primary, Modifiers::NONE);
    assert!(h.state().st.selected_surfaces().iter().all(|s| s.locked), "Lock applies to both");
    assert!(widget(&h, "Duplicate").is_none(), "choosing an item closes the menu");
}

#[test]
fn menus_are_keyboard_navigable_and_give_the_keys_back_when_closed() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let shape = h.state().st.project.surface(2).unwrap().shape.clone();
    let pos = centre_of(&h, 2);
    click_with(&mut h, pos, PointerButton::Secondary, Modifiers::NONE);
    key(&mut h, Key::ArrowDown, Modifiers::NONE);
    key(&mut h, Key::ArrowDown, Modifiers::NONE);
    assert_eq!(h.state().st.project.surface(2).unwrap().shape, shape, "arrows in a menu do not nudge");
    key(&mut h, Key::Enter, Modifiers::NONE);
    h.run_steps(3);
    assert_eq!(h.state().st.project.surface_count(), 4, "Down, Down, Enter: the second item, Duplicate");
    assert!(widget(&h, "Rename").is_none(), "and the menu closed");
    key(&mut h, Key::A, Modifiers::COMMAND);
    assert_eq!(selection(&h).len(), 4, "the shortcuts work again once it is closed");
}

#[test]
fn right_click_on_empty_raster_and_new_rectangle_here() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let pos = at(&h, 0.8, 0.15);
    click_with(&mut h, pos, PointerButton::Secondary, Modifiers::NONE);
    for label in ["Paste", "Select all", "Invert selection", "New rectangle here", "Guides on projector"] {
        assert!(widget(&h, label).is_some(), "the empty-raster menu has no '{label}'");
    }
    assert!(widget(&h, "Duplicate").is_none(), "no surface items on empty raster");
    let item = widget(&h, "New rectangle here").unwrap();
    click_with(&mut h, item.center(), PointerButton::Primary, Modifiers::NONE);
    let st = &h.state().st;
    assert_eq!(st.project.surface_count(), 4);
    let new = st.project.surface(st.selection.primary().unwrap()).unwrap();
    assert!((new.shape.centroid() - Vec2::new(0.8, 0.15)).length() < 0.01, "centred at the click");
    assert!(new.shape.points().iter().all(|p| p.cmpge(Vec2::ZERO).all()), "inside the image");
}

#[test]
fn right_click_on_a_handle_opens_the_point_menu() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let corner = h.state().st.project.surface(1).unwrap().shape.points()[2];
    let pos = at(&h, corner.x, corner.y);
    click_with(&mut h, pos, PointerButton::Secondary, Modifiers::NONE);
    for label in ["Reset this point", "Delete point", "Insert point after", "Select all points"] {
        assert!(widget(&h, label).is_some(), "the point menu has no '{label}'");
    }
    assert_eq!(h.state().st.selected_points(), [2], "right-click picks the point");
}

#[test]
fn shift_click_adds_cmd_click_toggles_and_empty_click_deselects() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let (wall, front, top) = (centre_of(&h, 1), centre_of(&h, 2), centre_of(&h, 3));
    click_with(&mut h, front, PointerButton::Primary, Modifiers::NONE);
    assert_eq!(selection(&h), [2], "a click selects only it");
    click_with(&mut h, top, PointerButton::Primary, Modifiers::SHIFT);
    assert_eq!(selection(&h), [2, 3], "Shift-click adds");
    click_with(&mut h, wall, PointerButton::Primary, Modifiers::COMMAND);
    assert_eq!(selection(&h), [2, 3, 1], "Cmd/Ctrl-click adds too");
    assert_eq!(h.state().st.primary(), Some(1), "the last one clicked is the primary");
    click_with(&mut h, front, PointerButton::Primary, Modifiers::SHIFT);
    assert_eq!(selection(&h), [3, 1], "and removes");
    let p = at(&h, 0.8, 0.15);
    click_with(&mut h, p, PointerButton::Primary, Modifiers::NONE);
    assert!(selection(&h).is_empty(), "a click on empty raster selects nothing");
}

#[test]
fn marquee_selects_what_it_touches_or_alt_only_what_is_inside() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let before = h.state().st.project.clone();
    let (a, b) = (at(&h, 0.64, 0.3), at(&h, 0.98, 0.97));
    drag(&mut h, a, b, Modifiers::NONE);
    assert_eq!(selection(&h), [2, 3], "both boxes");
    let (a, b) = (at(&h, 0.64, 0.3), at(&h, 0.5, 0.97));
    drag(&mut h, a, b, Modifiers::NONE);
    assert_eq!(selection(&h), [1], "touching the wall's edge is enough");
    let (a, b) = (at(&h, 0.64, 0.3), at(&h, 0.5, 0.97));
    drag(&mut h, a, b, Modifiers::ALT);
    assert!(selection(&h).is_empty(), "Alt: only what lies fully inside");
    let p = centre_of(&h, 1);
    click_with(&mut h, p, PointerButton::Primary, Modifiers::NONE);
    let (a, b) = (at(&h, 0.64, 0.3), at(&h, 0.98, 0.97));
    drag(&mut h, a, b, Modifiers::SHIFT);
    assert_eq!(selection(&h), [1, 2, 3], "Shift adds to the selection");
    assert_eq!(h.state().st.project, before, "a marquee moves nothing");

    // Dragging one of them moves all three by the same amount.
    let p = |h: &Harness<'static, App>, id| h.state().st.project.surface(id).unwrap().shape.points()[0];
    let start = [1, 2, 3].map(|id| p(&h, id));
    let from = centre_of(&h, 2);
    drag(&mut h, from, from + egui::vec2(40.0, 20.0), Modifiers::NONE);
    let moved = [1, 2, 3].map(|id| p(&h, id) - start[id as usize - 1]);
    assert!(moved[0].length() > 0.01, "moved by {:?}", moved[0]);
    assert!(moved.iter().all(|m| (*m - moved[0]).length() < 1e-4), "together: {moved:?}");
    h.state_mut().st.undo();
    assert_eq!(h.state().st.project, before, "one undo step");
}

#[test]
fn locked_surfaces_ignore_drags_and_the_marquee() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    h.state_mut().st.project.surface_mut(2).unwrap().locked = true;
    let front = h.state().st.project.surface(2).unwrap().shape.clone();
    let from = centre_of(&h, 2);
    drag(&mut h, from, from + egui::vec2(60.0, 0.0), Modifiers::NONE);
    assert_eq!(h.state().st.project.surface(2).unwrap().shape, front, "a drag on it does not move it");
    assert!(!h.state().st.selection.contains(2), "the drag became a marquee that skips it");
    let (a, b) = (at(&h, 0.64, 0.3), at(&h, 0.98, 0.97));
    drag(&mut h, a, b, Modifiers::NONE);
    assert_eq!(selection(&h), [3]);
}

#[test]
fn keyboard_select_all_none_invert_and_hide() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let cmd = Modifiers::COMMAND;
    key(&mut h, Key::I, cmd | Modifiers::SHIFT);
    assert_eq!(selection(&h), [2, 3], "Cmd+Shift+I inverts");
    key(&mut h, Key::A, cmd);
    assert_eq!(selection(&h), [1, 2, 3]);
    key(&mut h, Key::H, Modifiers::NONE);
    assert!(h.state().st.project.surfaces().all(|s| !s.enabled), "H hides the selection");
    key(&mut h, Key::A, cmd | Modifiers::SHIFT);
    assert!(selection(&h).is_empty(), "Cmd+Shift+A selects none");
    key(&mut h, Key::A, cmd);
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert!(selection(&h).is_empty(), "Esc selects none");
    key(&mut h, Key::A, cmd);
    key(&mut h, Key::D, cmd);
    assert_eq!(h.state().st.project.surface_count(), 6, "Cmd+D duplicates all three");
    key(&mut h, Key::Backspace, Modifiers::NONE);
    assert_eq!(h.state().st.project.surface_count(), 3, "Backspace deletes the copies");
    key(&mut h, Key::Z, cmd);
    assert_eq!(h.state().st.project.surface_count(), 6, "one undo brings all three back");
}

#[test]
fn the_list_selects_like_a_file_list() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let row = |h: &Harness<'static, App>, name: &str| {
        widget_rects(h).into_iter().find(|(l, r)| l == name && r.left() < 312.0).map(|(_, r)| r.center()).unwrap()
    };
    let (wall, top) = (row(&h, "Wall"), row(&h, "Box top"));
    click_with(&mut h, top, PointerButton::Primary, Modifiers::SHIFT);
    assert_eq!(selection(&h), [1, 2, 3], "Shift-click: the range from the primary");
    click_with(&mut h, wall, PointerButton::Primary, Modifiers::COMMAND);
    assert_eq!(selection(&h), [2, 3], "Cmd/Ctrl-click removes one");
    click_with(&mut h, wall, PointerButton::Secondary, Modifiers::NONE);
    assert_eq!(selection(&h), [1], "right-click on an unselected row selects it");
    assert!(widget(&h, "Duplicate").is_some(), "and opens the surface menu");
}

/// Keys typed while renaming are text, never shortcuts: no select all, invert, hide, lock,
/// delete, duplicate or reorder.
#[test]
fn typing_in_rename_never_triggers_shortcuts() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    let before = h.state().st.project.clone();
    h.state_mut().ui.renaming = Some((1, String::new()));
    h.run_steps(3);
    h.event(Event::Text("Hall [L]".into()));
    let cmd = Modifiers::COMMAND;
    for (k, m) in [
        (Key::H, Modifiers::NONE),
        (Key::L, Modifiers::NONE),
        (Key::OpenBracket, Modifiers::NONE),
        (Key::CloseBracket, Modifiers::SHIFT),
        (Key::Delete, Modifiers::NONE),
        (Key::I, cmd | Modifiers::SHIFT),
        (Key::D, cmd),
        (Key::V, cmd),
        (Key::C, cmd | Modifiers::ALT),
    ] {
        key(&mut h, k, m);
    }
    key(&mut h, Key::Enter, Modifiers::NONE);
    h.run_steps(3);
    let st = &h.state().st;
    assert!(h.state().ui.renaming.is_none());
    assert_eq!(st.selection.ids(), [1], "the selection did not change");
    let mut renamed = before.clone();
    renamed.surface_mut(1).unwrap().name = st.project.surface(1).unwrap().name.clone();
    assert_eq!(st.project, renamed, "only the name changed");
    assert!(st.project.surface(1).unwrap().name.starts_with("Hall"), "{}", st.project.surface(1).unwrap().name);
    assert_eq!(st.view, View::Map);
}

#[test]
fn show_view_right_click_offers_only_blackout_and_unlock() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = editor();
    h.state_mut().enter_show(0.0);
    h.run_steps(2);
    let before = h.state().st.project.clone();
    click_with(&mut h, egui::pos2(720.0, 400.0), PointerButton::Secondary, Modifiers::NONE);
    assert!(widget(&h, "Blackout").is_some() && widget(&h, "Unlock").is_some());
    assert!(widget(&h, "Duplicate").is_none() && widget(&h, "Select all").is_none(), "no editing items");
    let black = widget(&h, "Blackout").unwrap();
    click_with(&mut h, black.center(), PointerButton::Primary, Modifiers::NONE);
    assert!(h.state().st.blackout);
    assert_eq!(h.state().st.view, View::Show);
    assert_eq!(h.state().st.project, before);
}
