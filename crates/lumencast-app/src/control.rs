//! The local control server agents and scripts use (`lumencast-cli send`, `lumencast-cli mcp`).
//! Connection threads only queue command lines; the UI thread applies them each frame, so a
//! human edit is never lost to a stale client.
//!
//! While the show is locked every client is read-only: reads, snapshots, blackout and cue
//! playback (`go`, `back`, `cue <n>`, `release`) still work, anything else is refused with
//! [`LOCKED_REPLY`].

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use eframe::egui;
use lumencast_control::host::{self, HostCommand, Select, SnapshotTarget, EDITOR_HELP, HOST_HELP};
use lumencast_control::{ControlServer, Request};
use lumencast_core::{Command, CoreError};

use crate::app::App;
use crate::state::{EditorState, View};

/// Agents and scripts connect here (the first free port from 7878 to 7889, localhost only).
pub const CONTROL_PORTS: std::ops::RangeInclusive<u16> = 7878..=7889;
/// Set to a port number to listen on exactly that port (tests, a second editor for a script).
pub const CONTROL_PORT_ENV: &str = "LUMENCAST_CONTROL_PORT";
/// How long a control client waits for the UI thread to answer.
const CONTROL_TIMEOUT: Duration = Duration::from_secs(10);
/// Size of 3D room snapshots taken while the room view is not open.
const ROOM_SNAPSHOT_SIZE: [u32; 2] = [1280, 720];
/// The reply to any change asked for while the show is locked.
pub const LOCKED_REPLY: &str = "refused: show is locked; unlock in the editor";

pub enum Control {
    Running { addr: SocketAddr, rx: Receiver<Request>, _server: ControlServer },
    Failed(String),
}

impl Control {
    /// Listens on `LUMENCAST_CONTROL_PORT` if it is set, else on the first free port of
    /// [`CONTROL_PORTS`].
    pub fn start(ctx: egui::Context) -> Self {
        match port_from_env(std::env::var(CONTROL_PORT_ENV).ok().as_deref()) {
            Ok(Some(port)) => Self::start_on(ctx, [port]),
            Ok(None) => Self::start_on(ctx, CONTROL_PORTS),
            Err(e) => Control::Failed(e),
        }
    }

    /// Listens on the first free port of `ports`, on 127.0.0.1 only.
    pub fn start_on(ctx: egui::Context, ports: impl IntoIterator<Item = u16>) -> Self {
        let (handler, rx) = lumencast_control::channel_handler(move || ctx.request_repaint(), CONTROL_TIMEOUT);
        let mut last_err = String::new();
        let mut tried = Vec::new();
        for port in ports {
            tried.push(port.to_string());
            match ControlServer::spawn(&format!("127.0.0.1:{port}"), handler.clone()) {
                Ok(server) => return Control::Running { addr: server.addr, rx, _server: server },
                Err(e) => last_err = e.to_string(),
            }
        }
        Control::Failed(format!("Agent control is off: ports {} are busy ({last_err})", tried.join(", ")))
    }

    pub fn label(&self) -> String {
        match self {
            Control::Running { addr, .. } => format!("Control {addr}"),
            Control::Failed(msg) => msg.clone(),
        }
    }
}

/// The port `LUMENCAST_CONTROL_PORT` asks for (`None` when it is unset or empty).
pub fn port_from_env(value: Option<&str>) -> Result<Option<u16>, String> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => match v.parse::<u16>() {
            Ok(port) if port > 0 => Ok(Some(port)),
            _ => Err(format!("Agent control is off: {CONTROL_PORT_ENV}={v} is not a port number (1 to 65535)")),
        },
    }
}

/// What to do with a command line while the show is locked or not.
#[derive(Debug, PartialEq)]
pub enum Gate {
    /// Answer it normally.
    Allow,
    /// Only blackout commands: always allowed, they set the editor's live blackout.
    Blackout(Vec<Command>),
    /// Cue playback and `cues` (with blackouts, if any): always allowed; they change what the
    /// outputs show, never the project.
    Cue(Vec<Command>),
    /// Refuse with this reply.
    Refuse(String),
}

