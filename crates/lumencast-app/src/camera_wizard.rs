//! Calibrate camera (from the Cameras list), three ways:
//!
//! * **Floor (4 marks)**: tape marks (or marks the projector shows) on the floor at measured
//!   positions, clicked in the camera picture: a floor homography, plus a pose with its focal
//!   length estimated when the camera looks down at an angle. The quickest single-webcam setup.
//! * **Match to the scan**: a feature clicked in the picture, then the same feature in the room
//!   view, 6 or more times: PnP with a focal estimate.
//! * **Projected dots**: a calibrated projector shows dots one at a time; each is found in the
//!   picture (difference from a dark frame, blob centre) and its room point is known, so the
//!   camera is solved by PnP. Plain dots and one global solve, nothing else.
//!
//! Tap mode marks a picture point without a mouse at the camera: Space (or Capture) freezes the
//! picture 3 s later (a chime), and you click your hand or foot in it; a printed AprilTag held
//! still on the spot for a second is captured by itself; the people pipeline can feed pose
//! keypoints the same way (`App::feed_tap_points`). The live check draws the room's floor grid
//! and main wall into the picture, and a click on your feet makes every projector mark that spot.

use std::sync::Arc;

use eframe::egui::{self, Align2, Pos2, RichText, Sense, Stroke};
use glam::{DVec2, DVec3, Quat, Vec2, Vec3};
use lumencast_camera::detect::{find_dot, Luma};
use lumencast_camera::tags::{self, TagFinder};
use lumencast_core::calib::{self, LensPrior, Match};
use lumencast_core::space::{
    self as sp, room_from_world, world_from_room, CameraCalibration, CameraMethod, CameraPoint, Intrinsics, Pose,
};
use lumencast_core::tap::DwellSet;
use lumencast_core::Project;
use lumencast_render::guides::Guide;

use crate::app::App;
use crate::cameras::CameraState;
use crate::space_ui::{chime, target_guides, SpaceTool, Target};
use crate::theme::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Floor,
    Match,
    Dots,
}

/// A camera picture (RGBA8, as the camera sees it).
#[derive(Clone)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
    pub counter: u64,
}

impl Picture {
    fn luma(&self) -> Luma {
        Luma::from_rgba(&self.rgba, self.width, self.height)
    }
}

/// The projected-dots sequence in progress.
pub struct AutoDots {
    pub projector: u32,
    /// Each dot: where on the projector image, and where it lands in the room.
    pub targets: Vec<(Vec2, Vec3)>,
    pub i: usize,
    dark: Option<Luma>,
    /// Showing a dot (else the dark frame).
    pub lit: bool,
    since: f64,
    seen: u64,
    pub found: Vec<CameraPoint>,
}

/// How long the projector and camera take to show a new pattern, seconds.
const SETTLE: f64 = 0.45;

pub struct CameraWizard {
    pub camera: String,
    pub method: Method,
    /// Mirror the picture on screen (selfie view); points are always kept as the camera sees.
    pub mirror: bool,
    /// Floor marks (x, z metres) and where each is in the picture.
    pub marks: Vec<(Vec2, Option<Vec2>)>,
    pub current: usize,
    /// The projector that shows the floor marks, if any.
    pub show_marks_on: Option<u32>,
    /// Picture / room pairs (Match to the scan).
    pub pairs: Vec<CameraPoint>,
    /// A picture point clicked, waiting for its room point.
    pub pending: Option<Vec2>,
    pub frozen: Option<Picture>,
    pub countdown: Option<f64>,
    pub use_tag: bool,
    tags: Option<Result<TagFinder, String>>,
    dwell: DwellSet,
    tag_seen: u64,
    pub auto: Option<AutoDots>,
    /// The live check: the room drawn into the picture, clicks mark your feet.
    pub check: bool,
    pub message: Option<(bool, String)>,
    texture: Option<(egui::TextureHandle, u64)>,
    /// A fixed picture instead of the camera (tests and screenshots).
    pub test_picture: Option<Picture>,
}

impl CameraWizard {
    pub fn new(project: &Project, camera: &str) -> Self {
        let cal = project.space.camera(camera);
        let mut marks = vec![
            (Vec2::new(0.5, 1.0), None),
            (Vec2::new(2.5, 1.0), None),
            (Vec2::new(2.5, 3.0), None),
            (Vec2::new(0.5, 3.0), None),
        ];
        let mut pairs = Vec::new();
        let mut method = Method::Floor;
        if let Some(c) = cal {
            match c.method {
                Some(CameraMethod::Floor) => {
                    marks = c.points.iter().map(|p| (Vec2::new(p.room.x, p.room.z), Some(p.image))).collect();
                }
                Some(CameraMethod::MatchScan) => {
                    pairs = c.points.clone();
                    method = Method::Match;
                }
                _ => {}
            }
        }
        let lower = camera.to_ascii_lowercase();
        Self {
            camera: camera.to_string(),
            method,
            mirror: lower.contains("facetime") || lower.contains("built-in") || lower.contains("integrated"),
            current: marks.iter().position(|m| m.1.is_none()).unwrap_or(0),
            marks,
            show_marks_on: None,
            pairs,
            pending: None,
            frozen: None,
            countdown: None,
            use_tag: false,
            tags: None,
            dwell: DwellSet::default(),
            tag_seen: 0,
            auto: None,
            check: false,
            message: None,
            texture: None,
            test_picture: None,
        }
    }

