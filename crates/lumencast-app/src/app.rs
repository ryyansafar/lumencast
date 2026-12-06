//! The editor app: its state, the window layout (design spec §4.1) and the per-frame loop.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::{egui, egui_wgpu};
use lumencast_core::Project;
use lumencast_render::Engine;

use crate::actions::Action;
use crate::autosave;
use crate::cameras::Cameras;
use crate::control::Control;
use crate::first_run::FirstRun;
use crate::guide_fx::Effects;
use crate::hint::FirstLight;
use crate::menubar::MenuStyle;
use crate::prefs::Prefs;
use crate::project_io::Files;
use crate::show_view::ShowState;
use crate::state::{EditorState, View};
use crate::theme::*;
use crate::toasts::{Toast, Toasts};
use crate::{canvas, console, guides, output, room, textures};

/// How the editor starts.
pub struct Launch {
    pub path: Option<PathBuf>,
    pub room: bool,
    /// `--advanced` on the command line; otherwise the machine's remembered choice.
    pub advanced: Option<bool>,
    pub data_dir: PathBuf,
    pub first_run: bool,
}

/// Popovers, bars and other short-lived UI state.
#[derive(Default)]
pub struct UiState {
    pub chip_popover: Option<u32>,
    pub chip_rects: HashMap<u32, egui::Rect>,
    pub health_open: bool,
    pub health_rect: Option<egui::Rect>,
    pub popover_opened_at: f64,
    pub resolution_open: bool,
    pub revert_open: bool,
    pub how_to_fix: bool,
    pub backups_open: bool,
    pub settings_open: bool,
    pub missing_dismissed: HashSet<String>,
    pub toasts: Toasts,
    pub renaming: Option<(u32, String)>,
    /// Identify: until when each projector shows its test card.
    pub identify: HashMap<u32, f64>,
    /// The Keyboard shortcuts overlay, its search text, and whether its search box got the
    /// keyboard when it opened.
    pub shortcuts_open: bool,
    pub shortcuts_query: String,
    pub shortcuts_focused: bool,
    pub about_open: bool,
    /// The Cameras panel.
    pub cameras: crate::cameras_panel::CamerasPanel,
}

impl UiState {
    pub fn close_popovers(&mut self) {
        self.chip_popover = None;
        self.health_open = false;
        self.resolution_open = false;
        self.revert_open = false;
        self.renaming = None;
    }
}

/// Output frame rate (the outputs are drawn in the editor's loop) and slow detection: more
/// than 20 % below the display's refresh rate for 3 s. Displays that do not report a rate are
/// compared with the editor's own median frame rate over the last 10 s.
#[derive(Default)]
pub struct FrameStats {
    /// Tests keep the rate fixed at 60 fps (headless frames are not real time).
    pub frozen: bool,
    pub fps: f32,
    pub render_ms: f32,
    now: f64,
    samples: std::collections::VecDeque<(f64, f32)>,
    /// Keyed by millihertz (0 = no reported display rate): when the rate first stayed low.
    low_since: std::collections::HashMap<u32, f64>,
}

impl FrameStats {
    pub fn update(&mut self, dt: f32, now: f64, refresh_rates: &[Option<f32>]) {
        if self.frozen {
            self.fps = 60.0;
            return;
        }
        self.now = now;
        self.fps = 1.0 / dt.max(1e-4);
        self.samples.push_back((now, self.fps));
        while self.samples.front().is_some_and(|(t, _)| now - t > 10.0) {
            self.samples.pop_front();
        }
        let active: std::collections::HashSet<u32> = refresh_rates.iter().map(|r| refresh_key(*r)).collect();
        self.low_since.retain(|key, _| active.contains(key));
        for refresh in refresh_rates {
            let key = refresh_key(*refresh);
            if self.fps < self.expected_fps(*refresh) * 0.8 {
                self.low_since.entry(key).or_insert(now);
            } else {
                self.low_since.remove(&key);
            }
        }
    }

