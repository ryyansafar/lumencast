//! The Show view (design spec §4.11): the locked screen for the day. Live thumbnails of every
//! output, their state in words, Blackout, the cue display with GO and Back (`cues_show.rs`), and
//! `Hold to unlock`. Nothing here can edit.

use eframe::egui::{self, Align2, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use lumencast_core::OutputTarget;

use crate::app::App;
use crate::icons;
use crate::menus;
use crate::outputs_strip::{where_to, ChipState};
use crate::testcard;
use crate::textures::{fit_rect, uv01};
use crate::theme::*;

pub const HOLD_SECONDS: f32 = 0.8;
/// ⌘L unlocks on a second press within this many seconds…
pub const UNLOCK_AGAIN_SECONDS: f64 = 2.0;
/// …or when held this long (L alone locks a surface, one modifier away).
pub const UNLOCK_KEY_HOLD_SECONDS: f32 = 1.0;

/// ⌘L in the locked Show view: the first press only says how to unlock; a second press within
/// 2 s, or holding the keys for 1 s, unlocks.
#[derive(Default)]
pub struct UnlockKey {
    armed_at: Option<f64>,
    held: f32,
}

impl UnlockKey {
    /// A fresh press at `now`: true if it unlocks (the second one within 2 s).
    pub fn press(&mut self, now: f64) -> bool {
        match self.armed_at {
            Some(t) if now - t <= UNLOCK_AGAIN_SECONDS => {
                *self = Self::default();
                true
            }
            _ => {
                self.armed_at = Some(now);
                false
            }
        }
    }

    /// Every frame: whether ⌘L is down and the frame time. True once it was held for 1 s.
    pub fn hold(&mut self, down: bool, dt: f32) -> bool {
        if !down {
            self.held = 0.0;
            return false;
        }
        self.held += dt;
        if self.held >= UNLOCK_KEY_HOLD_SECONDS {
            *self = Self::default();
            return true;
        }
        false
    }
}
const UNLOCK: Vec2 = Vec2::new(240.0, 44.0);

#[derive(Default)]
pub struct ShowState {
    since: Option<f64>,
    /// How long Hold to unlock has been held, in seconds.
    pub hold: f32,
    /// The window was asked to close during the show: ask first.
    pub quit_confirm: bool,
    /// The user confirmed Quit.
    pub allow_close: bool,
    /// Show was asked for with unsaved changes or an untitled project: `Save before going live?`.
    pub save_prompt: bool,
    /// ⌘L presses and hold.
    pub unlock_key: UnlockKey,
    /// ⌘L was down in an output window this frame.
    pub window_key_down: bool,
}

/// Why Show asks first, or `None` when the project is saved in a file.
pub fn save_prompt_reason(untitled: bool, dirty: bool) -> Option<&'static str> {
    match (untitled, dirty) {
        (true, _) => Some("This project has no file yet (Untitled). If the computer fails, only an autosave in the app's data folder is left."),
        (false, true) => Some("You have changes that are not in the project file yet."),
        (false, false) => None,
    }
}

impl ShowState {
    pub fn enter(&mut self, now: f64) {
        self.since = Some(now);
        self.hold = 0.0;
        self.unlock_key = UnlockKey::default();
    }
}

