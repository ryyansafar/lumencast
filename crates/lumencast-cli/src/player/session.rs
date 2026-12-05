//! The player's in-memory project plus the player-only commands (`save`, `reload`, `quit`) and
//! cue playback (`go`, `back`, `cue <n>`, `release`). Played cues only change what the outputs
//! show, never the project. No windows or GPU here, so it is unit tested directly.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::time::Instant;

use lumencast_control::host::{self, HostCommand, SnapshotTarget, HOST_HELP};
use lumencast_core::{Command, CuePlayer, Fired, Layer, Project};

use crate::commands::load_project;

pub const PLAYER_HELP: &str = "\
player commands:
  save                         write the project back to its file
  reload                       re-read the project file
  quit                         stop the player";

pub struct Session {
    pub project: Project,
    pub path: PathBuf,
    /// File contents we last loaded or saved, so our own saves don't trigger a reload.
    last_text: Option<String>,
    /// Cue playback (runtime only).
    pub cues: CuePlayer,
    started: Instant,
}

/// What the event loop should do after a command.
#[derive(Debug, PartialEq)]
pub struct Outcome {
    pub reply: String,
    /// The project changed shape (projectors added/removed/retargeted): resync windows.
    pub changed: bool,
    pub quit: bool,
    /// The event loop must save this snapshot (it owns the GPU) and send the reply itself.
    pub snapshot: Option<(SnapshotTarget, PathBuf)>,
}

impl Outcome {
    fn reply(reply: impl Into<String>) -> Self {
        Self { reply: reply.into(), changed: false, quit: false, snapshot: None }
    }
}

impl Session {
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        let project = load_project(path)?;
        let last_text = std::fs::read_to_string(path).ok();
        Ok(Self { project, path: path.to_path_buf(), last_text, cues: CuePlayer::default(), started: Instant::now() })
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// What the outputs show now (cue looks, fades, cue blackout) and the surfaces drawn with a
    /// second layer. Also fires a follow that is due. Call once a frame.
    pub fn output(&mut self) -> (Cow<'_, Project>, Vec<Layer>) {
        let now = self.now();
        if let Some(f) = self.cues.tick(&self.project.cues, &self.project, now) {
            println!("follow: {}", f.label);
            self.on_enter(f);
        }
        if !self.cues.active() {
            return (Cow::Borrowed(&self.project), Vec::new());
        }
        let mut frame = self.project.clone();
        let layers = self.cues.apply_frame(&mut frame, now);
        (Cow::Owned(frame), layers)
    }

    /// Runs a cue's on-enter commands (never cue playback).
    fn on_enter(&mut self, fired: Fired) {
        for line in fired.on_enter {
            if Command::parse(&line).is_ok_and(|c| c.is_cue_playback()) {
                continue;
            }
            let out = self.handle(&line);
            if out.reply.starts_with("error") {
                eprintln!("{}: on-enter '{line}' failed: {}", fired.label, out.reply);
            }
        }
    }

    /// `go`, `back`, `cue <n>`, `release`, `cues` (and blackouts in the same batch).
    fn cue_commands(&mut self, cmds: &[Command]) -> Outcome {
        let now = self.now();
        let mut replies = Vec::new();
        for c in cmds {
            let (list, project) = (&self.project.cues, &self.project);
            let reply = match c {
                Command::CueGo => self.cues.go(list, project, now).map(|f| ("GO", f)),
                Command::CueBack => self.cues.back(list, project, now).map(|f| ("Back", f)),
                Command::CueJump { number } => self.cues.jump(list, project, *number, now).map(|f| ("Jump", f)),
                Command::CueRelease => {
                    self.cues.release();
                    replies.push("released: follow timers stopped until the next go".to_string());
                    continue;
                }
                Command::CueList => {
                    replies.push(self.project.cues.describe(self.cues.current));
                    continue;
                }
                other => match host::apply(&mut self.project, std::slice::from_ref(other)) {
                    Ok(r) => {
                        replies.push(r);
                        continue;
                    }
                    Err(e) => return Outcome::reply(format!("error: {e}")),
                },
            };
            match reply {
                Ok((verb, fired)) => {
                    replies.push(format!("{verb}: {}", fired.label));
                    self.on_enter(fired);
                }
                Err(e) => return Outcome::reply(format!("error: {e}")),
            }
        }
        Outcome::reply(replies.join("\n"))
    }

