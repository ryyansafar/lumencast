//! Commands every host (the editor and the CLI player) answers on top of the core command
//! language, plus helpers to answer them the same way everywhere.
//!
//! * `get-project`: the whole project as pretty-printed JSON. The reply spans several lines;
//!   join them with `\n` to get the JSON document back. Each projector also carries its
//!   runtime `blackout` state, which is never saved in project files.
//! * `snapshot <projector-id|room> <absolute-path.png> [guides]`: the host saves what that
//!   projector (or the 3D practice room) currently shows as a PNG file and replies
//!   `saved snapshot <w>x<h> to <path>`. The editor's projector guides are left out unless the
//!   line ends in `guides`.
//! * `guides [on|off]` (editor only): the projector guides, or their state without an argument.
//!   The player answers with an error: it never shows guides.
//! * `select [ids…|all|none|invert]` (editor only): the editor's selection. Runtime state, never
//!   saved and never an undo step; the player answers with an error.
//! * `displays` / `displays json`: the connected displays, as text or as a one-line JSON array.
//! * `batch <cmd> ; <cmd> ; ...`: several core commands applied as one step: all of them or
//!   none (the editor records a single undo step).

use std::path::{Path, PathBuf};

use lumencast_core::{Command, CoreError, OutputTarget, Project};
use lumencast_render::{displays, snapshot, wgpu, RenderTarget};

pub const HOST_HELP: &str = "\
agent commands:
  get-project                  the whole project as JSON (several lines)
  snapshot <projector|room> <file.png> [guides]
                               save what a projector or the 3D room shows (absolute path);
                               add 'guides' to keep the editor's projector guides in it
  displays [json]              list connected displays
  batch <cmd> ; <cmd> ...      run several commands as one step (all or nothing)";

pub const EDITOR_HELP: &str = "\
editor commands:
  guides on|off                show the shape being edited on the projectors: its outline,
                               points and a crosshair (never in Show or during Blackout)
  select <surface> ...         select these surfaces, e.g. select 1 2 3 (one projector at a
                               time; the last one is the primary the Look section shows)
  select all|none|invert       every surface of the projector being edited, none, or the
                               others; 'select' alone lists the selection (never saved)";

/// The reply of hosts that are not the editor to `guides`.
pub const GUIDES_EDITOR_ONLY: &str = "error: guides only exist in the editor (lumencast); the player never shows them";

/// The reply of hosts that are not the editor to `select`.
pub const SELECT_EDITOR_ONLY: &str = "error: selection only exists in the editor (lumencast)";

/// What `select` asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Select {
    /// `select` alone: report the selection.
    Report,
    All,
    None,
    Invert,
    /// These surface ids, in this order (the last one becomes the primary).
    Ids(Vec<u32>),
}

