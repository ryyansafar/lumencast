//! The bottom bar (design spec §4.8): the last event on the left, the command field in the
//! reserved middle slot (Advanced), the current cue, the camera chip and the agent chip on the
//! right. Fixed 32 px.

use eframe::egui::{self, Align2, FontId, Pos2, Rect, Stroke, UiBuilder, Vec2};

use crate::app::App;
use crate::control::Control;
use crate::icons;
use crate::state::View;
use crate::theme::*;

const LEFT_MAX: f32 = 420.0;
/// Width kept for the agent chip in both modes (Advanced adds the address).
const AGENT_SLOT: f32 = 200.0;
const CAMERA_SLOT: f32 = 260.0;

impl App {
    /// The agent chip's text and colour (§7.1).
    pub fn agent_chip(&self) -> Option<(String, egui::Color32)> {
        if self.prefs.agents_off {
            return None;
        }
        let control = self.control.as_ref()?;
        Some(match control {
            Control::Failed(_) => ("Control port busy".into(), WARN),
            Control::Running { .. } if self.st.locked() => ("Agents: read-only".into(), TEXT_3),
            Control::Running { addr, .. } if self.st.advanced => (format!("Control {addr}"), TEXT_3),
            Control::Running { .. } => ("Agents: off".into(), TEXT_3),
        })
    }

    pub fn bottom_bar(&mut self, ui: &mut egui::Ui, rect: Rect, now: f64) {
        ui.painter().rect_filled(rect, 0, BG_1);
        ui.painter().hline(rect.x_range(), rect.top() + 0.5, Stroke::new(STROKE_HAIRLINE, LINE));
        let cy = rect.center().y;
        let small = FontId::proportional(12.0);
        // Show has no command field or camera chip: its health line names every warning.
        let left_w = if self.st.view == View::Show { (rect.width() * 0.6).max(LEFT_MAX) } else { LEFT_MAX };
        let left =
            Rect::from_min_size(Pos2::new(rect.left() + PANEL_PADDING, rect.top()), Vec2::new(left_w, rect.height()));
        let (text, color) = match (self.console.reply(now), self.st.view) {
            (Some((reply, error)), _) => (reply.to_string(), if error { DANGER } else { TEXT_2 }),
            (None, View::Show) => self.show_health_line(),
            (None, _) => (self.st.status.clone(), if self.st.status_is_error() { DANGER } else { TEXT_2 }),
        };
        ui.painter().with_clip_rect(left).text(
            Pos2::new(left.left(), cy),
            Align2::LEFT_CENTER,
            text,
            small.clone(),
            color,
        );

        let agent = Rect::from_min_size(
            Pos2::new(rect.right() - PANEL_PADDING - AGENT_SLOT, rect.top()),
            Vec2::new(AGENT_SLOT, rect.height()),
        );
        if let Some((text, color)) = self.agent_chip() {
            let label = format!("{} {text}", icons::PLUGS_CONNECTED);
            ui.painter().text(Pos2::new(agent.right(), cy), Align2::RIGHT_CENTER, label, small.clone(), color);
        }
        let camera = Rect::from_min_size(
            Pos2::new(agent.left() - GAP_16 - CAMERA_SLOT, rect.top()),
            Vec2::new(CAMERA_SLOT, rect.height()),
        );
        if let Some((text, color)) = self.cameras.status_line(ui.visuals()).filter(|_| self.st.view != View::Show) {
            let painter = ui.painter().with_clip_rect(camera);
            let galley = painter.layout_no_wrap(format!("{} {text}", icons::CAMERA), small, color);
            let chip = Rect::from_min_size(
                Pos2::new(camera.right() - galley.size().x - 2.0 * GAP_8, cy - 11.0),
                Vec2::new(galley.size().x + 2.0 * GAP_8, 22.0),
            );
            painter.rect_filled(chip, RADIUS_CHIP, BG_2);
            painter.galley(Pos2::new(chip.left() + GAP_8, cy - galley.size().y / 2.0), galley, color);
        }

        let mut middle = Rect::from_min_max(
            Pos2::new(left.right() + GAP_16, rect.top() + 4.0),
            Pos2::new(camera.left() - GAP_16, rect.bottom() - 4.0),
        );
        let show = self.st.view == View::Show;
        if let Some(cue) = self.st.cue_chip().or_else(|| (!show).then(|| "Cues".to_string())) {
            let chip = crate::cues_show::cue_chip(ui.painter(), middle, &cue);
            middle.max.x = chip.left() - GAP_8;
            let resp = ui.interact(chip, egui::Id::unique("cue-chip"), egui::Sense::click());
            if !show && resp.on_hover_text("Show or hide the Cues panel").clicked() {
                self.run_action(ui.ctx(), crate::actions::Action::ToggleCuesPanel);
            }
        }
        if self.st.advanced && self.st.view != View::Show && middle.width() > 120.0 {
            ui.scope_builder(
                UiBuilder::new().max_rect(middle).layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.spacing_mut().interact_size.y = 24.0;
                    self.console.show(ui, &mut self.st, now);
                },
            );
        }
    }

    /// The Show view's health text and colour: `All good · camera FaceTime HD 30 fps`, or every
    /// warning by name (amber), never `All good` while one is open.
    fn show_health_line(&self) -> (String, egui::Color32) {
        let items = self.health_items();
        let warn = items.iter().any(|i| i.warning);
        let health = crate::health::show_line(&items);
        let health = if warn { format!("{} {health}", icons::WARNING) } else { health };
        let text = match self.cameras.status_line(&egui::Visuals::dark()) {
            Some((camera, _)) => format!("{health} · {camera}"),
            None => health,
        };
        (text, if warn { WARN } else { TEXT_2 })
    }
}
