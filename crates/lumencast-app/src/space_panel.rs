//! The scan & calibration panel of the Room view, the open tool's window, what the Room view
//! draws for the tools (axes, the main wall, clicked points) and what the projectors show for
//! them (targets, the live-check marker). The tools' state is in `space_ui`.

use eframe::egui::{self, Align2, Color32, Pos2, RichText, Stroke};
use glam::Vec3;
use lumencast_core::space::{self as sp, room_from_world, world_from_room, ScanRef};
use lumencast_render::guides::Guide;

use crate::actions::Action;
use crate::app::App;
use crate::camera_wizard::CameraWizard;
use crate::space_ui::{AlignStep, AlignWizard, DrawOnScan, SpaceTool, GOLD, WHITE};
use crate::theme::*;
use crate::widgets;

impl App {
    /// The Space section of the Room view's left panel: scan, wall, projector and cameras.
    pub(crate) fn space_panel(&mut self, ui: &mut egui::Ui) {
        widgets::hairline(ui, GAP_12);
        widgets::overline(ui, "Scan & calibration");
        let note = |ui: &mut egui::Ui, text: &str| {
            ui.label(RichText::new(text).small().color(TEXT_2));
        };
        let mut run = None;
        let scan = self.st.project.space.scan.clone();
        match &scan {
            None => {
                note(ui, "Import a LiDAR scan of the venue (GLB, OBJ or PLY, in metres) to calibrate against it.");
                if ui.button("Import scan…").clicked() {
                    run = Some(Action::ImportScan);
                }
            }
            Some(s) => {
                ui.label(RichText::new(lumencast_core::source::file_name(&s.path)).color(TEXT_1));
                let status = &self.engine.playground.scan_status;
                if !status.is_empty() {
                    note(ui, status);
                }
                note(ui, if s.align.is_some() { "Aligned with the room." } else { "Not aligned yet." });
                ui.horizontal(|ui| {
                    if ui.button("Align…").clicked() {
                        run = Some(Action::AlignScan);
                    }
                    if ui.button("Replace…").clicked() {
                        run = Some(Action::ImportScan);
                    }
                    if ui.button("Remove").clicked() {
                        self.st.checkpoint();
                        self.st.project.space.scan = None;
                    }
                });
                let mut show = self.engine.playground.show_scan;
                if widgets::switch_row(ui, &mut show, "Show the scan").changed() {
                    self.engine.playground.show_scan = show;
                }
                widgets::slider_row(
                    ui,
                    "Scan light",
                    egui::Slider::new(&mut self.engine.playground.scan_light, 0.0..=1.5),
                );
                self.scale_row(ui, s);
            }
        }
        if let Some(size) = self.st.project.space.wall_size {
            note(ui, &format!("Main wall: {:.2} m × {:.2} m", size.x, size.y));
        }
        widgets::hairline(ui, GAP_8);
        let pid = self.st.projector;
        let state = match self.st.project.space.projector(pid) {
            Some(c) => match (c.pose, c.error_px) {
                (Some(_), Some(e)) => format!("P{pid} calibrated: {e:.1} px rms over {} dots", c.measured()),
                _ => format!("P{pid}: {} of {} dots measured", c.measured(), c.dots.len()),
            },
            None => format!("P{pid} is not calibrated"),
        };
        note(ui, &state);
        ui.horizontal(|ui| {
            if ui.button(format!("Calibrate P{pid}…")).clicked() {
                run = Some(Action::CalibrateProjector);
            }
            if ui.button("Draw on scan…").clicked() {
                run = Some(Action::DrawOnScan);
            }
        });
        widgets::hairline(ui, GAP_8);
        self.cameras_list(ui);
        if let Some(a) = run {
            self.run_action(ui.ctx(), a);
        }
    }

    /// Scan units: metres unless the file says otherwise.
    fn scale_row(&mut self, ui: &mut egui::Ui, s: &ScanRef) {
        const UNITS: [(&str, f32); 4] = [("m", 1.0), ("cm", 0.01), ("mm", 0.001), ("in", 0.0254)];
        let current = UNITS.iter().position(|(_, f)| (f - s.scale).abs() < 1e-7);
        let labels: Vec<&str> = UNITS.iter().map(|u| u.0).collect();
        let mut scale = s.scale;
        widgets::labelled(ui, "Scan units", |ui| {
            if let Some(i) = widgets::segmented(ui, &labels, current, egui::vec2(40.0, CONTROL_H_SMALL)) {
                scale = UNITS[i].1;
            }
        });
        widgets::labelled(ui, "Scale", |ui| {
            ui.add(egui::DragValue::new(&mut scale).range(0.0001..=100.0).speed(0.001).max_decimals(4))
                .on_hover_text("Scan units to metres: 1 if the scanning app exported metres (iPhone apps do)");
        });
        if (scale - s.scale).abs() > 1e-9 {
            let inside = self.engine.playground.scan().map_or(Vec3::ZERO, |l| l.centre());
            self.st.checkpoint_gesture(ui.input(|i| i.pointer.any_down()));
            if let Some(scan) = self.st.project.space.scan.as_mut() {
                let old = scan.scale;
                scan.scale = scale;
                if scan.align.is_none() {
                    // Not aligned: keep where it stands, only change its size.
                    let m =
                        glam::Mat4::from_cols_array(&scan.transform) * glam::Mat4::from_scale(Vec3::splat(scale / old));
                    scan.transform = m.to_cols_array();
                } else {
                    scan.update_transform(inside);
                }
            }
        }
    }

