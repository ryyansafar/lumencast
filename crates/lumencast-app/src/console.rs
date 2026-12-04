//! The command field in the bottom bar's middle slot (Advanced): type the same commands the CLI
//! accepts (`help` lists them). The reply replaces the bottom bar's event text for 6 s.

use eframe::egui;
use lumencast_control::host;
use lumencast_core::Command;

use crate::control::{apply_blackout, apply_guides, apply_select, gate, Gate};
use crate::state::EditorState;
use crate::theme::*;

/// A test checks that the example in it works on a new project.
pub const PLACEHOLDER: &str = "Type a command, e.g. pattern S1 plasma  ·  help lists all";
const REPLY_SECONDS: f64 = 6.0;

#[derive(Default)]
pub struct Console {
    input: String,
    /// The last reply, until when to show it, and whether it was an error.
    reply: Option<(String, f64, bool)>,
}

impl Console {
    /// The command field, filling `ui`'s width.
    pub fn show(&mut self, ui: &mut egui::Ui, st: &mut EditorState, now: f64) {
        let resp = ui.add(
            egui::TextEdit::singleline(&mut self.input)
                .hint_text(egui::RichText::new(PLACEHOLDER).color(TEXT_3))
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace)
                .margin(egui::Margin::symmetric(GAP_8 as i8, 3)),
        );
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let line = std::mem::take(&mut self.input);
            if !line.trim().is_empty() {
                let (text, error) = run(&line, st);
                self.reply = Some((text, now + REPLY_SECONDS, error));
            }
            resp.request_focus();
        }
    }

    /// The reply to show in place of the bottom bar's event text, if it is still fresh.
    pub fn reply(&self, now: f64) -> Option<(&str, bool)> {
        self.reply.as_ref().filter(|r| now < r.1).map(|r| (r.0.lines().next().unwrap_or(""), r.2))
    }
}

/// Runs one line on the project as one undo step. Returns the reply and whether it failed.
pub fn run(line: &str, st: &mut EditorState) -> (String, bool) {
    match gate(line, st.locked()) {
        Gate::Blackout(cmds) => {
            return apply_blackout(st, &cmds).map_or_else(|e| (format!("error: {e}"), true), |r| (r, false))
        }
        Gate::Cue(cmds) => {
            return crate::cues::apply_commands(st, &cmds)
                .map_or_else(|e| (format!("error: {e}"), true), |r| (r, false))
        }
        _ => {}
    }
    if line
        .split_whitespace()
        .next()
        .is_some_and(|v| v.eq_ignore_ascii_case("guides") || v.eq_ignore_ascii_case("select"))
    {
        return match host::HostCommand::parse(line) {
            Ok(host::HostCommand::Guides { on }) => (apply_guides(st, on), false),
            Ok(host::HostCommand::Select(what)) => {
                let reply = apply_select(st, what);
                let error = reply.starts_with("error");
                (reply, error)
            }
            Ok(_) => ("error: use guides on|off or select 1 2 3 | all | none | invert".into(), true),
            Err(e) => (e, true),
        };
    }
    match Command::parse(line) {
        Ok(cmd) => {
            let mut next = st.project.clone();
            match host::apply(&mut next, &[cmd]) {
                Ok(reply) => {
                    if next != st.project {
                        st.checkpoint();
                        st.project = next;
                    }
                    (reply, false)
                }
                Err(e) => (format!("error: {e}"), true),
            }
        }
        Err(e) => (format!("error: {e}"), true),
    }
}

#[cfg(test)]
mod tests {
    use lumencast_core::{Pattern, Project};

    use super::*;

    const EXAMPLE: &str = "pattern S1 plasma";

    #[test]
    fn the_placeholder_example_works_on_a_new_project() {
        assert!(PLACEHOLDER.contains(EXAMPLE));
        let mut st = EditorState::new(Project::default(), None);
        let (reply, error) = run(EXAMPLE, &mut st);
        assert!(!error, "{reply}");
        assert_eq!(st.project.surface(1).unwrap().source.pattern, Pattern::Plasma);
        assert!(st.can_undo());
        let before = st.project.clone();
        let (reply, error) = run("opacity S1 7", &mut st);
        assert!(error && reply.starts_with("error"), "{reply}");
        assert_eq!(st.project, before, "a failed command changes nothing");
    }

    #[test]
    fn select_and_lock_from_the_console() {
        let mut st = EditorState::new(lumencast_core::sample::boxes_and_wall(), None);
        assert_eq!(run("select 1 2", &mut st), ("selected S1 S2 on P1".to_string(), false));
        assert_eq!(st.selection.ids(), [1, 2]);
        assert!(!st.can_undo(), "selecting is not an undo step");
        assert_eq!(run("lock S1 on", &mut st).0, "ok surface 1");
        assert!(st.project.surface(1).unwrap().locked && st.can_undo(), "locking is");
        assert!(run("select S7", &mut st).1);
    }

    #[test]
    fn guides_switch_from_the_console_without_an_undo_step() {
        let mut st = EditorState::new(Project::default(), None);
        assert_eq!(run("guides off", &mut st), ("guides off".to_string(), false));
        assert!(!st.guides && !st.can_undo() && !st.dirty);
        assert_eq!(run("guides on", &mut st).0, "guides on");
        st.view = crate::state::View::Show;
        assert_eq!(run("guides", &mut st).0, "guides on (hidden now: Show or Blackout)");
    }
}
