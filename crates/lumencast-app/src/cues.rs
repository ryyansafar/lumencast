//! The cue list in the editor (no UI here): playback state, GO / Back / jump / Release from keys,
//! buttons, text commands and remote triggers, recording and editing cues (one undo step each),
//! on-enter commands, and the frame the outputs show.
//!
//! Playing a cue never edits the project directly: the looks it sets live in the cue player, and
//! whenever the show is not locked they are written into the project as one undo step
//! ([`EditorState::commit_cues`]). So in Map the Look panel always shows what is on the wall, and
//! in the locked Show view the project never changes at all (the lock's guard stays exact). The
//! first frame after unlocking writes the show's looks in, so unlocking never changes the
//! outputs.

use std::borrow::Cow;

use lumencast_core::cue::format_number;
use lumencast_core::{Command, CoreError, CuePlayer, Fired, Layer, Look, Project};

use crate::state::EditorState;

/// Playback and panel state. Runtime only: never saved, reset when another project opens.
#[derive(Default)]
pub struct CueState {
    pub player: CuePlayer,
    /// The player's clock: `ctx.input().time` this frame.
    pub now: f64,
    /// The cue picked in the Cues panel (Update, Rename, the settings below the list).
    pub selected: Option<u32>,
    /// Blind: clicking a cue in the panel only picks it; nothing changes on the outputs.
    pub blind: bool,
    /// The cue number being typed in the Show view (digits and one point).
    pub typed: String,
    /// Cues that started this frame, whose on-enter commands still have to run.
    pending: Vec<Fired>,
    /// The Cues panel is docked at the right of the stage.
    pub panel_open: bool,
    /// The panel was opened by itself once for this project (it has cues).
    pub panel_shown: bool,
    /// The frame started in the locked Show view: nothing may reach the project before it ends.
    frame_locked: bool,
}

/// Most characters in a typed cue number (`9999.999`).
const MAX_TYPED: usize = 8;

impl CueState {
    /// Adds a typed character (`0`-`9` or `.`) to the Show view's cue number.
    pub fn type_char(&mut self, c: char) {
        let ok = c.is_ascii_digit() || (c == '.' && !self.typed.contains('.'));
        if ok && self.typed.len() < MAX_TYPED {
            self.typed.push(c);
        }
    }
}

impl EditorState {
    fn fired(&mut self, verb: &str, fired: Result<Fired, String>) -> Result<String, String> {
        match fired {
            Ok(f) => {
                let reply = format!("{verb}: {}", f.label);
                self.status = reply.clone();
                self.cues.selected = Some(f.cue);
                self.cues.pending.push(f);
                Ok(reply)
            }
            Err(e) => {
                self.status = format!("Can't {}: {e}", verb.to_ascii_lowercase());
                Err(e)
            }
        }
    }

    /// GO: the next cue.
    pub fn cue_go(&mut self) -> Result<String, String> {
        let fired = self.cues.player.go(&self.project.cues, &self.project, self.cues.now);
        self.fired("GO", fired)
    }

    /// Back: the cue before the current one.
    pub fn cue_back(&mut self) -> Result<String, String> {
        let fired = self.cues.player.back(&self.project.cues, &self.project, self.cues.now);
        self.fired("Back", fired)
    }

    /// Jumps to the cue with this number.
    pub fn cue_jump(&mut self, number: f32) -> Result<String, String> {
        let fired = self.cues.player.jump(&self.project.cues, &self.project, number, self.cues.now);
        self.fired("Jump", fired)
    }

    /// Fires cue `id` (a click in the Cues panel).
    pub fn cue_fire(&mut self, id: u32) -> Result<String, String> {
        let fired = self
            .cues
            .player
            .fire(&self.project.cues, &self.project, id, self.cues.now)
            .ok_or_else(|| "that cue is gone".to_string());
        self.fired("Fire", fired)
    }

    /// Jumps to the number typed in the Show view, and clears it.
    pub fn cue_jump_typed(&mut self) -> Result<String, String> {
        let typed = std::mem::take(&mut self.cues.typed);
        match lumencast_core::cue::parse_number(&typed) {
            Ok(n) => self.cue_jump(n),
            Err(e) => {
                self.status = format!("Can't jump: {e}");
                Err(e)
            }
        }
    }