    /// The rate the output should reach: the display's refresh rate, or the editor's own median.
    pub fn expected_fps(&self, refresh: Option<f32>) -> f32 {
        refresh.filter(|r| *r > 0.0).unwrap_or_else(|| self.median_fps().unwrap_or(60.0))
    }

    fn median_fps(&self) -> Option<f32> {
        if self.samples.is_empty() {
            return None;
        }
        let mut fps: Vec<f32> = self.samples.iter().map(|(_, fps)| *fps).collect();
        fps.sort_by(f32::total_cmp);
        Some(fps[fps.len() / 2])
    }

    /// Some(current fps) when this output stayed more than 20 % below its expected rate for 3 s.
    pub fn slow_fps_for(&self, refresh: Option<f32>) -> Option<u32> {
        if self.frozen {
            return None;
        }
        let since = *self.low_since.get(&refresh_key(refresh))?;
        (self.now - since >= 3.0).then_some(self.fps.round() as u32)
    }
}

fn refresh_key(refresh: Option<f32>) -> u32 {
    refresh.filter(|r| *r > 0.0).map(|r| (r * 1000.0).round() as u32).unwrap_or(0)
}

/// Window regions at the current size (§4.1). The left panel scrolls; nothing else resizes.
pub struct Regions {
    pub top: egui::Rect,
    pub strip: egui::Rect,
    pub left: egui::Rect,
    pub hint: egui::Rect,
    pub stage: egui::Rect,
    pub bottom: egui::Rect,
    pub show: egui::Rect,
    pub bar: egui::Rect,
}

impl Regions {
    pub fn new(screen: egui::Rect) -> Self {
        use egui::{pos2, Rect};
        let (x0, y0, x1, y1) = (screen.left(), screen.top(), screen.right(), screen.bottom());
        let strip_top = y0 + TOP_BAR_H;
        let body_top = strip_top + STRIP_H;
        let bottom_top = y1 - BOTTOM_H;
        let left_right = x0 + LEFT_PANEL_W;
        Self {
            top: Rect::from_min_max(pos2(x0, y0), pos2(x1, strip_top)),
            strip: Rect::from_min_max(pos2(x0, strip_top), pos2(x1, body_top)),
            left: Rect::from_min_max(pos2(x0, body_top), pos2(left_right, bottom_top)),
            hint: Rect::from_min_max(pos2(left_right, body_top), pos2(x1, body_top + HINT_H)),
            stage: Rect::from_min_max(pos2(left_right, body_top + HINT_H), pos2(x1, bottom_top)),
            bottom: Rect::from_min_max(pos2(x0, bottom_top), pos2(x1, y1)),
            show: Rect::from_min_max(pos2(x0, strip_top), pos2(x1, bottom_top)),
            bar: Rect::from_min_max(pos2(left_right, body_top), pos2(x1, body_top + BAR_H)),
        }
    }
}

