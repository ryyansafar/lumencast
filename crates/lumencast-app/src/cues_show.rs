//! The cue display of the Show view: the current cue (number, name, notes), its fade, the follow
//! countdown, the next cue, the number being typed, and big GO and Back buttons. Shown in a
//! column right of the output thumbnails whenever the project has cues.

use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Vec2};
use lumencast_core::cue::format_number;

use crate::actions::Action;
use crate::app::App;
use crate::theme::*;
use crate::widgets;

/// The current cue (or `Cues`) as a chip at the right end of `slot` (bottom bar); returns it.
pub fn cue_chip(painter: &egui::Painter, slot: Rect, text: &str) -> Rect {
    let galley = painter.layout_no_wrap(text.to_string(), egui::FontId::proportional(12.0), ACCENT);
    let w = (galley.size().x + 2.0 * GAP_8).min(280.0);
    let chip = Rect::from_min_size(Pos2::new(slot.right() - w, slot.center().y - 11.0), Vec2::new(w, 22.0));
    let painter = painter.with_clip_rect(chip);
    painter.rect_filled(chip, RADIUS_CHIP, ACCENT_DIM);
    painter.galley(Pos2::new(chip.left() + GAP_8, chip.center().y - galley.size().y / 2.0), galley, ACCENT);
    chip
}

/// Width of the cue column.
pub const CUE_COLUMN: f32 = 400.0;
const GO_H: f32 = 96.0;
const BACK_H: f32 = 44.0;

impl App {
    /// Width the Show view keeps for the cue display (none without cues).
    pub fn cue_column_width(&self) -> f32 {
        if self.st.project.cues.is_empty() {
            0.0
        } else {
            CUE_COLUMN
        }
    }