    /// Ends finished fades and fires a follow that is due. Call once a frame.
    pub fn cue_tick(&mut self) {
        if let Some(f) = self.cues.player.tick(&self.project.cues, &self.project, self.cues.now) {
            self.status = format!("Follow: {}", f.label);
            self.cues.selected = Some(f.cue);
            self.cues.pending.push(f);
        }
    }

    /// Release: follow timers stop until the next GO.
    pub fn cue_release(&mut self) -> String {
        self.cues.player.release();
        self.status = "Released: follow timers stopped until the next GO".into();
        "released: follow timers stopped until the next go".into()
    }

    /// Writes the looks cues set into the project as one undo step. Does nothing while the show
    /// is locked (the outputs show them anyway). Call once a frame.
    pub fn commit_cues(&mut self) {
        if self.locked() || self.cues.frame_locked {
            return;
        }
        let mut next = self.project.clone();
        if self.cues.player.commit(&mut next) && next != self.project {
            self.checkpoint();
            self.project = next;
        }
    }

    /// Call at the start of every frame, before the Show lock's guard: commits the looks cues
    /// played (when unlocked) and notes whether the frame started locked.
    pub fn begin_cue_frame(&mut self) {
        self.cues.frame_locked = false;
        self.commit_cues();
        self.cues.frame_locked = self.locked();
    }

    /// Runs the on-enter commands of cues that started since the last call. The cues' looks go
    /// in first (when allowed), so an on-enter edit is not overwritten by them.
    pub fn run_cue_commands(&mut self) {
        if !self.cues.pending.is_empty() {
            self.commit_cues();
        }
        for fired in std::mem::take(&mut self.cues.pending) {
            for line in &fired.on_enter {
                let (reply, error) = self.on_enter(line);
                if error {
                    self.status = format!("{}: on-enter '{line}' failed: {reply}", fired.label);
                    log::warn!("{}", self.status);
                }
            }
        }
    }

    /// One on-enter command: like a typed command, but never cue playback (a cue that starts
    /// another one is what Follow is for, and a loop could never be stopped), and in the locked
    /// Show view only what the lock allows.
    fn on_enter(&mut self, line: &str) -> (String, bool) {
        if Command::parse(line).is_ok_and(|c| c.is_cue_playback()) {
            return ("cues cannot start other cues from on-enter; use Follow".into(), true);
        }
        if self.locked() {
            if let crate::control::Gate::Refuse(reply) = crate::control::gate(line, true) {
                return (reply, true);
            }
        }
        crate::console::run(line, self)
    }

    /// Records a new cue after the last one from every surface's look, or only the selected
    /// surfaces' with `selected_only`. One undo step; the new cue is picked.
    pub fn record_cue(&mut self, selected_only: bool) -> Option<u32> {
        self.commit_cues();
        let ids = self.selection.ids().to_vec();
        if selected_only && ids.is_empty() {
            self.status = "Select the surfaces to record first".into();
            return None;
        }
        let looks = self.project.capture_looks(selected_only.then_some(ids.as_slice()));
        let mut next = self.project.clone();
        match next.cues.record(None, "", looks) {
            Ok(id) => {
                self.checkpoint();
                self.project = next;
                let cue = self.project.cues.get(id).expect("just recorded");
                self.status = format!("Recorded {} ({} surfaces)", cue.label(), cue.looks.len());
                self.cues.selected = Some(id);
                self.cues.panel_open = true;
                self.cues.panel_shown = true;
                Some(id)
            }
            Err(e) => {
                self.status = format!("Can't record: {e}");
                None
            }
        }
    }

    /// Records the current looks into cue `id`: every surface, or with `selected_only` just the
    /// selected ones (added to what the cue already sets). One undo step.
    pub fn update_cue(&mut self, id: u32, selected_only: bool) {
        self.commit_cues();
        let ids = self.selection.ids().to_vec();
        let looks = self.project.capture_looks(selected_only.then_some(ids.as_slice()));
        if looks.is_empty() {
            self.status = "Select the surfaces to update first".into();
            return;
        }
        self.edit_cue(id, |c| {
            if selected_only {
                c.looks.extend(looks);
            } else {
                c.looks = looks;
            }
        });
        if let Some(c) = self.project.cues.get(id) {
            self.status = format!("Updated {} ({} surfaces)", c.label(), c.looks.len());
        }
    }

