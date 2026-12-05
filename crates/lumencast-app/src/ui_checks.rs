//! Whole-editor checks in a headless harness (they need a GPU and skip without one):
//! the stability rule (design spec §3.4), the Show lock (§4.11, fuzzed) and the blackout keys.

use eframe::egui::{self, Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use lumencast_core::sample;

use crate::state::View;
use crate::ui_harness::*;

fn key(h: &egui_kittest::Harness<'static, crate::app::App>, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        h.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
    }
}

fn open_sample(h: &mut egui_kittest::Harness<'static, crate::app::App>) {
    h.state_mut().open_sample(sample::boxes_and_wall(), None, false);
    close_output_windows(h);
}

/// Toggling Advanced never moves a Simple control and never changes the stage (§3.4).
#[test]
fn advanced_moves_nothing() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let rects = |advanced: bool, view: View| {
        let mut h = harness(advanced, false);
        open_sample(&mut h);
        h.state_mut().st.view = view;
        h.run_steps(4);
        (widget_rects(&h), h.state().raster)
    };
    for view in [View::Map, View::Room] {
        let (simple, raster_simple) = rects(false, view);
        let (advanced, raster_advanced) = rects(true, view);
        assert_eq!(raster_simple, raster_advanced, "{view:?}: the stage moved");
        assert!(simple.len() > 15, "{view:?}: only {} widgets found", simple.len());
        for (label, rect) in &simple {
            let same = advanced.iter().any(|(l, r)| {
                l == label && (r.min - rect.min).length() < 0.5 && (r.size() - rect.size()).length() < 0.5
            });
            assert!(same, "{view:?}: '{label}' at {rect:?} moved or vanished when Advanced was turned on");
        }
    }
}

/// 500 random clicks and key presses in Show leave the project byte-identical (§8a A3).
#[test]
fn show_lock_survives_random_input() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = harness(false, false);
    open_sample(&mut h);
    let file = temp_data_dir().join("show.ron");
    h.state_mut().save_to(file).unwrap();
    h.state_mut().enter_show(0.0);
    h.run_steps(2);
    let before = h.state().st.project.to_ron().unwrap();
    let keys = [
        Key::Delete,
        Key::Backspace,
        Key::Z,
        Key::D,
        Key::O,
        Key::Escape,
        Key::Enter,
        Key::Tab,
        Key::Num1,
        Key::Num2,
        Key::V,
        Key::R,
        Key::P,
        Key::ArrowLeft,
        Key::ArrowDown,
        Key::B,
        Key::Space,
    ];
    let mut seed: u64 = 0x5eed_1234_abcd_ef01;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for i in 0..500 {
        let r = next();
        if r % 2 == 0 {
            let pos = egui::pos2((r >> 8) as f32 % WIDTH, (r >> 24) as f32 % HEIGHT);
            click(&h, pos);
        } else {
            let k = keys[(r >> 8) as usize % keys.len()];
            let modifiers = match (r >> 20) % 3 {
                0 => Modifiers::NONE,
                1 => Modifiers::COMMAND,
                _ => Modifiers::COMMAND | Modifiers::SHIFT,
            };
            key(&h, k, modifiers);
        }
        h.run_steps(1);
        assert_eq!(h.state().st.view, View::Show, "step {i}: the show was left without Unlock");
    }
    h.state_mut().st.blackout = false;
    assert_eq!(h.state().st.project.to_ron().unwrap(), before, "the locked project changed");
    assert!(!h.state().st.dirty);

    // The same kind of input on the unlocked stage does change things, so the input above
    // really reached the editor. (Only the stage: elsewhere a click could open a file dialog.)
    h.state_mut().unlock();
    h.run_steps(1);
    for _ in 0..200 {
        let r = next();
        if r % 3 == 0 {
            key(&h, [Key::ArrowLeft, Key::ArrowDown, Key::Delete][(r >> 8) as usize % 3], Modifiers::NONE);
        } else {
            let pos = egui::pos2(336.0 + (r >> 8) as f32 % 1080.0, 160.0 + (r >> 24) as f32 % 680.0);
            click(&h, pos);
        }
        h.run_steps(1);
    }
    assert_ne!(h.state().st.project.to_ron().unwrap(), before, "unlocked, the same input edits the project");
}

