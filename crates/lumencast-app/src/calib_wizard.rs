//! Calibrate projector (Room view): the projector shows 6 to 12 numbered dots on black, laid
//! out clear of its masks; for each one you click where it really lands on the scan (or the
//! practice room). Solving gives the projector's lens and pose (DLT, then Levenberg–Marquardt
//! with priors from its throw ratio and lens shift), shows each dot's error, and moves the
//! projector in the 3D room to where it really is. The dots and the result are saved in the
//! project (`space.projectors`), so a dot can be redone later.
//!
//! Tap mode measures the dots without the mouse: a calibrated camera watches, and a hand held
//! on a wall dot or feet standing on a floor dot (or a printed tag held there) gives the camera
//! ray, which meets the scan (or the practice room, or the floor) where the dot lands.

use eframe::egui::{self, RichText};
use glam::{Vec2, Vec3};
use lumencast_core::space::{
    room_from_world, set_placement_from_pinhole, world_from_room, ProjectorCalibration, Space,
};
use lumencast_core::Project;
use lumencast_render::guides::Guide;

use crate::app::App;
use crate::space_ui::{chime, target_guides, SpaceTool, Target};
use crate::tap_source::{Picture, TapBody, TapSource};
use crate::theme::*;
use crate::widgets;

pub struct ProjectorWizard {
    pub projector: u32,
    /// Dots to lay out at the start.
    pub count: usize,
    pub started: bool,
    /// The dot being measured.
    pub current: usize,
    /// The last solve, or why it failed (true: an error).
    pub message: Option<(bool, String)>,
    /// Tap mode: the calibrated camera that watches, and what it looks for.
    pub tap: Option<ProjectorTap>,
}

/// Tap mode of the projector wizard.
pub struct ProjectorTap {
    pub camera: String,
    pub source: TapSource,
}

impl ProjectorWizard {
    /// Picks up a calibration already started for `projector`.
    pub fn new(project: &Project, projector: u32) -> Self {
        let existing = project.space.projector(projector).filter(|c| !c.dots.is_empty());
        Self {
            projector,
            count: existing.map_or(8, |c| c.dots.len().clamp(6, 12)),
            started: existing.is_some(),
            current: existing.and_then(|c| c.dots.iter().position(|d| d.room.is_none())).unwrap_or(0),
            message: None,
            tap: None,
        }
    }
}

impl App {
    pub(crate) fn projector_window(&mut self, ui: &mut egui::Ui, w: &mut ProjectorWizard) -> bool {
        let Some(p) = self.st.project.projector(w.projector).cloned() else { return false };
        if !w.started {
            ui.label(
                RichText::new(format!(
                    "P{} shows numbered dots (on the real projector, and in this view where it thinks they land). \
                     For each dot, click where it really lands on the scan; orbit and zoom to find it. Put a few \
                     dots on the floor or on a box: dots that are all on one wall measure where the projector is, \
                     but not its lens.",
                    p.id
                ))
                .color(TEXT_1),
            );
            widgets::slider_row(ui, "Dots", egui::Slider::new(&mut w.count, 6..=12));
            if widgets::primary_button(ui, egui::vec2(120.0, CONTROL_H), "Show the dots").clicked() {
                self.st.checkpoint();
                self.st.project.space.projectors.retain(|c| c.projector != p.id);
                self.st.project.space.projectors.push(ProjectorCalibration::start(&p, w.count));
                (w.started, w.current, w.message) = (true, 0, None);
            }
            return true;
        }
        let Some(cal) = self.st.project.space.projector(w.projector).cloned() else {
            w.started = false;
            return true;
        };
        let instruction = match cal.dots.get(w.current) {
            Some(_) => format!("Click dot {} where it lands in the room.", w.current + 1),
            None if cal.measured() >= 6 => "Every dot is measured. Redo any dot that looks wrong.".into(),
            None => "Redo a dot, or start over.".into(),
        };
        ui.label(RichText::new(instruction).color(TEXT_1));
        let errors = cal.dot_errors_px();
        let mut sorted: Vec<f32> = errors.iter().flatten().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
        egui::Grid::new("projector-dots").num_columns(4).spacing([GAP_12, GAP_4]).show(ui, |ui| {
            for (i, d) in cal.dots.iter().enumerate() {
                let color = if i == w.current { ACCENT } else { TEXT_1 };
                ui.label(RichText::new(format!("{}", i + 1)).font(mono()).color(color));
                let at = d.room.map_or("—".to_string(), |r| format!("{:.2} {:.2} {:.2}", r.x, r.y, r.z));
                ui.label(RichText::new(at).font(mono()).color(TEXT_2));
                match errors.get(i).copied().flatten() {
                    Some(e) => {
                        let bad = e > (3.0 * median).max(6.0);
                        let text = RichText::new(format!("{e:.1} px")).font(mono());
                        ui.label(if bad { text.color(DANGER) } else { text.color(TEXT_2) }).on_hover_text(if bad {
                            "Much worse than the others: redo this dot"
                        } else {
                            "Reprojection error"
                        });
                    }
                    None => {
                        ui.label("");
                    }
                }
                if ui.small_button(if d.room.is_some() { "Redo" } else { "Measure" }).clicked() {
                    w.current = i;
                }
                ui.end_row();
            }
        });
        self.projector_tap_ui(ui, w);
        ui.horizontal(|ui| {
            if ui.add_enabled(cal.measured() >= 6, egui::Button::new("Solve")).clicked() {
                self.solve_projector(w);
            }
            if ui.button("Start over").clicked() {
                w.started = false;
            }
        });
        if let Some((error, text)) = &w.message {
            ui.label(RichText::new(text).small().color(if *error { DANGER } else { TEXT_2 }));
        }
        true
    }