    /// Changes cue `id` as one undo step (checked; an invalid change is refused).
    pub fn edit_cue(&mut self, id: u32, change: impl FnOnce(&mut lumencast_core::Cue)) -> bool {
        self.edit_cue_gesture(id, false, change)
    }

    /// Like [`Self::edit_cue`], but a slider drag (`pointer` down) makes only one undo step.
    pub fn edit_cue_gesture(&mut self, id: u32, pointer: bool, change: impl FnOnce(&mut lumencast_core::Cue)) -> bool {
        let mut next = self.project.clone();
        let Some(cue) = next.cues.get_mut(id) else { return false };
        change(cue);
        if next == self.project {
            return false;
        }
        if let Err(e) = next.cues.validate() {
            self.status = format!("Can't change the cue: {e}");
            return false;
        }
        self.checkpoint_gesture(pointer);
        self.project = next;
        true
    }

    /// Changes the cue list as one undo step (checked; an invalid list is refused).
    pub fn edit_cue_list(&mut self, change: impl FnOnce(&mut lumencast_core::CueList) -> Result<(), String>) -> bool {
        let mut next = self.project.clone();
        if let Err(e) = change(&mut next.cues) {
            self.status = format!("Can't change the cues: {e}");
            return false;
        }
        self.apply_cues(next)
    }

    fn apply_cues(&mut self, next: Project) -> bool {
        if next == self.project {
            return false;
        }
        if let Err(e) = next.cues.validate() {
            self.status = format!("Can't change the cues: {e}");
            return false;
        }
        self.checkpoint();
        self.project = next;
        true
    }

    /// Renumbers cue `id` (the list re-sorts).
    pub fn renumber_cue(&mut self, id: u32, number: f32) -> bool {
        self.edit_cue_list(|l| l.renumber(id, number))
    }

    pub fn duplicate_cue(&mut self, id: u32) {
        let mut new_id = None;
        if self.edit_cue_list(|l| l.duplicate(id).map(|n| new_id = Some(n))) {
            self.cues.selected = new_id;
        }
    }

    pub fn delete_cue(&mut self, id: u32) {
        let label = self.project.cues.get(id).map(|c| c.label());
        if self.edit_cue_list(|l| if l.remove(id) { Ok(()) } else { Err("that cue is gone".into()) }) {
            self.status = format!("Deleted {}", label.unwrap_or_default());
            if self.cues.selected == Some(id) {
                self.cues.selected = None;
            }
        }
    }

    /// Moves cue `id` to position `to` (drag to reorder; it is renumbered to fit).
    pub fn move_cue(&mut self, id: u32, to: usize) {
        self.edit_cue_list(|l| {
            l.move_to(id, to);
            Ok(())
        });
    }

    /// The cue that went last, if it still exists.
    pub fn current_cue(&self) -> Option<&lumencast_core::Cue> {
        self.project.cues.get(self.cues.player.current?)
    }

    /// The cue GO would start.
    pub fn next_cue(&self) -> Option<&lumencast_core::Cue> {
        self.project.cues.get(self.cues.player.next_cue(&self.project.cues)?)
    }

    /// `Cue 2 · Sunset` for the bottom bar and the outputs strip, while a cue has gone.
    pub fn cue_chip(&self) -> Option<String> {
        let c = self.current_cue()?;
        let fading =
            self.cues.player.fade_progress(self.cues.now).map_or(String::new(), |p| format!("  {:.0} %", p * 100.0));
        Some(format!("Cue {} · {}{fading}", format_number(c.number), c.title()))
    }

    /// What the outputs show now: the project with the cues' looks, fades and cue blackout, and
    /// the global blackout; plus the surfaces drawn with a second (incoming) layer.
    pub fn output_frame(&self) -> (Cow<'_, Project>, Vec<Layer>) {
        let cues = self.cues.player.active();
        if !self.blackout && !cues {
            return (Cow::Borrowed(&self.project), Vec::new());
        }
        let mut p = self.project.clone();
        let layers = if cues { self.cues.player.apply_frame(&mut p, self.cues.now) } else { Vec::new() };
        if self.blackout {
            p.projectors.iter_mut().for_each(|p| p.blackout = true);
        }
        (Cow::Owned(p), layers)
    }

