//! The cue list on the whole editor (GPU, skips without one): record two cues from the Cues
//! panel, run them in the locked Show view with Space, Shift+Space and a typed number, and check
//! that Backspace never fires a cue and the locked project never changes. With
//! `LUMENCAST_UI_SNAPSHOTS=1` it also writes the Cues panel, the Show view's cue display and the
//! phone remote card to `design/screenshots/`.

use eframe::egui::{self, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumencast_core::sample;

use crate::app::App;
use crate::state::View;
use crate::ui_harness::*;

fn key(h: &Harness<'static, App>, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        h.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
    }
}

fn number(h: &Harness<'static, App>) -> Option<f32> {
    let app = h.state();
    app.st.current_cue().map(|c| c.number)
}

/// The sample with two cues recorded from the Cues panel: 1 (the sample's looks) and 2 (the
/// wall on Plasma, blue). Both cut (no fade) so each step shows at once.
pub(crate) fn two_cues() -> Harness<'static, App> {
    let mut h = harness(false, false);
    h.state_mut().open_sample(sample::boxes_and_wall(), None, false);
    close_output_windows(&mut h);
    h.state_mut().st.cues.panel_open = true;
    h.run_steps(3);
    h.get_by_label("Record").click();
    h.run_steps(2);
    command(&mut h, "pattern 1 plasma");
    command(&mut h, "color 1 0 0.4 1");
    h.run_steps(1);
    h.get_by_label("Record").click();
    h.run_steps(2);
    command(&mut h, "cue-fade 1 0");
    command(&mut h, "cue-fade 2 0");
    command(&mut h, "pattern 1 rings");
    h.run_steps(2);
    h
}

