//! The "Align camera to projector" window: the live camera picture (as tracking sees it) with
//! the dots found so far (or the hands and touches of Touch the dots), the progress, the result
//! and Retry / Click 4 corners / Touch the dots.

use eframe::egui::{self, Align2, RichText, Sense, Stroke};
use glam::Vec2;
use lumencast_core::people_setup::is_hub_camera;

use crate::app::App;
use crate::camera_align::{AlignMode, CameraAlign};
use crate::cameras::CameraState;
use crate::theme::*;

impl App {
    /// The window's contents; false closes it.
    pub(crate) fn camera_align_window(&mut self, ui: &mut egui::Ui, w: &mut CameraAlign) -> bool {
        self.align_camera_picker(ui, w);
        let cam = crate::cameras_panel::camera_label(&w.camera);
        let intro = match w.mode {
            AlignMode::Touch => format!(
                "Touch each numbered target on the wall with your hand and hold still for a second; {cam} \
                 follows your hand. A pink ring on the wall shows where it sees your hand once 4 targets \
                 are touched."
            ),
            AlignMode::Light => format!(
                "The projector shows black, white, red, green, blue and grey for about 3 seconds, while {cam} \
                 learns how the projection looks. Keep people out of the projection and the room's light as \
                 it will be in the show."
            ),
            _ => format!(
                "The projector goes black and shows dots one at a time; {cam} finds them. Keep the camera \
                 still, and keep people out of the projection for these few seconds."
            ),
        };
        ui.label(RichText::new(intro).color(TEXT_2));
        ui.add_space(GAP_4);
        if is_hub_camera(w.camera.as_deref())
            && matches!(self.cameras.state(w.camera.as_deref()), CameraState::NeedsAccess)
            && ui.button("Allow camera").clicked()
        {
            self.cameras.request_access();
        }
        if let Some(uv) = self.align_picture_ui(ui, w) {
            self.camera_align_click(w, uv);
        }
        ui.add_space(GAP_4);
        ui.label(RichText::new(w.progress()).font(emphasis()).color(TEXT_1));
        if let Some((problem, text)) = &w.message {
            ui.label(RichText::new(text).color(if *problem { WARN } else { TEXT_1 }));
        }
        if !w.errors.is_empty() {
            let each: Vec<String> = w.errors.iter().enumerate().map(|(i, e)| format!("{}: {e:.1}", i + 1)).collect();
            ui.label(
                RichText::new(format!("Error per point (px): {}", each.join(" · "))).font(caption()).color(TEXT_2),
            );
        }
        if let Some(a) = self.st.project.space.alignment(w.projector, w.camera.as_deref()) {
            ui.label(RichText::new(format!("Saved: {}", a.describe())).font(caption()).color(TEXT_2));
        }
        if w.mode == AlignMode::Touch {
            return self.touch_buttons(ui, w);
        }
        if w.mode == AlignMode::Light {
            return self.light_buttons(ui, w);
        }
        let mut keep = true;
        ui.horizontal(|ui| {
            let label = if w.found.is_empty() && !w.running && w.message.is_none() { "Start" } else { "Retry" };
            if ui.add_enabled(!w.running, egui::Button::new(label)).clicked() {
                w.start_dots(self.now);
            }
            if w.mode == AlignMode::Dots {
                if ui.button("Click 4 corners instead").on_hover_text("When the dots are not found").clicked() {
                    w.start_clicks();
                }
            } else if ui.button("Undo click").clicked() {
                w.clicks.pop();
            }
            if ui.button("Touch the dots").on_hover_text("Touch projected targets with your hand instead").clicked() {
                let saved = self.st.project.space.alignment(w.projector, w.camera.as_deref()).and_then(|a| a.matrix());
                w.start_touch(9, saved);
            }
            if ui.button("Done").clicked() {
                keep = false;
            }
        });
        self.learn_light_button(ui, w);
        keep
    }

    /// "Learn how the projection looks", once the camera is aligned.
    fn learn_light_button(&mut self, ui: &mut egui::Ui, w: &mut CameraAlign) {
        let aligned =
            lumencast_core::people_mask::alignment_for(&self.st.project.space, w.projector, w.camera.as_deref())
                .is_some_and(|a| a.matrix().is_some());
        let learned = self.projection.model(&self.st.project, w.projector, &w.camera).map(|m| m.describe());
        let label =
            if learned.is_some() { "Learn how the projection looks again" } else { "Learn how the projection looks" };
        let hover = "Shows black, white and colours for about 3 s, so people lit by the projection are still found \
                     (Ignore the projection, under People)";
        if ui.add_enabled(aligned && !w.running, egui::Button::new(label)).on_hover_text(hover).clicked() {
            if let Err(e) = self.start_light_learn(w.projector, w.camera.clone()) {
                w.message = Some((true, e));
            } else {
                w.start_light(self.now);
            }
        }
        if let Some(text) = learned {
            ui.label(RichText::new(format!("Light: {text}")).font(caption()).color(TEXT_2));
        }
    }

