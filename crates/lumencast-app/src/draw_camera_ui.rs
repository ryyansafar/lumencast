//! The drawing camera controls, shown in a Drawable wall's Look section and in the projector
//! chip's People block: which camera's hands draw on this projector's walls, when a hand draws,
//! the hand cursors, the camera's alignment and "Touch the dots…".

use eframe::egui::{self, RichText};
use lumencast_core::draw_setup::{DrawSetup, DrawWhen};

use crate::app::App;
use crate::cameras_panel::camera_label;
use crate::theme::*;
use crate::widgets;

/// The drawing camera choice: Auto, or a camera.
fn choice_label(choice: &Option<Option<String>>) -> String {
    match choice {
        None => "Auto (each wall's own camera)".into(),
        Some(c) => camera_label(c),
    }
}

impl App {
    /// The cameras offered: the default, the connected ones and the people cameras.
    pub(crate) fn drawing_camera_choices(&mut self) -> Vec<Option<String>> {
        let mut out: Vec<Option<String>> = vec![None];
        out.extend(self.cameras.device_names().into_iter().map(Some));
        out.extend(crate::people::people_cameras(&self.st.project, &[]));
        if self.st.project.people.sim.enabled {
            out.extend(self.st.project.people.sim.cameras.iter().map(|c| Some(c.key())));
        }
        let mut seen = Vec::new();
        out.retain(|c| {
            let fresh = !seen.contains(c);
            seen.push(c.clone());
            fresh
        });
        out
    }

    /// The block for projector `id`; `salt` keeps two copies apart.
    pub(crate) fn drawing_camera_block(&mut self, ui: &mut egui::Ui, id: u32, salt: &str) {
        let before = self.st.project.people.draw(id).cloned();
        let mut setup = before.clone();
        let mut choice = setup.as_ref().map(|d| d.camera.clone());
        let choices = self.drawing_camera_choices();
        widgets::labelled(ui, "Drawing camera", |ui| {
            egui::ComboBox::from_id_salt(("draw-camera", salt, id))
                .width(168.0)
                .selected_text(choice_label(&choice))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut choice, None, choice_label(&None));
                    for c in &choices {
                        ui.selectable_value(&mut choice, Some(c.clone()), camera_label(c));
                    }
                });
        });
        setup = match (choice, setup) {
            (None, _) => None,
            (Some(c), Some(d)) => Some(DrawSetup { camera: c, ..d }),
            (Some(c), None) => Some(DrawSetup::new(id, c)),
        };
        if let Some(d) = &mut setup {
            self.draw_setup_rows(ui, id, salt, d);
        }
        if setup != before {
            self.st.checkpoint_gesture(ui.input(|i| i.pointer.any_down()));
            self.st.project.people.drawing.retain(|d| d.projector != id);
            self.st.project.people.drawing.extend(setup);
        }
    }

    /// Draw when, the cursors, the alignment and Touch the dots.
    fn draw_setup_rows(&mut self, ui: &mut egui::Ui, id: u32, salt: &str, d: &mut DrawSetup) {
        let aspect = self.people.frame().camera(d.camera.as_deref()).map_or(16.0 / 9.0, |c| c.aspect);
        let alignment = self.st.project.space.alignment(id, d.camera.as_deref()).filter(|a| a.matrix().is_some());
        let band = alignment.and_then(|a| a.wall_band(aspect)).is_some();
        let auto = format!("Auto (now {})", d.resolved(band).label().to_lowercase());
        widgets::labelled(ui, "Draw when", |ui| {
            let shown = if d.when == DrawWhen::Auto { auto.clone() } else { d.when.label().to_string() };
            egui::ComboBox::from_id_salt(("draw-when", salt, id)).width(168.0).selected_text(shown).show_ui(ui, |ui| {
                for w in DrawWhen::ALL {
                    let label = if w == DrawWhen::Auto { auto.clone() } else { w.label().to_string() };
                    ui.selectable_value(&mut d.when, w, label);
                }
            });
        });
        ui.checkbox(&mut d.cursor, "Show hand cursors on the wall")
            .on_hover_text("A ring where each hand points, filled while it draws");
        let note = match (alignment, band) {
            (None, _) => format!("{} is not aligned to P{id} yet: touch the dots first.", camera_label(&d.camera)),
            (Some(a), true) => format!("{}. It looks along the wall: Touching wall works.", capitalise(&a.describe())),
            (Some(a), false) => format!(
                "{}. It faces the wall, so it cannot tell touching from hovering: Pointer held is best.",
                capitalise(&a.describe())
            ),
        };
        ui.label(RichText::new(note).font(caption()).color(if alignment.is_none() { WARN } else { TEXT_2 }));
        if ui.button("Touch the dots…").on_hover_text("Align this camera by touching projected targets").clicked() {
            match self.start_touch_align(id, d.camera.clone(), 9) {
                Ok(_) => self.ui.chip_popover = None,
                Err(e) => self.st.status = e,
            }
        }
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}
