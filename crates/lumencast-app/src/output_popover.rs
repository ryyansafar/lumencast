//! Popovers anchored under the Outputs strip: a projector's output settings (design spec §4.4)
//! and the Health list.

use eframe::egui::{self, Pos2, Rect, RichText};
use lumencast_core::OutputTarget;
use lumencast_render::displays::Display;

use crate::app::App;
use crate::autosave;
use crate::health::{self, Action};
use crate::outputs_strip::ChipState;
use crate::state::View;
use crate::theme::*;
use crate::toasts::Toast;
use crate::widgets;

const RESOLUTIONS: [(u32, u32); 4] = [(1280, 720), (1920, 1080), (1920, 1200), (3840, 2160)];

/// Shows a popover of `width` under `anchor`. Returns true when the user clicked outside it
/// (the caller then closes it). `opened_at` ignores the click that opened it.
pub fn popover(
    ctx: &egui::Context,
    id: &str,
    anchor: Rect,
    width: f32,
    opened_at: f64,
    add: impl FnOnce(&mut egui::Ui),
) -> bool {
    let screen = ctx.content_rect();
    let x = anchor.left().min(screen.right() - width - GAP_8).max(GAP_8);
    let area = egui::Area::new(egui::Id::unique(id))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(x, anchor.bottom() + GAP_4))
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).corner_radius(RADIUS_CHIP).inner_margin(GAP_16 as i8).show(ui, |ui| {
                ui.set_width(width - 2.0 * GAP_16);
                ui.spacing_mut().interact_size.y = CONTROL_H_SMALL;
                ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::new(STROKE_HAIRLINE, LINE_STRONG);
                // Long popovers (a projector with its people settings open) scroll instead of
                // running off the bottom of the window.
                let room = (screen.bottom() - anchor.bottom() - 2.0 * GAP_16 - 3.0 * GAP_8).max(160.0);
                egui::ScrollArea::vertical()
                    .max_height(room)
                    .min_scrolled_height(room)
                    .auto_shrink([true, true])
                    .show(ui, add);
            });
        });
    let (clicked, pos, time) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos(), i.time));
    clicked && time > opened_at && pos.is_some_and(|p| !area.response.rect.contains(p) && !anchor.contains(p))
}

/// Names for the Send to list; two displays with the same name get `(left)` / `(right)`.
pub fn display_labels(displays: &[Display]) -> Vec<String> {
    displays
        .iter()
        .map(|d| {
            let same: Vec<&Display> = displays.iter().filter(|o| o.name == d.name).collect();
            let size = format!("{}×{}", (d.width as f32 * d.scale) as u32, (d.height as f32 * d.scale) as u32);
            if same.len() < 2 {
                return format!("{} — {size}", d.name);
            }
            let min = same.iter().map(|o| o.x).min().unwrap_or(d.x);
            let max = same.iter().map(|o| o.x).max().unwrap_or(d.x);
            let side = if d.x == min {
                "left"
            } else if d.x == max {
                "right"
            } else {
                "middle"
            };
            format!("{} ({side}) — {size}", d.name)
        })
        .collect()
}

impl App {
    pub fn popovers(&mut self, ctx: &egui::Context) {
        if self.st.view == View::Show {
            return;
        }
        if let Some(id) = self.ui.chip_popover {
            let anchor = self.ui.chip_rects.get(&id).copied().unwrap_or(Rect::NOTHING);
            let outside = popover(ctx, "output-popover", anchor, 320.0, self.ui.popover_opened_at, |ui| {
                self.output_popover(ui, id)
            });
            if outside || self.st.project.projector(id).is_none() {
                self.ui.chip_popover = None;
                self.ui.revert_open = false;
                self.ui.resolution_open = false;
            }
        }
        if self.ui.health_open {
            let anchor = self.ui.health_rect.unwrap_or(Rect::NOTHING);
            let outside =
                popover(ctx, "health-popover", anchor, 360.0, self.ui.popover_opened_at, |ui| self.health_list(ui));
            if outside {
                self.ui.health_open = false;
            }
        }
    }