    /// True while a picture point waits for its room point (Match to the scan).
    pub fn wants_room_point(&self) -> bool {
        self.method == Method::Match && self.pending.is_some() && !self.check
    }

    /// Points to show in the room view: matched room points and floor marks.
    pub fn room_marks(&self) -> Vec<(Vec3, String)> {
        let mut out: Vec<(Vec3, String)> =
            self.pairs.iter().enumerate().map(|(i, p)| (world_from_room(p.room), format!("{}", i + 1))).collect();
        if self.method == Method::Floor {
            out.extend(
                self.marks
                    .iter()
                    .enumerate()
                    .map(|(i, m)| (world_from_room(Vec3::new(m.0.x, 0.0, m.0.y)), format!("mark {}", i + 1))),
            );
        }
        out
    }

    /// Records a picture point for what is being measured now (a click, a tap or a tag).
    fn mark(&mut self, uv: Vec2) {
        match self.method {
            Method::Floor => {
                if let Some(m) = self.marks.get_mut(self.current) {
                    m.1 = Some(uv);
                }
                let n = self.marks.len();
                self.current =
                    (self.current + 1..n).chain(0..self.current).find(|i| self.marks[*i].1.is_none()).unwrap_or(n);
            }
            Method::Match => self.pending = Some(uv),
            Method::Dots => {}
        }
        chime();
    }
}

fn pose_of(s: &calib::Solution) -> Pose {
    Pose { rotation: Quat::from_mat3(&s.rotation.as_mat3()).normalize(), position: s.position.as_vec3() }
}

impl App {
    fn wizard_picture(&self, w: &CameraWizard) -> Option<Picture> {
        if let Some(p) = &w.test_picture {
            return Some(p.clone());
        }
        let f = self.cameras.frame(Some(&w.camera))?;
        Some(Picture { width: f.width, height: f.height, rgba: f.rgba.clone(), counter: f.counter })
    }

    /// Space / Capture: freeze the picture 3 s from now.
    pub(crate) fn capture_tap(&mut self) {
        let now = self.now;
        if let Some(SpaceTool::Camera(w)) = &mut self.space.tool {
            if w.frozen.is_none() && w.countdown.is_none() {
                w.countdown = Some(now + 3.0);
                self.st.status = "Capturing in 3 s: touch or stand on the spot".into();
            }
        }
    }

    /// For the people pipeline: candidate points this frame in the calibrating camera's picture
    /// (normalised, as the camera sees it), keyed by person and joint (a raised wrist, the
    /// feet). One held still for a second is captured as a tap.
    #[allow(dead_code)]
    pub(crate) fn feed_tap_points(&mut self, points: &[(u64, Vec2)]) {
        let now = self.now;
        if let Some(SpaceTool::Camera(w)) = &mut self.space.tool {
            if let Some(uv) = w.dwell.update(points, now) {
                w.mark(uv);
            }
        }
    }

    /// Once a frame: the countdown, the tag watcher and the projected-dots sequence.
    pub(crate) fn camera_tick(&mut self, w: &mut CameraWizard) {
        let pic = self.wizard_picture(w);
        if let (Some(t), Some(p)) = (w.countdown, &pic) {
            if self.now >= t {
                w.countdown = None;
                w.frozen = Some(p.clone());
                chime();
                self.st.status = "Picture frozen: click your hand or foot in it".into();
            }
        }
        if let (true, Some(p)) = (w.use_tag && w.frozen.is_none(), &pic) {
            let finder = w.tags.get_or_insert_with(TagFinder::new);
            if let (Ok(finder), true) = (finder, p.counter != w.tag_seen) {
                w.tag_seen = p.counter;
                let found: Vec<(u64, Vec2)> =
                    finder.find(&p.luma()).iter().map(|t| (t.id as u64, Vec2::new(t.centre.0, t.centre.1))).collect();
                if let Some(uv) = w.dwell.update(&found, self.now) {
                    w.mark(uv);
                }
            }
        }
        let Some(a) = &mut w.auto else { return };
        let Some(p) = pic.filter(|p| p.counter != a.seen && self.now - a.since >= SETTLE) else { return };
        a.seen = p.counter;
        a.since = self.now;
        if !a.lit {
            a.dark = Some(p.luma());
            a.lit = true;
            return;
        }
        if let (Some(dark), Some(target)) = (&a.dark, a.targets.get(a.i)) {
            if let Ok(b) = find_dot(dark, &p.luma()) {
                a.found.push(CameraPoint { image: Vec2::new(b.centre.0, b.centre.1), room: target.1 });
            }
        }
        a.i += 1;
        // A fresh dark frame every few dots, in case the light in the room changes.
        a.lit = a.i % 6 != 0;
        if a.i >= a.targets.len() {
            let auto = w.auto.take().expect("running");
            let n = auto.targets.len();
            w.pairs = auto.found;
            w.message = Some((false, format!("Found {} of {n} dots in the picture.", w.pairs.len())));
            if w.pairs.len() >= 6 {
                self.solve_camera(w, (p.width, p.height));
            }
        }
    }