/// Most commands in one `batch`.
pub const MAX_BATCH: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum SnapshotTarget {
    Projector(u32),
    Room,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HostCommand {
    /// One core command, or several from `batch`.
    Core(Vec<Command>),
    GetProject,
    Snapshot {
        target: SnapshotTarget,
        path: PathBuf,
        /// Keep the editor's projector guides in the picture.
        guides: bool,
    },
    Displays {
        json: bool,
    },
    /// Switch the editor's projector guides (`None`: report whether they are on).
    Guides {
        on: Option<bool>,
    },
    /// Change or report the editor's selection (runtime only, never part of the project).
    Select(Select),
}

fn parse_select(rest: &str) -> Result<Select, String> {
    let words: Vec<&str> = rest.split_whitespace().collect();
    match words.as_slice() {
        [] => return Ok(Select::Report),
        [w] => match w.to_ascii_lowercase().as_str() {
            "all" => return Ok(Select::All),
            "none" | "nothing" => return Ok(Select::None),
            "invert" => return Ok(Select::Invert),
            _ => {}
        },
        _ => {}
    }
    let id = |w: &&str| {
        let digits = w.strip_prefix(['s', 'S']).unwrap_or(w);
        digits
            .parse::<u32>()
            .map_err(|_| format!("error: '{w}' is not a surface id (use: select 1 2 3 | all | none | invert)"))
    };
    words.iter().map(id).collect::<Result<_, _>>().map(Select::Ids)
}

impl HostCommand {
    /// Parses a line. Errors are ready to send as a reply (they start with `error:`).
    pub fn parse(line: &str) -> Result<HostCommand, String> {
        let line = line.trim();
        let (verb, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        let core = |text: &str| Command::parse(text).map_err(|e| format!("error: {e}"));
        match verb.to_ascii_lowercase().as_str() {
            "get-project" => Ok(HostCommand::GetProject),
            "displays" => match rest.to_ascii_lowercase().as_str() {
                "" => Ok(HostCommand::Displays { json: false }),
                "json" | "--json" => Ok(HostCommand::Displays { json: true }),
                other => Err(format!("error: unknown displays option '{other}' (use: displays [json])")),
            },
            "snapshot" => {
                let (what, path) = rest.split_once(char::is_whitespace).ok_or_else(|| {
                    "error: usage: snapshot <projector-id|room> <absolute-path.png> [guides]".to_string()
                })?;
                let target = if what.eq_ignore_ascii_case("room") {
                    SnapshotTarget::Room
                } else {
                    SnapshotTarget::Projector(
                        what.parse().map_err(|_| format!("error: '{what}' is not a projector id or 'room'"))?,
                    )
                };
                let path = path.trim();
                let (path, guides) = match path.rsplit_once(char::is_whitespace) {
                    Some((file, word)) if word.eq_ignore_ascii_case("guides") => (file.trim_end(), true),
                    _ => (path, false),
                };
                let path = PathBuf::from(path);
                check_png_path(&path)?;
                Ok(HostCommand::Snapshot { target, path, guides })
            }
            "guides" => match rest.to_ascii_lowercase().as_str() {
                "" => Ok(HostCommand::Guides { on: None }),
                "on" => Ok(HostCommand::Guides { on: Some(true) }),
                "off" => Ok(HostCommand::Guides { on: Some(false) }),
                other => Err(format!("error: unknown guides option '{other}' (use: guides on|off)")),
            },
            "select" => parse_select(rest).map(HostCommand::Select),
            "batch" => {
                let parts: Vec<&str> = rest.split(';').map(str::trim).filter(|p| !p.is_empty()).collect();
                if parts.is_empty() {
                    return Err("error: batch needs at least one command".into());
                }
                if parts.len() > MAX_BATCH {
                    return Err(format!("error: a batch may hold at most {MAX_BATCH} commands"));
                }
                parts.into_iter().map(core).collect::<Result<_, _>>().map(HostCommand::Core)
            }
            _ => core(line).map(|c| HostCommand::Core(vec![c])),
        }
    }

    /// True if answering this command can change the project.
    pub fn mutates(&self) -> bool {
        matches!(self, HostCommand::Core(cmds) if cmds.iter().any(Command::mutates))
    }
}

fn check_png_path(path: &Path) -> Result<(), String> {
    if !path.is_absolute() {
        return Err(format!("error: the snapshot path must be absolute, got '{}'", path.display()));
    }
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
        return Err(format!("error: the snapshot file must end in .png, got '{}'", path.display()));
    }
    Ok(())
}

/// Applies `cmds` in order, all or nothing: on error the project is left untouched. Returns the
/// replies joined by newlines. Sending a projector to a display that is not connected still
/// succeeds, but the reply says so.
pub fn apply(project: &mut Project, cmds: &[Command]) -> Result<String, CoreError> {
    apply_with_displays(project, cmds, connected_displays)
}

/// What a project file says after `blackout`: it only exists while a show plays.
pub const RUNTIME_ONLY: &str = "(runtime only, not saved)";

/// Like [`apply`], for a project file that nothing is playing (`exec`, MCP `--project`):
/// Blackout is runtime state, so its reply says it is not saved, e.g.
/// `blackout on (runtime only, not saved)`. If any command fails, `project` is unchanged.
pub fn apply_to_file(project: &mut Project, cmds: &[Command]) -> Result<String, CoreError> {
    let mut next = project.clone();
    let mut replies = Vec::with_capacity(cmds.len());
    for c in cmds {
        let reply = apply(&mut next, std::slice::from_ref(c))?;
        replies.push(match c {
            Command::Blackout { on, projector } => {
                let state = if *on { "on" } else { "off" };
                match projector.and_then(|id| next.projector(id)) {
                    Some(p) => format!("blackout {state} for {} {RUNTIME_ONLY}", p.label()),
                    None => format!("blackout {state} {RUNTIME_ONLY}"),
                }
            }
            _ => reply,
        });
    }
    *project = next;
    Ok(replies.join("\n"))
}

/// Names of the displays connected right now.
pub fn connected_displays() -> Vec<String> {
    displays::list().into_iter().map(|d| d.name).collect()
}

/// Like [`apply`], with the connected display names from `connected` (only asked for when a
/// command sends a projector to a display).
pub fn apply_with_displays(
    project: &mut Project,
    cmds: &[Command],
    connected: impl Fn() -> Vec<String>,
) -> Result<String, CoreError> {
    let mut next = project.clone();
    let mut replies = Vec::with_capacity(cmds.len());
    let mut names: Option<Vec<String>> = None;
    for c in cmds {
        let mut reply = c.apply(&mut next)?;
        if let Command::SetOutput { projector, target: OutputTarget::Display { .. } } = c {
            let names = names.get_or_insert_with(&connected);
            if let Some(warning) = next.projector(*projector).and_then(|p| p.display_warning(names)) {
                reply = format!("ok, but {warning}");
            }
        }
        replies.push(reply);
    }
    if cmds.iter().any(Command::mutates) {
        next.validate()?;
        *project = next;
    }
    Ok(replies.join("\n"))
}

/// The project as pretty-printed JSON, plus each projector's runtime `blackout` state (which
/// project files never contain) and, when the room is scanned or calibrated, `space_summary`:
/// a few lines on what is calibrated (no meshes or pictures are ever included).
pub fn project_json(project: &Project) -> String {
    let encode = || -> Result<String, serde_json::Error> {
        // Through text, not `to_value`, so f32 values keep their short form (0.3, not 0.30000001).
        let mut value: serde_json::Value = serde_json::from_str(&serde_json::to_string(project)?)?;
        if let Some(list) = value["projectors"].as_array_mut() {
            for (json, p) in list.iter_mut().zip(&project.projectors) {
                json["blackout"] = p.blackout.into();
            }
        }
        let summary = project.space.summary();
        if !summary.is_empty() {
            value["space_summary"] = summary.into();
        }
        serde_json::to_string_pretty(&value)
    };
    encode().unwrap_or_else(|e| format!("error: could not encode the project: {e}"))
}

/// The reply to `displays` / `displays json`.
pub fn displays_reply(json: bool) -> String {
    let list = displays::list();
    if json {
        return serde_json::to_string(&list).unwrap_or_else(|e| format!("error: {e}"));
    }
    if list.is_empty() {
        return "no displays found".into();
    }
    list.iter().map(|d| format!("{}  at {},{}", d.label(), d.x, d.y)).collect::<Vec<_>>().join("\n")
}

/// Reads `target` back from the GPU now and writes the PNG on a helper thread, so the caller's
/// (UI) thread only waits for the copy, not for the PNG encoder. `reply` gets the result text.
pub fn snapshot(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &RenderTarget,
    path: PathBuf,
    reply: impl FnOnce(String) + Send + 'static,
) {
    let size = target.size;
    let rgba = match snapshot::read_rgba(device, queue, target) {
        Ok(rgba) => rgba,
        Err(e) => return reply(format!("error: could not read the frame: {e}")),
    };
    let spawned = std::thread::Builder::new().name("snapshot-png".into()).spawn(move || {
        reply(match snapshot::write_png(&path, size, &rgba) {
            Ok(()) => format!("saved snapshot {}x{} to {}", size[0], size[1], path.display()),
            Err(e) => format!("error: could not write the PNG: {e}"),
        })
    });
    if let Err(e) = spawned {
        log::error!("could not start the snapshot writer: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_host_commands() {
        assert_eq!(HostCommand::parse("get-project"), Ok(HostCommand::GetProject));
        assert_eq!(HostCommand::parse("displays"), Ok(HostCommand::Displays { json: false }));
        assert_eq!(HostCommand::parse(" DISPLAYS json "), Ok(HostCommand::Displays { json: true }));
        assert!(HostCommand::parse("displays xml").unwrap_err().starts_with("error:"));
        let abs = std::env::temp_dir().join("my shot.png");
        assert_eq!(
            HostCommand::parse(&format!("snapshot room {}", abs.display())),
            Ok(HostCommand::Snapshot { target: SnapshotTarget::Room, path: abs.clone(), guides: false })
        );
        assert_eq!(
            HostCommand::parse(&format!("snapshot 3 {}", abs.display())),
            Ok(HostCommand::Snapshot { target: SnapshotTarget::Projector(3), path: abs.clone(), guides: false })
        );
        assert_eq!(
            HostCommand::parse(&format!("snapshot 3 {}  GUIDES", abs.display())),
            Ok(HostCommand::Snapshot { target: SnapshotTarget::Projector(3), path: abs, guides: true })
        );
        assert_eq!(HostCommand::parse("guides on"), Ok(HostCommand::Guides { on: Some(true) }));
        assert_eq!(HostCommand::parse("GUIDES Off"), Ok(HostCommand::Guides { on: Some(false) }));
        assert_eq!(HostCommand::parse("guides"), Ok(HostCommand::Guides { on: None }));
        assert!(HostCommand::parse("guides maybe").unwrap_err().contains("guides on|off"));
        assert_eq!(HostCommand::parse("select"), Ok(HostCommand::Select(Select::Report)));
        assert_eq!(HostCommand::parse("select ALL"), Ok(HostCommand::Select(Select::All)));
        assert_eq!(HostCommand::parse("select none"), Ok(HostCommand::Select(Select::None)));
        assert_eq!(HostCommand::parse("select invert"), Ok(HostCommand::Select(Select::Invert)));
        assert_eq!(HostCommand::parse("select 1 S2 s3"), Ok(HostCommand::Select(Select::Ids(vec![1, 2, 3]))));
        assert!(HostCommand::parse("select 1 wall").unwrap_err().contains("not a surface id"));
        assert!(!HostCommand::parse("select all").unwrap().mutates(), "selection is not part of the project");
        assert!(!HostCommand::parse("guides off").unwrap().mutates(), "guides never change the project");
        assert!(HostCommand::parse("snapshot 3 shot.png").unwrap_err().contains("absolute"));
        let not_png = std::env::temp_dir().join("shot.jpg");
        assert!(HostCommand::parse(&format!("snapshot 3 {}", not_png.display())).unwrap_err().contains(".png"));
        assert!(HostCommand::parse("snapshot moon /x.png").unwrap_err().contains("not a projector id"));
        assert!(HostCommand::parse("snapshot").is_err());
        assert_eq!(
            HostCommand::parse("opacity 2 0.5"),
            Ok(HostCommand::Core(vec![Command::parse("opacity 2 0.5").unwrap()]))
        );
        assert!(HostCommand::parse("frobnicate").unwrap_err().starts_with("error: unknown command"));
    }

    #[test]
    fn batch_is_all_or_nothing() {
        let mut p = Project::default();
        let id = p.projectors[0].surfaces[0].id;
        let HostCommand::Core(ok) =
            HostCommand::parse(&format!("batch opacity {id} 0.5 ; pattern {id} rings")).unwrap()
        else {
            panic!("expected core commands")
        };
        assert_eq!(ok.len(), 2);
        assert_eq!(apply(&mut p, &ok).unwrap(), format!("ok surface {id}\nok surface {id}"));
        assert_eq!(p.surface(id).unwrap().opacity, 0.5);

        let before = p.clone();
        let HostCommand::Core(bad) = HostCommand::parse(&format!("batch opacity {id} 0.1 ; opacity 999 1")).unwrap()
        else {
            panic!("expected core commands")
        };
        assert_eq!(apply(&mut p, &bad), Err(CoreError::NoSurface(999)));
        assert_eq!(p, before, "a failed batch changes nothing");
        assert!(HostCommand::parse("batch ; ;").is_err());
        assert!(HostCommand::parse("batch opacity 1 0.5 ; nope").is_err());
        let many = vec!["status"; MAX_BATCH + 1].join(";");
        assert!(HostCommand::parse(&format!("batch {many}")).is_err());
    }

    #[test]
    fn mutation_is_detected() {
        assert!(!HostCommand::parse("get-project").unwrap().mutates());
        assert!(!HostCommand::parse("batch list ; status").unwrap().mutates());
        assert!(HostCommand::parse("batch list ; add-projector").unwrap().mutates());
    }

    #[test]
    fn project_json_round_trips_and_shows_blackout() {
        let mut p = Project::default();
        let text = project_json(&p);
        assert!(text.lines().count() > 1, "pretty-printed over several lines");
        assert_eq!(serde_json::from_str::<Project>(&text).unwrap(), p);
        assert!(text.contains("\"blackout\": false"), "{text}");
        p.projectors[0].blackout = true;
        assert!(project_json(&p).contains("\"blackout\": true"));
        assert!(!text.contains("space_summary"), "nothing calibrated, no summary");
        p.projectors[0].blackout = false;
        p.space.wall_size = Some([3.0, 2.0].into());
        let text = project_json(&p);
        assert!(text.contains("\"space_summary\": [\n    \"main wall 3.00 x 2.00 m\"\n  ]"), "{text}");
        assert_eq!(serde_json::from_str::<Project>(&text).unwrap(), p, "the summary is ignored when read back");
    }

    #[test]
    fn output_to_a_missing_display_succeeds_with_a_warning() {
        let mut p = Project::default();
        let HostCommand::Core(cmds) = HostCommand::parse("output 1 display \"Nope\"").unwrap() else { panic!() };
        let reply = apply_with_displays(&mut p, &cmds, || vec!["Built-in".into()]).unwrap();
        assert_eq!(
            reply,
            "ok, but display 'Nope' is not connected right now; P1 will show in a virtual window until it is plugged in"
        );
        assert_eq!(p.projectors[0].target, OutputTarget::Display { name: "Nope".into() });
        let reply = apply_with_displays(&mut p, &cmds, || vec!["Nope".into()]).unwrap();
        assert_eq!(reply, "ok projector 1");
    }
}