    /// Learning the light: learn again, back to the dots, Done.
    fn light_buttons(&mut self, ui: &mut egui::Ui, w: &mut CameraAlign) -> bool {
        let mut keep = true;
        ui.horizontal(|ui| {
            if ui.add_enabled(!w.running, egui::Button::new("Learn again")).clicked() {
                w.start_light(self.now);
            }
            if ui.add_enabled(!w.running, egui::Button::new("Align again")).clicked() {
                w.start_dots(self.now);
            }
            if ui.button("Done").clicked() {
                keep = false;
            }
        });
        if let Some(text) = self.projection.model(&self.st.project, w.projector, &w.camera).map(|m| m.describe()) {
            ui.label(RichText::new(format!("Light: {text}")).font(caption()).color(TEXT_2));
        }
        keep
    }

    /// Touch the dots: Undo last touch, Retry, 4 or 9 targets, back to the dots, Done.
    fn touch_buttons(&mut self, ui: &mut egui::Ui, w: &mut CameraAlign) -> bool {
        ui.label(
            RichText::new(
                "Exact for hands touching the wall, whatever the camera's angle; bodies away from the wall \
                 land only roughly. Hands come from the body keypoints and outline, never from dark areas, \
                 so shadows do not matter.",
            )
            .font(caption())
            .color(TEXT_3),
        );
        let mut keep = true;
        let count = w.touch.as_ref().map_or(9, |t| t.align.targets.len());
        ui.horizontal(|ui| {
            let touched = w.touch.as_ref().is_some_and(|t| !t.align.points.is_empty());
            if ui.add_enabled(touched, egui::Button::new("Undo last touch")).clicked() {
                if let Some(t) = &mut w.touch {
                    t.align.undo();
                }
                w.message = None;
            }
            if ui.button("Retry").clicked() {
                if let Some(t) = &mut w.touch {
                    t.restart();
                }
                w.errors.clear();
                w.message = None;
            }
            let other = if count == 9 { 4 } else { 9 };
            if ui.button(format!("{other} targets")).on_hover_text("4 is quicker; 9 also measures the error").clicked()
            {
                let saved = self.st.project.space.alignment(w.projector, w.camera.as_deref()).and_then(|a| a.matrix());
                w.start_touch(other, saved);
            }
            if ui.button("Use dots instead").clicked() {
                w.start_dots(self.now);
            }
            if ui.button("Done").clicked() {
                keep = false;
            }
        });
        keep
    }