    /// Tap mode: pick the camera that watches and what it looks for.
    fn projector_tap_ui(&mut self, ui: &mut egui::Ui, w: &mut ProjectorWizard) {
        let cameras: Vec<String> =
            self.st.project.space.cameras.iter().filter(|c| c.is_calibrated()).map(|c| c.camera.clone()).collect();
        egui::CollapsingHeader::new("Tap mode (a calibrated camera watches)").default_open(w.tap.is_some()).show(ui, |ui| {
            if cameras.is_empty() {
                ui.label(
                    RichText::new("Calibrate a camera first (Cameras list): then touch each dot, or stand on it, instead of clicking it.")
                        .small()
                        .color(TEXT_2),
                );
                return;
            }
            let mut on = w.tap.is_some();
            if ui.checkbox(&mut on, "Measure dots by touching them").changed() {
                w.tap = on.then(|| {
                    let mut source = TapSource::new(TapBody::Hand);
                    source.use_pose = true;
                    ProjectorTap { camera: cameras[0].clone(), source }
                });
            }
            let Some(tap) = &mut w.tap else { return };
            if cameras.len() > 1 {
                egui::ComboBox::from_id_salt("tap-camera").selected_text(tap.camera.clone()).show_ui(ui, |ui| {
                    for c in &cameras {
                        ui.selectable_value(&mut tap.camera, c.clone(), c);
                    }
                });
            }
            tap.source.ui(ui, self.now, true);
            ui.horizontal(|ui| {
                if ui.button("Capture now  Space").clicked() {
                    self.space.capture_requested = true;
                }
            });
        });
    }

    /// Once a frame in tap mode: a held-still hand, feet or tag measures the current dot.
    pub(crate) fn projector_tick(&mut self, w: &mut ProjectorWizard) {
        if self.space.capture_requested {
            self.space.capture_requested = false;
            let seen = w.tap.as_ref().and_then(|t| t.source.capture_now());
            match seen {
                Some(uv) => self.projector_tap(w, uv),
                None => self.st.status = "Nothing seen to capture: no hand, feet or tag in the camera picture".into(),
            }
        }
        let Some(tap) = &mut w.tap else { return };
        tap.source.share(self.pipeline_pose(&tap.camera));
        let pic = self.cameras.frame(Some(&tap.camera)).map(|f| Picture {
            width: f.width,
            height: f.height,
            rgba: f.rgba.clone(),
            counter: f.counter,
        });
        if let Some(uv) = tap.source.tick(pic.as_ref(), self.now) {
            self.projector_tap(w, uv);
        }
    }

    /// Space in tap mode: take what the camera sees right now.
    pub(crate) fn projector_capture_now(&mut self) {
        if matches!(&self.space.tool, Some(SpaceTool::Projector(w)) if w.tap.is_some()) {
            self.space.capture_requested = true;
        }
    }

