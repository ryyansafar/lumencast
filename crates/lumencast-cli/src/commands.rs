//! Offline subcommands: they work on project files and never open a window.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use lumencast_core::{Command, CoreError, OutputTarget, Project, Shape};
use lumencast_render::{displays, snapshot, Engine};

use lumencast_control as control;
use lumencast_control::host;

/// Loads and validates a project with a message that names the file.
pub fn load_project(path: &Path) -> Result<Project> {
    Project::load(path).map_err(|e| match e {
        CoreError::Io(_, reason) => anyhow!("cannot read {}: {reason}", path.display()),
        other => anyhow!("{} is not a valid lumencast project: {other}", path.display()),
    })
}

fn save_project(project: &Project, path: &Path) -> Result<()> {
    project.save(path).map_err(|e| anyhow!("could not save {}: {e}", path.display()))
}

pub fn displays(json: bool) -> Result<()> {
    let list = displays::list();
    if json {
        println!("{}", serde_json::to_string_pretty(&list)?);
        return Ok(());
    }
    if list.is_empty() {
        println!("no displays found");
    }
    for d in &list {
        println!(
            "{:<32} at {},{}  {}x{} points  scale {}{}",
            format!("'{}'", d.name),
            d.x,
            d.y,
            d.width,
            d.height,
            d.scale,
            if d.primary { "  (primary)" } else { "" }
        );
    }
    Ok(())
}

pub fn new(path: &Path, projectors: usize, force: bool) -> Result<()> {
    if path.exists() && !force {
        bail!("{} already exists (use --force to overwrite it)", path.display());
    }
    let mut project = Project::default();
    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
        project.name = stem.to_string();
    }
    for _ in 1..projectors {
        let id = project.add_projector();
        project.add_quad(id, "", Shape::default_quad_corners())?;
    }
    save_project(&project, path)?;
    println!(
        "wrote {} with {} projector(s) and {} surface(s)",
        path.display(),
        project.projectors.len(),
        project.surface_count()
    );
    Ok(())
}

/// The folder relative image paths in the project at `path` are relative to.
pub fn project_dir(path: &Path) -> Option<PathBuf> {
    path.parent().map(Path::to_path_buf)
}

/// Prints a warning on stderr for every projector whose display is not connected right now,
/// every image file that cannot be found and every folded or collapsed outline. Returns how many
/// there were.
fn print_warnings(project: &Project, path: &Path) -> usize {
    let mut warnings = project.display_warnings(&host::connected_displays());
    warnings.extend(project.media_warnings(project_dir(path).as_deref()));
    warnings.extend(project.shape_warnings());
    for w in &warnings {
        eprintln!("warning: {w}");
    }
    warnings.len()
}

pub fn validate(path: &Path, strict: bool) -> Result<()> {
    let project = load_project(path)?;
    println!(
        "ok: '{}' has {} projector(s) and {} surface(s)",
        project.name,
        project.projectors.len(),
        project.surface_count()
    );
    println!("{}", Command::List.apply(&mut project.clone())?);
    let warnings = print_warnings(&project, path);
    if strict && warnings > 0 {
        bail!("{warnings} warning(s) and --strict was given");
    }
    Ok(())
}

pub fn exec(path: &Path, commands: &[String]) -> Result<()> {
    let mut project = load_project(path)?;
    let original = project.clone();
    for line in commands {
        let verb = line.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        if ["save", "reload", "quit", "exit"].contains(&verb.as_str()) {
            bail!("'{verb}' only works in the live player (lumencast-cli run / send); nothing was saved");
        }
        let reply = Command::parse(line)
            .and_then(|c| host::apply_to_file(&mut project, &[c]))
            .map_err(|e| anyhow!("command '{line}' failed: {e}; nothing was saved"))?;
        println!("{reply}");
    }
    // Blackout is runtime state: it alone never rewrites the file.
    if !project.same_file(&original) {
        save_project(&project, path)?;
        println!("saved {}", path.display());
    }
    print_warnings(&project, path);
    Ok(())
}

pub struct RenderOptions<'a> {
    pub path: &'a Path,
    pub out: &'a Path,
    pub projector: Option<u32>,
    pub room: bool,
    pub time: f32,
    pub room_size: [u32; 2],
}

