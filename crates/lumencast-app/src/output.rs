//! Projector outputs: for each projector, a virtual window on this screen or a borderless
//! window covering the real projector's display. They show the same textures as the editor.

use std::collections::HashSet;

use eframe::egui::{self, Color32, ViewportBuilder, ViewportClass, ViewportCommand, ViewportId};
use lumencast_core::{OutputTarget, Projector};
use lumencast_render::displays::{self, Display};

use crate::actions::Action;
use crate::testcard::{self, Card};
use crate::textures::{fit_rect, uv01};

const REFRESH_SECONDS: f64 = 3.0;
const VIRTUAL_SIZE: [f32; 2] = [520.0, 292.0];

pub struct Outputs {
    pub displays: Vec<Display>,
    last_refresh: f64,
    /// Projectors whose virtual window the user closed.
    pub(crate) closed: HashSet<u32>,
    /// Tests use a fixed display list.
    pub(crate) frozen: bool,
}

impl Default for Outputs {
    fn default() -> Self {
        Self { displays: displays::list(), last_refresh: 0.0, closed: HashSet::new(), frozen: false }
    }
}

/// Window geometry in logical points for a display.
fn display_rect(d: &Display) -> ([f32; 2], [f32; 2]) {
    // display-info reports physical pixels on Windows and logical points elsewhere.
    let k = if cfg!(windows) { 1.0 / d.scale.max(0.1) } else { 1.0 };
    ([d.x as f32 * k, d.y as f32 * k], [d.width as f32 * k, d.height as f32 * k])
}

pub enum OutputEvent {
    /// The user pressed Esc on (or closed) the projector's fullscreen output.
    LeftProjector(u32),
    /// B or Cmd/Ctrl+B pressed while an output window had the keyboard.
    ToggleBlackout,
    /// Cmd/Ctrl+L pressed while an output window had the keyboard.
    Unlock,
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
        for p in projectors {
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
            let (closed, left) = show_window(ctx, id, builder, &win, &mut events);
            if closed {
                self.closed.insert(p.id);
            }
            if left {
                events.push(OutputEvent::LeftProjector(p.id));
            }
        }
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

/// Returns (closed by user, left projector with Esc).
fn show_window(
    ctx: &egui::Context,
    id: ViewportId,
    builder: ViewportBuilder,
    win: &Window,
    events: &mut Vec<OutputEvent>,
) -> (bool, bool) {
    let (mut closed, mut left) = (false, false);
    let is_projector = win.is_projector;
    ctx.show_viewport_immediate(id, builder, |ui, class| {
        let draw = |ui: &mut egui::Ui| {
            let rect = fit_rect(ui.max_rect(), win.aspect);
            ui.painter().image(win.tex, rect, uv01(), Color32::WHITE);
            if let Some(card) = win.card {
                testcard::paint(ui.painter(), rect, card, 1.0, true);
            }
        };
        if class == ViewportClass::EmbeddedWindow {
            egui::Window::new(format!("Projector output {id:?}")).show(ui.ctx(), |ui| {
                ui.set_min_size(egui::vec2(480.0, 270.0));
                draw(ui);
            });
            return;
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::BLACK)).show(ui, |ui| {
            draw(ui);
            if is_projector {
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            }
        });
        if is_projector {
            go_fullscreen_when_placed(ui.ctx(), id);
        }
        // The keys come from the action registry (Output windows: B / ⌘B, ⌘L, Esc).
        let close = ui.input(|i| i.viewport().close_requested());
        let mut esc = false;
        for action in ui.input_mut(crate::keys::output_window_keys) {
            match action {
                Action::Blackout => events.push(OutputEvent::ToggleBlackout),
                Action::Unlock => events.push(OutputEvent::Unlock),
                Action::LeaveOutput => esc = true,
                _ => {}
            }
        }
        if win.locked {
            // The show is locked: Esc does nothing and the window cannot be closed.
            if close {
                ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
            }
            return;
        }
        closed = close && !is_projector;
        if is_projector && (esc || close) {
            left = true;
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    });
    (closed, left)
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
