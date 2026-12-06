//! The People block of a projector's output popover: the camera's alignment with this
//! projector ("Align webcam to projector…", used by the people mask and by every people effect
//! placed "Aligned to projector"), the "Don't light people" mask's settings, "Ignore the
//! projection" (people lit by the projection are still found), how long people the camera loses
//! are held, and the shadow outline (`shadow_outline_ui`).

use eframe::egui::{self, RichText};
use lumencast_core::people_mask::{MaskMode, PeopleMask, FEATHER_RANGE, GROW_RANGE};
use lumencast_core::people_setup::VIRTUAL_CAMERA;

use crate::app::App;
use crate::cameras_panel::camera_label;
use crate::theme::*;
use crate::widgets;

impl App {
    pub(crate) fn people_mask_block(&mut self, ui: &mut egui::Ui, id: u32) {
        widgets::overline(ui, "People");
        let settings = self.st.project.people.mask(id).cloned().unwrap_or_else(|| PeopleMask::new(id));
        // The mapping in use right now (it knows the simulation's stand-in camera; the mask or
        // the outline is on), else what the project knows.
        let live = self.pmask.masks.get(&id).filter(|_| self.st.project.people.watches_shadows(id));
        let text = match live.and_then(|l| Some((l.camera_label.clone(), l.mapping.as_ref()?.source.describe()))) {
            Some((cam, how)) => format!("{cam}: {how}"),
            None => match lumencast_core::mapping_note(&self.st.project, id, settings.camera.as_deref()) {
                Some(n) => format!("{}: {n}", camera_label(&settings.camera)),
                None => format!("{} is not aligned to this projector yet", camera_label(&settings.camera)),
            },
        };
        ui.label(RichText::new(text).font(caption()).color(TEXT_2));
        let label = if settings.camera.as_deref().is_some_and(|c| c.starts_with(VIRTUAL_CAMERA)) {
            "Align camera to projector…"
        } else {
            "Align webcam to projector…"
        };
        if ui
            .button(label)
            .on_hover_text("Projects dots one at a time and finds them in the camera picture, so the people mask and the people effects land exactly on people")
            .clicked()
        {
            match self.start_camera_align(id, settings.camera.clone()) {
                Ok(_) => self.ui.chip_popover = None,
                Err(e) => self.st.status = e,
            }
        }
        let mut m = settings.clone();
        widgets::switch_row(ui, &mut m.enabled, "Don't light people")
            .on_hover_text("Projects black (or dim) where the camera sees people in front of this projector");
        if m.enabled {
            self.mask_settings(ui, id, &mut m);
        }
        widgets::switch_row(ui, &mut m.ignore_projection, "Ignore the projection").on_hover_text(
            "Also finds people the projection lands on (its colours on their bodies hide them from the camera), \
             from how the projection looks to this camera",
        );
        if m.ignore_projection {
            self.projection_line(ui, id, &m);
        }
        self.hold_people_row(ui);
        if m != settings {
            self.st.checkpoint_gesture(ui.input(|i| i.pointer.any_down()));
            *self.st.project.people.mask_mut(id) = m;
        }
        self.shadow_outline_block(ui, id);
        let drawable = self.st.project.projector(id).is_some_and(|p| {
            p.surfaces.iter().any(|s| matches!(s.source.kind, lumencast_core::SourceKind::Drawing(_)))
        });
        if drawable || self.st.project.people.draw(id).is_some() {
            widgets::hairline(ui, GAP_8);
            self.drawing_camera_block(ui, id, "chip");
        }
    }

