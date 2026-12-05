//! The winit event loop: owns the project, the GPU, the engine and the output windows.

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::Instant;

use anyhow::{anyhow, Result};
use lumencast_camera::{describe, Camera, CameraHub, Status};
use lumencast_control::host::{self, SnapshotTarget};
use lumencast_core::OutputTarget;
use lumencast_render::wgpu;
use lumencast_render::{Engine, LiveInputs, VideoFrame};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{Key, NamedKey};
use winit::window::WindowId;

use super::session::Session;
use super::windows::{self, Gpu, NewWindow, OutputWindow};
use crate::commands::describe_target;

/// Size of 3D room snapshots (the player never shows the room itself).
const ROOM_SNAPSHOT_SIZE: [u32; 2] = [1280, 720];

pub enum UserEvent {
    /// A command line from stdin or a control client; the reply goes back on `reply`.
    Command { line: String, reply: Sender<String> },
    /// The project file changed on disk (`--watch`).
    FileChanged,
}

pub struct App {
    session: Session,
    /// Printed under the window list in the start-up banner.
    banner_footer: String,
    gpu: Option<Gpu>,
    engine: Option<Engine>,
    windows: Vec<OutputWindow>,
    start: Instant,
    /// The engine already rendered the current frame (reset in `about_to_wait`).
    frame_fresh: bool,
    /// Cameras for camera surfaces and React to movement (created when first needed).
    cameras: Option<CameraHub>,
    /// Camera states last printed, so only changes are reported.
    camera_states: String,
    pub error: Option<anyhow::Error>,
}

/// A camera's state in a word or two (no frame rate, which changes all the time).
fn state_word(camera: &Camera) -> &'static str {
    match camera.status() {
        Status::Live { .. } => "live",
        Status::Starting => "starting",
        Status::NoPermission => "no access",
        Status::Missing if camera.latest_frame().is_some() => "lost",
        Status::Missing => "missing",
        Status::Error(_) => "error",
    }
}

impl App {
    pub fn new(session: Session, banner_footer: String) -> Self {
        Self {
            session,
            banner_footer,
            gpu: None,
            engine: None,
            windows: Vec::new(),
            start: Instant::now(),
            frame_fresh: false,
            cameras: None,
            camera_states: String::new(),
            error: None,
        }
    }