pub struct App {
    pub(crate) rs: egui_wgpu::RenderState,
    pub(crate) engine: Engine,
    pub(crate) st: EditorState,
    pub(crate) canvas: canvas::Canvas,
    pub(crate) out: output::Outputs,
    pub(crate) room: room::RoomEditor,
    pub(crate) console: console::Console,
    pub(crate) tex: textures::TextureCache,
    pub(crate) room_status: String,
    title: String,
    start: Instant,
    pub(crate) control: Option<Control>,
    /// Cameras for camera surfaces and React to movement.
    pub(crate) cameras: Cameras,
    /// People for the people effects: the cameras' workers, the simulation, the room.
    pub(crate) people: crate::people::PeopleHub,
    /// People events sent to music software over OSC and MIDI.
    pub(crate) events_out: crate::events_out::EventsOut,
    /// The projector image on screen this frame (Map view), for dropping files on surfaces.
    pub(crate) raster: Option<egui::Rect>,
    pub(crate) prefs: Prefs,
    pub(crate) data_dir: PathBuf,
    pub(crate) files: Files,
    pub(crate) ui: UiState,
    pub(crate) show: ShowState,
    pub(crate) first_run: Option<FirstRun>,
    pub(crate) first_light: FirstLight,
    pub(crate) stats: FrameStats,
    /// `ctx.input().time` this frame.
    pub(crate) now: f64,
    /// Off in headless tests, where output windows would be embedded in the editor.
    pub(crate) output_windows: bool,
    /// Highlights on the projector guides (press pulses, nudge and identify flashes).
    pub(crate) fx: Effects,
    /// The native macOS menu bar, or menus in the top bar.
    pub(crate) menu_style: MenuStyle,
    /// Menu bar commands for the next frame, with the pasteboard text for a Paste while typing.
    pub(crate) menu_queue: Vec<(Action, Option<String>)>,
    #[cfg(target_os = "macos")]
    pub(crate) native: Option<crate::native_menu::NativeMenu>,
    /// The pasteboard's change count when last read, and whether it held Lumencast surfaces.
    #[cfg(target_os = "macos")]
    pub(crate) pasteboard: (isize, bool),
    /// Scan import, alignment and the calibration wizards.
    pub(crate) space: crate::space_ui::SpaceTools,
    /// "Don't light people" masks at work.
    pub(crate) pmask: crate::people_mask_live::PeopleMaskRuntime,
    /// "Ignore the projection": projector copies, light models, projection-aware masks.
    pub(crate) projection: crate::projection_live::ProjectionRuntime,
    /// Cue triggers from OSC, WebSocket, the phone remote and MIDI.
    pub(crate) remote: crate::remote::Remote,
    /// Running with the editor window covered or minimised (`background.rs`).
    pub(crate) bg: crate::background::Background,
}

impl App {
    pub fn new(ctx: &egui::Context, rs: egui_wgpu::RenderState, launch: Launch) -> Self {
        install_theme(ctx);
        let prefs = Prefs::load(&launch.data_dir);
        let mut failed = None;
        let (project, path) = match launch.path {
            Some(p) => match Project::load(&p) {
                Ok(project) => (project, Some(p)),
                Err(e) => {
                    failed = Some(format!("Could not open {}: {e}", crate::project_io::file_name(&p)));
                    (Project::default(), None)
                }
            },
            None => (Project::default(), None),
        };
        let engine = Engine::new(&rs.device);
        let mut fx = Effects::default();
        fx.reduce_motion = prefs.reduce_motion;
        let mut st = EditorState::new(project, path);
        st.advanced = launch.advanced.unwrap_or(prefs.advanced);
        if launch.room {
            st.view = View::Room;
        }
        let mut app = Self {
            rs,
            engine,
            st,
            canvas: canvas::Canvas::default(),
            out: output::Outputs::default(),
            room: room::RoomEditor::default(),
            console: console::Console::default(),
            tex: textures::TextureCache::default(),
            room_status: String::new(),
            title: String::new(),
            start: Instant::now(),
            control: None,
            cameras: Cameras::default(),
            people: Default::default(),
            events_out: Default::default(),
            raster: None,
            prefs,
            data_dir: launch.data_dir,
            files: Files::default(),
            ui: UiState::default(),
            show: ShowState::default(),
            first_run: launch.first_run.then(FirstRun::default),
            first_light: FirstLight::default(),
            stats: FrameStats::default(),
            now: 0.0,
            output_windows: true,
            fx,
            menu_style: MenuStyle::default(),
            menu_queue: Vec::new(),
            #[cfg(target_os = "macos")]
            native: None,
            #[cfg(target_os = "macos")]
            pasteboard: (-1, false),
            space: Default::default(),
            pmask: Default::default(),
            projection: Default::default(),
            remote: Default::default(),
            bg: Default::default(),
        };
        app.projection.data_dir = app.data_dir.clone();
        app.note_file();
        app.files.recovery = autosave::find_recovery(app.st.path.as_deref(), &app.data_dir);
        if let Some(text) = failed {
            app.ui.toasts.push(Toast::error(&text));
            app.st.status = text;
        }
        app
    }