    pub fn handle(&mut self, line: &str) -> Outcome {
        let line = line.trim();
        let verb = line.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        match verb.as_str() {
            "quit" | "exit" => Outcome { quit: true, ..Outcome::reply("bye") },
            "save" => Outcome::reply(self.save()),
            "reload" => match self.reload(false) {
                Ok(msg) => Outcome { changed: true, ..Outcome::reply(msg.unwrap_or_default()) },
                Err(e) => Outcome::reply(e),
            },
            _ => match HostCommand::parse(line) {
                Err(e) => Outcome::reply(e),
                Ok(HostCommand::GetProject) => Outcome::reply(host::project_json(&self.project)),
                Ok(HostCommand::Displays { json }) => Outcome::reply(host::displays_reply(json)),
                Ok(HostCommand::Snapshot { target, path, .. }) => {
                    Outcome { snapshot: Some((target, path)), ..Outcome::reply("") }
                }
                Ok(HostCommand::Guides { .. }) => Outcome::reply(host::GUIDES_EDITOR_ONLY),
                Ok(HostCommand::Select(_)) => Outcome::reply(host::SELECT_EDITOR_ONLY),
                Ok(HostCommand::Core(cmds))
                    if cmds.iter().any(|c| c.is_cue_playback() || *c == Command::CueList)
                        && cmds.iter().all(|c| {
                            c.is_cue_playback() || matches!(c, Command::CueList | Command::Blackout { .. })
                        }) =>
                {
                    self.cue_commands(&cmds)
                }
                Ok(HostCommand::Core(cmds)) => match host::apply(&mut self.project, &cmds) {
                    Ok(reply) if verb == "help" || verb == "?" => {
                        Outcome::reply(format!("{reply}\n{HOST_HELP}\n{PLAYER_HELP}"))
                    }
                    Ok(reply) => Outcome { changed: cmds.iter().any(Command::mutates), ..Outcome::reply(reply) },
                    Err(e) => Outcome::reply(format!("error: {e}")),
                },
            },
        }
    }

    pub fn save(&mut self) -> String {
        match self.project.save(&self.path).and_then(|_| self.project.to_ron()) {
            Ok(text) => {
                self.last_text = Some(text);
                format!("saved {}", self.path.display())
            }
            Err(e) => format!("error: could not save: {e}"),
        }
    }