    /// "Ignore the projection"'s state, and the button that learns the light.
    fn projection_line(&mut self, ui: &mut egui::Ui, id: u32, m: &PeopleMask) {
        use crate::projection_live::AwareState;
        let state = self.projection.state(id);
        let colour = if state.warning(id).is_some() { WARN } else { TEXT_2 };
        ui.label(RichText::new(state.line()).font(caption()).color(colour));
        let aligned = !matches!(state, AwareState::NotAligned | AwareState::Off);
        let label = if matches!(state, AwareState::NeedsLight) {
            "Learn how the projection looks…"
        } else {
            "Learn the projection again…"
        };
        let hover = "The projector shows black, white and colours for about 3 s while the camera learns how the \
                     projection looks (keep people out of the picture)";
        let learning = matches!(state, AwareState::Learning);
        if aligned && ui.add_enabled(!learning, egui::Button::new(label)).on_hover_text(hover).clicked() {
            match self.start_light_learn(id, m.camera.clone()) {
                Ok(_) => self.ui.chip_popover = None,
                Err(e) => self.st.status = e,
            }
        }
    }

    /// "Hold people for": how long someone the camera loses is still covered (every camera).
    fn hold_people_row(&mut self, ui: &mut egui::Ui) {
        let (lo, hi) = lumencast_core::people_hold::HOLD_RANGE;
        let mut hold = self.st.project.people.hold_s;
        widgets::slider_row(ui, "Hold people for", egui::Slider::new(&mut hold, lo..=hi).suffix(" s"))
            .on_hover_text("Someone the camera loses for a moment is still covered and followed where they were heading, for this long (every camera)");
        if hold != self.st.project.people.hold_s {
            self.st.checkpoint_gesture(ui.input(|i| i.pointer.any_down()));
            self.st.project.people.hold_s = hold;
        }
    }

    fn mask_settings(&mut self, ui: &mut egui::Ui, id: u32, m: &mut PeopleMask) {
        let mut cameras: Vec<Option<String>> = vec![None];
        cameras.extend(self.cameras.device_names().into_iter().map(Some));
        if self.st.project.people.sim.enabled {
            cameras.extend(self.st.project.people.sim.cameras.iter().map(|c| Some(c.key())));
        }
        if !cameras.contains(&m.camera) {
            cameras.push(m.camera.clone());
        }
        widgets::labelled(ui, "Camera", |ui| {
            egui::ComboBox::from_id_salt(("pmask-camera", id))
                .width(168.0)
                .selected_text(camera_label(&m.camera))
                .show_ui(ui, |ui| {
                    for c in &cameras {
                        ui.selectable_value(&mut m.camera, c.clone(), camera_label(c));
                    }
                });
        });
        widgets::slider_row(ui, "Grow", egui::Slider::new(&mut m.grow, GROW_RANGE.0..=GROW_RANGE.1).suffix(" px"))
            .on_hover_text("How far past the body the mask reaches (covers the camera's delay when people move)");
        widgets::slider_row(
            ui,
            "Feather",
            egui::Slider::new(&mut m.feather, FEATHER_RANGE.0..=FEATHER_RANGE.1).suffix(" px"),
        )
        .on_hover_text("The soft edge outside Grow");
        let modes = ["Black", "Dim"];
        let i = usize::from(m.mode == MaskMode::Dim);
        let picked =
            ui.push_id(("pmask-mode", id), |ui| widgets::segmented(ui, &modes, Some(i), egui::vec2(72.0, CONTROL_H)));
        if let Some(i) = picked.inner {
            m.mode = if i == 0 { MaskMode::Black } else { MaskMode::Dim };
        }
        if m.mode == MaskMode::Dim {
            widgets::slider_row(ui, "Level", egui::Slider::new(&mut m.level, 0.0..=1.0))
                .on_hover_text("The share of light that still lands on people");
        }
        ui.checkbox(&mut self.pmask.preview, "Show mask")
            .on_hover_text("Tints the mask over the editor's picture and the Cameras panel (never on the projector)");
        let line = match self.pmask.masks.get(&id) {
            Some(live) => live.warning(id).unwrap_or_else(|| live.mask_status(id, std::time::Instant::now())),
            None => "Starting…".into(),
        };
        ui.label(RichText::new(line).font(caption()).color(TEXT_2));
    }
}
