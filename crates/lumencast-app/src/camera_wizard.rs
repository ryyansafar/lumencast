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
//! still on the spot for a second is captured by itself; when the people pipeline already runs a
//! pose model on the camera, tap mode uses its results instead of starting a second one
//! (`App::pipeline_pose`). The live check draws the room's floor grid and main wall into the
//! picture, and a click on your feet (or the feet the pose model sees) makes every projector
//! mark that spot.

use eframe::egui;
use glam::{DVec2, Quat, Vec2, Vec3};
use lumencast_camera::detect::{find_dot, Luma};
use lumencast_core::calib::{self, LensPrior, Match};
use lumencast_core::space::{
    self as sp, room_from_world, world_from_room, CameraCalibration, CameraMethod, CameraPoint, Intrinsics, Pose,
};
use lumencast_core::Project;
use lumencast_render::guides::Guide;

use crate::app::App;
use crate::space_ui::{chime, target_guides, SpaceTool, Target};
pub use crate::tap_source::Picture;
use crate::tap_source::{primary_feet, SharedPose, TapBody, TapSource};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Floor,
    Match,
    Dots,
}

/// `uv` flipped left to right when `mirrored`.
fn flip_if(uv: Vec2, mirrored: bool) -> Vec2 {
    if mirrored {
        Vec2::new(1.0 - uv.x, uv.y)
    } else {
        uv
    }
}

/// The calibration points (as the picture arrives) in the picture tracking uses.
pub fn tracking_points(points: &[CameraPoint], stream_mirrored: bool) -> Vec<CameraPoint> {
    points.iter().map(|p| CameraPoint { image: flip_if(p.image, stream_mirrored), ..*p }).collect()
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
    /// The camera's own picture is a mirror image (its Mirror in the Cameras panel): the points
    /// here stay as the picture arrives and are flipped back for the solve, so the calibration
    /// lives in the same picture as the people tracking.
    pub stream_mirrored: bool,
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
    /// Tap mode: a hand, the feet or a printed tag held still is captured by itself.
    pub tap: TapSource,
    pub auto: Option<AutoDots>,
    /// The live check: the room drawn into the picture, clicks mark your feet.
    pub check: bool,
    pub message: Option<(bool, String)>,
    pub(crate) texture: Option<(egui::TextureHandle, u64)>,
    /// A fixed picture instead of the camera (tests and screenshots).
    pub test_picture: Option<Picture>,
}