    /// Hands camera pictures and movement to the renderer and points relative image paths at
    /// the project's folder. Call once per frame before rendering.
    fn feed_engine(&mut self, now: f64) {
        let project = self.st.camera_project().into_owned();
        self.cameras.extra = self.people.panel.clone();
        let mut live = self.cameras.update(&project, now);
        let cameras = &self.cameras;
        let sensors = self.remote.sensor_people();
        self.people.root = self.st.path.as_deref().and_then(Path::parent).map(Path::to_path_buf);
        self.projection.begin_frame(&project);
        let aware = &mut self.projection;
        let mut hook = |key: &Option<String>,
                        pic: &crate::people::Picture,
                        mirror: bool,
                        hint: Option<&lumencast_core::people::Mask>| {
            aware.mask_for(&project, now, key, pic, mirror, hint)
        };
        let frame = self.people.update(&project, |k| cameras.picture(k), sensors, self.st.locked(), &mut hook);
        self.events_out.tick(&project, frame, now);
        for s in project.surfaces().filter(|s| !s.is_mask()) {
            let Some(react) = s.active_react().filter(|r| r.input != lumencast_core::ReactInput::Movement) else {
                continue;
            };
            let camera = s.camera().flatten();
            live.movement.insert(s.id, crate::people::people_level(frame, react.input, camera, react.sensitivity));
        }
        self.pmask.submit(&project, frame, now);
        live.people = frame.clone();
        self.engine.live = live;
        for m in self.pmask.masks.values_mut() {
            m.models = m.camera.as_ref().and_then(|k| self.people.workers(k)).map(|w| w.status()).unwrap_or_default();
        }
        let root = self.st.path.as_deref().and_then(Path::parent);
        if self.engine.compositor.media.root.as_deref() != root {
            self.engine.set_media_root(root.map(Path::to_path_buf));
        }
    }

    /// Hands this frame's projector guides to the renderer (none in Show, Blackout or when off).
    pub(crate) fn update_guides(&mut self) {
        let pointer = match self.st.view {
            View::Map => self.canvas.pointer(),
            View::Room => self.room.pointer(),
            View::Show => guides::Pointer::default(),
        };
        let now = self.now;
        self.fx.observe_press(pointer.pressed(), now);
        self.fx.retain(now);
        let frame = guides::Frame { fx: &self.fx, now, scale: self.prefs.guide_size.scale() };
        self.engine.guides = guides::build(&self.st, &pointer, &frame);
        self.space_guides();
    }