/// Decides how to treat `line`. Blackout and cue playback are always allowed; while `locked`,
/// anything else that would change the project or the file is refused.
pub fn gate(line: &str, locked: bool) -> Gate {
    let verb = line.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    if matches!(verb.as_str(), "reload" | "quit" | "exit") {
        return Gate::Refuse(format!("error: '{verb}' only works in the CLI player (lumencast-cli run)"));
    }
    let parsed = HostCommand::parse(line);
    if let Ok(HostCommand::Core(cmds)) = &parsed {
        if cmds.iter().all(|c| matches!(c, Command::Blackout { .. })) {
            return Gate::Blackout(cmds.clone());
        }
        if cmds.iter().all(|c| c.is_cue_playback() || matches!(c, Command::Blackout { .. } | Command::CueList)) {
            return Gate::Cue(cmds.clone());
        }
    }
    // A projector's people mask may be switched on or off during the show (a safety switch).
    if let Ok(HostCommand::Core(cmds)) = &parsed {
        if !cmds.is_empty() && cmds.iter().all(Command::allowed_in_show) {
            return Gate::Allow;
        }
    }
    // Some live commands (they never change the project) still disrupt a running show — wiping the
    // wall, relearning the camera background over the audience, toggling a phone-camera feed, or
    // firing test events. A locked show refuses them, matching what the editor disables in its UI
    // while locked, so a stray command cannot derail the performance.
    if locked {
        if let Ok(HostCommand::Core(cmds)) = &parsed {
            if cmds.iter().any(Command::disrupts_locked_show) {
                return Gate::Refuse(LOCKED_REPLY.into());
            }
        }
    }
    let writes = verb == "save" || parsed.as_ref().is_ok_and(HostCommand::mutates);
    if locked && writes {
        return Gate::Refuse(LOCKED_REPLY.into());
    }
    Gate::Allow
}

/// Applies blackout commands to the editor: without a projector id they switch the global
/// blackout, with one that projector's own blackout. Never an undo step, never saved.
pub fn apply_blackout(st: &mut EditorState, cmds: &[Command]) -> Result<String, CoreError> {
    for c in cmds {
        if let Command::Blackout { projector: Some(id), .. } = c {
            st.project.projector(*id).ok_or(CoreError::NoProjector(*id))?;
        }
    }
    let mut replies = Vec::new();
    for c in cmds {
        let Command::Blackout { on, projector } = c else { continue };
        let state = if *on { "on" } else { "off" };
        match projector {
            None => {
                st.blackout = *on;
                if !*on {
                    st.project.projectors.iter_mut().for_each(|p| p.blackout = false);
                }
                replies.push(format!("blackout {state}: all projectors"));
            }
            Some(id) => {
                let p = st.project.projector_mut(*id).ok_or(CoreError::NoProjector(*id))?;
                p.blackout = *on;
                replies.push(format!("blackout {state}: {}", p.label()));
            }
        }
    }
    Ok(replies.join("\n"))
}

/// `guides on|off` (or just `guides`): switches the projector guides, or reports them. Editor
/// state only: allowed while the show is locked, where guides are never shown anyway.
pub fn apply_guides(st: &mut EditorState, on: Option<bool>) -> String {
    if let Some(on) = on {
        st.guides = on;
        st.status = crate::keys::guides_status(on).into();
    }
    let state = if st.guides { "on" } else { "off" };
    let note = if st.guides && !crate::guides::shown(st) { " (hidden now: Show or Blackout)" } else { "" };
    format!("guides {state}{note}")
}

/// `select …`: changes or reports the editor's selection. Runtime state only: never an undo
/// step, never saved, and fine while the show is locked (nothing is edited).
pub fn apply_select(st: &mut EditorState, what: Select) -> String {
    match what {
        Select::Report => {}
        Select::All => st.select_all(),
        Select::None => st.deselect_all(),
        Select::Invert => st.invert_selection(),
        Select::Ids(ids) => {
            if let Some(missing) = ids.iter().find(|id| st.project.surface(**id).is_none()) {
                return format!("error: there is no surface {missing}");
            }
            // One projector at a time: the one the first surface is on.
            let owner = st.project.owner_of(ids[0]);
            let (here, elsewhere): (Vec<u32>, Vec<u32>) = ids.iter().partition(|id| st.project.owner_of(**id) == owner);
            st.select_surface(Some(here[0]));
            st.selection.set(here);
            if !elsewhere.is_empty() {
                let list: Vec<String> = elsewhere.iter().map(|id| format!("S{id}")).collect();
                return format!("{} ({} not selected: on another projector)", select_reply(st), list.join(" "));
            }
        }
    }
    select_reply(st)
}