    /// Starts the projected-dots sequence on the first calibrated projector.
    fn start_auto_dots(&mut self, w: &mut CameraWizard) {
        let Some(cal) = self.st.project.space.projectors.iter().find(|c| c.pose.is_some()).cloned() else {
            w.message =
                Some((true, "Calibrate a projector first: the camera needs to know where its dots land.".into()));
            return;
        };
        let pose = cal.pose.expect("filtered");
        let masks: Vec<_> = self
            .st
            .project
            .projector(cal.projector)
            .map_or(Vec::new(), |p| p.surfaces.iter().filter(|s| s.is_mask()).map(|s| s.shape.clone()).collect());
        let mut targets = Vec::new();
        for j in 0..4 {
            for i in 0..6 {
                let uv = Vec2::new(0.1 + 0.8 * i as f32 / 5.0, 0.12 + 0.76 * j as f32 / 3.0);
                if masks.iter().any(|m| m.contains(uv)) {
                    continue;
                }
                let dir = (pose.rotation * cal.intrinsics.unproject(uv)).normalize();
                if let Some(hit) = self.engine.playground.hit(world_from_room(pose.position), dir) {
                    targets.push((uv, room_from_world(hit)));
                }
            }
        }
        if targets.len() < 6 {
            w.message = Some((true, "Too few dots land in the room; check the projector's calibration.".into()));
            return;
        }
        w.auto = Some(AutoDots {
            projector: cal.projector,
            targets,
            i: 0,
            dark: None,
            lit: false,
            since: self.now,
            seen: 0,
            found: Vec::new(),
        });
        w.message = None;
    }

    /// A room point for the picture point waiting (Match to the scan).
    pub(crate) fn camera_room_pick(&mut self, w: &mut CameraWizard, world: Vec3) {
        if let Some(image) = w.pending.take() {
            w.pairs.push(CameraPoint { image, room: room_from_world(world) });
            chime();
        }
    }

    /// Solves the camera from what was measured and saves it in the project.
    fn solve_camera(&mut self, w: &mut CameraWizard, size: (u32, u32)) {
        let existing = self.st.project.space.camera(&w.camera).cloned();
        let mut cal = existing.unwrap_or_else(|| CameraCalibration::new(&w.camera, size.0, size.1));
        cal.intrinsics = Intrinsics::from_hfov(size.0, size.1, sp::DEFAULT_CAMERA_HFOV);
        let px = |uv: Vec2| DVec2::new(uv.x as f64 * size.0 as f64, uv.y as f64 * size.1 as f64);
        let prior = LensPrior::camera(size, sp::DEFAULT_CAMERA_HFOV as f64);
        let result = match w.method {
            Method::Floor => {
                let done: Vec<(Vec2, Vec2)> = w.marks.iter().filter_map(|(f, i)| Some((*f, (*i)?))).collect();
                if done.len() < 4 {
                    Err("Click at least 4 marks in the picture.".to_string())
                } else {
                    let (floor, image): (Vec<Vec2>, Vec<Vec2>) = done.iter().copied().unzip();
                    match sp::floor_homography_n(&image, &floor) {
                        None => Err("Those marks are on one line; spread them out.".into()),
                        Some(h) => {
                            cal.floor_homography = Some(h);
                            cal.points = done
                                .iter()
                                .map(|(f, i)| CameraPoint { image: *i, room: Vec3::new(f.x, 0.0, f.y) })
                                .collect();
                            let matches: Vec<Match> =
                                cal.points.iter().map(|p| Match { room: p.room.as_dvec3(), px: px(p.image) }).collect();
                            // A pose too, when the floor tells it (the camera looking down at an angle).
                            cal.pose = None;
                            if let Some(s) = calib::solve_plane(&matches, &prior).ok().filter(|s| s.rms_px < 6.0) {
                                cal.intrinsics = Intrinsics::from_lens(size.0, size.1, &s.lens);
                                cal.pose = Some(pose_of(&s));
                            }
                            cal.method = Some(CameraMethod::Floor);
                            Ok(())
                        }
                    }
                }
            }
            Method::Match | Method::Dots => {
                let matches: Vec<Match> =
                    w.pairs.iter().map(|p| Match { room: p.room.as_dvec3(), px: px(p.image) }).collect();
                calib::solve_auto(&matches, &prior).map_err(|e| e.to_string()).map(|s| {
                    cal.intrinsics = Intrinsics::from_lens(size.0, size.1, &s.lens);
                    cal.pose = Some(pose_of(&s));
                    cal.floor_homography = None;
                    cal.points = w.pairs.clone();
                    cal.method = Some(if w.method == Method::Dots {
                        CameraMethod::ProjectedDots
                    } else {
                        CameraMethod::MatchScan
                    });
                })
            }
        };
        match result {
            Ok(()) => {
                let errors: Vec<f32> = cal.point_errors_px().into_iter().flatten().collect();
                let rms = (errors.iter().map(|e| e * e).sum::<f32>() / errors.len().max(1) as f32).sqrt();
                cal.error_px = Some(rms);
                let what = if cal.pose.is_some() { "pose" } else { "floor only" };
                let fov = cal.intrinsics.hfov_degrees();
                w.message = Some((
                    false,
                    format!(
                        "Calibrated ({what}): {rms:.1} px rms over {} points, field of view {fov:.0}°.",
                        errors.len()
                    ),
                ));
                self.st.checkpoint();
                self.st.project.space.set_camera(cal);
                self.st.status = format!("Camera '{}' calibrated", w.camera);
                w.check = true;
            }
            Err(e) => w.message = Some((true, e)),
        }
    }