    /// Runs the menu bar commands queued since the last frame.
    fn menu_commands(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "macos")]
        self.native_menu_frame(ctx);
        for (action, paste) in std::mem::take(&mut self.menu_queue) {
            self.menu_command(ctx, action, paste);
        }
    }

    /// Renders every projector output (with the cues' looks and fades and the global blackout).
    pub(crate) fn render_outputs(&mut self, with_room: bool) {
        let time = self.start.elapsed().as_secs_f32();
        let began = Instant::now();
        let (project, layers) = self.st.output_frame();
        self.engine.crossfades = lumencast_render::crossfades(&project, &layers);
        if let Some(people) = self.pmask.collect(&self.st.project) {
            self.engine.people_masks = people.masks;
            self.engine.shadow_outlines = people.outlines;
        }
        if let Some(status) = self.engine.render(&self.rs.device, &self.rs.queue, &project, time, with_room) {
            self.room_status = status.unwrap_or_else(|e| format!("Model error: {e}"));
        }
        self.projection.capture(&self.rs.device, &self.rs.queue, &self.engine, self.now);
        self.stats.render_ms = began.elapsed().as_secs_f32() * 1000.0;
    }

    /// The Show lock's safety net: `guard` is the project as it was when the work began (taken
    /// only while locked). Any change found now, blackout aside, is put back.
    pub(crate) fn restore_lock_guard(&mut self, guard: Option<Project>) {
        if let Some(mut locked) = guard {
            locked.keep_blackout_from(&self.st.project);
            locked.keep_people_mask_switches_from(&self.st.project);
            if locked != self.st.project {
                log::error!("a change reached the project while the show was locked; it was put back");
                self.st.project = locked;
            }
        }
    }

    /// `App::logic`: while `ui` is not running (the editor window is covered, minimised or the
    /// screen is locked, and no projector output window is visible), answers the control port,
    /// carries out remote cue triggers and runs the cue timers, then polls again shortly. While
    /// `ui` runs, it does nothing: `ui` does the same work each frame.
    pub(crate) fn background_logic(&mut self, ctx: &egui::Context) {
        self.bg.root = ctx.input(|i| crate::background::RootWindow::of(i.viewport()));
        // `logic` runs before every `ui` pass too, so this holds App Nap off for the whole run.
        self.bg.awake.set(crate::activity::Level::for_view(self.st.locked()));
        if !self.bg.take_turn() || self.first_run.is_some() {
            return;
        }
        let now = self.bg.now();
        self.now = now;
        let guard = self.st.locked().then(|| self.st.project.clone());
        self.cue_remote_tick(ctx, now);
        self.drain_control();
        self.restore_lock_guard(guard);
        self.on_close_request(ctx);
        ctx.request_repaint_after(crate::background::BACKGROUND_POLL);
    }

    /// Window close: during the show, ask first (§4.11); otherwise keep unsaved work in the
    /// autosave, or drop a stale autosave when everything is saved.
    fn on_close_request(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.st.locked() && !self.show.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.show.quit_confirm = true;
            return;
        }
        if self.st.dirty {
            self.autosave_now();
        } else {
            autosave::remove_autosave(self.st.path.as_deref(), &self.data_dir);
        }
        // A clean stop, even during the show: nothing to go back to on the next start.
        self.prefs.note_show(&self.data_dir, None);
    }
}

/// Fonts and style (A6), plus the theme for every viewport.
fn install_theme(ctx: &egui::Context) {
    crate::theme::install(ctx);
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.background_logic(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.request_repaint();
        let (now, dt) = ctx.input(|i| (i.time, i.stable_dt));
        self.now = now;
        if let Some(hide) = self.bg.note_ui(now) {
            ctx.send_viewport_cmd(hide);
        }
        self.bg.root = ctx.input(|i| crate::background::RootWindow::of(i.viewport()));
        let refresh_rates: Vec<Option<f32>> =
            self.st.project.projectors.iter().map(|p| self.target_refresh(p)).collect();
        self.stats.update(dt, now, &refresh_rates);
        self.out.refresh(now);
        if self.first_run.is_some() {
            self.feed_engine(now);
            self.first_run_screen(ui);
            self.engine.guides.clear();
            self.render_outputs(false);
            return;
        }
        // Looks played by cues go into the project only while unlocked, before the lock's
        // guard is taken (so the first frame after unlocking keeps the show's looks).
        self.st.begin_cue_frame();
        // While locked, nothing in this frame may change the project (blackout aside): any
        // change found at the end of the frame is put back.
        let guard = self.st.locked().then(|| self.st.project.clone());
        self.menu_commands(&ctx);
        self.keys(&ctx);
        self.space_tick();
        self.cue_frame(&ctx, now);
        self.feed_engine(now);

        let mut r = Regions::new(ui.max_rect());
        let cue_dock = (self.st.view != View::Show && self.st.cues.panel_open).then(|| crate::cues_panel::dock(&mut r));
        self.top_bar(ui, r.top, now);
        if self.st.view == View::Show {
            self.show_view(ui, r.show, now);
        } else {
            self.outputs_strip(ui, r.strip);
            self.left_panel(ui, r.left);
            self.hint_row(ui, r.hint);
            self.stage(ui, r.stage);
            self.bar_under_strip(ui, r.bar);
            if let Some(dock) = cue_dock {
                self.cues_dock(ui, dock);
            }
        }
        self.bottom_bar(ui, r.bottom, now);
        if self.st.blackout {
            let line = egui::Rect::from_min_size(r.top.min, egui::vec2(r.top.width(), STROKE_HANDLE));
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("blackout-line")))
                .rect_filled(line, 0, DANGER);
        }
        self.popovers(&ctx);
        self.windows(&ctx);
        self.space_windows(&ctx);
        self.cameras_panel(&ctx);
        self.about_window(&ctx);
        self.shortcuts_overlay(&ctx);
        self.ui.toasts.show(&ctx, &mut self.st, PANEL_PADDING, r.bottom.top(), now);
        self.quit_dialog(&ctx);
        self.save_before_show_dialog(&ctx);
        self.handle_dropped_files(&ctx);

        self.update_guides();
        self.render_outputs(self.st.view == View::Room);
        self.drain_control();
        self.show_outputs(&ctx);
        self.restore_lock_guard(guard);

        self.first_light.observe(&self.st.project, self.st.view == View::Show);
        if self.first_light.tick(now) {
            self.prefs.first_light_done = true;
            self.prefs.save(&self.data_dir);
        }
        self.file_tick(now);
        self.on_close_request(&ctx);
        let alive: Vec<u32> = self.st.project.surfaces().map(|s| s.id).collect();
        self.tex.retain_previews(&self.rs, |id| alive.contains(&id));
        let projectors: Vec<u32> = self.st.project.projectors.iter().map(|p| p.id).collect();
        self.tex.retain_targets(&self.rs, |id| projectors.contains(&id));
        self.ui.identify.retain(|_, until| *until > now);
        self.st.end_frame(ctx.input(|i| i.pointer.any_down()));

        let title = self.st.title();
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