    /// The project cameras should follow: the outputs' looks, except that a surface fading to a
    /// camera already asks for it (so the picture is there when the fade needs it).
    pub fn camera_project(&self) -> Cow<'_, Project> {
        if !self.cues.player.active() {
            return Cow::Borrowed(&self.project);
        }
        let mut p = self.project.clone();
        let layers = self.cues.player.apply_frame(&mut p, self.cues.now);
        for l in layers.iter().filter(|l| {
            matches!(l.incoming.source.kind, lumencast_core::SourceKind::Camera { .. })
                || l.incoming.source.kind.follows_people()
        }) {
            if let Some(s) = p.surface_mut(l.surface) {
                Look { opacity: s.opacity, ..l.incoming.clone() }.apply(s);
            }
        }
        Cow::Owned(p)
    }
}

/// Runs cue playback commands (`go`, `back`, `cue <n>`, `release`), `cues` and blackouts from
/// the console, the control port or MCP. Allowed while the show is locked: they change what the
/// outputs show, never the project.
pub fn apply_commands(st: &mut EditorState, cmds: &[Command]) -> Result<String, CoreError> {
    let mut replies = Vec::new();
    for c in cmds {
        let reply = match c {
            Command::CueGo => st.cue_go(),
            Command::CueBack => st.cue_back(),
            Command::CueJump { number } => st.cue_jump(*number),
            Command::CueRelease => Ok(st.cue_release()),
            Command::CueList => Ok(st.project.cues.describe(st.cues.player.current)),
            Command::Blackout { .. } => {
                crate::control::apply_blackout(st, std::slice::from_ref(c)).map_err(|e| e.to_string())
            }
            other => Err(format!("'{other:?}' is not a cue command")),
        };
        replies.push(reply.map_err(CoreError::Invalid)?);
    }
    Ok(replies.join("\n"))
}

#[cfg(test)]
mod tests {
    use lumencast_core::{Project, Shape};

    use super::*;
    use crate::control::{gate, Gate};
    use crate::state::View;

    fn editor() -> EditorState {
        let mut p = Project::default();
        let pid = p.projectors[0].id;
        p.add_quad(pid, "Right", Shape::default_quad_corners()).unwrap();
        let mut st = EditorState::new(p, None);
        for line in ["pattern 1 solid", "color 1 1 0 0"] {
            crate::console::run(line, &mut st);
        }
        st
    }

    fn run(st: &mut EditorState, line: &str) -> Result<String, CoreError> {
        match gate(line, st.locked()) {
            Gate::Cue(cmds) => apply_commands(st, &cmds),
            Gate::Refuse(r) => Err(CoreError::Invalid(r)),
            _ => {
                let (reply, error) = crate::console::run(line, st);
                if error {
                    Err(CoreError::Invalid(reply))
                } else {
                    Ok(reply)
                }
            }
        }
    }

    #[test]
    fn recording_and_playing_cues_in_the_editor() {
        let mut st = editor();
        assert_eq!(st.record_cue(false), Some(1));
        assert!(st.can_undo() && st.status.starts_with("Recorded Cue 1"));
        crate::console::run("color 1 0 0 1", &mut st);
        st.record_cue(false);
        st.cues.now = 10.0;
        assert_eq!(st.cue_jump(1.0).unwrap(), "Jump: Cue 1");
        let (out, _) = st.output_frame();
        assert_eq!(out.surface(1).unwrap().source.color_a, [0.0, 0.0, 1.0], "the fade starts where it was");
        st.cues.now = 13.0;
        assert_eq!(st.output_frame().0.surface(1).unwrap().source.color_a, [1.0, 0.0, 0.0]);
        // Map view: the looks go into the project as one undo step.
        let depth = st.undo_depth();
        st.commit_cues();
        assert_eq!(st.project.surface(1).unwrap().source.color_a, [1.0, 0.0, 0.0]);
        assert_eq!(st.undo_depth(), depth + 1);
        st.undo();
        assert_eq!(st.project.surface(1).unwrap().source.color_a, [0.0, 0.0, 1.0], "a fired cue can be undone");
    }