    /// Re-reads the file. With `only_if_changed`, returns `Ok(None)` when the contents are the
    /// ones we already have. On error the current project is kept.
    pub fn reload(&mut self, only_if_changed: bool) -> Result<Option<String>, String> {
        let text = std::fs::read_to_string(&self.path)
            .map_err(|e| format!("error: could not read {}: {e}", self.path.display()))?;
        if only_if_changed && self.last_text.as_deref() == Some(text.as_str()) {
            return Ok(None);
        }
        let mut project = Project::from_ron(&text).map_err(|e| {
            format!("error: {} was not reloaded, keeping the current project: {e}", self.path.display())
        })?;
        // Blackout is live state: reloading the file must not switch a blacked-out projector on.
        project.keep_blackout_from(&self.project);
        self.project = project;
        self.last_text = Some(text);
        Ok(Some(format!("reloaded {}", self.path.display())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_project(tag: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("lumencast-cli-session-{tag}-{}.ron", std::process::id()));
        Project::default().save(&path).expect("write temp project");
        path
    }

    #[test]
    fn applies_core_commands_and_reports_errors() {
        let path = temp_project("core");
        let mut s = Session::open(&path).unwrap();
        let id = s.project.projectors[0].surfaces[0].id;
        let out = s.handle(&format!("opacity {id} 0.25"));
        assert_eq!(out.reply, format!("ok surface {id}"));
        assert_eq!(s.project.surface(id).unwrap().opacity, 0.25);
        assert!(s.handle("frobnicate").reply.starts_with("error: unknown command"));
        assert!(s.handle("help").reply.contains("player commands"));
        assert!(s.handle("help").reply.contains("get-project"));
        assert!(s.handle("quit").quit);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn plays_cues_without_changing_the_project() {
        let path = temp_project("cues");
        let mut s = Session::open(&path).unwrap();
        let id = s.project.projectors[0].surfaces[0].id;
        assert!(s.handle("go").reply.contains("no cues yet"));
        for line in [
            format!("pattern {id} solid"),
            "cue-record 1 Red".into(),
            format!("pattern {id} rings"),
            "cue-record 2".into(),
        ] {
            assert!(!s.handle(&line).reply.starts_with("error"), "{line}");
        }
        let before = s.project.clone();
        assert_eq!(s.handle("cue 1").reply, "Jump: Cue 1 'Red'");
        assert_eq!(s.handle("go").reply, "GO: Cue 2");
        assert_eq!(s.handle("back").reply, "Back: Cue 1 'Red'");
        assert!(s.handle("cues").reply.contains("> "));
        assert!(s.handle("release").reply.contains("released"));
        assert_eq!(s.project, before, "playing cues never edits the project");
        let (frame, _) = s.output();
        assert_eq!(frame.surface(id).unwrap().shape, before.surface(id).unwrap().shape);
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn save_and_reload_round_trip_and_bad_file_is_ignored() {
        let path = temp_project("reload");
        let mut s = Session::open(&path).unwrap();
        s.handle("add-projector");
        assert!(s.handle("save").reply.starts_with("saved"));
        assert_eq!(s.reload(true), Ok(None), "our own save must not trigger a watch reload");
        assert_eq!(Project::load(&path).unwrap().projectors.len(), 2);

        std::fs::write(&path, "this is not a project").unwrap();
        let err = s.reload(true).unwrap_err();
        assert!(err.contains("keeping the current project"), "{err}");
        assert_eq!(s.project.projectors.len(), 2);

        Project::default().save(&path).unwrap();
        s.handle("blackout on");
        let out = s.handle("reload");
        assert!(out.reply.starts_with("reloaded") && out.changed);
        assert_eq!(s.project.projectors.len(), 1);
        assert!(s.project.projectors[0].blackout, "a reload keeps the live blackout");
        std::fs::remove_file(path).ok();
    }

    /// The command reference in README.md and in the guide's command-line page is generated from
    /// the real help texts, so it cannot drift. Run
    /// `LUMENCAST_UPDATE_README=1 cargo test -p lumencast-cli readme` to refresh both.
    #[test]
    fn readme_command_reference_matches_help() {
        const BEGIN: &str = "<!-- BEGIN GENERATED HELP -->\n";
        const END: &str = "<!-- END GENERATED HELP -->";
        let want = format!(
            "```text\n{}\n\n{HOST_HELP}\n\n{}\n\n{PLAYER_HELP}\n```\n",
            lumencast_core::command::HELP,
            host::EDITOR_HELP
        );
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for path in [root.join("README.md"), root.join("../../docs/guide/11-command-line.md")] {
            let text = std::fs::read_to_string(&path).unwrap();
            let name = path.display();
            let start = text.find(BEGIN).unwrap_or_else(|| panic!("{name} has no BEGIN GENERATED HELP marker"));
            let start = start + BEGIN.len();
            let end = text.find(END).unwrap_or_else(|| panic!("{name} has no END GENERATED HELP marker"));
            if std::env::var("LUMENCAST_UPDATE_README").as_deref() == Ok("1") {
                std::fs::write(&path, format!("{}{want}{}", &text[..start], &text[end..])).unwrap();
                continue;
            }
            assert_eq!(
                text[start..end],
                want,
                "the command reference in {name} is out of date: run LUMENCAST_UPDATE_README=1 cargo test -p lumencast-cli readme"
            );
        }
    }

    #[test]
    fn answers_agent_commands() {
        let path = temp_project("agent");
        let mut s = Session::open(&path).unwrap();
        let out = s.handle("get-project");
        assert_eq!(serde_json::from_str::<Project>(&out.reply).unwrap(), s.project);
        assert!(!out.changed);
        assert!(!s.handle("status").changed, "read-only commands do not resync windows");
        let id = s.project.projectors[0].surfaces[0].id;
        let out = s.handle(&format!("batch opacity {id} 0.3 ; scale {id} 2"));
        assert!(out.changed, "{}", out.reply);
        assert_eq!(s.project.surface(id).unwrap().source.scale, 2.0);
        let shot = std::env::temp_dir().join("x.png");
        let out = s.handle(&format!("snapshot room {}", shot.display()));
        assert_eq!(out.snapshot, Some((SnapshotTarget::Room, shot)));
        assert!(s.handle("snapshot room relative.png").reply.starts_with("error"));
        assert!(!s.handle("displays").reply.starts_with("error"));
        assert!(s.handle("guides on").reply.contains("only exist in the editor"), "the player never shows guides");
        assert!(s.handle("select all").reply.contains("only exists in the editor"), "the player has no selection");
        std::fs::remove_file(path).ok();
    }
}