    /// Draws the cue display in `rect` (the buttons sit at its bottom).
    pub fn cue_column(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let now = self.st.cues.now;
        let p = ui.painter().with_clip_rect(rect);
        let mut y = rect.top();
        let x = rect.left();
        p.text(Pos2::new(x, y), Align2::LEFT_TOP, "CUE", caption(), TEXT_3);
        y += 18.0;
        let current = self.st.current_cue().cloned();
        match &current {
            Some(c) => {
                let number = p.layout_no_wrap(format_number(c.number), mono_size(SIZE_DISPLAY), ACCENT);
                let w = number.size().x;
                p.galley(Pos2::new(x, y), number, ACCENT);
                let name = if c.name.trim().is_empty() { String::new() } else { c.name.clone() };
                let name_clip = Rect::from_min_max(Pos2::new(x + w + GAP_16, y), Pos2::new(rect.right(), y + 52.0));
                p.with_clip_rect(name_clip).text(
                    Pos2::new(name_clip.left(), y + 26.0),
                    Align2::LEFT_CENTER,
                    name,
                    title(),
                    TEXT_1,
                );
                y += 56.0;
                if !c.notes.trim().is_empty() {
                    let galley = p.layout(c.notes.clone(), body(), TEXT_2, rect.width());
                    let h = galley.size().y.min(80.0);
                    p.with_clip_rect(Rect::from_min_size(Pos2::new(x, y), Vec2::new(rect.width(), h))).galley(
                        Pos2::new(x, y),
                        galley,
                        TEXT_2,
                    );
                    y += h + GAP_8;
                }
            }
            None => {
                p.text(Pos2::new(x, y + 8.0), Align2::LEFT_TOP, "No cue yet: press GO", title(), TEXT_2);
                y += 56.0;
            }
        }
        if let Some(progress) = self.st.cues.player.fade_progress(now) {
            let bar = Rect::from_min_size(Pos2::new(x, y), Vec2::new(rect.width(), 6.0));
            p.rect_filled(bar, 3, BG_2);
            p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * progress, 6.0)), 3, ACCENT);
            let left = self.st.cues.player.transition.as_ref().map_or(0.0, |t| t.duration * f64::from(1.0 - progress));
            p.text(Pos2::new(x, y + 12.0), Align2::LEFT_TOP, format!("Fading · {left:.1} s left"), body(), TEXT_2);
            y += 36.0;
        }
        if let Some(left) = self.st.cues.player.follow_remaining(&self.st.project.cues, now) {
            p.text(Pos2::new(x, y), Align2::LEFT_TOP, format!("Next cue in {left:.0} s (follow)"), body(), WARN);
            y += 24.0;
        }
        if self.st.cues.player.master_at(now) < 1.0 && !self.st.cues.player.fading(now) {
            p.text(Pos2::new(x, y), Align2::LEFT_TOP, "This cue fades the projectors to black", body(), DANGER);
            y += 24.0;
        }
        y += GAP_12;
        p.text(Pos2::new(x, y), Align2::LEFT_TOP, "NEXT", caption(), TEXT_3);
        y += 18.0;
        let next = match self.st.next_cue() {
            Some(n) => format!("{}   {}", format_number(n.number), n.title()),
            None => "End of the cue list".into(),
        };
        p.text(Pos2::new(x, y), Align2::LEFT_TOP, next, emphasis(), TEXT_2);
        y += 32.0;
        let typed = &self.st.cues.typed;
        let entry = Rect::from_min_size(Pos2::new(x, y), Vec2::new(rect.width(), CONTROL_H));
        if typed.is_empty() {
            p.text(entry.left_center(), Align2::LEFT_CENTER, "Type a cue number + Enter to jump", caption(), TEXT_3);
        } else {
            p.rect(entry, RADIUS_CONTROL, ACCENT_DIM, Stroke::new(STROKE_HAIRLINE, ACCENT), egui::StrokeKind::Inside);
            let text = format!("Go to cue {typed}_   Enter · Esc cancels");
            p.text(entry.left_center() + Vec2::new(GAP_12, 0.0), Align2::LEFT_CENTER, text, button(), TEXT_1);
        }

        let mut remotes = Vec::new();
        if let Some(name) = self.remote.midi.connected() {
            remotes.push(format!("MIDI {name}"));
        }
        if self.remote.phone_running() {
            remotes.push("phone remote on".to_string());
        }
        if self.prefs.remote_cues {
            remotes.push("OSC / WebSocket cues on".to_string());
        }
        if !remotes.is_empty() {
            let at = entry.left_bottom() + Vec2::new(0.0, GAP_8);
            p.text(at, Align2::LEFT_TOP, format!("Remotes: {}", remotes.join(" · ")), caption(), TEXT_3);
        }

        let back = Rect::from_min_size(Pos2::new(x, rect.bottom() - BACK_H), Vec2::new(rect.width(), BACK_H));
        let go = Rect::from_min_size(Pos2::new(x, back.top() - GAP_12 - GO_H), Vec2::new(rect.width(), GO_H));
        if self.show_button(ui, go, "GO", "Space", true) {
            self.run_action(ui.ctx(), Action::CueGo);
        }
        if self.show_button(ui, back, "Back", "⇧Space", false) {
            self.run_action(ui.ctx(), Action::CueBack);
        }
    }

    /// A big Show view button; returns true when clicked.
    fn show_button(&self, ui: &mut egui::Ui, rect: Rect, label: &str, key: &str, primary: bool) -> bool {
        let resp = ui.interact(rect, egui::Id::unique(("show-cue", label)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let p = ui.painter();
        let (fill, text) = match (primary, resp.hovered()) {
            (true, false) => (ACCENT, ON_ACCENT),
            (true, true) => (ACCENT.gamma_multiply(0.9), ON_ACCENT),
            (false, false) => (BG_2, TEXT_1),
            (false, true) => (BG_3, TEXT_1),
        };
        p.rect(
            rect,
            RADIUS_CHIP,
            fill,
            Stroke::new(STROKE_HAIRLINE, if primary { fill } else { LINE_STRONG }),
            egui::StrokeKind::Inside,
        );
        let font = if primary { display() } else { button() };
        p.text(rect.center(), Align2::CENTER_CENTER, label, font, text);
        widgets::keycap(p, Pos2::new(rect.right() - 40.0, rect.center().y), key, text);
        resp.clicked()
    }
}
