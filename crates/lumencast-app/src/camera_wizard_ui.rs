//! The camera calibration window: the live (or frozen) picture with what was clicked on it,
//! the three methods' controls, tap mode, and the live check's room lines drawn into the
//! picture. The state and the maths are in `camera_wizard`.

use eframe::egui::{self, Align2, Pos2, RichText, Sense, Stroke};
use glam::{DVec3, Vec2, Vec3};
use lumencast_core::space::CameraCalibration;

use crate::app::App;
use crate::camera_wizard::{CameraWizard, Method, Picture};
use crate::cameras::CameraState;
use crate::tap_source::TapBody;
use crate::theme::*;

impl App {
    /// The camera picture with what was clicked on it; returns a click (as the camera sees it).
    fn picture_ui(&mut self, ui: &mut egui::Ui, w: &mut CameraWizard, pic: Option<&Picture>) -> Option<Vec2> {
        let aspect = pic.map_or(16.0 / 9.0, |p| p.width as f32 / p.height.max(1) as f32);
        let size = egui::vec2(ui.available_width(), ui.available_width() / aspect);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, RADIUS_CONTROL, BG_0);
        let flip = |uv: Vec2| if w.mirror { Vec2::new(1.0 - uv.x, uv.y) } else { uv };
        let to_screen = |uv: Vec2| {
            let d = flip(uv);
            rect.min + egui::vec2(d.x * rect.width(), d.y * rect.height())
        };
        match pic {
            Some(p) => {
                let image = egui::ColorImage::from_rgba_unmultiplied([p.width as usize, p.height as usize], &p.rgba);
                let fresh = w.texture.as_ref().is_none_or(|(_, c)| *c != p.counter);
                if fresh {
                    match &mut w.texture {
                        Some((t, c)) => {
                            t.set(image, egui::TextureOptions::LINEAR);
                            *c = p.counter;
                        }
                        None => {
                            w.texture = Some((
                                ui.ctx().load_texture("calibration-camera", image, egui::TextureOptions::LINEAR),
                                p.counter,
                            ))
                        }
                    }
                }
                if let Some((t, _)) = &w.texture {
                    let uv = if w.mirror {
                        egui::Rect::from_min_max(egui::pos2(1.0, 0.0), egui::pos2(0.0, 1.0))
                    } else {
                        crate::textures::uv01()
                    };
                    painter.image(t.id(), rect, uv, egui::Color32::WHITE);
                }
            }
            None => {
                let text = match self.cameras.state(Some(&w.camera)) {
                    CameraState::NeedsAccess => "Lumencast may not use the camera yet: press Allow camera",
                    CameraState::AccessOff => {
                        "Camera access is off for Lumencast (System Settings → Privacy & Security → Camera)"
                    }
                    CameraState::NotFound => "This camera is not connected",
                    _ => "Waiting for the camera…",
                };
                painter.text(rect.center(), Align2::CENTER_CENTER, text, body(), TEXT_2);
            }
        }
        let cal = self.st.project.space.camera(&w.camera).cloned();
        if let Some(cal) = cal.as_ref().filter(|c| w.check && c.is_calibrated()) {
            // The calibration lives in the tracking picture; this one is as the camera delivers it.
            draw_room_lines(&painter, cal, self.st.project.space.wall_size, &|uv| to_screen(w.tracking(uv)));
        }
        let dot = |at: Vec2, label: &str, hot: bool| {
            let s = to_screen(at);
            painter.circle_filled(s, if hot { 6.0 } else { 4.5 }, if hot { ACCENT } else { OUTLINE });
            painter.circle_stroke(s, 6.0, Stroke::new(1.5, OUTLINE_HALO));
            painter.text(s + egui::vec2(8.0, -6.0), Align2::LEFT_BOTTOM, label, mono(), OUTLINE);
        };
        match w.method {
            Method::Floor => {
                for (i, m) in w.marks.iter().enumerate() {
                    if let Some(at) = m.1 {
                        dot(at, &format!("{}", i + 1), false);
                    }
                }
            }
            Method::Match | Method::Dots => {
                for (i, p) in w.pairs.iter().enumerate() {
                    dot(p.image, &format!("{}", i + 1), false);
                }
                if let Some(at) = w.pending {
                    dot(at, "?", true);
                }
            }
        }
        if w.frozen.is_some() {
            painter.text(
                rect.left_top() + egui::vec2(8.0, 8.0),
                Align2::LEFT_TOP,
                "FROZEN: click the hand or foot",
                mono(),
                ACCENT,
            );
        }
        if let Some(t) = w.countdown {
            let left = (t - self.now).max(0.0);
            painter.text(rect.center(), Align2::CENTER_CENTER, format!("{left:.1}"), display(), ACCENT);
        }
        let click = resp.interact_pointer_pos().filter(|_| resp.clicked())?;
        let d = Vec2::new((click.x - rect.left()) / rect.width(), (click.y - rect.top()) / rect.height());
        Some(flip(d))
    }

    pub(crate) fn camera_window(&mut self, ui: &mut egui::Ui, w: &mut CameraWizard) -> bool {
        let pic = w.frozen.clone().or_else(|| self.wizard_picture(w));
        if matches!(self.cameras.state(Some(&w.camera)), CameraState::NeedsAccess)
            && w.test_picture.is_none()
            && ui.button("Allow camera").clicked()
        {
            self.cameras.request_access();
        }
        if let Some(uv) = self.picture_ui(ui, w, pic.as_ref()) {
            if w.check {
                let cal = self.st.project.space.camera(&w.camera).cloned();
                self.space.check_marker = cal.and_then(|c| c.floor_point(w.tracking(uv)));
            } else {
                w.mark(uv);
                w.frozen = None;
            }
        }
        ui.horizontal(|ui| {
            let size = pic.as_ref().map(|p| (p.width, p.height));
            if ui.add_enabled(size.is_some(), egui::Button::new("Solve")).clicked() {
                self.solve_camera(w, size.expect("enabled"));
            }
            ui.checkbox(&mut w.mirror, "Mirror the picture")
                .on_hover_text("Only how it is shown; points are kept as the camera sees");
            ui.checkbox(&mut w.check, "Live check");
        });
        if let Some((error, text)) = &w.message {
            ui.label(RichText::new(text).small().color(if *error { DANGER } else { TEXT_2 }));
        }
        if w.check {
            ui.label(RichText::new(
                "Stand in the space and click your feet in the picture: every projector marks that spot. If the marker \
                 sits under your feet (and the grid lies on the floor), you're calibrated.",
            ).small().color(TEXT_2));
        }
        let labels = ["Floor (4 marks)", "Match to the scan", "Projected dots"];
        let current = [Method::Floor, Method::Match, Method::Dots].iter().position(|m| *m == w.method);
        if let Some(i) =
            crate::widgets::segmented(ui, &labels, current, egui::vec2(ui.available_width() / 3.0, CONTROL_H_SMALL))
        {
            w.method = [Method::Floor, Method::Match, Method::Dots][i];
            w.pending = None;
            w.tap.body = if w.method == Method::Floor { TapBody::Feet } else { TapBody::Hand };
        }
        match w.method {
            Method::Floor => self.floor_section(ui, w),
            Method::Match => {
                let text = match w.pending {
                    None => "Click a sharp feature in the picture (a corner, an outlet, a poster's corner)…",
                    Some(_) => "…now click the same feature in the room view.",
                };
                ui.label(RichText::new(text).color(TEXT_1));
                ui.label(
                    RichText::new(format!("{} pairs; 6 or more, spread out, not all on one wall.", w.pairs.len()))
                        .small()
                        .color(TEXT_2),
                );
                if ui.add_enabled(!w.pairs.is_empty(), egui::Button::new("Remove the last pair")).clicked() {
                    w.pairs.pop();
                }
            }
            Method::Dots => match &w.auto {
                Some(a) => {
                    ui.label(
                        RichText::new(format!("Dot {} of {}, {} found", a.i + 1, a.targets.len(), a.found.len()))
                            .color(TEXT_1),
                    );
                    if ui.button("Stop").clicked() {
                        w.auto = None;
                    }
                }
                None => {
                    ui.label(RichText::new(
                            "A calibrated projector shows dots one at a time; the camera finds each one. Dim the room, \
                             point the camera at the projection and keep everyone out of the picture.",
                        ).small().color(TEXT_2));
                    if ui.button("Start").clicked() {
                        self.start_auto_dots(w);
                    }
                }
            },
        }
        if w.method != Method::Dots {
            self.tap_section(ui, w);
        }
        true
    }

    fn floor_section(&mut self, ui: &mut egui::Ui, w: &mut CameraWizard) {
        egui::CollapsingHeader::new("Where to put the laptop").default_open(false).show(ui, |ui| {
            ui.label(RichText::new(
                "At the side of the space on a table or shelf, 1 to 1.5 m up, the screen tilted back so the camera \
                 looks down across the floor where people will stand (not into the projector). From 3 m away a \
                 laptop camera sees about 4 m of floor. Keep it still afterwards; if it moves, calibrate again.",
            ).small().color(TEXT_2));
        });
        ui.label(RichText::new(
            "Tape marks on the floor (a 2 × 2 m square is fine), measure each from the main wall's bottom-left corner \
             (x along the wall, z out of it), type them in, then click each mark in the picture.",
        ).small().color(TEXT_2));
        egui::Grid::new("floor-marks").num_columns(4).spacing([GAP_8, GAP_4]).show(ui, |ui| {
            for (i, m) in w.marks.iter_mut().enumerate() {
                ui.label(RichText::new(format!("{}", i + 1)).font(mono()).color(if i == w.current {
                    ACCENT
                } else {
                    TEXT_1
                }));
                ui.add(egui::DragValue::new(&mut m.0.x).speed(0.01).range(-50.0..=50.0).prefix("x ").suffix(" m"));
                ui.add(egui::DragValue::new(&mut m.0.y).speed(0.01).range(-50.0..=50.0).prefix("z ").suffix(" m"));
                if ui.small_button(if m.1.is_some() { "Redo" } else { "Click it" }).clicked() {
                    w.current = i;
                }
                ui.end_row();
            }
        });
        ui.horizontal(|ui| {
            if ui.small_button("Add a mark").clicked() {
                w.marks.push((Vec2::new(1.5, 2.0), None));
                w.current = w.marks.len() - 1;
            }
            if w.marks.len() > 4 && ui.small_button("Remove the last").clicked() {
                w.marks.pop();
            }
            let mut on = w.show_marks_on.is_some();
            if ui.checkbox(&mut on, "Projector shows the marks").changed() {
                w.show_marks_on = on.then_some(self.st.projector);
            }
        });
    }

    fn tap_section(&mut self, ui: &mut egui::Ui, w: &mut CameraWizard) {
        ui.horizontal(|ui| {
            let label = if w.countdown.is_some() { "Capturing…" } else { "Capture in 3 s  Space" };
            if ui.add_enabled(w.frozen.is_none() && w.countdown.is_none(), egui::Button::new(label)).clicked() {
                w.countdown = Some(self.now + 3.0);
            }
            if w.frozen.is_some() && ui.button("Live again").clicked() {
                w.frozen = None;
            }
        });
        w.tap.ui(ui, self.now, w.method == Method::Match);
        if w.check && w.tap.tracked().is_some() {
            ui.label(
                RichText::new("The marker follows the feet of the person nearest the camera.").small().color(TEXT_2),
            );
        }
    }
}