    /// The Cameras list: every connected camera and every calibrated one, how it is calibrated,
    /// and its buttons.
    fn cameras_list(&mut self, ui: &mut egui::Ui) {
        if self.space.names_read_at.is_none_or(|t| self.now - t > 2.0) {
            self.space.camera_names = self.cameras.device_names();
            self.space.names_read_at = Some(self.now);
        }
        let mut names = self.space.camera_names.clone();
        for c in &self.st.project.space.cameras {
            if !names.contains(&c.camera) {
                names.push(c.camera.clone());
            }
        }
        ui.label(RichText::new("Cameras").color(TEXT_2));
        if names.is_empty() {
            ui.label(RichText::new("No camera found yet.").small().color(TEXT_3));
        }
        for name in names {
            let cal = self.st.project.space.camera(&name).cloned();
            let state = match &cal {
                Some(c) if c.is_calibrated() => {
                    let how = c.method.map_or("", |m| m.label());
                    let what = if c.pose.is_some() { "pose" } else { "floor only" };
                    format!("{what}, {how}{}", c.error_px.map_or(String::new(), |e| format!(", {e:.1} px")))
                }
                _ => "not calibrated".into(),
            };
            ui.label(RichText::new(&name).color(TEXT_1)).on_hover_text(&state);
            ui.label(RichText::new(state).small().color(TEXT_3));
            ui.horizontal(|ui| {
                if ui.button("Calibrate…").clicked() {
                    self.space.tool = Some(SpaceTool::Camera(Box::new(CameraWizard::new(&self.st.project, &name))));
                }
                if cal.as_ref().is_some_and(|c| c.is_calibrated()) && ui.button("Check").clicked() {
                    let mut w = CameraWizard::new(&self.st.project, &name);
                    w.check = true;
                    self.space.tool = Some(SpaceTool::Camera(Box::new(w)));
                }
                if cal.is_some() && ui.button("Clear").clicked() {
                    self.st.checkpoint();
                    let _ = lumencast_core::Command::ClearCameraCalibration { camera: name.clone() }
                        .apply(&mut self.st.project);
                }
            });
        }
    }

    /// The open tool's window (not in the locked Show view).
    pub(crate) fn space_windows(&mut self, ctx: &egui::Context) {
        if self.st.locked() {
            return;
        }
        let Some(mut tool) = self.space.tool.take() else { return };
        let title = match &tool {
            SpaceTool::Align(_) => "Align the scan".to_string(),
            SpaceTool::Projector(w) => format!("Calibrate P{}", w.projector),
            SpaceTool::Camera(w) => format!("Calibrate camera · {}", w.camera),
            SpaceTool::Draw(_) => "Draw a surface on the scan".to_string(),
            SpaceTool::CameraAlign(w) => format!("Align camera to P{}", w.projector),
        };
        let mut open = true;
        let mut keep = true;
        let width = if matches!(tool, SpaceTool::Camera(_) | SpaceTool::CameraAlign(_)) { 560.0 } else { 360.0 };
        let top = TOP_BAR_H + STRIP_H + HINT_H + GAP_12;
        // Room for the title bar, the window's margins and a gap above the bottom bar.
        const CHROME: f32 = 96.0;
        let max_height = (ctx.content_rect().height() - top - BOTTOM_H - CHROME).max(200.0);
        egui::Window::new(RichText::new(title).font(emphasis()))
            .id(egui::Id::unique("space-tool"))
            .open(&mut open)
            .collapsible(false)
            .auto_sized()
            .anchor(Align2::RIGHT_TOP, egui::vec2(-GAP_12, top))
            .show(ctx, |ui| {
                // Never taller than the space under the bars: the rest scrolls.
                egui::ScrollArea::vertical().max_height(max_height).auto_shrink([true, true]).show(ui, |ui| {
                    ui.set_width(width);
                    keep = match &mut tool {
                        SpaceTool::Align(w) => self.align_window(ui, w),
                        SpaceTool::Projector(w) => self.projector_window(ui, w),
                        SpaceTool::Camera(w) => self.camera_window(ui, w),
                        SpaceTool::Draw(w) => self.draw_window(ui, w),
                        SpaceTool::CameraAlign(w) => self.camera_align_window(ui, w),
                    };
                });
            });
        if open && keep && self.space.tool.is_none() {
            self.space.tool = Some(tool);
        } else if !open || !keep {
            self.space.check_marker = None;
        }
    }

