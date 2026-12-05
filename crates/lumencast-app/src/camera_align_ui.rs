//! The "Align camera to projector" window: the live camera picture (as tracking sees it) with
//! the dots found so far, the progress, the result and Retry / Click 4 corners.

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
        let cam = crate::cameras_panel::camera_label(&w.camera);
        ui.label(
            RichText::new(format!(
                "The projector goes black and shows dots one at a time; {cam} finds them. Keep the camera \
                 still, and keep people out of the projection for these few seconds."
            ))
            .color(TEXT_2),
        );
        ui.add_space(GAP_4);
        if matches!(self.cameras.state(w.camera.as_deref()), CameraState::NeedsAccess)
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
        if let Some(a) = self.st.project.space.alignment(w.projector, w.camera.as_deref()) {
            ui.label(RichText::new(format!("Saved: {}", a.describe())).font(caption()).color(TEXT_2));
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
            if ui.button("Done").clicked() {
                keep = false;
            }
        });
        keep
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
        };
        for (i, p) in points.iter().enumerate() {
            let s = at(*p);
            painter.circle_filled(s, 5.0, ACCENT);
            painter.circle_stroke(s, 6.0, Stroke::new(1.5, OUTLINE_HALO));
            painter.text(s + egui::vec2(8.0, -6.0), Align2::LEFT_BOTTOM, format!("{}", i + 1), mono(), OUTLINE);
        }
        if w.mode == AlignMode::Clicks {
            let text = format!("Click target {} as you see it here", (w.clicks.len() + 1).min(4));
            painter.text(rect.left_top() + egui::vec2(8.0, 8.0), Align2::LEFT_TOP, text, mono(), ACCENT);
        }
        let click = resp.interact_pointer_pos().filter(|_| resp.clicked())?;
        Some(Vec2::new((click.x - rect.left()) / rect.width(), (click.y - rect.top()) / rect.height()))
    }
}