    /// Starts and stops cameras as surfaces need them and hands their pictures and movement to
    /// the engine; prints when a camera's state changes.
    fn feed_cameras(&mut self) {
        let Some(engine) = &mut self.engine else { return };
        let project = &self.session.project;
        engine.set_media_root(crate::commands::project_dir(&self.session.path));
        let wanted = project.cameras_in_use();
        if wanted.is_empty() && self.cameras.is_none() {
            return;
        }
        let hub = self.cameras.get_or_insert_with(CameraHub::new);
        hub.sync(&wanted);
        let frame = |device: Option<&str>| {
            let camera = hub.get(device)?;
            let f = camera.latest_frame()?;
            let source = camera.device().unwrap_or("first camera").to_string();
            Some(VideoFrame { source, counter: f.counter, width: f.width, height: f.height, rgba: f.rgba.clone() })
        };
        engine.live = LiveInputs::collect(project, frame, |d, s| hub.get(d).map_or(0.0, |c| c.level(s)));
        let states: Vec<String> = hub.cameras().map(|c| format!("{} {}", c.name(), state_word(c))).collect();
        let states = states.join(", ");
        if states != self.camera_states {
            for c in hub.cameras() {
                println!("camera {}", describe(c));
            }
            self.camera_states = states;
        }
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, e: anyhow::Error) {
        self.error = Some(e);
        event_loop.exit();
    }

    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let instance = wgpu::Instance::default();
        let mut opened: Vec<NewWindow> = Vec::new();
        let mut banner =
            vec![format!("lumencast-cli player: '{}' ({})", self.session.project.name, self.session.path.display())];
        for (i, p) in self.session.project.projectors.iter().enumerate() {
            match windows::open(event_loop, &instance, p, i)? {
                Some(w) => {
                    banner.push(format!("  projector {} '{}' -> {}", p.id, p.name, w.placement));
                    opened.push(w);
                }
                None => banner.push(format!("  projector {} '{}' -> {}", p.id, p.name, describe_target(&p.target))),
            }
        }
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: opened.first().map(|w| &w.surface),
            ..Default::default()
        }))
        .map_err(|e| anyhow!("no usable graphics adapter: {e}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .map_err(|e| anyhow!("could not open the graphics device: {e}"))?;
        log::info!("GPU: {}", adapter.get_info().name);
        let gpu = Gpu { instance, adapter, device, queue };
        for w in opened {
            self.windows.push(OutputWindow::new(&gpu, w)?);
        }
        self.engine = Some(Engine::new(&gpu.device));
        self.gpu = Some(gpu);
        banner.push(self.banner_footer.clone());
        println!("{}", banner.join("\n"));
        self.update_control_flow(event_loop);
        Ok(())
    }

    /// Opens/closes windows after projectors were added, removed or retargeted.
    fn sync_windows(&mut self, event_loop: &ActiveEventLoop) {
        let Some(gpu) = &self.gpu else { return };
        let project = &self.session.project;
        self.windows.retain(|w| project.projector(w.projector).is_some_and(|p| p.target == w.target));
        for (i, p) in project.projectors.iter().enumerate() {
            if p.target == OutputTarget::RoomOnly || self.windows.iter().any(|w| w.projector == p.id) {
                continue;
            }
            let opened = match windows::open(event_loop, &gpu.instance, p, i) {
                Ok(Some(w)) => {
                    let placement = w.placement.clone();
                    OutputWindow::new(gpu, w).map(|w| (w, placement))
                }
                Ok(None) => continue,
                Err(e) => Err(e),
            };
            match opened {
                Ok((w, placement)) => {
                    println!("projector {} '{}' -> {placement}", p.id, p.name);
                    self.windows.push(w);
                }
                Err(e) => log::error!("could not open a window for '{}': {e:#}", p.name),
            }
        }
        for w in &self.windows {
            if let Some(p) = project.projector(w.projector) {
                w.window.set_title(&format!("{} — lumencast", p.name));
            }
        }
        self.update_control_flow(event_loop);
    }

    fn update_control_flow(&self, event_loop: &ActiveEventLoop) {
        // With no windows there is nothing to draw: sleep until a command arrives.
        event_loop.set_control_flow(if self.windows.is_empty() { ControlFlow::Wait } else { ControlFlow::Poll });
    }

    /// Renders a fresh frame and saves the requested output as a PNG; replies on `reply`.
    fn snapshot(&mut self, target: SnapshotTarget, path: PathBuf, reply: Sender<String>) {
        let (Some(gpu), Some(engine)) = (&self.gpu, &mut self.engine) else {
            let _ = reply.send("error: the player is still starting; try again in a moment".into());
            return;
        };
        engine.set_media_root(crate::commands::project_dir(&self.session.path));
        let room = target == SnapshotTarget::Room;
        if room && engine.playground.target.size[0] < ROOM_SNAPSHOT_SIZE[0] {
            engine.playground.target.resize(&gpu.device, ROOM_SNAPSHOT_SIZE);
        }
        let time = self.start.elapsed().as_secs_f32();
        let (project, layers) = self.session.output();
        engine.crossfades = lumencast_render::crossfades(&project, &layers);
        if let Some(Err(e)) = engine.render(&gpu.device, &gpu.queue, &project, time, room) {
            log::warn!("room model: {e}");
        }
        let rt = match target {
            SnapshotTarget::Room => &engine.playground.target,
            SnapshotTarget::Projector(id) => match engine.output(id) {
                Some(rt) => rt,
                None => {
                    let _ = reply.send(format!("error: there is no projector {id}"));
                    return;
                }
            },
        };
        host::snapshot(&gpu.device, &gpu.queue, rt, path, move |text| {
            let _ = reply.send(text);
        });
    }

    fn redraw(&mut self, id: WindowId) {
        if !self.frame_fresh {
            self.feed_cameras();
        }
        let (Some(gpu), Some(engine)) = (&self.gpu, &mut self.engine) else { return };
        if !self.frame_fresh {
            let time = self.start.elapsed().as_secs_f32();
            let (project, layers) = self.session.output();
            engine.crossfades = lumencast_render::crossfades(&project, &layers);
            if let Some(Err(e)) = engine.render(&gpu.device, &gpu.queue, &project, time, false) {
                log::warn!("{e}");
            }
            self.frame_fresh = true;
        }
        if let Some(w) = self.windows.iter_mut().find(|w| w.id() == id) {
            w.draw(gpu, engine.output(w.projector));
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }
        if let Err(e) = self.start(event_loop) {
            self.fail(event_loop, e);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Command { line, reply } => {
                let out = self.session.handle(&line);
                match out.snapshot {
                    Some((target, path)) => self.snapshot(target, path, reply),
                    None => drop(reply.send(out.reply)),
                }
                if out.quit {
                    event_loop.exit();
                } else if out.changed {
                    self.sync_windows(event_loop);
                }
            }
            UserEvent::FileChanged => match self.session.reload(true) {
                Ok(Some(msg)) => {
                    println!("{msg}");
                    self.sync_windows(event_loop);
                }
                Ok(None) => {}
                Err(e) => eprintln!("{e}"),
            },
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && event.logical_key == Key::Named(NamedKey::Escape) =>
            {
                event_loop.exit()
            }
            WindowEvent::Resized(size) => {
                if let (Some(gpu), Some(w)) = (&self.gpu, self.windows.iter_mut().find(|w| w.id() == id)) {
                    w.resize(gpu, size.width, size.height);
                }
            }
            WindowEvent::RedrawRequested => self.redraw(id),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        self.frame_fresh = false;
        for w in &self.windows {
            w.window.request_redraw();
        }
    }
}