fn select_reply(st: &EditorState) -> String {
    let ids: Vec<String> = st.selection.ids().iter().map(|id| format!("S{id}")).collect();
    if ids.is_empty() {
        format!("selected nothing on P{}", st.projector)
    } else {
        format!("selected {} on P{}", ids.join(" "), st.projector)
    }
}

impl App {
    /// Answers every queued control command. Runs on the UI thread after the frame was
    /// rendered, so snapshots see the current state.
    pub fn drain_control(&mut self) {
        let mut pending = Vec::new();
        if let Some(Control::Running { rx, .. }) = &self.control {
            pending.extend(rx.try_iter());
        }
        for req in pending {
            self.handle_control(req);
        }
    }

    pub fn handle_control(&mut self, req: Request) {
        let line = req.line.trim().to_string();
        let verb = line.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        if self.prefs.agents_off {
            return req.reply("error: agent access is turned off in Lumencast's Settings");
        }
        match gate(&line, self.st.locked()) {
            Gate::Refuse(reply) => return req.reply(reply),
            Gate::Blackout(cmds) => {
                return req.reply(apply_blackout(&mut self.st, &cmds).unwrap_or_else(|e| format!("error: {e}")))
            }
            Gate::Cue(cmds) => {
                return req
                    .reply(crate::cues::apply_commands(&mut self.st, &cmds).unwrap_or_else(|e| format!("error: {e}")))
            }
            Gate::Allow => {}
        }
        if verb == "save" {
            return match self.st.path.clone() {
                Some(path) => match self.save_to(path) {
                    Ok(()) => req.reply(self.st.status.clone()),
                    Err(e) => req.reply(format!("error: could not save: {e}")),
                },
                None => req.reply("error: this project has no file yet; save it once in the editor (Save as…)"),
            };
        }
        match HostCommand::parse(&line) {
            Err(e) => req.reply(e),
            Ok(HostCommand::GetProject) => req.reply(host::project_json(&self.st.output_project())),
            Ok(HostCommand::Displays { json }) => req.reply(host::displays_reply(json)),
            Ok(HostCommand::Snapshot { target, path, guides }) => self.control_snapshot(target, path, guides, req),
            Ok(HostCommand::Guides { on }) => req.reply(apply_guides(&mut self.st, on)),
            Ok(HostCommand::Select(what)) => req.reply(apply_select(&mut self.st, what)),
            Ok(HostCommand::Core(cmds)) if !cmds.is_empty() && cmds.iter().all(Command::is_live) => {
                let replies: Result<Vec<String>, String> = cmds.iter().map(|c| self.apply_live(c)).collect();
                req.reply(replies.map(|r| r.join("\n")).unwrap_or_else(|e| format!("error: {e}")))
            }
            Ok(HostCommand::Core(cmds)) => {
                let mut next = self.st.project.clone();
                match host::apply(&mut next, &cmds) {
                    Ok(reply) => {
                        if next != self.st.project {
                            // One undo step per agent command (a whole batch included).
                            self.st.checkpoint();
                            self.st.project = next;
                            self.st.fix_selection();
                            let short: String = line.chars().take(80).collect();
                            self.st.status = format!("Agent: {short}");
                        }
                        let reply = self.with_ignore_projection_advice(reply, &cmds);
                        let help = verb == "help" || verb == "?";
                        let reply = if verb == "status" {
                            let f = self.people.frame();
                            // When simulating, name the virtual and real sides apart: one count of
                            // "N people seen by M cameras" with a "(simulated)" tag hid real
                            // cameras' own (possibly phantom) detections behind the sim total.
                            let virtual_cams = f.cameras.iter().filter(|c| c.simulated).count();
                            let people = if virtual_cams == 0 {
                                format!("{} people seen by {} camera(s)", f.count(), f.cameras.len())
                            } else {
                                let real_cams = f.cameras.len() - virtual_cams;
                                let sim_people = f.room.iter().filter(|p| p.simulated).count();
                                let real_people = f.room.iter().filter(|p| !p.simulated).count();
                                let mut s = format!("{sim_people} simulated people ({virtual_cams} virtual camera(s))");
                                if real_cams > 0 {
                                    s += &format!("; {real_people} real seen by {real_cams} camera(s)");
                                }
                                s
                            };
                            let now = std::time::Instant::now();
                            let bg = self.bg.status_suffix(&self.out.rates, now);
                            let masks = self.pmask.status_suffix();
                            let aware = self.projection.status_suffix(&self.st.project);
                            let held = match self.people.held() {
                                0 => String::new(),
                                n => format!("; {n} held (the camera lost them a moment ago)"),
                            };
                            let phones =
                                self.remote.phone_camera.describe().map(|p| format!("; {p}")).unwrap_or_default();
                            let events_loop = self
                                .st
                                .project
                                .events
                                .loopback_warning(self.remote.osc_input_port())
                                .map(|w| format!("; {w}"))
                                .unwrap_or_default();
                            let blackout = if self.st.blackout { "BLACKOUT (all projectors); " } else { "" };
                            format!("{blackout}{reply}; {people}{held}{bg}{masks}{aware}{phones}{events_loop}")
                        } else {
                            reply
                        };
                        req.reply(if help { format!("{reply}\n{HOST_HELP}\n{EDITOR_HELP}") } else { reply })
                    }
                    Err(e) => req.reply(format!("error: {e}")),
                }
            }
        }
    }