    /// A tap at `uv` in the tap camera's picture: the current dot lands where its ray meets the
    /// room.
    fn projector_tap(&mut self, w: &mut ProjectorWizard, uv: Vec2) {
        let Some(camera) = w.tap.as_ref().map(|t| t.camera.clone()) else { return };
        match self.tap_room_point(&camera, uv) {
            Some(room) => self.projector_pick(w, world_from_room(room)),
            None => self.st.status = "That tap does not land in the room: check the camera's calibration".into(),
        }
    }

    /// Where the camera ray through `uv` meets the scan (or the practice room); for a camera
    /// calibrated on the floor only, the floor point.
    pub(crate) fn tap_room_point(&self, camera: &str, uv: Vec2) -> Option<Vec3> {
        let cal = self.st.project.space.camera(camera)?;
        let hit = cal.ray(uv).and_then(|r| self.engine.playground.hit(world_from_room(r.origin), r.dir));
        hit.map(room_from_world).or_else(|| cal.floor_point(uv))
    }

    /// A click in the room: where the current dot lands.
    pub(crate) fn projector_pick(&mut self, w: &mut ProjectorWizard, world: Vec3) {
        let n = self.st.project.space.projector(w.projector).map_or(0, |c| c.dots.len());
        if w.current >= n {
            return;
        }
        self.st.checkpoint();
        let Some(cal) = self.st.project.space.projector_mut(w.projector) else { return };
        cal.dots[w.current].room = Some(room_from_world(world));
        chime();
        let next = (w.current + 1..n).chain(0..w.current).find(|i| cal.dots[*i].room.is_none());
        w.current = next.unwrap_or(n);
        if next.is_none() && cal.measured() >= 6 {
            self.solve_projector(w);
        }
    }

    /// Solves the lens and pose and moves the projector there; anchored surfaces follow.
    fn solve_projector(&mut self, w: &mut ProjectorWizard) {
        let Some(p) = self.st.project.projector(w.projector).cloned() else { return };
        let Some(mut cal) = self.st.project.space.projector(w.projector).cloned() else { return };
        match cal.solve(&p.placement) {
            Ok(s) => {
                self.st.checkpoint();
                let pose = cal.pose.expect("solved");
                if let Some(target) = self.st.project.projector_mut(p.id) {
                    set_placement_from_pinhole(&mut target.placement, &cal.intrinsics, &pose);
                }
                let pl = self.st.project.projector(p.id).map(|q| q.placement.clone()).unwrap_or_default();
                if let Some(c) = self.st.project.space.projector_mut(p.id) {
                    *c = cal;
                }
                let moved = Space::sync_anchors(&mut self.st.project);
                let mut text = format!(
                    "{:.1} px rms over {} dots. P{} is at {:.2} {:.2} {:.2} m (±{:.0} cm), throw ratio {:.2}, lens shift {:.2}.",
                    s.rms_px,
                    s.residuals_px.len(),
                    p.id,
                    pose.position.x,
                    pose.position.y,
                    pose.position.z,
                    (s.position_sigma_m * 100.0).max(0.1),
                    pl.throw_ratio,
                    pl.lens_shift_v
                );
                if s.unknowns != lumencast_core::calib::Unknowns::Lens {
                    text.push_str(" Every dot is on one plane, so the lens shift comes from the placement.");
                } else if s.focal_sigma_rel > 0.03 {
                    text.push_str(" The lens is only roughly measured: add dots further off the wall.");
                }
                if !moved.is_empty() {
                    text.push_str(&format!(" {} surface(s) drawn on the scan follow.", moved.len()));
                }
                self.st.status = format!("P{} calibrated: {:.1} px rms", p.id, s.rms_px);
                w.message = Some((false, text));
            }
            Err(e) => w.message = Some((true, e.to_string())),
        }
    }

    /// The dots on black, the one being measured ringed.
    pub(crate) fn projector_pattern(&self, w: &ProjectorWizard) -> Option<(u32, Vec<Guide>)> {
        let cal = self.st.project.space.projector(w.projector).filter(|_| w.started)?;
        let targets: Vec<Target> = cal
            .dots
            .iter()
            .enumerate()
            .map(|(i, d)| Target {
                at: d.image,
                label: format!("{}", i + 1),
                current: i == w.current,
                done: d.room.is_some(),
            })
            .collect();
        Some((w.projector, target_guides(&targets, true)))
    }
}