/// The room's floor grid (every 0.5 m) and main wall drawn into the camera picture (also the
/// Cameras panel's grid overlay).
pub(crate) fn draw_room_lines(
    painter: &egui::Painter,
    cal: &CameraCalibration,
    wall: Option<Vec2>,
    to_screen: &dyn Fn(Vec2) -> Pos2,
) {
    let on_floor = |x: f32, z: f32| {
        cal.project_floor(Vec3::new(x, 0.0, z)).map(|uv| if cal.mirrored { Vec2::new(1.0 - uv.x, uv.y) } else { uv })
    };
    let inside = |uv: Vec2| (-0.2..=1.2).contains(&uv.x) && (-0.2..=1.2).contains(&uv.y);
    let stroke = Stroke::new(1.0, OUTLINE.gamma_multiply(0.8));
    let seg = |a: Option<Vec2>, b: Option<Vec2>, stroke: Stroke| {
        if let (Some(a), Some(b)) = (a, b) {
            if inside(a) && inside(b) {
                painter.line_segment([to_screen(a), to_screen(b)], stroke);
            }
        }
    };
    for k in 0..=10 {
        let v = k as f32 * 0.5;
        for s in 0..10 {
            let (t0, t1) = (s as f32 * 0.5, (s + 1) as f32 * 0.5);
            seg(on_floor(v - 0.5, t0), on_floor(v - 0.5, t1), stroke);
            seg(on_floor(t0 - 0.5, v), on_floor(t1 - 0.5, v), stroke);
        }
    }
    if let (Some(size), Some(_)) = (wall, cal.pose) {
        let c = [
            DVec3::ZERO,
            DVec3::new(size.x as f64, 0.0, 0.0),
            DVec3::new(size.x as f64, size.y as f64, 0.0),
            DVec3::new(0.0, size.y as f64, 0.0),
        ];
        let p: Vec<Option<Vec2>> = c.iter().map(|q| cal.project(q.as_vec3())).collect();
        for i in 0..4 {
            seg(p[i], p[(i + 1) % 4], Stroke::new(2.0, ACCENT));
        }
    }
}