    /// `people-mask <P> ignore-projection on` is accepted even when it cannot work yet (no
    /// alignment, no light calibration): the reply then says what to do, with the command.
    fn with_ignore_projection_advice(&mut self, reply: String, cmds: &[Command]) -> String {
        use lumencast_core::command::MaskChange;
        let mut out = reply;
        for c in cmds {
            if let Command::PeopleMask { projector, change: MaskChange::IgnoreProjection(true) } = c {
                if let Some(advice) = self.projection.advice_now(&self.st.project, *projector) {
                    out.push('\n');
                    out.push_str(&advice);
                }
            }
        }
        out
    }

    /// Answers a live people or video command (`play`, `pause`, `people`, `clear`, ...): they
    /// change what the outputs show, never the project.
    pub fn apply_live(&mut self, cmd: &Command) -> Result<String, String> {
        use lumencast_core::command_people::PeopleCmd;
        if matches!(cmd, Command::Events(lumencast_core::command_events::EventsCmd::Test)) {
            self.events_out.test(&self.st.project.events.clone(), self.now);
            return Ok("sent one of every events-out message".into());
        }
        if let Command::AlignCamera { projector, camera, step } = cmd {
            match step {
                lumencast_core::command::AlignStep::Touch { targets } => {
                    return self.start_touch_align(*projector, camera.clone(), usize::from(*targets));
                }
                lumencast_core::command::AlignStep::Light => {
                    return self.start_light_learn(*projector, camera.clone());
                }
                _ => {}
            }
            return self.start_camera_align(*projector, camera.clone());
        }
        let Command::People(p) = cmd else { return Err("not a live command".into()) };
        let video_path = |st: &crate::state::EditorState, id: u32| -> Result<String, String> {
            match &st.project.surface(id).ok_or(format!("there is no surface {id}"))?.source.kind {
                lumencast_core::SourceKind::Video { path, .. } => Ok(path.clone()),
                _ => Err(format!("surface {id} does not show a video")),
            }
        };
        let transport = |p: &PeopleCmd| {
            use crate::video_ui::Transport;
            Some(match p {
                PeopleCmd::Play { .. } => Transport::Play,
                PeopleCmd::Pause { .. } => Transport::Pause,
                PeopleCmd::Restart { .. } => Transport::Restart,
                PeopleCmd::Seek { seconds, .. } => Transport::Seek(std::time::Duration::from_secs_f32(*seconds)),
                _ => return None,
            })
        };
        if let (Some(t), Some(id)) = (transport(p), p.surface()) {
            let path = video_path(&self.st, id)?;
            if self.engine.compositor.media.video_player(&path).is_none() {
                return Err(format!("the video on surface {id} is not playing (yet)"));
            }
            self.video_transport(&path, t);
            return Ok(format!("ok surface {id}"));
        }
        self.apply_people_live(p)
    }

