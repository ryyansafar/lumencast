//! First run (design spec §6.1): one screen, one question, "Where should the light go?". Start
//! opens the "Boxes and wall" sample on the chosen output and begins the first-light path.

use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Vec2};
use lumencast_core::{sample, OutputTarget};
use lumencast_render::displays::Display;

use crate::app::App;
use crate::health::{self, HOW_TO_FIX};
use crate::theme::*;
use crate::widgets;

const CARD: Vec2 = Vec2::new(320.0, 120.0);

#[derive(Default)]
pub struct FirstRun {
    /// The chosen card: an index into the projector list, or `None` for This screen.
    choice: Option<Option<String>>,
    how_to: bool,
}

/// The cards: one per connected display that is not the main one, then This screen.
pub fn choices(displays: &[Display]) -> Vec<Option<&Display>> {
    let mut v: Vec<Option<&Display>> = displays.iter().filter(|d| !d.primary).map(Some).collect();
    v.push(None);
    v
}

impl App {
    /// The first-run screen over the whole window. Returns once a choice was made.
    pub fn first_run_screen(&mut self, ui: &mut egui::Ui) {
        let Some(mut fr) = self.first_run.take() else { return };
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0, BG_0);
        let cards = choices(&self.out.displays);
        let names: Vec<Option<String>> = cards.iter().map(|c| c.map(|d| d.name.clone())).collect();
        let chosen = fr.choice.clone().filter(|c| names.contains(c)).unwrap_or_else(|| names[0].clone());
        let n = cards.len() as f32;
        let row_w = CARD.x * n + GAP_16 * (n - 1.0);
        let top = rect.center().y - 150.0;
        let c = rect.center().x;
        let p = ui.painter();
        p.text(Pos2::new(c, top), Align2::CENTER_TOP, "Where should the light go?", display_title(), TEXT_1);
        p.text(Pos2::new(c, top + 44.0), Align2::CENTER_TOP, "You can change this any time.", body(), TEXT_2);
        let mut y = top + 88.0;
        if health::mirrored(&self.out.displays) {
            let text = "Your displays are mirrored, so the projector can't be used separately.";
            p.text(Pos2::new(c - 120.0, y), Align2::CENTER_TOP, text, body(), WARN);
            let link = Rect::from_min_size(Pos2::new(c + 160.0, y - 4.0), Vec2::new(220.0, 24.0));
            let resp = ui.interact(link, ui.scope_id().with("how-to-extend"), Sense::click());
            ui.painter().text(link.left_center(), Align2::LEFT_CENTER, "How to switch to extended", body(), ACCENT);
            if resp.clicked() {
                fr.how_to = !fr.how_to;
            }
            y += 28.0;
            if fr.how_to {
                ui.painter().text(Pos2::new(c, y), Align2::CENTER_TOP, HOW_TO_FIX, caption(), TEXT_2);
                y += 24.0;
            }
        }
        let mut x = c - row_w / 2.0;
        for (card, name) in cards.iter().zip(&names) {
            let r = Rect::from_min_size(Pos2::new(x, y), CARD);
            x += CARD.x + GAP_16;
            let resp = ui.interact(r, ui.scope_id().with(("first-run-card", name)), Sense::click());
            let on = *name == chosen;
            let title_text = card.map_or("This screen".to_string(), |d| d.name.clone());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, &title_text));
            let p = ui.painter();
            p.rect_filled(
                r,
                RADIUS_CHIP,
                if on {
                    BG_3
                } else if resp.hovered() {
                    BG_2
                } else {
                    BG_1
                },
            );
            let stroke =
                if on { Stroke::new(STROKE_SELECTION, ACCENT) } else { Stroke::new(STROKE_HAIRLINE, LINE_STRONG) };
            p.rect_stroke(r, RADIUS_CHIP, stroke, egui::StrokeKind::Inside);
            let (l2, l3) = match card {
                Some(d) => (
                    format!("{}×{}", (d.width as f32 * d.scale) as u32, (d.height as f32 * d.scale) as u32),
                    "Projector",
                ),
                None => ("Practice in a preview window".to_string(), "No projector needed"),
            };
            let tx = r.left() + GAP_16;
            p.text(Pos2::new(tx, r.top() + 20.0), Align2::LEFT_TOP, &title_text, emphasis(), TEXT_1);
            let font = if card.is_some() { mono() } else { body() };
            p.text(Pos2::new(tx, r.top() + 50.0), Align2::LEFT_TOP, l2, font, TEXT_2);
            p.text(Pos2::new(tx, r.top() + 76.0), Align2::LEFT_TOP, l3, caption(), TEXT_3);
            if resp.clicked() {
                fr.choice = Some(name.clone());
            }
        }
        y += CARD.y + GAP_16;
        if cards.len() == 1 {
            let text = "No projector found. Plug one in and it appears here.";
            ui.painter().text(Pos2::new(c, y), Align2::CENTER_TOP, text, body(), TEXT_2);
            y += 28.0;
        }
        y += GAP_16;
        let start = Rect::from_center_size(Pos2::new(c, y + CONTROL_H / 2.0), Vec2::new(160.0, CONTROL_H));
        let mut go = ui.put(start, |ui: &mut egui::Ui| widgets::primary_button(ui, start.size(), "Start")).clicked();
        go |= ui.input(|i| i.key_pressed(egui::Key::Enter));
        let open = Rect::from_center_size(Pos2::new(c, start.bottom() + 28.0), Vec2::new(160.0, 24.0));
        let open = ui.put(open, |ui: &mut egui::Ui| widgets::ghost_button(ui, "Open a project…", ACCENT));
        if go {
            let target = chosen.map(|name| OutputTarget::Display { name });
            self.open_sample(sample::boxes_and_wall(), target, true);
            return;
        }
        if open.clicked() {
            self.open_dialog();
            if self.st.path.is_some() {
                return;
            }
        }
        self.first_run = Some(fr);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_screen_is_always_offered_after_the_projectors() {
        let d = |name: &str, primary| Display {
            name: name.into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1200,
            scale: 1.0,
            primary,
        };
        let list = [d("Built-in", true), d("EPSON PJ", false)];
        let c = choices(&list);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].map(|d| d.name.as_str()), Some("EPSON PJ"), "the first projector is pre-selected");
        assert!(c[1].is_none());
        assert_eq!(choices(&[]).len(), 1);
    }
}
