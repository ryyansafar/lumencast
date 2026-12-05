use eframe::egui::{self, Event, Key, Modifiers};

use super::*;
use crate::actions::{Scope, Shortcut};
use crate::keys::{action_for, output_window_keys, When};
use crate::state::Tool;

/// A situation in which keys of `scope` work.
fn when_for(scope: Scope) -> When {
    match scope {
        Scope::Points => When { points: true, ..When::default() },
        Scope::Pen => When { tool: Tool::Pen, ..When::default() },
        Scope::Overlay => When { overlay: true, ..When::default() },
        Scope::Show => When { view: View::Show, ..When::default() },
        _ => When::default(),
    }
}

fn mods(s: &Shortcut) -> Modifiers {
    s.modifiers()
}

#[test]
fn every_action_has_a_unique_id_and_shortcut() {
    let mut ids: Vec<&str> = REGISTRY.iter().map(|e| e.id).collect();
    ids.sort_unstable();
    let n = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), n, "ids are unique");
    assert!(REGISTRY.iter().all(|e| e.action.is_some() || e.sub.is_some() || e.how.is_some()), "nothing does nothing");
    // In every situation, no key belongs to two entries that work at the same time.
    let views = [View::Map, View::Room, View::Show];
    let tools = [Tool::Select, Tool::Rect, Tool::Pen, Tool::Mask];
    for (view, tool, bits) in
        views.iter().flat_map(|v| tools.iter().flat_map(move |t| (0..32u8).map(move |b| (*v, *t, b))))
    {
        let w = When {
            view,
            tool,
            typing: bits & 1 != 0,
            overlay: bits & 2 != 0,
            drawing: bits & 4 != 0,
            points: bits & 8 != 0,
            arrows_free: bits & 16 != 0,
            menu_open: false,
        };
        let mut seen: Vec<(Key, Modifiers, &str)> = Vec::new();
        for e in REGISTRY.iter().filter(|e| e.on.here(MAC) && e.scope.active(&w)) {
            for s in e.keys_for(MAC) {
                if let Some(other) = seen.iter().find(|(k, m, _)| *k == s.key && *m == mods(s)) {
                    panic!("{} and {} share a key in {w:?}", other.2, e.id);
                }
                seen.push((s.key, mods(s), e.id));
            }
        }
    }
    let mnemonics: Vec<Key> = MenuId::BAR.iter().filter_map(|m| m.mnemonic()).collect();
    assert_eq!(mnemonics.len(), 7);
    assert!(mnemonics.iter().enumerate().all(|(i, k)| !mnemonics[i + 1..].contains(k)), "Alt mnemonics are unique");
}

/// Every key in the table reaches its action through the dispatcher that handles it (the
/// editor's keys, or a projector window's), and mouse gestures have no keys.
#[test]
fn every_shortcut_in_the_table_is_handled() {
    for e in REGISTRY.iter().filter(|e| e.on.here(MAC)) {
        if e.scope == Scope::Mouse {
            assert!(e.keys.is_empty() && e.how.is_some(), "{}: a gesture is only described", e.id);
            continue;
        }
        for s in e.keys_for(MAC) {
            let got = if e.scope == Scope::OutputWindow {
                let mut input = egui::InputState::default();
                input.events.push(Event::Key {
                    key: s.key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: mods(s),
                });
                output_window_keys(&mut input).first().copied()
            } else {
                action_for(s.key, mods(s), &when_for(e.scope))
            };
            assert_eq!(got, e.action, "{} ({})", e.id, s.label(MAC));
            if let Some(logical) = s.logical {
                let m = Modifiers { shift: false, ..mods(s) };
                assert_eq!(action_for(logical, m, &when_for(e.scope)), e.action, "{}: the typed character", e.id);
            }
        }
    }
}

#[test]
fn menu_items_and_keys_reach_the_same_handler() {
    for mac in [true, false] {
        for menu in MenuId::BAR.iter().chain([&MenuId::App]) {
            for e in sections(*menu, mac).into_iter().flatten() {
                assert!(e.action.is_some() || e.sub.is_some(), "{}: a menu item does something", e.id);
                if mac != MAC {
                    continue;
                }
                // The item gives `e.action` to run_action; so does its key.
                for s in e.keys_for(mac) {
                    assert_eq!(action_for(s.key, mods(s), &when_for(e.scope)), e.action, "{}", e.id);
                }
            }
        }
    }
    // Every keyed action a user would look for is in the menu bar.
    for id in ["edit.undo", "edit.copy", "edit.paste", "surface.hide", "view.guides", "help.shortcuts", "app.settings"]
    {
        assert!(entry(id).unwrap().slot(MAC).is_some(), "{id} is in the menus");
    }
}

#[test]
fn menus_follow_each_platform() {
    let titles = |m: MenuId, mac: bool| -> Vec<&str> {
        sections(m, mac).into_iter().flatten().map(|e| e.label_for(mac)).collect()
    };
    let app = titles(MenuId::App, true);
    assert_eq!(app.first(), Some(&"About Lumencast"));
    assert!(app.contains(&"Settings…") && app.last() == Some(&"Quit Lumencast"));
    assert!(titles(MenuId::App, false).is_empty(), "no application menu on Windows and Linux");
    assert_eq!(titles(MenuId::File, false).last(), Some(&"Exit"), "Exit, not Quit");
    assert!(titles(MenuId::Edit, false).contains(&"Settings…"), "Settings under Edit");
    assert!(!titles(MenuId::Edit, true).contains(&"Settings…"));
    assert!(titles(MenuId::Help, false).contains(&"About Lumencast"));
    let edit = titles(MenuId::Edit, true);
    for item in
        ["Undo", "Redo", "Cut", "Copy", "Paste", "Duplicate", "Delete", "Select All", "Deselect", "Invert Selection"]
    {
        assert!(edit.contains(&item), "Edit has {item}");
    }
    assert_eq!(&edit[..2], ["Undo", "Redo"]);
}