#[test]
fn blackout_keys_and_unlock_work_in_every_view() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = harness(false, false);
    open_sample(&mut h);
    h.run_steps(2);
    key(&h, Key::B, Modifiers::NONE);
    h.run_steps(1);
    assert!(h.state().st.blackout, "B blacks out");
    key(&h, Key::Num3, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(h.state().st.view, View::Map, "an untitled project asks before going live");
    assert!(h.state().show.save_prompt);
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    assert_eq!(h.state().st.view, View::Map, "Cancel stays in the editor");
    key(&h, Key::Num3, Modifiers::NONE);
    h.run_steps(2);
    h.get_by_label("Go live anyway").click();
    h.run_steps(2);
    assert_eq!(h.state().st.view, View::Show, "3 enters Show");
    key(&h, Key::B, Modifiers::COMMAND);
    h.run_steps(1);
    assert!(!h.state().st.blackout, "Cmd+B works while locked");
    key(&h, Key::Escape, Modifiers::NONE);
    key(&h, Key::Num1, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(h.state().st.view, View::Show, "Esc and 1 do not leave the show");
    key(&h, Key::L, Modifiers::COMMAND);
    h.run_steps(1);
    assert_eq!(h.state().st.view, View::Show, "one Cmd+L only says how to unlock");
    assert!(
        h.state().st.status.starts_with("Press ⌘L again to unlock") || h.state().st.status.starts_with("Press Ctrl+L")
    );
    key(&h, Key::L, Modifiers::NONE);
    h.run_steps(1);
    assert_eq!(h.state().st.view, View::Show, "L alone never unlocks");
    key(&h, Key::L, Modifiers::COMMAND);
    h.run_steps(1);
    assert_eq!(h.state().st.view, View::Map, "a second Cmd+L within 2 s unlocks");
}

/// Renaming a surface: type a name, press Enter, and it sticks. Keys typed into the field
/// (B, digits, Backspace, arrows) must not trigger shortcuts or move the surface.
#[test]
fn rename_with_enter_commits() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = harness(false, false);
    open_sample(&mut h);
    let id = h.state().st.project.projectors[0].surfaces[0].id;
    let before = h.state().st.project.surface(id).unwrap().shape.clone();
    h.state_mut().st.select_surface(Some(id));
    h.state_mut().ui.renaming = Some((id, String::new()));
    h.run_steps(3);
    h.event(egui::Event::Text("Back wall 2".into()));
    key(&h, Key::ArrowLeft, Modifiers::NONE);
    key(&h, Key::Backspace, Modifiers::NONE);
    h.run_steps(2);
    key(&h, Key::Enter, Modifiers::NONE);
    h.run_steps(4);
    let app = h.state();
    assert!(app.ui.renaming.is_none(), "still renaming after Enter");
    let s = app.st.project.surface(id).unwrap();
    assert_eq!(s.name, "Back wall2", "name not committed");
    assert_eq!(s.shape, before, "typing moved the surface");
    assert!(!app.st.project.projectors[0].blackout, "typing B toggled blackout");
    assert_eq!(app.st.view, View::Map, "typing a digit switched views");
}

/// Values an agent set through the command language are not clamped by opening Look.
#[test]
fn look_numeric_fields_keep_full_command_ranges() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = harness(false, false);
    open_sample(&mut h);
    command(&mut h, "speed 1 8");
    command(&mut h, "scale 1 0.05");
    h.state_mut().st.select_surface(Some(1));
    h.run_steps(5);
    let s = h.state().st.project.surface(1).unwrap();
    assert_eq!(s.source.speed, 8.0);
    assert_eq!(s.source.scale, 0.05);
}

/// While the show is locked the project menu's Settings item is visibly disabled.
#[test]
fn settings_is_disabled_while_locked() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = harness(false, false);
    open_sample(&mut h);
    h.state_mut().enter_show(0.0);
    h.run_steps(2);
    let menu = h.get_by_label_contains("Untitled");
    menu.click();
    h.run_steps(2);
    let settings = h.get_by_label("Settings…");
    assert!(settings.accesskit_node().is_disabled());
}

/// A successful autosave refreshes the file-risk clock instead of leaving it at the first edit.
#[test]
fn autosave_success_refreshes_the_not_saved_clock() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = harness(false, false);
    open_sample(&mut h);
    command(&mut h, "opacity 1 0.5");
    {
        let app = h.state_mut();
        app.st.dirty = true;
        app.now = 100.0;
        app.file_tick(100.0);
        assert_eq!(app.files.dirty_since, Some(100.0));
        app.now = 131.0;
        app.file_tick(131.0);
        assert_eq!(app.files.dirty_since, Some(131.0));
        assert_eq!(app.files.autosave_error, None);
    }
}

#[test]
fn after_a_crash_during_the_show_the_recovery_bar_goes_back_to_show() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = harness(false, false);
    {
        let app = h.state_mut();
        let autosave = app.data_dir.join("crashed.autosave.ron");
        sample::boxes_and_wall().save(&autosave).unwrap();
        app.files.recovery = Some(crate::autosave::Recovery { autosave, modified: std::time::SystemTime::now() });
        app.prefs.show_running = Some(crate::prefs::ShowRunning { project: None });
    }
    h.run_steps(2);
    assert!(h.query_by_label("Restore only").is_some(), "plain Restore is still there");
    h.get_by_label("Restore and go back to Show").click();
    h.run_steps(2);
    let app = h.state();
    assert_eq!(app.st.view, View::Show, "one click: restored and locked again");
    assert_eq!(app.st.project.surface_count(), sample::boxes_and_wall().surface_count());
    assert!(app.files.recovery.is_none());
    assert!(app.prefs.show_running.is_some(), "the show runs again, so a new crash is still caught");
}