    #[test]
    fn the_locked_show_plays_cues_without_touching_the_project() {
        let mut st = editor();
        st.record_cue(false);
        crate::console::run("color 1 0 1 0", &mut st);
        st.record_cue(false);
        st.view = View::Show;
        let before = st.project.clone();
        st.cues.now = 1.0;
        assert_eq!(run(&mut st, "cue 1").unwrap(), "Jump: Cue 1");
        assert_eq!(run(&mut st, "go").unwrap(), "GO: Cue 2");
        assert!(run(&mut st, "go").unwrap_err().to_string().contains("last cue"));
        assert_eq!(run(&mut st, "back").unwrap(), "Back: Cue 1");
        assert!(run(&mut st, "release").unwrap().contains("released"));
        assert!(run(&mut st, "cues").unwrap().contains("> "), "the current cue is marked");
        assert!(run(&mut st, "blackout on").is_ok() && st.blackout);
        for line in ["cue-record", "cue-update 1", "cue-fade 1 3", "opacity 1 0.5"] {
            assert!(run(&mut st, line).unwrap_err().to_string().contains("locked"), "{line} is refused in Show");
        }
        st.commit_cues();
        assert_eq!(st.project, before, "nothing reached the project while locked");
        assert_eq!(st.cues.player.current, Some(1));
        // Unlocking writes the show's looks in, so the outputs do not change.
        st.cues.now = 100.0;
        let shown = st.output_frame().0.surface(1).unwrap().source.clone();
        st.view = View::Map;
        st.commit_cues();
        assert_eq!(st.project.surface(1).unwrap().source, shown);
    }

    #[test]
    fn on_enter_commands_run_but_never_start_cues() {
        let mut st = editor();
        let id = st.record_cue(false).unwrap();
        st.edit_cue(id, |c| c.on_enter = vec!["opacity 2 0.25".into(), "go".into()]);
        st.cue_go().unwrap();
        st.run_cue_commands();
        assert_eq!(st.project.surface(2).unwrap().opacity, 0.25);
        assert!(st.status.contains("on-enter 'go' failed"), "{}", st.status);
        // In Show only what the lock allows runs.
        st.edit_cue(id, |c| c.on_enter = vec!["blackout on".into(), "opacity 2 1".into()]);
        st.view = View::Show;
        st.cue_jump(1.0).unwrap();
        st.run_cue_commands();
        assert!(st.blackout);
        assert_eq!(st.project.surface(2).unwrap().opacity, 0.25);
        assert!(st.status.contains("locked"), "{}", st.status);
    }

    #[test]
    fn editing_cues_is_undoable_and_checked() {
        let mut st = editor();
        let a = st.record_cue(false).unwrap();
        st.select_surface(Some(2));
        let b = st.record_cue(true).unwrap();
        assert_eq!(st.project.cues.get(b).unwrap().looks.len(), 1, "only the selected surface");
        st.duplicate_cue(a);
        assert_eq!(st.project.cues.cues.iter().map(|c| c.number).collect::<Vec<_>>(), [1.0, 1.5, 2.0]);
        assert!(st.renumber_cue(b, 7.0));
        assert!(!st.renumber_cue(b, 1.0), "taken");
        assert!(!st.edit_cue(a, |c| c.fade = std::time::Duration::from_secs(99)), "out of range");
        st.move_cue(b, 0);
        assert_eq!(st.project.cues.cues[0].id, b);
        st.delete_cue(a);
        assert!(st.project.cues.get(a).is_none());
        crate::console::run("color 2 0 1 0", &mut st);
        st.update_cue(b, true);
        assert_eq!(st.project.cues.get(b).unwrap().looks[&2].source.color_a, [0.0, 1.0, 0.0]);
        let typed = &mut st.cues;
        for c in "2.5.x5".chars() {
            typed.type_char(c);
        }
        assert_eq!(typed.typed, "2.55", "one point, digits only");
    }
}
