//! Projector outputs: for each projector, a virtual window on this screen or a borderless
//! window covering the real projector's display. They show the same textures as the editor.

use std::collections::{HashMap, HashSet};

use eframe::egui::{self, Color32, ViewportBuilder, ViewportClass, ViewportCommand, ViewportId};
use lumencast_core::{OutputTarget, Projector};
use lumencast_render::displays::{self, Display};

use crate::actions::Action;
use crate::background::OutputRates;
use crate::testcard::{self, Card};
use crate::textures::{fit_rect, uv01};

const REFRESH_SECONDS: f64 = 3.0;
const VIRTUAL_SIZE: [f32; 2] = [520.0, 292.0];

pub struct Outputs {
    pub displays: Vec<Display>,
    last_refresh: f64,
    /// Projectors whose virtual window the user closed.
    pub(crate) closed: HashSet<u32>,
    /// Projector -> when Esc first took its output out of fullscreen. Runtime only: never saved.
    fullscreen_left: HashMap<u32, f64>,
    /// Projector -> the refresh rate winit reports for the monitor its output window is on.
    refresh_rates: HashMap<u32, f32>,
    /// Tests use a fixed display list.
    pub(crate) frozen: bool,
    /// How often each output window is really drawn (`status` reports it).
    pub(crate) rates: OutputRates,
}

impl Default for Outputs {
    fn default() -> Self {
        Self {
            displays: displays::list(),
            last_refresh: 0.0,
            closed: HashSet::new(),
            fullscreen_left: HashMap::new(),
            refresh_rates: HashMap::new(),
            frozen: false,
            rates: OutputRates::default(),
        }
    }
}

/// Window geometry in logical points for a display.
fn display_rect(d: &Display) -> ([f32; 2], [f32; 2]) {
    // display-info reports physical pixels on Windows and logical points elsewhere.
    let k = if cfg!(windows) { 1.0 / d.scale.max(0.1) } else { 1.0 };
    ([d.x as f32 * k, d.y as f32 * k], [d.width as f32 * k, d.height as f32 * k])
}

pub enum OutputEvent {
    /// Esc first took a projector output out of fullscreen; the saved target is unchanged.
    LeftFullscreen(u32),
    /// Esc or close twice within two seconds really leaves the projector.
    LeftProjector(u32),
    /// B or Cmd/Ctrl+B pressed while an output window had the keyboard.
    ToggleBlackout,
    /// Cmd/Ctrl+L pressed while an output window had the keyboard.
    UnlockKey,
    /// Cmd/Ctrl+L is held down in an output window (this frame).
    UnlockKeyDown,
}

/// What the output windows need from the editor this frame.
pub struct ShowOptions<'a> {
    /// The show is locked: Esc and closing do nothing on any output window.
    pub locked: bool,
    /// A test card to draw over a projector's image (Identify, or a projector without surfaces).
    pub card: &'a dyn Fn(u32) -> Option<Card>,
}

impl Outputs {
    pub fn is_closed(&self, projector: u32) -> bool {
        self.closed.contains(&projector)
    }

    pub fn reopen(&mut self, projector: u32) {
        self.closed.remove(&projector);
        self.fullscreen_left.remove(&projector);
    }

    /// True while Esc's first step has this projector out of fullscreen for this session.
    pub fn fullscreen_paused(&self, projector: u32) -> bool {
        self.fullscreen_left.contains_key(&projector)
    }

    /// The chip's way back: the output window is allowed to fullscreen itself again.
    pub fn resume_fullscreen(&mut self, projector: u32) {
        self.fullscreen_left.remove(&projector);
    }

    /// The refresh rate of the monitor this projector's output is really on, when winit reports it.
    pub fn reported_refresh_rate(&self, projector: u32) -> Option<f32> {
        self.refresh_rates.get(&projector).copied().filter(|r| *r > 0.0)
    }

    pub fn refresh(&mut self, now: f64) {
        if !self.frozen && now - self.last_refresh > REFRESH_SECONDS {
            self.displays = displays::list();
            self.last_refresh = now;
        }
    }

    /// Virtual windows stack down the right edge of the main display, floating above the
    /// editor (picture-in-picture) so they are never hidden behind it.
    fn virtual_position(&self, index: usize) -> [f32; 2] {
        let main = self.displays.iter().find(|d| d.primary).or(self.displays.first());
        let (pos, size) = main.map_or(([0.0, 0.0], [1600.0, 1000.0]), display_rect);
        let y = pos[1] + 60.0 + index as f32 * (VIRTUAL_SIZE[1] + 40.0);
        [pos[0] + size[0] - VIRTUAL_SIZE[0] - 24.0, y.min(pos[1] + size[1] - VIRTUAL_SIZE[1])]
    }