    fn output_popover(&mut self, ui: &mut egui::Ui, id: u32) {
        let Some(p) = self.st.project.projector(id).cloned() else { return };
        if self.st.advanced {
            let mut name = p.name.clone();
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("P{id} ·")).font(emphasis()));
                if ui.text_edit_singleline(&mut name).changed() {
                    self.st.checkpoint_gesture(true);
                    if let Some(p) = self.st.project.projector_mut(id) {
                        p.name = name;
                    }
                }
            });
        } else {
            ui.label(RichText::new(format!("P{id} · {}", p.name)).font(emphasis()).color(TEXT_1));
        }
        widgets::overline(ui, "Send to");
        let mut chosen = None;
        if ui.radio(p.target == OutputTarget::Virtual, "Preview window (this screen)").clicked() {
            chosen = Some(OutputTarget::Virtual);
        }
        let labels = display_labels(&self.out.displays);
        for (d, label) in self.out.displays.iter().zip(labels) {
            let t = OutputTarget::Display { name: d.name.clone() };
            if ui.radio(p.target == t, label).clicked() {
                chosen = Some(t);
            }
        }
        if let OutputTarget::Display { name } = &p.target {
            if !self.out.is_live(&p) {
                let _ = ui.radio(true, RichText::new(format!("{name} — not connected")).color(WARN));
            }
        }
        if ui.radio(p.target == OutputTarget::RoomOnly, "3D room only").clicked() {
            chosen = Some(OutputTarget::RoomOnly);
        }
        if let Some(t) = chosen.filter(|t| *t != p.target) {
            if matches!(t, OutputTarget::Display { .. }) && self.out.displays.len() == 1 {
                self.st.status = "Only one display is connected, so the projector image covers this screen. First Esc leaves fullscreen, a second within 2 seconds chooses a preview.".into();
            }
            self.st.checkpoint();
            if let Some(p) = self.st.project.projector_mut(id) {
                p.target = t;
            }
            self.out.reopen(id);
        }
        widgets::hairline(ui, GAP_4);
        self.resolution_rows(ui, id);
        widgets::hairline(ui, GAP_4);
        ui.horizontal(|ui| {
            if ui.button("Identify").on_hover_text("Show this projector's test card for 5 seconds").clicked() {
                self.ui.identify.insert(id, self.now + crate::testcard::IDENTIFY_SECONDS);
            }
            if self.chip_state_of(&p) == ChipState::PreviewClosed && ui.button("Open preview window").clicked() {
                self.out.reopen(id);
            }
            if self.out.fullscreen_paused(id) && ui.button("Back to fullscreen").clicked() {
                self.out.resume_fullscreen(id);
            }
        });
        let mut own = p.blackout;
        // Live show state: not an undo step and not saved in the project file.
        if widgets::switch_row(ui, &mut own, "Black out this projector").changed() {
            if let Some(p) = self.st.project.projector_mut(id) {
                p.blackout = own;
            }
        }
        widgets::hairline(ui, GAP_4);
        self.edges_block(ui, id);
        widgets::hairline(ui, GAP_4);
        self.people_mask_block(ui, id);
        widgets::hairline(ui, GAP_4);
        if ui.button("Revert calibration…").clicked() {
            self.ui.revert_open = !self.ui.revert_open;
        }
        if self.ui.revert_open {
            self.revert_list(ui, id);
        }
        widgets::hairline(ui, GAP_4);
        let only = self.st.project.projectors.len() <= 1;
        let remove = ui
            .add_enabled_ui(!only, |ui| widgets::ghost_button(ui, "Remove projector", DANGER))
            .inner
            .on_disabled_hover_text("A project needs at least one projector");
        if remove.clicked() {
            self.st.checkpoint();
            if self.st.project.remove_projector(id).is_ok() {
                self.st.select_projector(self.st.project.projectors[0].id);
                let text = format!("{} removed", p.name);
                self.ui.toasts.push(Toast::undo(&text, self.st.undo_depth()));
                self.st.status = text;
                self.ui.chip_popover = None;
            }
        }
    }

    fn resolution_rows(&mut self, ui: &mut egui::Ui, id: u32) {
        let Some(p) = self.st.project.projector(id).cloned() else { return };
        let matches = match &p.target {
            OutputTarget::Display { name } => self.out.displays.iter().find(|d| &d.name == name).is_some_and(|d| {
                ((d.width as f32 * d.scale) as u32, (d.height as f32 * d.scale) as u32) == (p.width, p.height)
            }),
            _ => false,
        };
        ui.horizontal(|ui| {
            let text = format!("{}×{}{}", p.width, p.height, if matches { " · matches display" } else { "" });
            ui.label(RichText::new(text).font(mono()).color(TEXT_1));
            if ui.link("Change").clicked() {
                self.ui.resolution_open = !self.ui.resolution_open;
            }
        });
        if !self.ui.resolution_open {
            return;
        }
        let mut size = (p.width, p.height);
        ui.horizontal_wrapped(|ui| {
            for (w, h) in RESOLUTIONS {
                if ui.selectable_label(size == (w, h), RichText::new(format!("{w}×{h}")).font(mono())).clicked() {
                    size = (w, h);
                }
            }
        });
        if self.st.advanced {
            ui.horizontal(|ui| {
                ui.label("Custom…");
                ui.add(egui::DragValue::new(&mut size.0).range(64..=8192).suffix(" px"));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut size.1).range(64..=8192).suffix(" px"));
            });
            let mut shift = p.placement.lens_shift_v;
            if widgets::slider_row(ui, "Lens shift", egui::Slider::new(&mut shift, -0.6..=0.6)).changed() {
                self.st.checkpoint_gesture(ui.input(|i| i.pointer.any_down()));
                if let Some(p) = self.st.project.projector_mut(id) {
                    p.placement.lens_shift_v = shift;
                }
            }
        }
        if size != (p.width, p.height) {
            self.st.checkpoint_gesture(ui.input(|i| i.pointer.any_down()));
            if let Some(p) = self.st.project.projector_mut(id) {
                (p.width, p.height) = size;
            }
        }
    }

    fn revert_list(&mut self, ui: &mut egui::Ui, id: u32) {
        let Some(path) = self.st.path.clone() else {
            ui.label(RichText::new("Save the project first; a backup is made on every Save.").small().color(TEXT_2));
            return;
        };
        let backups = autosave::list_backups(&path);
        if backups.is_empty() {
            ui.label(
                RichText::new("No backups yet. One is made on every Save and when the show starts.")
                    .small()
                    .color(TEXT_2),
            );
            return;
        }
        let today = autosave::today();
        egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
            for b in backups {
                if ui
                    .button(RichText::new(b.label(&today)).font(mono()))
                    .on_hover_text("Restore only this projector's points")
                    .clicked()
                {
                    self.revert_calibration(id, &b);
                    self.ui.revert_open = false;
                }
            }
        });
    }

    fn health_list(&mut self, ui: &mut egui::Ui) {
        let items = self.health_items();
        if items.is_empty() {
            ui.label(RichText::new("Everything the app can check looks good.").color(TEXT_2));
        }
        for item in items {
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(328.0);
                ui.label(RichText::new(&item.text).color(if item.warning { TEXT_1 } else { TEXT_2 }));
                let Some(action) = &item.action else { return };
                let label = match action {
                    Action::ChooseDisplay(_) => "Choose display",
                    Action::HowToFix => "How to fix",
                    Action::ChooseCamera(_) => "Choose camera",
                    Action::Save => "Save",
                };
                if ui.link(label).clicked() {
                    self.health_action(action.clone());
                }
            });
            if item.action == Some(Action::HowToFix) && self.ui.how_to_fix {
                ui.label(RichText::new(health::HOW_TO_FIX).small().color(TEXT_2));
            }
            widgets::hairline(ui, GAP_4);
        }
    }

    pub fn health_action(&mut self, action: Action) {
        match action {
            Action::ChooseDisplay(id) => {
                self.st.select_projector(id);
                self.ui.health_open = false;
                self.ui.chip_popover = Some(id);
                self.ui.popover_opened_at = self.now;
            }
            Action::HowToFix => self.ui.how_to_fix = !self.ui.how_to_fix,
            Action::ChooseCamera(surface) => {
                self.st.select_surface(Some(surface));
                self.ui.health_open = false;
            }
            Action::Save => self.save(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_display_names_get_a_side() {
        let d = |name: &str, x| Display {
            name: name.into(),
            x,
            y: 0,
            width: 1920,
            height: 1200,
            scale: 1.0,
            primary: false,
        };
        let labels = display_labels(&[d("Built-in", 0), d("EPSON PJ", 1920), d("EPSON PJ", 3840)]);
        assert_eq!(labels, ["Built-in — 1920×1200", "EPSON PJ (left) — 1920×1200", "EPSON PJ (right) — 1920×1200"]);
    }
}
