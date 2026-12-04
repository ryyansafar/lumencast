//! Toasts: short notices bottom-left above the bottom bar for 8 s, at most three, some with an
//! Undo action (removing a projector, deleting a surface, restoring a calibration).

use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Vec2};

use crate::state::EditorState;
use crate::theme::*;

pub struct Toast {
    text: String,
    /// Undo is offered while the undo stack is still this deep (nothing else happened since).
    undo_depth: Option<usize>,
    error: bool,
    born: Option<f64>,
}

impl Toast {
    pub fn undo(text: &str, depth: usize) -> Self {
        Self { text: text.into(), undo_depth: Some(depth), error: false, born: None }
    }

    pub fn info(text: impl Into<String>) -> Self {
        Self { text: text.into(), undo_depth: None, error: false, born: None }
    }

    pub fn error(text: &str) -> Self {
        Self { text: text.into(), undo_depth: None, error: true, born: None }
    }
}

#[derive(Default)]
pub struct Toasts {
    list: Vec<Toast>,
}

impl Toasts {
    pub fn push(&mut self, t: Toast) {
        self.list.push(t);
        if self.list.len() > 3 {
            self.list.remove(0);
        }
    }

    /// Draws the toasts with their bottom edge at `bottom` (the top of the bottom bar).
    pub fn show(&mut self, ctx: &egui::Context, st: &mut EditorState, left: f32, bottom: f32, now: f64) {
        self.list.retain(|t| t.born.is_none_or(|b| now - b < TOAST_SECONDS));
        let mut y = bottom - GAP_8;
        let mut undo = false;
        for (i, t) in self.list.iter_mut().enumerate().rev() {
            let born = *t.born.get_or_insert(now);
            let fade = (((now - born) as f32) / POPOVER_TIME).clamp(0.0, 1.0);
            let can_undo = t.undo_depth.is_some_and(|d| d == st.undo_depth() && !st.locked());
            let area = egui::Area::new(egui::Id::unique(("toast", i)))
                .order(egui::Order::Foreground)
                .pivot(Align2::LEFT_BOTTOM)
                .fixed_pos(Pos2::new(left, y + (1.0 - fade) * 4.0))
                .show(ctx, |ui| {
                    ui.multiply_opacity(fade);
                    egui::Frame::new()
                        .fill(BG_2)
                        .stroke(Stroke::new(STROKE_HAIRLINE, if t.error { DANGER } else { LINE_STRONG }))
                        .corner_radius(RADIUS_CHIP)
                        .inner_margin(egui::Margin::symmetric(GAP_12 as i8, GAP_4 as i8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let color = if t.error { DANGER } else { TEXT_1 };
                                ui.label(egui::RichText::new(&t.text).color(color));
                                if can_undo {
                                    ui.label(egui::RichText::new("·").color(TEXT_3));
                                    let (r, resp) =
                                        ui.allocate_exact_size(Vec2::new(44.0, CONTROL_H_SMALL), Sense::click());
                                    let c = if resp.hovered() { TEXT_1 } else { ACCENT };
                                    ui.painter().text(r.center(), Align2::CENTER_CENTER, "Undo", button(), c);
                                    if resp.clicked() {
                                        undo = true;
                                    }
                                }
                            });
                        });
                });
            let r: Rect = area.response.rect;
            y = r.top() - GAP_8;
        }
        if undo {
            st.undo();
            self.list.clear();
        }
    }
}