#[test]
fn the_show_view_keeps_only_blackout_unlock_quit_and_help() {
    let s = MenuState {
        locked: true,
        selected: true,
        surfaces: true,
        copied: true,
        can_undo: true,
        ..MenuState::default()
    };
    for e in REGISTRY.iter().filter(|e| e.slot(MAC).is_some()) {
        if let Some(a) = e.action {
            assert_eq!(enabled(a, &s), allowed_in_show(a), "{}", e.id);
        }
    }
    for a in [
        Action::Duplicate,
        Action::Paste,
        Action::Undo,
        Action::New,
        Action::ToggleHidden,
        Action::View(0),
        Action::Tool(Tool::Rect),
    ] {
        assert!(!enabled(a, &s), "{a:?} is off in Show");
    }
    for a in [Action::Blackout, Action::Unlock, Action::Quit, Action::Shortcuts, Action::UserGuide] {
        assert!(enabled(a, &s), "{a:?} works in Show");
    }
    let edit = MenuState { surfaces: true, ..MenuState::default() };
    assert!(!enabled(Action::Unlock, &edit), "Unlock only while locked");
    assert!(!enabled(Action::Paste, &edit), "Paste with nothing copied");
    assert!(enabled(Action::Paste, &MenuState { copied: true, ..edit.clone() }));
    assert_eq!(checked(Action::ToggleGuides, &MenuState { guides: true, ..edit.clone() }), Some(true));
    assert_eq!(checked(Action::Duplicate, &edit), None);
}

#[test]
fn text_field_focus_routes_copy_and_paste_to_the_text() {
    let paste = || Some("Hall".to_string());
    assert_eq!(route(Action::Copy, true, paste), Route::Text(vec![Event::Copy]));
    assert_eq!(route(Action::Paste, true, paste), Route::Text(vec![Event::Paste("Hall".into())]));
    assert!(
        matches!(route(Action::SelectAll, true, paste), Route::Text(e) if matches!(e[0], Event::Key { key: Key::A, .. }))
    );
    assert_eq!(route(Action::Duplicate, true, paste), Route::Ignore, "surfaces are left alone while typing");
    assert_eq!(route(Action::Blackout, true, paste), Route::Run, "Blackout always works");
    assert_eq!(route(Action::Copy, false, paste), Route::Run, "not typing: copy the surfaces");
    let s = MenuState { typing: true, ..MenuState::default() };
    assert!(enabled(Action::Paste, &s) && enabled(Action::Copy, &s) && enabled(Action::Undo, &s));
}

#[test]
fn native_menu_ids_map_back_to_actions() {
    let s = MenuState {
        recent: vec!["a.ron".into(), "b.ron".into()],
        outputs: vec![(3, "P3".into())],
        ..MenuState::default()
    };
    assert_eq!(action_of_id("edit.copy", &s), Some(Action::Copy));
    assert_eq!(action_of_id("recent:1", &s), Some(Action::OpenRecent(1)));
    assert_eq!(action_of_id("output:0", &s), Some(Action::FocusOutput(3)));
    assert_eq!(action_of_id("size:2", &s), Some(Action::GuideSize(GuideSize::Large)));
    assert_eq!(action_of_id("nope", &s), None);
}

#[test]
fn masks_are_in_the_registry_the_menus_and_the_keys() {
    let none = Modifiers::NONE;
    assert_eq!(action_for(Key::M, none, &When::default()), Some(Action::Tool(Tool::Mask)), "M is the Mask tool");
    assert_eq!(action_for(Key::M, Modifiers::COMMAND, &When::default()), Some(Action::Minimize), "⌘M still minimizes");
    let surface: Vec<&str> = sections(MenuId::Surface, MAC).into_iter().flatten().map(|e| e.label).collect();
    assert!(surface.contains(&"New Mask") && surface.contains(&"Make Mask"), "{surface:?}");
    let e = entry("surface.mask").unwrap();
    let sel = MenuState { selected: true, ..MenuState::default() };
    assert_eq!(label(e, &sel, MAC), "Make Mask");
    assert_eq!(
        label(e, &MenuState { masks: true, ..sel.clone() }, MAC),
        "Make Normal Surface",
        "every selected one is a mask"
    );
    assert!(enabled(Action::ToggleMask, &sel) && !enabled(Action::ToggleMask, &MenuState::default()));
    assert!(!enabled(Action::ToggleMask, &MenuState { locked: true, ..sel }), "not in the locked Show view");
    assert_eq!(route(Action::ToggleMask, true, || None), Route::Ignore, "left alone while typing");
    // The Mask tool places points like the pen: Enter, Backspace and Esc work the same.
    let mask = When { tool: Tool::Mask, drawing: true, ..When::default() };
    assert_eq!(action_for(Key::Enter, none, &mask), Some(Action::PenFinish));
    assert_eq!(action_for(Key::Backspace, none, &mask), Some(Action::PenUndo));
    assert_eq!(action_for(Key::Escape, none, &mask), Some(Action::PenCancel));
    let rows = crate::shortcuts::rows(MAC, "mask");
    assert!(rows.iter().any(|r| r.ids.contains(&"tool.mask")) && rows.iter().any(|r| r.ids.contains(&"mouse.mask")));
}