    fn builder(&self, p: &Projector, index: usize) -> Option<(ViewportBuilder, bool)> {
        match &p.target {
            OutputTarget::RoomOnly => None,
            OutputTarget::Virtual => Some((
                ViewportBuilder::default()
                    .with_title(format!("{} — virtual", p.name))
                    .with_inner_size(VIRTUAL_SIZE)
                    .with_position(self.virtual_position(index))
                    .with_window_level(egui::WindowLevel::AlwaysOnTop),
                false,
            )),
            OutputTarget::Display { name } => match displays::find(&self.displays, name) {
                Some(d) => {
                    let (pos, size) = display_rect(d);
                    let b = ViewportBuilder::default()
                        .with_title(p.name.clone())
                        .with_decorations(false)
                        .with_resizable(false)
                        .with_taskbar(false)
                        .with_position(pos)
                        .with_inner_size(size);
                    Some((b, true))
                }
                // Not connected (yet): a virtual window until the display is plugged in. The
                // project keeps its target so a show can be prepared offline.
                None => Some((
                    ViewportBuilder::default()
                        .with_title(format!("{} — waiting for display '{name}'", p.name))
                        .with_inner_size(VIRTUAL_SIZE)
                        .with_position(self.virtual_position(index))
                        .with_window_level(egui::WindowLevel::AlwaysOnTop),
                    false,
                )),
            },
        }
    }

    /// The id of the projector's output window (Window menu: bring it to the front).
    pub fn viewport_of(&self, p: &Projector) -> ViewportId {
        let is_projector = self.is_live(p);
        ViewportId::from_hash_of(("output", p.id, &p.target, is_projector))
    }

    /// True if the projector is fullscreen on its (connected) display.
    pub fn is_live(&self, p: &Projector) -> bool {
        matches!(&p.target, OutputTarget::Display { name } if displays::find(&self.displays, name).is_some())
    }

    /// Shows every projector's output window. `texture` gives each projector's image.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        projectors: &[Projector],
        texture: impl Fn(u32) -> Option<(egui::TextureId, f32)>,
        opts: &ShowOptions,
    ) -> Vec<OutputEvent> {
        let mut events = Vec::new();
        let mut virtual_index = 0;
        let now = ctx.input(|i| i.time);
        let mut drawn = HashSet::new();
        for p in projectors {
            if !matches!(&p.target, OutputTarget::Display { .. }) {
                self.fullscreen_left.remove(&p.id);
                self.refresh_rates.remove(&p.id);
            }
            let Some((builder, is_projector)) = self.builder(p, virtual_index) else { continue };
            if !is_projector {
                virtual_index += 1;
            }
            // A closed virtual window stays closed, but a real projector always shows.
            if !is_projector && self.closed.contains(&p.id) {
                continue;
            }
            let Some((tex, aspect)) = texture(p.id) else { continue };
            let id = ViewportId::from_hash_of(("output", p.id, &p.target, is_projector));
            let card = (opts.card)(p.id);
            let win = Window { is_projector, tex, aspect, locked: opts.locked, card: card.as_ref() };
            let paused_at = self.fullscreen_left.get(&p.id).copied();
            let result = show_window(ctx, id, builder, &win, &mut events, paused_at, now);
            if result.drawn {
                self.rates.drawn(p.id, std::time::Instant::now());
                drawn.insert(p.id);
            }
            if result.closed {
                self.closed.insert(p.id);
            }
            if result.left_fullscreen {
                self.fullscreen_left.insert(p.id, now);
                events.push(OutputEvent::LeftFullscreen(p.id));
            }
            if result.refullscreened {
                self.fullscreen_left.remove(&p.id);
            }
            if result.left_projector {
                self.fullscreen_left.remove(&p.id);
                events.push(OutputEvent::LeftProjector(p.id));
            }
            if is_projector {
                match result.monitor_refresh_rate.filter(|r| *r > 0.0) {
                    Some(rate) => {
                        self.refresh_rates.insert(p.id, rate);
                    }
                    None => {
                        self.refresh_rates.remove(&p.id);
                    }
                }
            } else {
                self.refresh_rates.remove(&p.id);
            }
        }
        self.rates.retain(|id| drawn.contains(&id));
        events
    }
}

struct Window<'a> {
    is_projector: bool,
    tex: egui::TextureId,
    aspect: f32,
    locked: bool,
    card: Option<&'a Card>,
}

#[derive(Default)]
struct WindowResult {
    closed: bool,
    left_fullscreen: bool,
    refullscreened: bool,
    left_projector: bool,
    monitor_refresh_rate: Option<f32>,
    /// The window was drawn as its own OS window this frame.
    drawn: bool,
}