    /// The marks the projector shows on the floor, or the dot of the sequence.
    pub(crate) fn camera_pattern(&self, w: &CameraWizard) -> Option<(u32, Vec<Guide>)> {
        if let Some(a) = &w.auto {
            let dot: Vec<Target> = a
                .targets
                .get(a.i)
                .filter(|_| a.lit)
                .map(|t| Target { at: t.0, label: String::new(), current: false, done: false })
                .into_iter()
                .collect();
            return Some((a.projector, target_guides(&dot, true)));
        }
        let pid = w.show_marks_on.filter(|_| w.method == Method::Floor)?;
        let p = self.st.project.projector(pid)?;
        let (k, pose) = match self.st.project.space.projector(pid) {
            Some(sp::ProjectorCalibration { intrinsics, pose: Some(pose), .. }) => (*intrinsics, *pose),
            _ => sp::placement_pinhole(&p.placement, p.width, p.height),
        };
        let targets: Vec<Target> = w
            .marks
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                let uv = k.project(pose.to_device(Vec3::new(m.0.x, 0.0, m.0.y)))?;
                Some(Target { at: uv, label: format!("{}", i + 1), current: i == w.current, done: m.1.is_some() })
            })
            .collect();
        Some((pid, target_guides(&targets, true)))
    }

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
            draw_room_lines(&painter, cal, self.st.project.space.wall_size, &to_screen);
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
                self.space.check_marker = cal.and_then(|c| c.floor_point(uv));
            } else {
                w.mark(uv);
                w.frozen = None;
            }
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut w.mirror, "Mirror the picture")
                .on_hover_text("Only how it is shown; points are kept as the camera sees");
            ui.checkbox(&mut w.check, "Live check");
        });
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
        ui.horizontal(|ui| {
            let size = pic.as_ref().map(|p| (p.width, p.height));
            if ui.add_enabled(size.is_some(), egui::Button::new("Solve")).clicked() {
                self.solve_camera(w, size.expect("enabled"));
            }
        });
        if let Some((error, text)) = &w.message {
            ui.label(RichText::new(text).small().color(if *error { DANGER } else { TEXT_2 }));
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
            ui.add_enabled_ui(tags::AVAILABLE, |ui| {
                ui.checkbox(&mut w.use_tag, "Find a printed tag")
                    .on_hover_text("Hold an AprilTag 36h11 (docs/guide/apriltag-36h11.svg) still on the spot for 1 s");
            });
        });
        if let Some(Err(e)) = &w.tags {
            ui.label(RichText::new(e).small().color(DANGER));
        } else if w.use_tag {
            let p = w.dwell.progress(self.now);
            let text = if p > 0.0 {
                format!("Tag seen: hold still ({:.0} %)", p * 100.0)
            } else {
                "Looking for a tag…".into()
            };
            ui.label(RichText::new(text).small().color(TEXT_2));
        }
    }
}

/// The room's floor grid (every 0.5 m) and main wall drawn into the camera picture.
fn draw_room_lines(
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