#[test]
fn record_two_cues_and_run_them_in_show() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = two_cues();
    let cues: Vec<f32> = h.state().st.project.cues.cues.iter().map(|c| c.number).collect();
    assert_eq!(cues, [1.0, 2.0], "two cues recorded from the panel");
    assert_eq!(h.state().st.project.cues.cues[1].looks[&1].source.pattern, lumencast_core::Pattern::Plasma);

    key(&h, Key::Num3, Modifiers::NONE);
    h.run_steps(2);
    go_live_anyway(&mut h);
    assert_eq!(h.state().st.view, View::Show);
    let locked = h.state().st.project.to_ron().unwrap();

    // Backspace never fires a cue.
    key(&h, Key::Backspace, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(number(&h), None, "Backspace fired a cue");
    key(&h, Key::Space, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(number(&h), Some(1.0), "Space is GO: the first cue");
    key(&h, Key::Space, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(number(&h), Some(2.0));
    let shown = h.state().st.output_project().surface(1).unwrap().source.clone();
    assert_eq!(
        (shown.pattern, shown.color_a),
        (lumencast_core::Pattern::Plasma, [0.0, 0.4, 1.0]),
        "cue 2 is on the outputs"
    );
    key(&h, Key::Space, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(number(&h), Some(2.0), "GO at the last cue stays there");
    key(&h, Key::Space, Modifiers::SHIFT);
    h.run_steps(2);
    assert_eq!(number(&h), Some(1.0), "Shift+Space is Back");

    // A typed number: shown while typed, Backspace removes a digit (never GO), Enter jumps.
    key(&h, Key::Num2, Modifiers::NONE);
    key(&h, Key::Num7, Modifiers::NONE);
    h.run_steps(1);
    assert_eq!(h.state().st.cues.typed, "27");
    key(&h, Key::Backspace, Modifiers::NONE);
    h.run_steps(1);
    assert_eq!((h.state().st.cues.typed.as_str(), number(&h)), ("2", Some(1.0)), "Backspace only removed a digit");
    key(&h, Key::Enter, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!((number(&h), h.state().st.cues.typed.as_str()), (Some(2.0), ""), "2 Enter jumped to cue 2");
    key(&h, Key::Num9, Modifiers::NONE);
    key(&h, Key::Escape, Modifiers::NONE);
    key(&h, Key::Enter, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!((number(&h), h.state().st.view), (Some(2.0), View::Show), "Esc cancelled; still locked");

    // The GO button and Blackout work too; Blackout wins over the cue.
    h.get_by_label("Back").click();
    h.run_steps(2);
    assert_eq!(number(&h), Some(1.0));
    key(&h, Key::B, Modifiers::NONE);
    h.run_steps(1);
    assert!(h.state().st.output_project().projectors.iter().all(|p| p.blackout));
    key(&h, Key::B, Modifiers::NONE);
    h.get_by_label("GO").click();
    h.run_steps(2);
    assert_eq!(number(&h), Some(2.0));
    assert_eq!(h.state().st.project.to_ron().unwrap(), locked, "the locked project never changed");

    // Unlocking (Cmd+L twice) writes the show's looks in, so the outputs stay as they are.
    key(&h, Key::L, Modifiers::COMMAND);
    h.run_steps(1);
    key(&h, Key::L, Modifiers::COMMAND);
    h.run_steps(3);
    assert_eq!(h.state().st.view, View::Map);
    assert_eq!(h.state().st.project.surface(1).unwrap().source, shown);
}

fn enabled() -> bool {
    std::env::var("LUMENCAST_UI_SNAPSHOTS").as_deref() == Ok("1")
}

fn save(h: &mut Harness<'static, App>, name: &str) {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/screenshots");
    std::fs::create_dir_all(&dir).expect("design/screenshots");
    let img = h.render().unwrap_or_else(|e| panic!("rendering {name} failed: {e}"));
    let path = dir.join(name);
    img.save(&path).unwrap_or_else(|e| panic!("saving {} failed: {e}", path.display()));
    println!("wrote {}", path.display());
}

#[test]
fn cue_snapshots() {
    if !enabled() {
        return println!("LUMENCAST_UI_SNAPSHOTS is not set; skipping");
    }
    let mut h = two_cues();
    command(&mut h, "cue-record 3 Finale");
    let ids: Vec<u32> = h.state().st.project.cues.cues.iter().map(|c| c.id).collect();
    {
        let st = &mut h.state_mut().st;
        st.edit_cue(ids[0], |c| c.name = "Doors open".into());
        st.edit_cue(ids[1], |c| {
            c.name = "Storm".into();
            c.fade = std::time::Duration::from_secs(4);
            c.notes = "Wait for the thunder cue from sound".into();
        });
        st.edit_cue(ids[2], |c| {
            c.follow = Some(std::time::Duration::from_secs(8));
            c.blackout = true;
        });
        st.cues.selected = Some(ids[1]);
    }
    h.run_steps(4);
    save(&mut h, "29_cues_panel.png");

    key(&h, Key::Num3, Modifiers::NONE);
    h.run_steps(2);
    go_live_anyway(&mut h);
    key(&h, Key::Space, Modifiers::NONE);
    h.run_steps(2);
    key(&h, Key::Space, Modifiers::NONE);
    h.run_steps(3);
    key(&h, Key::Num3, Modifiers::NONE);
    h.run_steps(3);
    save(&mut h, "30_show_cues.png");

    let mut card = Harness::builder()
        .with_size(egui::vec2(460.0, 200.0))
        .with_pixels_per_point(PPP)
        .with_context_setup(crate::theme::install)
        .wgpu()
        .build_ui(|ui| {
            egui::Frame::new().fill(crate::theme::BG_1).inner_margin(16.0).show(ui, |ui| {
                crate::remote_ui::phone_card(ui, "http://192.168.1.20:9102/remote", "4821");
            });
        });
    card.run_steps(2);
    let img = card.render().expect("render the phone card");
    let path =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../design/screenshots/31_phone_remote.png");
    img.save(&path).expect("save the phone card");
    println!("wrote {}", path.display());
}