    fn align_window(&mut self, ui: &mut egui::Ui, w: &mut AlignWizard) -> bool {
        ui.label(RichText::new(w.instruction()).color(TEXT_1));
        ui.label(
            RichText::new("Orbit (drag) and zoom (scroll) to see the spots; clicks land exactly on the scan.")
                .small()
                .color(TEXT_2),
        );
        let mut keep = true;
        ui.horizontal(|ui| {
            if ui.add_enabled(!w.floor.is_empty(), egui::Button::new("Undo click")).clicked() {
                if !w.top.is_empty() {
                    w.top.pop();
                } else if !w.wall.is_empty() {
                    w.wall.pop();
                } else {
                    w.floor.pop();
                }
            }
            if w.step() == AlignStep::Top && ui.button("Skip").clicked() {
                w.done = true;
            }
            if w.step() == AlignStep::Done && widgets::primary_button(ui, egui::vec2(90.0, CONTROL_H), "Done").clicked()
            {
                keep = false;
            }
        });
        keep
    }

    fn draw_window(&mut self, ui: &mut egui::Ui, w: &mut DrawOnScan) -> bool {
        let pid = self.st.projector;
        let text = match w.plane {
            None => "1. Click a flat part of the scan: a wall, a box side, a pillar's face.".to_string(),
            Some(_) => format!(
                "2. Click the corners of the surface on that face ({} so far). Four make a quad; more make a \
                 shape. It becomes a surface of P{pid}, mapped from where P{pid} really is.",
                w.points.len()
            ),
        };
        ui.label(RichText::new(text).color(TEXT_1));
        let mut keep = true;
        ui.horizontal(|ui| {
            if ui.add_enabled(w.plane.is_some(), egui::Button::new("Undo")).clicked() && w.points.pop().is_none() {
                w.plane = None;
            }
            let ready = w.points.len() >= 3;
            if ui.add_enabled(ready, egui::Button::new("Finish")).clicked() {
                match self.finish_draw(w) {
                    Ok(id) => {
                        self.st.status = format!("Added S{id} on the scan; it follows P{pid}'s calibration");
                        keep = false;
                    }
                    Err(e) => self.st.status = e,
                }
            }
        });
        keep
    }