/// `01:12:40`.
pub fn running(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Thumbnail size for `n` outputs in a row of width `avail` (two: 560 × 315, one: 880 × 495).
pub fn thumb_size(n: usize, avail: f32) -> Vec2 {
    let gap = 40.0;
    let w = match n {
        0 | 1 => 880.0,
        2 => 560.0,
        n => ((avail - gap * (n - 1) as f32) / n as f32).min(560.0),
    };
    let w = w.min(avail);
    Vec2::new(w, w * 9.0 / 16.0)
}

impl App {
    pub fn show_view(&mut self, ui: &mut egui::Ui, rect: Rect, now: f64) {
        ui.painter().rect_filled(rect, 0, BG_0);
        // Right-click anywhere: only Blackout and Unlock (nothing here edits).
        let background = ui.interact(rect, ui.scope_id().with("show-background"), Sense::click());
        let chosen = egui::Popup::context_menu(&background).show(|ui| menus::show_items(ui, &self.st));
        if let Some(action) = chosen.and_then(|r| r.inner) {
            self.run_action(ui.ctx(), action);
        }
        let p = ui.painter();
        let margin = 48.0;
        let top = rect.top() + 40.0;
        p.text(Pos2::new(rect.left() + margin, top), Align2::LEFT_TOP, "SHOW", display(), TEXT_1);
        p.text(
            Pos2::new(rect.left() + margin, top + 48.0),
            Align2::LEFT_TOP,
            format!("{} Locked", icons::LOCK),
            emphasis(),
            TEXT_2,
        );
        let elapsed = self.show.since.map_or(0.0, |s| now - s);
        let run = format!("Running {}", running(elapsed));
        p.text(Pos2::new(rect.right() - margin, top + 12.0), Align2::RIGHT_TOP, run, mono_size(SIZE_EMPHASIS), TEXT_2);
        let health_bottom = self.show_health(ui, Pos2::new(rect.right() - margin, top + 48.0));

        let projectors = self.st.project.projectors.clone();
        let gap = 40.0;
        // With cues, the cue display takes a column on the right.
        let cue_w = self.cue_column_width();
        let avail = rect.width() - 2.0 * margin - if cue_w > 0.0 { cue_w + gap } else { 0.0 };
        let size = thumb_size(projectors.len(), avail);
        let row = size.x * projectors.len() as f32 + gap * projectors.len().saturating_sub(1) as f32;
        let mut x = rect.left() + margin + (avail - row.min(avail)) / 2.0;
        let y = (top + 112.0).max(health_bottom + GAP_16);
        if cue_w > 0.0 {
            let column = Rect::from_min_max(
                Pos2::new(rect.right() - margin - cue_w, y),
                Pos2::new(rect.right() - margin, rect.bottom() - 32.0),
            );
            self.cue_column(ui, column);
        }
        for pr in &projectors {
            let thumb = Rect::from_min_size(Pos2::new(x, y), size);
            x += size.x + gap;
            if thumb.left() > rect.left() + margin + avail {
                break;
            }
            ui.painter().rect_filled(thumb, RADIUS_CONTROL, RASTER);
            if let Some(out) = self.engine.output(pr.id) {
                let aspect = out.aspect();
                let tex = self.tex.target(&self.rs, ("output", pr.id), out);
                let image = fit_rect(thumb, aspect);
                ui.painter().image(tex, image, uv01(), egui::Color32::WHITE);
                if let Some(card) = self.output_card(pr.id) {
                    testcard::paint(ui.painter(), image, &card, 1.0, true);
                }
            }
            let state = self.chip_state_of(pr);
            // In a show every output that is not on a projector is a warning.
            let border = match state {
                ChipState::Live => LIVE,
                ChipState::Missing
                | ChipState::Slow(_)
                | ChipState::Preview
                | ChipState::PreviewClosed
                | ChipState::RoomOnly => WARN,
                ChipState::Blackout => DANGER,
            };
            ui.painter().rect_stroke(
                thumb,
                RADIUS_CONTROL,
                Stroke::new(STROKE_HAIRLINE, border),
                egui::StrokeKind::Outside,
            );
            let name = format!("P{}  {}", pr.id, pr.name);
            let p = ui.painter();
            p.text(thumb.left_bottom() + Vec2::new(0.0, GAP_12), Align2::LEFT_TOP, name, emphasis(), TEXT_1);
            let line = match (&state, &pr.target) {
                (ChipState::Missing, OutputTarget::Display { name }) => format!("MISSING · waiting for {name}"),
                _ => format!("{} · {} · {}×{}", state.word().to_uppercase(), where_to(pr), pr.width, pr.height),
            };
            p.text(thumb.left_bottom() + Vec2::new(0.0, GAP_12 + 24.0), Align2::LEFT_TOP, line, body(), border);
            if self.st.advanced {
                let stats = format!("{:.1} fps · {:.1} ms", self.stats.fps, self.stats.render_ms);
                p.text(thumb.left_bottom() + Vec2::new(0.0, GAP_12 + 46.0), Align2::LEFT_TOP, stats, mono(), TEXT_3);
            }
        }

        let unlock = Rect::from_center_size(Pos2::new(rect.center().x, rect.bottom() - 72.0), UNLOCK);
        self.hold_to_unlock(ui, unlock);
    }

    /// Under the running time: `All good`, or each warning on its own line (amber). Returns
    /// where the list ends.
    fn show_health(&self, ui: &egui::Ui, at: Pos2) -> f32 {
        let warnings: Vec<String> = self
            .health_items()
            .into_iter()
            .filter(|i| i.warning)
            .map(|i| i.text.trim_end_matches('.').into())
            .collect();
        let p = ui.painter();
        if warnings.is_empty() {
            let text = format!("{} {}", icons::CHECK_CIRCLE, crate::health::pill_text(0));
            p.text(at, Align2::RIGHT_TOP, text, body(), TEXT_2);
            return at.y + 20.0;
        }
        let head = format!("{} {}", icons::WARNING, crate::health::pill_text(warnings.len()));
        p.text(at, Align2::RIGHT_TOP, head, emphasis(), WARN);
        const SHOWN: usize = 4;
        let mut y = at.y + 26.0;
        for w in warnings.iter().take(SHOWN) {
            p.text(Pos2::new(at.x, y), Align2::RIGHT_TOP, w, body(), WARN);
            y += 20.0;
        }
        if warnings.len() > SHOWN {
            let more = format!("and {} more (see the bottom bar)", warnings.len() - SHOWN);
            p.text(Pos2::new(at.x, y), Align2::RIGHT_TOP, more, body(), WARN);
            y += 20.0;
        }
        y
    }

    fn hold_to_unlock(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let resp = ui.interact(rect, ui.scope_id().with("hold-to-unlock"), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Hold to unlock"));
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        if resp.is_pointer_button_down_on() {
            self.show.hold += dt;
            ui.ctx().request_repaint();
        } else {
            self.show.hold = 0.0;
        }
        let t = (self.show.hold / HOLD_SECONDS).clamp(0.0, 1.0);
        let p = ui.painter();
        p.rect(
            rect,
            RADIUS_CONTROL,
            if resp.hovered() { BG_3 } else { BG_2 },
            Stroke::new(STROKE_HAIRLINE, LINE_STRONG),
            egui::StrokeKind::Inside,
        );
        let ring = Pos2::new(rect.left() + 26.0, rect.center().y);
        p.circle_stroke(ring, 9.0, Stroke::new(2.0, LINE_STRONG));
        if t > 0.0 {
            let pts: Vec<Pos2> = (0..=32)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * t * i as f32 / 32.0;
                    ring + 9.0 * Vec2::angled(a)
                })
                .collect();
            p.add(egui::Shape::line(pts, Stroke::new(2.0, ACCENT)));
        }
        p.text(ring, Align2::CENTER_CENTER, icons::LOCK_OPEN, caption(), TEXT_2);
        p.text(
            Pos2::new(rect.center().x + 12.0, rect.center().y),
            Align2::CENTER_CENTER,
            "Hold to unlock",
            button(),
            TEXT_1,
        );
        let tip = format!("Hold for a moment, or press {}L twice", crate::topbar::cmd());
        resp.on_hover_text(tip);
        if t >= 1.0 {
            self.unlock();
        }
    }

    /// ⌘L (editor or an output window): unlocks on the second press within 2 s; the first one
    /// says so in a toast.
    pub fn unlock_key_press(&mut self) {
        if !self.st.locked() {
            return;
        }
        if self.show.unlock_key.press(self.now) {
            self.unlock();
        } else {
            let text = format!("Press {}L again to unlock", crate::topbar::cmd());
            self.ui.toasts.push(crate::toasts::Toast::info(text.clone()));
            self.st.status = format!("{text} (or hold it)");
        }
    }

    /// Every frame: ⌘L held for 1 s unlocks. Returns true while it is held (keep repainting).
    pub fn unlock_key_hold(&mut self, down: bool, dt: f32) -> bool {
        if !self.st.locked() {
            self.show.unlock_key.hold(false, dt);
            return false;
        }
        if self.show.unlock_key.hold(down, dt) {
            self.unlock();
        }
        down
    }

    /// Show from the switch, the key 3 or the View menu: asks `Save before going live?` first
    /// when the project is untitled or has unsaved changes.
    pub fn request_show(&mut self, now: f64) {
        if save_prompt_reason(self.st.path.is_none(), self.st.dirty).is_some() {
            self.ui.close_popovers();
            self.show.save_prompt = true;
        } else {
            self.enter_show(now);
        }
    }

    /// `Save before going live?`: Save / Go live anyway / Cancel.
    pub fn save_before_show_dialog(&mut self, ctx: &egui::Context) {
        if !self.show.save_prompt {
            return;
        }
        let Some(reason) = save_prompt_reason(self.st.path.is_none(), self.st.dirty) else {
            self.show.save_prompt = false;
            return;
        };
        let now = self.now;
        let modal = egui::Modal::new(egui::Id::unique("save-before-show")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new("Save before going live?").font(emphasis()).color(TEXT_1));
            ui.add_space(GAP_8);
            ui.label(RichText::new(reason).color(TEXT_2));
            ui.add_space(GAP_12);
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new("Save").color(TEXT_1)).fill(ACCENT_DIM)).clicked() {
                    self.show.save_prompt = false;
                    self.save();
                    // Save As can be cancelled: then stay in the editor.
                    if save_prompt_reason(self.st.path.is_none(), self.st.dirty).is_none() {
                        self.enter_show(now);
                    }
                }
                if ui.button("Go live anyway").clicked() {
                    self.show.save_prompt = false;
                    self.enter_show(now);
                }
                if ui.button("Cancel").clicked() {
                    self.show.save_prompt = false;
                }
            });
        });
        if modal.should_close() {
            self.show.save_prompt = false;
        }
    }

    /// Asks before quitting during the show: `Stop the show and quit?`.
    pub fn quit_dialog(&mut self, ctx: &egui::Context) {
        if !self.show.quit_confirm {
            return;
        }
        let modal = egui::Modal::new(egui::Id::unique("quit-show")).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.label(RichText::new("Stop the show and quit?").font(emphasis()).color(TEXT_1));
            ui.add_space(GAP_8);
            ui.horizontal(|ui| {
                if ui.button("Keep running").clicked() {
                    self.show.quit_confirm = false;
                }
                if ui.add(egui::Button::new(RichText::new("Quit").color(DANGER))).clicked() {
                    self.show.quit_confirm = false;
                    self.show.allow_close = true;
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
        if modal.should_close() {
            self.show.quit_confirm = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_time_and_thumbnail_sizes_follow_the_spec() {
        assert_eq!(running(4360.4), "01:12:40");
        assert_eq!(thumb_size(1, 1344.0), Vec2::new(880.0, 495.0));
        assert_eq!(thumb_size(2, 1344.0), Vec2::new(560.0, 315.0));
        assert!(thumb_size(4, 1344.0).x * 4.0 + 120.0 <= 1344.0);
    }

    #[test]
    fn cmd_l_needs_a_second_press_or_a_hold() {
        let mut k = UnlockKey::default();
        assert!(!k.press(10.0), "the first press only arms");
        assert!(k.press(11.5), "the second within 2 s unlocks");
        assert!(!k.press(20.0));
        assert!(!k.press(22.5), "too late: this one arms again");
        assert!(k.press(23.0));
        let mut h = UnlockKey::default();
        assert!(!h.hold(true, 0.5) && !h.hold(true, 0.4));
        assert!(!h.hold(false, 0.1), "letting go starts over");
        assert!(!h.hold(true, 0.6));
        assert!(h.hold(true, 0.5), "held for 1 s");
    }

    #[test]
    fn going_live_asks_to_save_an_untitled_or_changed_project() {
        assert!(save_prompt_reason(true, false).unwrap().contains("Untitled"));
        assert!(save_prompt_reason(false, true).unwrap().contains("not in the project file"));
        assert_eq!(save_prompt_reason(false, false), None);
    }
}
