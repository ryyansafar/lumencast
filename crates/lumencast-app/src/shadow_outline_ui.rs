//! The shadow outline's switch and settings in the People block of a projector's popover, under
//! "Don't light people".

use eframe::egui::{self, RichText};
use lumencast_core::shadow_outline::{OutlineColor, OutlineStyle, ShadowOutline, SPEED_RANGE, THICKNESS_RANGE};

use crate::app::App;
use crate::theme::*;
use crate::widgets;

impl App {
    pub(crate) fn shadow_outline_block(&mut self, ui: &mut egui::Ui, id: u32) {
        let settings = self.st.project.people.outline(id).cloned().unwrap_or_else(|| ShadowOutline::new(id));
        let mut o = settings.clone();
        widgets::switch_row(ui, &mut o.enabled, "Shadow outline").on_hover_text(
            "Draws around the shadows people cast on the wall, just outside their bodies (with or without Don't light people)",
        );
        if o.enabled {
            outline_settings(ui, id, &mut o);
            let live = self.pmask.masks.get(&id);
            let line =
                live.and_then(|l| l.warning(id).or_else(|| l.outline_status(id))).unwrap_or_else(|| "Starting…".into());
            ui.label(RichText::new(line).font(caption()).color(TEXT_2));
        }
        if o != settings {
            self.st.checkpoint_gesture(ui.input(|i| i.pointer.any_down()));
            *self.st.project.people.outline_mut(id) = o;
        }
    }
}

fn outline_settings(ui: &mut egui::Ui, id: u32, o: &mut ShadowOutline) {
    widgets::labelled(ui, "Style", |ui| {
        egui::ComboBox::from_id_salt(("outline-style", id)).width(168.0).selected_text(o.style.label()).show_ui(
            ui,
            |ui| {
                for s in OutlineStyle::ALL {
                    ui.selectable_value(&mut o.style, s, s.label());
                }
            },
        );
    });
    widgets::labelled(ui, "Colour", |ui| {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt(("outline-color", id)).width(124.0).selected_text(o.color.label()).show_ui(
                ui,
                |ui| {
                    for c in OutlineColor::ALL {
                        ui.selectable_value(&mut o.color, c, c.label());
                    }
                },
            );
            if o.color == OutlineColor::Fixed {
                egui::color_picker::color_edit_button_rgb(ui, &mut o.rgb);
            }
        });
    });
    widgets::slider_row(ui, "Strength", egui::Slider::new(&mut o.strength, 0.0..=1.0));
    widgets::slider_row(
        ui,
        "Thickness",
        egui::Slider::new(&mut o.thickness, THICKNESS_RANGE.0..=THICKNESS_RANGE.1).suffix(" px"),
    )
    .on_hover_text("Line width, halo size or spark size, in projector pixels (for a 1080-line projector)");
    widgets::slider_row(ui, "Speed", egui::Slider::new(&mut o.speed, SPEED_RANGE.0..=SPEED_RANGE.1))
        .on_hover_text("How fast it moves: ripples, colour cycling, sparks (0 holds it still)");
    widgets::switch_row(ui, &mut o.fill, "Fill the shadow")
        .on_hover_text("Washes the shadow itself with the outline's colour. That light lands on people");
}