#[cfg(test)]
mod frame_stats_tests {
    use super::FrameStats;

    fn run(stats: &mut FrameStats, fps: f32, start: f64, seconds: f64, refresh: Option<f32>) {
        let fps64 = f64::from(fps);
        let frames = (seconds * fps64) as usize;
        for i in 0..frames {
            stats.update(1.0 / fps, start + i as f64 / fps64, &[refresh]);
        }
    }

    #[test]
    fn a_30hz_display_is_not_slow_at_30fps() {
        let mut stats = FrameStats::default();
        run(&mut stats, 30.0, 0.0, 5.0, Some(30.0));
        assert_eq!(stats.slow_fps_for(Some(30.0)), None);
    }

    #[test]
    fn slow_means_twenty_percent_down_for_three_seconds() {
        let mut stats = FrameStats::default();
        run(&mut stats, 60.0, 0.0, 1.0, Some(60.0));
        run(&mut stats, 50.0, 1.0, 4.0, Some(60.0));
        assert_eq!(stats.slow_fps_for(Some(60.0)), None, "50 fps is less than 20% down");
        let mut stats = FrameStats::default();
        run(&mut stats, 60.0, 0.0, 1.0, Some(60.0));
        run(&mut stats, 45.0, 1.0, 2.9, Some(60.0));
        assert_eq!(stats.slow_fps_for(Some(60.0)), None, "not sustained yet");
        run(&mut stats, 45.0, 4.0, 0.3, Some(60.0));
        assert_eq!(stats.slow_fps_for(Some(60.0)), Some(45));
    }

    #[test]
    fn without_a_reported_refresh_the_editor_median_is_the_reference() {
        let mut stats = FrameStats::default();
        run(&mut stats, 30.0, 0.0, 10.0, None);
        run(&mut stats, 25.0, 10.0, 4.0, None);
        assert_eq!(stats.slow_fps_for(None), None, "25 fps is not 20% below a 30 fps editor");
        let mut stats = FrameStats::default();
        run(&mut stats, 30.0, 0.0, 10.0, None);
        run(&mut stats, 20.0, 10.0, 4.0, None);
        assert_eq!(stats.slow_fps_for(None), Some(20));
    }
}