pub fn render(o: RenderOptions) -> Result<()> {
    let project = load_project(o.path)?;
    let projector = match o.projector {
        Some(id) => project.projector(id).ok_or_else(|| {
            let ids: Vec<String> = project.projectors.iter().map(|p| p.id.to_string()).collect();
            anyhow!("there is no projector {id} (this project has: {})", ids.join(", "))
        })?,
        None => project.projectors.first().context("the project has no projectors")?,
    };
    for w in project.media_warnings(project_dir(o.path).as_deref()) {
        eprintln!("warning: {w}");
    }
    let (_instance, _adapter, device, queue) =
        snapshot::headless_device().map_err(|e| anyhow!("no GPU available for rendering: {e}"))?;
    let mut engine = Engine::new(&device);
    // Images must be in this single frame; cameras are not opened here (they show a dim test card).
    engine.set_media_root(project_dir(o.path));
    engine.set_blocking_loads(true);
    if o.room {
        engine.playground.target.resize(&device, o.room_size);
    }
    for _ in 0..2 {
        match engine.render(&device, &queue, &project, o.time, o.room) {
            Some(Err(e)) => log::warn!("room model: {e}"),
            Some(Ok(msg)) => log::debug!("room model: {msg}"),
            None => {}
        }
    }
    let (target, what) = if o.room {
        (&engine.playground.target, "3D room view".to_string())
    } else {
        let target = engine.output(projector.id).context("the renderer produced no output for this projector")?;
        (target, format!("projector {} '{}'", projector.id, projector.name))
    };
    snapshot::save_png(&device, &queue, target, o.out).map_err(|e| anyhow!("could not write the PNG: {e}"))?;
    println!("rendered {what} ({}x{}) to {}", target.size[0], target.size[1], o.out.display());
    Ok(())
}

/// Parses `WIDTHxHEIGHT`, e.g. `1280x720`.
pub fn parse_size(s: &str) -> Result<[u32; 2], String> {
    let (w, h) = s.split_once(['x', 'X']).ok_or_else(|| format!("'{s}' should look like 1280x720"))?;
    let num = |v: &str| v.trim().parse::<u32>().map_err(|_| format!("'{v}' is not a whole number"));
    let size = [num(w)?, num(h)?];
    if size.iter().any(|v| !(16..=8192).contains(v)) {
        return Err("width and height must be between 16 and 8192".into());
    }
    Ok(size)
}

/// Exit statuses of `send` (and 1 for every other failure).
pub mod exit {
    /// The program answered with an error (`error: …`).
    pub const ERROR: u8 = 1;
    /// The program refused the command (`refused: show is locked; …`).
    pub const REFUSED: u8 = 2;
    /// Connected, but no answer within the timeout (a stuck editor, or one with a file dialog open).
    pub const NO_ANSWER: u8 = 3;
    /// Nothing listens at that address.
    pub const NO_CONNECTION: u8 = 4;
}

/// An error that ends the program with its own exit status.
#[derive(Debug)]
pub struct Exit {
    pub code: u8,
    pub message: String,
}

impl std::fmt::Display for Exit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Exit {}

fn exit(code: u8, message: String) -> anyhow::Error {
    Exit { code, message }.into()
}

pub fn send(addr: &str, command: &str, timeout: Duration) -> Result<()> {
    let lines = control::request_checked(addr, command, timeout).map_err(|e| match e {
        control::RequestError::NoAnswer(t) => exit(
            exit::NO_ANSWER,
            format!("no answer from {addr} within {} s; is a file dialog open in the editor, or is it stuck?", t.as_secs()),
        ),
        control::RequestError::Connect(e) => exit(
            exit::NO_CONNECTION,
            format!(
                "could not connect to {addr}: {e} (is the editor, or `lumencast-cli run` with that --control address, running?)"
            ),
        ),
        control::RequestError::Broken(e) => exit(exit::NO_CONNECTION, format!("the connection to {addr} broke: {e}")),
    })?;
    for l in &lines {
        println!("{l}");
    }
    match lines.first() {
        // `refused: …` comes from an editor whose show is locked.
        Some(first) if first.starts_with("refused") => Err(exit(exit::REFUSED, first.clone())),
        Some(first) if first.starts_with("error") => {
            Err(exit(exit::ERROR, "the program answered with an error (see above)".into()))
        }
        _ => Ok(()),
    }
}

/// Human description of where a projector's image goes.
pub fn describe_target(target: &OutputTarget) -> String {
    match target {
        OutputTarget::Virtual => "virtual window".into(),
        OutputTarget::Display { name } => format!("display '{name}'"),
        OutputTarget::RoomOnly => "3D room only (no window)".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::parse_size;

    #[test]
    fn parses_sizes() {
        assert_eq!(parse_size("1280x720"), Ok([1280, 720]));
        assert_eq!(parse_size("64X64"), Ok([64, 64]));
        assert!(parse_size("1280").is_err());
        assert!(parse_size("0x720").is_err());
        assert!(parse_size("axb").is_err());
    }
}