/// What one Esc does on a projector output: first only leave fullscreen; a second within two
/// seconds really switches the projector back to a preview window.
fn esc_action(paused_at: Option<f64>, now: f64) -> EscAction {
    if paused_at.is_some_and(|at| now - at <= 2.0) {
        EscAction::SwitchTarget
    } else {
        EscAction::LeaveFullscreen
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EscAction {
    LeaveFullscreen,
    SwitchTarget,
}

fn show_window(
    ctx: &egui::Context,
    id: ViewportId,
    builder: ViewportBuilder,
    win: &Window,
    events: &mut Vec<OutputEvent>,
    paused_at: Option<f64>,
    now: f64,
) -> WindowResult {
    let mut result = WindowResult::default();
    let is_projector = win.is_projector;
    ctx.show_viewport_immediate(id, builder, |ui, class| {
        result.monitor_refresh_rate = ui.input(|i| i.viewport().monitor_refresh_rate);
        let draw = |ui: &mut egui::Ui| {
            let rect = fit_rect(ui.max_rect(), win.aspect);
            ui.painter().image(win.tex, rect, uv01(), Color32::WHITE);
            if let Some(card) = win.card {
                testcard::paint_over_output(ui.painter(), rect, card);
            }
        };
        if class == ViewportClass::EmbeddedWindow {
            egui::Window::new(format!("Projector output {id:?}")).show(ui.ctx(), |ui| {
                ui.set_min_size(egui::vec2(480.0, 270.0));
                draw(ui);
            });
            return;
        }
        result.drawn = true;
        // Each output window asks for its own next frame. With the editor window minimised,
        // eframe repaints the editor only every 100 ms; a repaint of this window still runs the
        // editor's frame (which draws it) straight away, so the projector keeps its frame rate.
        ui.ctx().request_repaint();
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::BLACK)).show(ui, |ui| {
            draw(ui);
            if is_projector {
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            }
        });
        if is_projector && paused_at.is_none() {
            go_fullscreen_when_placed(ui.ctx(), id);
        }
        // The keys come from the action registry (Output windows: B / ⌘B, ⌘L, Esc). F puts a
        // projector output that left fullscreen with Esc back into fullscreen.
        let close = ui.input(|i| i.viewport().close_requested());
        if ui.input(|i| i.key_down(egui::Key::L) && i.modifiers.command) {
            events.push(OutputEvent::UnlockKeyDown);
        }
        let mut esc = false;
        for action in ui.input_mut(crate::keys::output_window_keys) {
            match action {
                Action::Blackout => events.push(OutputEvent::ToggleBlackout),
                Action::UnlockKey => events.push(OutputEvent::UnlockKey),
                Action::LeaveOutput => esc = true,
                _ => {}
            }
        }
        let refullscreen = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F));
        if is_projector && refullscreen && paused_at.is_some() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Fullscreen(true));
            result.refullscreened = true;
        }
        if win.locked {
            // The show is locked: Esc does nothing and the window cannot be closed.
            if close {
                ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
            }
            return;
        }
        result.closed = close && !is_projector;
        if is_projector && (close || esc) {
            match esc_action(paused_at, now) {
                EscAction::LeaveFullscreen => {
                    result.left_fullscreen = true;
                    ui.ctx().send_viewport_cmd(ViewportCommand::Fullscreen(false));
                    if close {
                        ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
                    }
                }
                EscAction::SwitchTarget => {
                    result.left_projector = true;
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    });
    result
}

/// Frames a projector window waits on its display before going fullscreen, and between retries.
const FULLSCREEN_AFTER_FRAMES: u32 = 3;
const FULLSCREEN_RETRY_FRAMES: u32 = 120;

/// Makes a projector window truly fullscreen (no menu bar, Dock or taskbar over the image).
///
/// egui's fullscreen flag can't name a monitor; set at creation, macOS takes the window fullscreen
/// on the screen it started from (the laptop). So the window is first placed borderless on the
/// projector's display, and only once it is there is it asked to go fullscreen on its current
/// screen, which is then the projector.
fn go_fullscreen_when_placed(ctx: &egui::Context, id: ViewportId) {
    let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
    let key = id.0.with("output-fullscreen-frames");
    let frames = ctx.data_mut(|d| {
        let n: &mut u32 = d.get_temp_mut_or_default(key);
        *n = if fullscreen { 0 } else { n.saturating_add(1) };
        *n
    });
    if !fullscreen
        && frames >= FULLSCREEN_AFTER_FRAMES
        && (frames - FULLSCREEN_AFTER_FRAMES).is_multiple_of(FULLSCREEN_RETRY_FRAMES)
    {
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esc_only_switches_the_target_on_a_second_press_within_two_seconds() {
        assert_eq!(esc_action(None, 10.0), EscAction::LeaveFullscreen);
        assert_eq!(esc_action(Some(10.0), 11.9), EscAction::SwitchTarget);
        assert_eq!(esc_action(Some(10.0), 12.0), EscAction::SwitchTarget);
        assert_eq!(esc_action(Some(10.0), 12.1), EscAction::LeaveFullscreen);

        let mut out = Outputs::default();
        out.fullscreen_left.insert(1, 10.0);
        assert!(out.fullscreen_paused(1));
        out.resume_fullscreen(1);
        assert!(!out.fullscreen_paused(1));
    }
}
