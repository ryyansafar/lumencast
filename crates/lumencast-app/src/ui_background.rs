//! The editor in the background (GPU, skips without one): with the editor window covered or
//! minimised and no output window visible, eframe calls only `App::logic`, never `App::ui`.
//! Control commands, cue playback and blackout must still be answered from there, and the Show
//! lock must still hold.

use std::net::TcpListener;
use std::time::{Duration, Instant};

use egui_kittest::Harness;

use crate::app::App;
use crate::control::Control;
use crate::state::View;
use crate::ui_harness::*;

/// Starts the control server on a free port and returns its address.
fn control_on_free_port(h: &mut Harness<'static, App>) -> String {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let control = Control::start_on(h.ctx.clone(), [port]);
    assert!(matches!(control, Control::Running { .. }), "{}", control.label());
    h.state_mut().control = Some(control);
    format!("127.0.0.1:{port}")
}

/// Sends `line` from another thread and runs only `App::logic` (as eframe does while the window
/// is hidden) until the reply arrives.
fn send_while_hidden(h: &mut Harness<'static, App>, addr: &str, line: &str) -> String {
    let (addr, line) = (addr.to_string(), line.to_string());
    let client = std::thread::spawn(move || lumencast_control::request(&addr, &line, Duration::from_secs(5)));
    let ctx = h.ctx.clone();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !client.is_finished() {
        assert!(Instant::now() < deadline, "no answer while the editor window was hidden");
        h.state_mut().background_logic(&ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
    client.join().unwrap().expect("reply").join("\n")
}

#[test]
fn control_commands_are_answered_while_ui_does_not_run() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = harness(false, false);
    h.run_steps(2);
    let addr = control_on_free_port(&mut h);
    let reply = send_while_hidden(&mut h, &addr, "status");
    assert!(reply.contains("projector(s)") && reply.contains("editor window"), "{reply}");
    let reply = send_while_hidden(&mut h, &addr, "opacity 1 0.5");
    assert!(!reply.starts_with("error"), "{reply}");
    assert_eq!(h.state().st.project.surface(1).unwrap().opacity, 0.5, "the edit reached the project");
    assert!(h.state().bg.background_passes > 0);
}

#[test]
fn a_hidden_editor_plays_cues_in_show_but_never_edits() {
    if !gpu_available() {
        return eprintln!("no GPU; skipping");
    }
    let mut h = crate::ui_cues::two_cues();
    h.state_mut().st.view = View::Show;
    h.run_steps(2);
    let locked = h.state().st.project.clone();
    let addr = control_on_free_port(&mut h);

    assert!(send_while_hidden(&mut h, &addr, "go").contains('1'));
    assert_eq!(h.state().st.current_cue().map(|c| c.number), Some(1.0));
    send_while_hidden(&mut h, &addr, "go");
    assert_eq!(h.state().st.current_cue().map(|c| c.number), Some(2.0), "GO while hidden");
    send_while_hidden(&mut h, &addr, "back");
    assert_eq!(h.state().st.current_cue().map(|c| c.number), Some(1.0), "Back while hidden");

    send_while_hidden(&mut h, &addr, "blackout on");
    assert!(h.state().st.blackout, "blackout while hidden");
    send_while_hidden(&mut h, &addr, "blackout off");
    assert!(!h.state().st.blackout);

    let refused = send_while_hidden(&mut h, &addr, "opacity 1 0.2");
    assert_eq!(refused, crate::control::LOCKED_REPLY);
    assert_eq!(h.state().st.project, locked, "the locked project never changes");
    assert_eq!(h.state().st.view, View::Show);
}