    /// What the Room view shows for the tools: the room's axes, the main wall, clicked points,
    /// the point under the mouse and the instruction.
    pub(crate) fn space_room_overlay(&self, ui: &egui::Ui, rect: egui::Rect) {
        let pg = &self.engine.playground;
        let painter = ui.painter_at(rect);
        let screen =
            |w: Vec3| pg.world_to_view(w).map(|uv| rect.min + egui::vec2(uv.x * rect.width(), uv.y * rect.height()));
        let line = |a: Vec3, b: Vec3, stroke: Stroke| {
            if let (Some(p), Some(q)) = (screen(a), screen(b)) {
                painter.line_segment([p, q], stroke);
            }
        };
        let space = &self.st.project.space;
        if space.scan.is_some() || self.space.tool.is_some() {
            let o = world_from_room(Vec3::ZERO);
            for (axis, color, name) in [
                (Vec3::X, Color32::from_rgb(235, 80, 70), "x"),
                (Vec3::Y, Color32::from_rgb(90, 210, 110), "y"),
                (Vec3::Z, Color32::from_rgb(80, 150, 255), "z"),
            ] {
                line(o, o + axis, Stroke::new(3.0, color));
                if let Some(p) = screen(o + axis * 1.08) {
                    painter.text(p, Align2::CENTER_CENTER, name, mono(), color);
                }
            }
            if let Some(size) = space.wall_size {
                let c = [
                    Vec3::ZERO,
                    Vec3::new(size.x, 0.0, 0.0),
                    Vec3::new(size.x, size.y, 0.0),
                    Vec3::new(0.0, size.y, 0.0),
                ]
                .map(world_from_room);
                for i in 0..4 {
                    line(c[i], c[(i + 1) % 4], Stroke::new(1.5, OUTLINE));
                }
            }
        }
        let mut marks: Vec<(Vec3, String)> = Vec::new();
        let to_world = pg.world_from_scan();
        match &self.space.tool {
            Some(SpaceTool::Align(w)) => {
                marks.extend(
                    w.floor
                        .iter()
                        .enumerate()
                        .map(|(i, p)| (to_world.transform_point3(*p), format!("floor {}", i + 1))),
                );
                marks.extend(
                    w.wall.iter().enumerate().map(|(i, p)| (to_world.transform_point3(*p), format!("wall {}", i + 1))),
                );
                marks.extend(w.top.iter().map(|p| (world_from_room(*p), "corner".to_string())));
            }
            Some(SpaceTool::Projector(w)) => {
                if let Some(cal) = space.projector(w.projector) {
                    marks.extend(
                        cal.dots
                            .iter()
                            .enumerate()
                            .filter_map(|(i, d)| Some((world_from_room(d.room?), format!("{}", i + 1)))),
                    );
                }
            }
            Some(SpaceTool::Draw(w)) => {
                marks.extend(w.points.iter().enumerate().map(|(i, p)| (*p, format!("{}", i + 1))));
                let pts: Vec<Pos2> = w.points.iter().filter_map(|p| screen(*p)).collect();
                if pts.len() > 1 {
                    let mut ring = pts.clone();
                    ring.push(pts[0]);
                    painter.add(egui::Shape::line(ring, Stroke::new(STROKE_SELECTION, ACCENT)));
                }
                if let Some((at, n)) = w.plane {
                    line(at, at + n * 0.3, Stroke::new(2.0, ACCENT));
                }
            }
            Some(SpaceTool::Camera(w)) => marks.extend(w.room_marks()),
            Some(SpaceTool::CameraAlign(_)) | None => {}
        }
        for (p, label) in marks {
            if let Some(s) = screen(p) {
                painter.circle_filled(s, 5.0, ACCENT);
                painter.circle_stroke(s, 5.0, Stroke::new(1.5, OUTLINE_HALO));
                painter.text(s + egui::vec2(8.0, -8.0), Align2::LEFT_BOTTOM, label, mono(), OUTLINE);
            }
        }
        if let Some(h) = self.room.hover.filter(|_| self.space.wants_room_pick()) {
            if let Some(s) = screen(h.world) {
                painter.circle_stroke(s, 9.0, Stroke::new(2.0, OUTLINE));
                let r = room_from_world(h.world);
                let text = format!("{:.2}  {:.2}  {:.2} m", r.x, r.y, r.z);
                painter.text(s + egui::vec2(12.0, 12.0), Align2::LEFT_TOP, text, mono(), TEXT_1);
            }
        }
    }

    /// What the projectors show for the open tool: its targets, and the live-check marker.
    pub(crate) fn space_guides(&mut self) {
        if self.st.locked() || self.st.blackout {
            return;
        }
        let scale = self.prefs.guide_size.scale();
        let pattern = match &self.space.tool {
            Some(SpaceTool::Projector(w)) => self.projector_pattern(w),
            Some(SpaceTool::Camera(w)) => self.camera_pattern(w),
            Some(SpaceTool::CameraAlign(w)) => Some((w.projector, w.guides())),
            _ => None,
        };
        if let Some((pid, guides)) = pattern {
            if self.st.project.projector(pid).is_some_and(|p| !p.blackout) {
                self.engine.guides.insert(pid, lumencast_render::guides::GuideSet { guides, scale });
            }
            if matches!(&self.space.tool, Some(SpaceTool::CameraAlign(w)) if w.blacks_out_others()) {
                for p in self.st.project.projectors.iter().filter(|p| p.id != pid) {
                    let black = vec![crate::camera_align::full_fill([0, 0, 0, 255])];
                    self.engine.guides.insert(p.id, lumencast_render::guides::GuideSet { guides: black, scale });
                }
            }
        }
        let Some(marker) = self.space.check_marker else { return };
        for p in self.st.project.projectors.iter().filter(|p| !p.blackout) {
            let (k, pose) = match self.st.project.space.projector(p.id) {
                Some(sp::ProjectorCalibration { intrinsics, pose: Some(pose), .. }) => (*intrinsics, *pose),
                _ => sp::placement_pinhole(&p.placement, p.width, p.height),
            };
            let Some(uv) = k
                .project(pose.to_device(marker))
                .filter(|uv| (0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y))
            else {
                continue;
            };
            let set = self
                .engine
                .guides
                .entry(p.id)
                .or_insert_with(|| lumencast_render::guides::GuideSet { guides: Vec::new(), scale });
            set.guides.push(Guide::Ring { at: uv, radius: 40.0, width: 6.0, color: GOLD, halo: true });
            set.guides.push(Guide::Cross { at: uv, arm: 60.0, color: WHITE });
        }
    }
}
