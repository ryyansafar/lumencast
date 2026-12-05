//! Where tool calls go: a running editor/player over the local control protocol (live), or a
//! project file edited in memory and rendered headlessly (offline).

use std::net::{SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use lumencast_control::host::{self, HostCommand};
use lumencast_core::{CoreError, Project};
use lumencast_render::{snapshot, wgpu, Engine};

use crate::image::Frame;
use crate::tools::Shot;

/// How long to wait for a live host to answer one command.
pub const TIMEOUT: Duration = Duration::from_secs(15);
/// Size of offline 3D room snapshots.
pub const ROOM_SIZE: [u32; 2] = [1280, 720];

pub trait Backend: Send {
    /// Runs one protocol line (a core command, `batch`, `get-project` or `displays json`).
    /// Returns the reply text, or an error message for the agent.
    fn run(&mut self, line: &str) -> Result<String, String>;
    /// Renders what a projector (or the 3D room) shows right now; `guides` keeps the editor's
    /// projector guides in it (live editor only).
    fn snapshot(&mut self, shot: Shot, guides: bool) -> Result<Frame, String>;
    /// One line for the server instructions, e.g. "live: editor at 127.0.0.1:7878".
    fn describe(&self) -> String;
}

/// Drives a running editor or `lumencast-cli run` player.
pub struct Live {
    addr: SocketAddr,
}

impl Live {
    /// Accepts loopback addresses only: snapshots are exchanged through local files and the
    /// control protocol has no authentication.
    pub fn new(addr: &str) -> Result<Self, String> {
        let addrs: Vec<SocketAddr> =
            addr.to_socket_addrs().map_err(|e| format!("'{addr}' is not a valid host:port address: {e}"))?.collect();
        let addr = addrs
            .iter()
            .copied()
            .find(|a| a.ip().is_loopback())
            .ok_or_else(|| format!("'{addr}' is not on this computer; only 127.0.0.1 / localhost can be used"))?;
        Ok(Self { addr })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Checks that something answers the protocol at the address.
    pub fn probe(&self) -> Result<String, String> {
        self.request("status")
    }

    fn request(&self, line: &str) -> Result<String, String> {
        let lines = lumencast_control::request(&self.addr.to_string(), line, TIMEOUT).map_err(|e| {
            format!(
                "could not reach Lumencast at {}: {e}. Make sure the editor (`lumencast`) or a player \
                 (`lumencast-cli run show.ron`) is running.",
                self.addr
            )
        })?;
        reply_result(lines.join("\n"))
    }
}

/// A host reply as a result: `error: …` and `refused: …` (an editor whose show is locked) are
/// errors for the agent.
fn reply_result(text: String) -> Result<String, String> {
    if text.starts_with("refused") {
        return Err(text);
    }
    match text.strip_prefix("error:").or_else(|| text.strip_prefix("error")) {
        Some(msg) => Err(msg.trim().to_string()),
        None => Ok(text),
    }
}

impl Backend for Live {
    fn run(&mut self, line: &str) -> Result<String, String> {
        self.request(line)
    }

    fn snapshot(&mut self, shot: Shot, guides: bool) -> Result<Frame, String> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "lumencast-mcp-{}-{}.png",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let what = match shot {
            Shot::Room => "room".to_string(),
            Shot::Projector(id) => id.to_string(),
        };
        let extra = if guides { " guides" } else { "" };
        let result = self.request(&format!("snapshot {what} {}{extra}", path.display())).and_then(|_| {
            let bytes = std::fs::read(&path).map_err(|e| format!("could not read the snapshot file: {e}"))?;
            Frame::from_png(&bytes)
        });
        let _ = std::fs::remove_file(&path);
        result
    }

    fn describe(&self) -> String {
        format!("live: driving the Lumencast editor or player at {}; changes are visible immediately", self.addr)
    }
}

/// Edits a project file: every successful change is saved straight away.
pub struct Offline {
    path: PathBuf,
    project: Project,
    gpu: Option<Gpu>,
    start: Instant,
}

struct Gpu {
    _instance: wgpu::Instance,
    _adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    engine: Engine,
}

impl Offline {
    pub fn open(path: &Path) -> Result<Self, String> {
        let project = Project::load(path).map_err(|e| match e {
            CoreError::Io(_, reason) => format!(
                "cannot read {}: {reason} (create a project first with `lumencast-cli new {}`)",
                path.display(),
                path.display()
            ),
            other => format!("{} is not a valid lumencast project: {other}", path.display()),
        })?;
        Ok(Self { path: path.to_path_buf(), project, gpu: None, start: Instant::now() })
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    fn gpu(&mut self) -> Result<&mut Gpu, String> {
        if self.gpu.is_none() {
            let (instance, adapter, device, queue) =
                snapshot::headless_device().map_err(|e| format!("no GPU available for rendering: {e}"))?;
            let engine = Engine::new(&device);
            self.gpu = Some(Gpu { _instance: instance, _adapter: adapter, device, queue, engine });
        }
        Ok(self.gpu.as_mut().expect("just created"))
    }
}

impl Backend for Offline {
    fn run(&mut self, line: &str) -> Result<String, String> {
        let verb = line.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        match verb.as_str() {
            "save" => return Ok(format!("{} is saved automatically after every change", self.path.display())),
            "reload" | "quit" | "exit" => return Err(format!("'{verb}' only works with a running player")),
            _ => {}
        }
        match HostCommand::parse(line).map_err(|e| e.trim_start_matches("error:").trim().to_string())? {
            HostCommand::GetProject => Ok(host::project_json(&self.project)),
            HostCommand::Displays { json } => Ok(host::displays_reply(json)),
            HostCommand::Snapshot { .. } => Err("use the render_snapshot tool to see the output".into()),
            HostCommand::Guides { .. } => Err(host::GUIDES_EDITOR_ONLY.trim_start_matches("error:").trim().into()),
            HostCommand::Select(_) => Err(host::SELECT_EDITOR_ONLY.trim_start_matches("error:").trim().into()),
            HostCommand::Core(cmds) => {
                let mut next = self.project.clone();
                let reply = host::apply_to_file(&mut next, &cmds).map_err(|e| e.to_string())?;
                if !next.same_file(&self.project) {
                    next.save(&self.path).map_err(|e| format!("could not save {}: {e}", self.path.display()))?;
                }
                self.project = next;
                if verb == "help" || verb == "?" {
                    return Ok(format!("{reply}\n{}", host::HOST_HELP));
                }
                Ok(reply)
            }
        }
    }

    fn snapshot(&mut self, shot: Shot, guides: bool) -> Result<Frame, String> {
        if guides {
            return Err("projector guides only exist in a running editor; render without them".into());
        }
        if let Shot::Projector(id) = shot {
            if self.project.projector(id).is_none() {
                return Err(format!("there is no projector {id}"));
            }
        }
        let time = self.start.elapsed().as_secs_f32();
        let project = self.project.clone();
        let gpu = self.gpu()?;
        let room = shot == Shot::Room;
        if room {
            gpu.engine.playground.target.resize(&gpu.device, ROOM_SIZE);
        }
        // Two frames, like `lumencast-cli render`: the first one loads any room model.
        for _ in 0..2 {
            if let Some(Err(e)) = gpu.engine.render(&gpu.device, &gpu.queue, &project, time, room) {
                log::warn!("room model: {e}");
            }
        }
        let target = match shot {
            Shot::Room => &gpu.engine.playground.target,
            Shot::Projector(id) => gpu.engine.output(id).ok_or("the renderer produced no image")?,
        };
        let rgba = snapshot::read_rgba(&gpu.device, &gpu.queue, target).map_err(|e| e.to_string())?;
        Ok(Frame { width: target.size[0], height: target.size[1], rgba })
    }

    fn describe(&self) -> String {
        format!("offline: editing {} (saved after every change; nothing is shown on a projector)", self.path.display())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_project(tag: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("lumencast-mcp-backend-{tag}-{}.ron", std::process::id()));
        Project::default().save(&path).unwrap();
        path
    }

    #[test]
    fn offline_saves_successful_changes_only() {
        let path = temp_project("save");
        let mut b = Offline::open(&path).unwrap();
        let id = b.project().projectors[0].surfaces[0].id;
        let before = std::fs::read_to_string(&path).unwrap();
        assert!(b.run("list").is_ok());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "read-only commands do not save");
        assert!(b.run(&format!("batch opacity {id} 0.5 ; opacity 999 1")).unwrap_err().contains("no surface 999"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "failed batches do not save");
        b.run(&format!("batch opacity {id} 0.5 ; pattern {id} rings")).unwrap();
        let saved = Project::load(&path).unwrap();
        assert_eq!(saved.surface(id).unwrap().opacity, 0.5);
        assert_eq!(serde_json::from_str::<Project>(&b.run("get-project").unwrap()).unwrap(), saved);
        let before = std::fs::read_to_string(&path).unwrap();
        assert_eq!(b.run("blackout on").unwrap(), "blackout on (runtime only, not saved)");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "blackout never rewrites the file");
        assert!(b.run("quit").is_err());
        assert!(b.run("frobnicate").unwrap_err().starts_with("unknown command"));
        assert!(b.run("help").unwrap().contains("get-project"));
        assert!(b.run("guides on").unwrap_err().contains("only exist in the editor"));
        assert!(b.snapshot(Shot::Room, true).unwrap_err().contains("running editor"));
        assert!(b.run("cue-record 1 Opening").unwrap().contains("Cue 1 'Opening'"));
        assert!(b.run("cues").unwrap().contains("Opening"));
        assert!(b.run("go").unwrap_err().contains("running show"), "playback needs a running show");
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn locked_show_refusals_reach_the_agent_as_errors() {
        let refused = "refused: show is locked; unlock in the editor".to_string();
        assert_eq!(reply_result(refused.clone()), Err(refused));
        assert_eq!(reply_result("error: no surface 9".into()), Err("no surface 9".into()));
        assert_eq!(reply_result("ok surface 1".into()), Ok("ok surface 1".into()));
    }

    #[test]
    fn offline_missing_file_explains_how_to_create_one() {
        let err = Offline::open(Path::new("/definitely/not/here.ron")).err().unwrap();
        assert!(err.contains("lumencast-cli new"), "{err}");
    }

    #[test]
    fn offline_snapshot_renders_or_reports_no_gpu() {
        let path = temp_project("shot");
        let mut b = Offline::open(&path).unwrap();
        assert!(b.snapshot(Shot::Projector(999), false).unwrap_err().contains("no projector 999"));
        let pid = b.project().projectors[0].id;
        match b.snapshot(Shot::Projector(pid), false) {
            Err(e) if e.contains("no GPU") => println!("note: {e}; skipping"),
            Err(e) => panic!("{e}"),
            Ok(f) => {
                assert_eq!((f.width, f.height), (1920, 1080));
                assert!(f.rgba.as_chunks::<4>().0.iter().any(|p| p[..3] != [0, 0, 0]), "the test card is not black");
                let room = b.snapshot(Shot::Room, false).unwrap();
                assert_eq!((room.width, room.height), (ROOM_SIZE[0], ROOM_SIZE[1]));
            }
        }
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn live_refuses_remote_addresses_and_reports_unreachable_hosts() {
        assert!(Live::new("192.0.2.1:7878").err().unwrap().contains("only 127.0.0.1"));
        let live = Live::new("127.0.0.1:9").unwrap();
        assert!(live.probe().unwrap_err().contains("could not reach Lumencast"));
    }
}
