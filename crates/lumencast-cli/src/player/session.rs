//! The player's in-memory project plus the player-only commands (`save`, `reload`, `quit`).
//! No windows or GPU here, so it is unit tested directly.

use std::path::{Path, PathBuf};

use lumencast_control::host::{self, HostCommand, SnapshotTarget, HOST_HELP};
use lumencast_core::{Command, Project};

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
        Ok(Self { project, path: path.to_path_buf(), last_text })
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

    /// The command reference in README.md is generated from the real help texts, so it cannot
    /// drift. Run `LUMENCAST_UPDATE_README=1 cargo test -p lumencast-cli readme` to refresh it.
    #[test]
    fn readme_command_reference_matches_help() {
        const BEGIN: &str = "<!-- BEGIN GENERATED HELP -->\n";
        const END: &str = "<!-- END GENERATED HELP -->";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md");
        let readme = std::fs::read_to_string(&path).unwrap();
        let start = readme.find(BEGIN).expect("README.md has the BEGIN GENERATED HELP marker") + BEGIN.len();
        let end = readme.find(END).expect("README.md has the END GENERATED HELP marker");
        let want = format!(
            "```text\n{}\n\n{HOST_HELP}\n\n{}\n\n{PLAYER_HELP}\n```\n",
            lumencast_core::command::HELP,
            host::EDITOR_HELP
        );
        if std::env::var("LUMENCAST_UPDATE_README").as_deref() == Ok("1") {
            std::fs::write(&path, format!("{}{want}{}", &readme[..start], &readme[end..])).unwrap();
            return;
        }
        assert_eq!(
            readme[start..end],
            want,
            "README.md command reference is out of date: run LUMENCAST_UPDATE_README=1 cargo test -p lumencast-cli readme"
        );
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