impl CameraWizard {
    pub fn new(project: &Project, camera: &str) -> Self {
        let cal = project.space.camera(camera);
        let stream_mirrored = project.people.stream_mirrored(camera);
        let delivered = |uv: Vec2| flip_if(uv, stream_mirrored);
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
                    marks =
                        c.points.iter().map(|p| (Vec2::new(p.room.x, p.room.z), Some(delivered(p.image)))).collect();
                }
                Some(CameraMethod::MatchScan) => {
                    pairs = c.points.iter().map(|p| CameraPoint { image: delivered(p.image), ..*p }).collect();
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
            stream_mirrored,
            current: marks.iter().position(|m| m.1.is_none()).unwrap_or(0),
            marks,
            show_marks_on: None,
            pairs,
            pending: None,
            frozen: None,
            countdown: None,
            tap: TapSource::new(if method == Method::Floor { TapBody::Feet } else { TapBody::Hand }),
            auto: None,
            check: false,
            message: None,
            texture: None,
            test_picture: None,
        }
    }

    /// A point of the picture as it arrives, in the picture the calibration and the tracking use
    /// (and back: it is its own inverse).
    pub fn tracking(&self, uv: Vec2) -> Vec2 {
        flip_if(uv, self.stream_mirrored)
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
    pub(crate) fn mark(&mut self, uv: Vec2) {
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
    pub(crate) fn wizard_picture(&self, w: &CameraWizard) -> Option<Picture> {
        if let Some(p) = &w.test_picture {
            return Some(p.clone());
        }
        let f = self.cameras.frame(Some(&w.camera))?;
        Some(Picture { width: f.width, height: f.height, rgba: f.rgba.clone(), counter: f.counter })
    }

    /// Space / Capture: freeze the camera picture 3 s from now (camera wizard), or take the
    /// hand, feet or tag seen right now (projector wizard in tap mode).
    pub(crate) fn capture_tap(&mut self) {
        let now = self.now;
        match &mut self.space.tool {
            Some(SpaceTool::Camera(w)) => {
                if w.frozen.is_none() && w.countdown.is_none() {
                    w.countdown = Some(now + 3.0);
                    self.st.status = "Capturing in 3 s: touch or stand on the spot".into();
                }
            }
            Some(SpaceTool::Projector(_)) => self.projector_capture_now(),
            _ => {}
        }
    }

    /// The people pipeline's pose model on `camera`, when it runs one there (the camera by
    /// name, or "the first camera found" when that is the same device), so tap mode and the
    /// live check use it instead of starting a second pose model on the same camera.
    pub(crate) fn pipeline_pose(&self, camera: &str) -> Option<SharedPose> {
        self.people.shared_pose(|key| key == Some(camera) || self.cameras.same_device(key, Some(camera)))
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
        w.tap.share(self.pipeline_pose(&w.camera));
        if w.frozen.is_none() {
            if let Some(uv) = w.tap.tick(pic.as_ref(), self.now).filter(|_| !w.check) {
                w.mark(uv);
            }
        }
        // The live check follows the person the pose model sees (their feet on the floor).
        if w.check {
            let cal = self.st.project.space.camera(&w.camera);
            let feet = w.tap.tracked().and_then(primary_feet);
            if let Some(room) = feet.and_then(|uv| cal?.floor_point(w.tracking(uv))) {
                self.set_check_marker(Some(room));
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
    pub(crate) fn start_auto_dots(&mut self, w: &mut CameraWizard) {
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
    pub(crate) fn solve_camera(&mut self, w: &mut CameraWizard, size: (u32, u32)) {
        let existing = self.st.project.space.camera(&w.camera).cloned();
        let mut cal = existing.unwrap_or_else(|| CameraCalibration::new(&w.camera, size.0, size.1));
        cal.intrinsics = Intrinsics::from_hfov(size.0, size.1, sp::DEFAULT_CAMERA_HFOV);
        let px = |uv: Vec2| DVec2::new(uv.x as f64 * size.0 as f64, uv.y as f64 * size.1 as f64);
        let prior = LensPrior::camera(size, sp::DEFAULT_CAMERA_HFOV as f64);
        // Solved in the picture the tracking uses (flipped back for a mirrored camera).
        w.stream_mirrored = self.st.project.people.stream_mirrored(&w.camera);
        let result = match w.method {
            Method::Floor => {
                let done: Vec<(Vec2, Vec2)> =
                    w.marks.iter().filter_map(|(f, i)| Some((*f, w.tracking((*i)?)))).collect();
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
                let pairs = tracking_points(&w.pairs, w.stream_mirrored);
                let matches: Vec<Match> =
                    pairs.iter().map(|p| Match { room: p.room.as_dvec3(), px: px(p.image) }).collect();
                calib::solve_auto(&matches, &prior).map_err(|e| e.to_string()).map(|s| {
                    cal.intrinsics = Intrinsics::from_lens(size.0, size.1, &s.lens);
                    cal.pose = Some(pose_of(&s));
                    cal.floor_homography = None;
                    cal.points = pairs;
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mirrored_camera_keeps_points_as_delivered_and_saves_them_flipped_back() {
        let mut p = Project::default();
        p.people.camera_mut(Some("Phone")).mirror = true;
        let mut cal = CameraCalibration::new("Phone", 640, 360);
        cal.method = Some(CameraMethod::MatchScan);
        cal.points = vec![CameraPoint { image: Vec2::new(0.25, 0.5), room: Vec3::ZERO }];
        p.space.set_camera(cal);
        let w = CameraWizard::new(&p, "Phone");
        assert!(w.stream_mirrored);
        assert_eq!(w.pairs[0].image, Vec2::new(0.75, 0.5), "shown where the delivered picture has it");
        assert_eq!(w.tracking(w.pairs[0].image), Vec2::new(0.25, 0.5));
        assert_eq!(tracking_points(&w.pairs, w.stream_mirrored)[0].image, Vec2::new(0.25, 0.5), "saved as tracked");
        let plain = CameraWizard::new(&Project::default(), "Phone");
        assert!(!plain.stream_mirrored && plain.tracking(Vec2::new(0.25, 0.5)) == Vec2::new(0.25, 0.5));
    }
}