    /// Re-renders the outputs (so even a projector added a moment ago has an image), reads the
    /// requested one back and writes the PNG off the UI thread. The projector guides are left
    /// out unless `guides` asks for them.
    fn control_snapshot(&mut self, target: SnapshotTarget, path: PathBuf, guides: bool, req: Request) {
        let room = target == SnapshotTarget::Room;
        if room && self.st.view != View::Room {
            let rt = &mut self.engine.playground.target;
            if rt.size[0] < ROOM_SNAPSHOT_SIZE[0] {
                rt.resize(&self.rs.device, ROOM_SNAPSHOT_SIZE);
            }
        }
        if let SnapshotTarget::Projector(id) = target {
            if self.st.project.projector(id).is_none() {
                return req.reply(format!("error: there is no projector {id}"));
            }
        }
        let with_room = room || self.st.view == View::Room;
        let kept = (!guides).then(|| std::mem::take(&mut self.engine.guides));
        self.render_outputs(with_room);
        let rt = match target {
            SnapshotTarget::Room => Some(&self.engine.playground.target),
            SnapshotTarget::Projector(id) => self.engine.output(id),
        };
        match rt {
            Some(rt) => {
                let (_, reply) = req.into_parts();
                host::snapshot(&self.rs.device, &self.rs.queue, rt, path, move |text| {
                    let _ = reply.send(text);
                });
            }
            None => req.reply("error: the renderer produced no image"),
        }
        // Put the guides straight back, so the projectors never show a frame without them.
        if let Some(kept) = kept.filter(|g| !g.is_empty()) {
            self.engine.guides = kept;
            self.render_outputs(with_room);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use lumencast_core::Project;

    use super::*;

    #[test]
    fn control_server_skips_busy_ports_and_queues_commands_for_the_ui_thread() {
        let busy = TcpListener::bind("127.0.0.1:0").unwrap();
        let free = TcpListener::bind("127.0.0.1:0").unwrap();
        let (busy_port, free_port) = (busy.local_addr().unwrap().port(), free.local_addr().unwrap().port());
        drop(free);
        let control = Control::start_on(egui::Context::default(), [busy_port, free_port]);
        let Control::Running { addr, rx, .. } = &control else { panic!("{}", control.label()) };
        assert_eq!(addr.port(), free_port);
        assert!(addr.ip().is_loopback());
        assert!(control.label().contains(&free_port.to_string()));

        let addr = addr.to_string();
        let client =
            std::thread::spawn(move || lumencast_control::request(&addr, "status", Duration::from_secs(5)).unwrap());
        let req = rx.recv_timeout(Duration::from_secs(5)).expect("command reaches the UI thread");
        assert_eq!(req.line, "status");
        req.reply("1 projector(s)");
        assert_eq!(client.join().unwrap(), vec!["1 projector(s)"]);

        let all_busy = Control::start_on(egui::Context::default(), [busy_port]);
        assert!(matches!(all_busy, Control::Failed(_)) && all_busy.label().contains("busy"));
    }

    #[test]
    fn the_control_port_can_be_pinned_for_tests() {
        assert_eq!(port_from_env(None), Ok(None));
        assert_eq!(port_from_env(Some(" ")), Ok(None));
        assert_eq!(port_from_env(Some("7895")), Ok(Some(7895)));
        assert!(port_from_env(Some("0")).is_err());
        assert!(port_from_env(Some("seven")).unwrap_err().contains(CONTROL_PORT_ENV));
    }

    #[test]
    fn a_locked_show_refuses_every_change_but_blackout() {
        for line in [
            "opacity 1 0.5",
            "pattern S1 plasma",
            "add-projector",
            "remove 1",
            "corner 1 0 0.1 0.1",
            "output 1 room",
            "source 1 camera",
            "batch opacity 1 0.2 ; blackout on",
            "clear 1",
            "batch clear 1 ; blackout on",
            "learn-background",
            "phone-camera on",
            "phone-camera off",
            "events test",
            "save",
        ] {
            assert_eq!(gate(line, true), Gate::Refuse(LOCKED_REPLY.into()), "{line}");
            assert!(!matches!(gate(line, false), Gate::Refuse(_)), "{line} is fine when unlocked");
        }
        // The report-only phone-camera form (no on/off) still works while locked.
        assert_eq!(gate("phone-camera", true), Gate::Allow, "phone-camera (report) only reads");
        for line in ["list", "status", "help", "get-project", "displays json", "batch list ; status"] {
            assert_eq!(gate(line, true), Gate::Allow, "{line} only reads");
        }
        let shot = std::env::temp_dir().join("shot.png");
        assert_eq!(gate(&format!("snapshot 1 {}", shot.display()), true), Gate::Allow);
        // The point of the Show view: cue playback works while locked, editing cues does not.
        for line in ["go", "back", "cue 2.5", "release", "cues", "batch go ; blackout on"] {
            assert!(matches!(gate(line, true), Gate::Cue(_)), "{line} works in Show");
            assert!(matches!(gate(line, false), Gate::Cue(_)), "{line}");
        }
        for line in ["cue-record", "cue-record 3 Finale", "cue-update 2", "cue-fade 2 4", "batch go ; opacity 1 0.5"] {
            assert_eq!(gate(line, true), Gate::Refuse(LOCKED_REPLY.into()), "{line} edits the cue list");
            assert_eq!(gate(line, false), Gate::Allow, "{line}");
        }
        for line in ["blackout on", "blackout off 1", "batch blackout on ; blackout off 1"] {
            assert!(matches!(gate(line, true), Gate::Blackout(_)), "{line}");
            assert!(matches!(gate(line, false), Gate::Blackout(_)), "{line}");
        }
        assert!(matches!(gate("quit", false), Gate::Refuse(r) if r.contains("CLI player")));
    }

    #[test]
    fn select_commands_change_the_selection_only() {
        let mut project = lumencast_core::sample::boxes_and_wall();
        let p2 = project.add_projector();
        let other = project.add_quad(p2, "Other", lumencast_core::Shape::default_quad_corners()).unwrap();
        let mut st = EditorState::new(project, None);
        let before = st.project.clone();
        let run = |st: &mut EditorState, line: &str| {
            let Ok(HostCommand::Select(what)) = HostCommand::parse(line) else { panic!("{line}") };
            apply_select(st, what)
        };
        assert_eq!(run(&mut st, "select 1 3"), "selected S1 S3 on P1");
        assert_eq!(st.selection.primary(), Some(3), "the last one is the primary");
        assert_eq!(run(&mut st, "select invert"), "selected S2 on P1");
        assert_eq!(run(&mut st, "select all"), "selected S1 S2 S3 on P1");
        assert_eq!(run(&mut st, "select none"), "selected nothing on P1");
        assert_eq!(run(&mut st, "select 9"), "error: there is no surface 9");
        assert_eq!(
            run(&mut st, &format!("select {other} 1")),
            format!("selected S{other} on P{p2} (S1 not selected: on another projector)")
        );
        assert_eq!(st.projector, p2, "the editor follows the selection to its projector");
        assert_eq!(run(&mut st, "select"), format!("selected S{other} on P{p2}"));
        assert_eq!(st.project, before);
        assert!(!st.can_undo() && !st.dirty, "selecting is not an edit");
        assert_eq!(gate("select all", true), Gate::Allow, "allowed while the show is locked");
    }

    #[test]
    fn blackout_commands_switch_live_state_only() {
        let mut project = Project::default();
        let p2 = project.add_projector();
        let mut st = EditorState::new(project, None);
        st.view = View::Show;
        let before = st.project.clone();
        let Gate::Blackout(on) = gate("blackout on", true) else { panic!() };
        assert_eq!(apply_blackout(&mut st, &on).unwrap(), "blackout on: all projectors");
        assert!(st.blackout && st.output_project().projectors.iter().all(|p| p.blackout));
        assert_eq!(st.project, before, "the project itself is untouched");
        assert!(!st.can_undo() && !st.dirty, "blackout is not an edit");

        let Gate::Blackout(one) = gate(&format!("blackout on {p2}"), true) else { panic!() };
        apply_blackout(&mut st, &one).unwrap();
        assert!(st.project.projector(p2).unwrap().blackout);
        let Gate::Blackout(off) = gate("blackout off", true) else { panic!() };
        apply_blackout(&mut st, &off).unwrap();
        assert!(!st.blackout && st.project.projectors.iter().all(|p| !p.blackout), "off means all lit");
        let Gate::Blackout(bad) = gate("blackout on 99", true) else { panic!() };
        assert!(apply_blackout(&mut st, &bad).is_err());
        assert!(!st.blackout);
    }
}