    /// Which camera aligns: the webcam, a phone camera, a network camera... Changing it starts
    /// the same kind of alignment again with the new camera.
    fn align_camera_picker(&mut self, ui: &mut egui::Ui, w: &mut CameraAlign) {
        let choices = self.drawing_camera_choices();
        let mut pick = w.camera.clone();
        ui.add_enabled_ui(!w.running, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Camera").color(TEXT_2));
                egui::ComboBox::from_id_salt(("align-camera-pick", w.projector))
                    .width(220.0)
                    .selected_text(crate::cameras_panel::camera_label(&pick))
                    .show_ui(ui, |ui| {
                        for c in &choices {
                            ui.selectable_value(&mut pick, c.clone(), crate::cameras_panel::camera_label(c));
                        }
                    });
            });
        });
        if pick == w.camera {
            return;
        }
        let touch = w.touch.as_ref().map(|t| t.align.targets.len());
        let saved = self.st.project.space.alignment(w.projector, pick.as_deref()).and_then(|a| a.matrix());
        let mut fresh = CameraAlign::new(w.projector, pick);
        match (w.mode, touch) {
            (AlignMode::Touch, Some(count)) => fresh.start_touch(count, saved),
            (AlignMode::Clicks, _) => fresh.start_clicks(),
            _ => {}
        }
        *w = fresh;
    }

    /// The camera picture, turned as tracking sees it; returns a click there.
    fn align_picture_ui(&mut self, ui: &mut egui::Ui, w: &mut CameraAlign) -> Option<Vec2> {
        let key = w.camera.as_deref();
        let pic = if is_hub_camera(key) { self.cameras.picture(key) } else { self.people.picture(&w.camera).cloned() };
        let aspect = pic.as_ref().map_or(16.0 / 9.0, |p| p.width as f32 / p.height.max(1) as f32);
        let size = egui::vec2(ui.available_width(), ui.available_width() / aspect.clamp(0.5, 3.0));
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, RADIUS_CONTROL, BG_0);
        let mirrored = self.st.project.people.camera(key).mirror;
        match &pic {
            Some(p) => {
                let image = egui::ColorImage::from_rgba_unmultiplied([p.width as usize, p.height as usize], &p.rgba);
                match &mut w.texture {
                    Some((t, c)) if *c != p.counter => {
                        t.set(image, egui::TextureOptions::LINEAR);
                        *c = p.counter;
                    }
                    Some(_) => {}
                    None => {
                        let t = ui.ctx().load_texture("align-camera", image, egui::TextureOptions::LINEAR);
                        w.texture = Some((t, p.counter));
                    }
                }
                if let Some((t, _)) = &w.texture {
                    let uv = if mirrored {
                        egui::Rect::from_min_max(egui::pos2(1.0, 0.0), egui::pos2(0.0, 1.0))
                    } else {
                        crate::textures::uv01()
                    };
                    painter.image(t.id(), rect, uv, egui::Color32::WHITE);
                }
            }
            None => {
                let text = match self.cameras.state(key) {
                    CameraState::NeedsAccess => "Lumencast may not use the camera yet: press Allow camera",
                    CameraState::AccessOff => "Camera access is off (System Settings → Privacy & Security → Camera)",
                    CameraState::NotFound => "This camera is not connected",
                    _ => "Waiting for the camera…",
                };
                painter.text(rect.center(), Align2::CENTER_CENTER, text, body(), TEXT_2);
            }
        }
        let at = |uv: Vec2| rect.min + egui::vec2(uv.x * rect.width(), uv.y * rect.height());
        let points: Vec<Vec2> = match w.mode {
            AlignMode::Dots => w.found.iter().map(|p| p.camera).collect(),
            AlignMode::Clicks => w.clicks.clone(),
            AlignMode::Touch => {
                w.touch.as_ref().map_or_else(Vec::new, |t| t.align.points.iter().map(|p| p.camera).collect())
            }
            AlignMode::Light => Vec::new(),
        };
        for (i, p) in points.iter().enumerate() {
            let s = at(*p);
            painter.circle_filled(s, 5.0, ACCENT);
            painter.circle_stroke(s, 6.0, Stroke::new(1.5, OUTLINE_HALO));
            painter.text(s + egui::vec2(8.0, -6.0), Align2::LEFT_BOTTOM, format!("{}", i + 1), mono(), OUTLINE);
        }
        if let Some(t) = w.touch.as_ref().filter(|_| w.mode == AlignMode::Touch) {
            touch_overlay(&painter, t, at);
        }
        if w.mode == AlignMode::Clicks {
            let text = format!("Click target {} as you see it here", (w.clicks.len() + 1).min(4));
            painter.text(rect.left_top() + egui::vec2(8.0, 8.0), Align2::LEFT_TOP, text, mono(), ACCENT);
        }
        let click = resp.interact_pointer_pos().filter(|_| resp.clicked())?;
        Some(Vec2::new((click.x - rect.left()) / rect.width(), (click.y - rect.top()) / rect.height()))
    }
}

/// Touch the dots over the camera picture: where the targets should be (once a mapping exists)
/// and every hand the camera sees, in the cursor's pink.
fn touch_overlay(painter: &egui::Painter, t: &crate::camera_touch::TouchMode, at: impl Fn(Vec2) -> egui::Pos2) {
    let [r, g, b, _] = crate::camera_touch::HAND;
    let hand = egui::Color32::from_rgb(r, g, b);
    let current = t.align.current();
    for (i, target) in t.align.targets.iter().enumerate() {
        let Some(c) = t.align.to_camera(*target).filter(|c| c.is_finite()) else { continue };
        let colour = if Some(i) == current { WARN } else { TEXT_3 };
        painter.circle_stroke(at(c), 7.0, Stroke::new(1.5, colour));
        painter.text(at(c) + egui::vec2(9.0, 6.0), Align2::LEFT_TOP, format!("{}", i + 1), mono(), colour);
    }
    for h in &t.hands {
        let s = at(h.tip.at);
        painter.circle_stroke(s, 9.0, Stroke::new(3.0, hand));
        painter.circle_stroke(s, 10.5, Stroke::new(1.0, OUTLINE_HALO));
        painter.text(s + egui::vec2(12.0, -8.0), Align2::LEFT_BOTTOM, "hand", mono(), hand);
    }
}
