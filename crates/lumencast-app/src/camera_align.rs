//! "Align camera to projector": maps a camera's picture onto a projector's image for the wall,
//! for the people mask and the people effects' "Aligned to projector" placement.
//!
//! **Dots** (the easy path): the projector goes black and shows one white dot at a time; each is
//! found in the camera picture (difference from the black frame, blob centre: the same detector
//! as the camera calibration's projected dots), and the camera → projector homography is solved
//! from the dots found (4 or more). **Click 4 corners** is the fallback: the projector shows four
//! numbered targets and you click each in the camera picture. **Touch the dots** (see
//! `camera_touch`): a person touches 4 or 9 projected targets with a hand, like a smart board.
//!
//! Points are kept in the picture the people tracking uses (a mirrored camera's picture flipped
//! back), like camera calibrations. The window is in `camera_align_ui`.

use eframe::egui;
use glam::Vec2;
use lumencast_camera::detect::{find_dot, Luma};
use lumencast_core::people_mask::{AlignPoint, CameraAlignment, MIN_ALIGN_POINTS};
use lumencast_core::people_setup::is_hub_camera;
use lumencast_render::guides::Guide;

use crate::app::App;
use crate::space_ui::{chime, target_guides, SpaceTool, Target};
use crate::tap_source::Picture;

/// How long the projector and the camera take to show a new pattern, seconds.
pub const SETTLE: f64 = 0.5;
/// The dots: a 3 x 3 grid clear of the image edges.
pub fn dot_layout() -> Vec<Vec2> {
    let mut out = Vec::new();
    for j in 0..3 {
        for i in 0..3 {
            out.push(Vec2::new(0.15 + 0.35 * i as f32, 0.15 + 0.35 * j as f32));
        }
    }
    out
}

/// A fill over the whole projector image.
pub fn full_fill(color: [u8; 4]) -> Guide {
    Guide::Fill {
        points: vec![Vec2::new(-0.01, -0.01), Vec2::new(1.01, -0.01), Vec2::ONE * 1.01, Vec2::new(-0.01, 1.01)],
        color,
    }
}

/// The four targets of Click 4 corners.
pub const CORNERS: [Vec2; 4] = [Vec2::new(0.1, 0.1), Vec2::new(0.9, 0.1), Vec2::new(0.9, 0.9), Vec2::new(0.1, 0.9)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignMode {
    Dots,
    Clicks,
    Touch,
    /// Learn how the projection looks (`camera_light`).
    Light,
}

/// The alignment in progress.
pub struct CameraAlign {
    pub projector: u32,
    pub camera: Option<String>,
    pub mode: AlignMode,
    pub targets: Vec<Vec2>,
    /// The dot shown now (Dots) or the corner to click next (Clicks).
    pub i: usize,
    /// The dots sequence runs.
    pub running: bool,
    dark: Option<Luma>,
    /// Showing a dot (else the black frame).
    pub lit: bool,
    since: f64,
    seen: u64,
    pub found: Vec<AlignPoint>,
    /// Corner clicks (camera picture, as tracking sees it).
    pub clicks: Vec<Vec2>,
    /// Touch the dots, while that mode runs.
    pub touch: Option<crate::camera_touch::TouchMode>,
    /// Learning the light, while it runs.
    pub light: Option<crate::camera_light::LightLearn>,
    /// Each point's error after the last solve, projector pixels.
    pub errors: Vec<f32>,
    /// The result or the problem: (is a problem, text).
    pub message: Option<(bool, String)>,
    pub(crate) texture: Option<(egui::TextureHandle, u64)>,
}

impl CameraAlign {
    pub fn new(projector: u32, camera: Option<String>) -> Self {
        Self {
            projector,
            camera,
            mode: AlignMode::Dots,
            targets: dot_layout(),
            i: 0,
            running: false,
            dark: None,
            lit: false,
            since: f64::NEG_INFINITY,
            seen: 0,
            found: Vec::new(),
            clicks: Vec::new(),
            touch: None,
            light: None,
            errors: Vec::new(),
            message: None,
            texture: None,
        }
    }

    /// Switches to Touch the dots with `count` targets (4 or 9); `saved` is the alignment saved
    /// before (the cursor's first guess).
    pub fn start_touch(&mut self, count: usize, saved: Option<glam::DMat3>) {
        self.light = None;
        self.mode = AlignMode::Touch;
        self.running = false;
        self.touch = Some(crate::camera_touch::TouchMode::new(count, saved));
        self.targets = self.touch.as_ref().map(|t| t.align.targets.clone()).unwrap_or_default();
        self.errors.clear();
        self.message = None;
    }

    /// Starts (or restarts) the dots at `now`.
    pub fn start_dots(&mut self, now: f64) {
        self.light = None;
        self.mode = AlignMode::Dots;
        self.targets = dot_layout();
        self.i = 0;
        self.running = true;
        self.dark = None;
        self.lit = false;
        self.since = now;
        self.found.clear();
        self.touch = None;
        self.errors.clear();
        self.message = None;
    }

    /// Switches to Click 4 corners.
    pub fn start_clicks(&mut self) {
        self.light = None;
        self.mode = AlignMode::Clicks;
        self.running = false;
        self.targets = CORNERS.to_vec();
        self.i = 0;
        self.clicks.clear();
        self.touch = None;
        self.errors.clear();
        self.message = None;
    }

    /// `Dot 4 of 9 · found 3`.
    pub fn progress(&self) -> String {
        match self.mode {
            AlignMode::Dots if self.running => {
                format!(
                    "Dot {} of {} · found {}",
                    (self.i + 1).min(self.targets.len()),
                    self.targets.len(),
                    self.found.len()
                )
            }
            AlignMode::Dots => format!("Found {} of {} dots", self.found.len(), self.targets.len()),
            AlignMode::Clicks => format!("Click target {} of 4 in the picture", (self.clicks.len() + 1).min(4)),
            AlignMode::Touch => self.touch.as_ref().map_or_else(String::new, |t| t.progress()),
            AlignMode::Light => self.light.as_ref().map_or_else(|| "Learned the light".into(), |l| l.progress()),
        }
    }

    /// What the projector shows now: black with the current dot, or the numbered corners.
    pub fn guides(&self) -> Vec<Guide> {
        match self.mode {
            AlignMode::Dots => {
                let mut g = target_guides(&[], self.running);
                if self.running && self.lit {
                    if let Some(at) = self.targets.get(self.i) {
                        // A large plain disc: easy for a webcam across the room to see.
                        g.push(Guide::Ring {
                            at: *at,
                            radius: 22.0,
                            width: 44.0,
                            color: [255, 255, 255, 255],
                            halo: false,
                        });
                    }
                }
                g
            }
            AlignMode::Clicks => {
                let targets: Vec<Target> = CORNERS
                    .iter()
                    .enumerate()
                    .map(|(i, at)| Target {
                        at: *at,
                        label: format!("{}", i + 1),
                        current: i == self.clicks.len(),
                        done: i < self.clicks.len(),
                    })
                    .collect();
                target_guides(&targets, true)
            }
            AlignMode::Touch => self.touch.as_ref().map_or_else(Vec::new, |t| t.guides()),
            AlignMode::Light => match self.light.as_ref().and_then(|l| l.pattern()) {
                Some(p) => {
                    let [r, g, b] = p.rgb();
                    vec![full_fill([r, g, b, 255])]
                }
                None => Vec::new(),
            },
        }
    }

    /// While the light is learned every other projector is black, so only this one's light
    /// is measured.
    pub fn blacks_out_others(&self) -> bool {
        self.mode == AlignMode::Light && self.light.is_some()
    }

    /// One frame of the dots at `now` with the camera's newest picture: waits [`SETTLE`] and a
    /// new picture after each change, takes a black frame, then looks for each dot. `tracking`
    /// turns a delivered picture point into the tracking picture. Returns the points when the
    /// last dot is done.
    pub fn step(
        &mut self,
        now: f64,
        pic: Option<&Picture>,
        tracking: impl Fn(Vec2) -> Vec2,
    ) -> Option<Vec<AlignPoint>> {
        if !(self.running && self.mode == AlignMode::Dots) {
            return None;
        }
        let p = pic.filter(|p| p.counter != self.seen && now - self.since >= SETTLE)?;
        self.seen = p.counter;
        self.since = now;
        if !self.lit {
            self.dark = Some(p.luma());
            self.lit = true;
            return None;
        }
        if let (Some(dark), Some(target)) = (&self.dark, self.targets.get(self.i).copied()) {
            match find_dot(dark, &p.luma()) {
                Ok(b) => {
                    let camera = tracking(Vec2::new(b.centre.0, b.centre.1));
                    self.found.push(AlignPoint { camera, projector: target });
                }
                Err(e) => self.message = Some((true, format!("Dot {}: {e}", self.i + 1))),
            }
        }
        self.i += 1;
        // A fresh black frame every third dot, in case the room's light changes.
        self.lit = !self.i.is_multiple_of(3);
        if self.i < self.targets.len() {
            return None;
        }
        self.running = false;
        Some(self.found.clone())
    }
}

impl App {
    /// `align-camera <projector> <camera> start`, or the button: opens the alignment window and
    /// starts the dots.
    pub(crate) fn start_camera_align(&mut self, projector: u32, camera: Option<String>) -> Result<String, String> {
        if self.st.locked() {
            return Err(crate::control::LOCKED_REPLY.into());
        }
        if self.st.project.projector(projector).is_none() {
            return Err(format!("there is no projector {projector}"));
        }
        let mut w = CameraAlign::new(projector, camera.clone());
        w.start_dots(self.now);
        self.space.tool = Some(SpaceTool::CameraAlign(Box::new(w)));
        let cam = camera.as_deref().unwrap_or("default camera");
        Ok(format!(
            "aligning camera '{cam}' to P{projector}: the projector shows 9 dots one at a time (about 10 s); \
             the result shows in the editor, in 'list' and in get-project"
        ))
    }

    /// `align-camera <projector> <camera> touch [4|9]`, or the button: opens the alignment window
    /// in Touch the dots.
    pub(crate) fn start_touch_align(
        &mut self,
        projector: u32,
        camera: Option<String>,
        count: usize,
    ) -> Result<String, String> {
        if self.st.locked() {
            return Err(crate::control::LOCKED_REPLY.into());
        }
        if self.st.project.projector(projector).is_none() {
            return Err(format!("there is no projector {projector}"));
        }
        let saved = self.st.project.space.alignment(projector, camera.as_deref()).and_then(|a| a.matrix());
        let mut w = CameraAlign::new(projector, camera.clone());
        w.start_touch(count, saved);
        self.space.tool = Some(SpaceTool::CameraAlign(Box::new(w)));
        let cam = camera.as_deref().unwrap_or("default camera");
        Ok(format!(
            "touch the dots on P{projector} with '{cam}': the projector shows {count} numbered targets; touch each \
             with a hand and hold still for a second"
        ))
    }

    /// The picture the alignment works on: the camera's newest (as it arrives).
    pub(crate) fn align_picture(&self, w: &CameraAlign) -> Option<Picture> {
        let key = w.camera.as_deref();
        let p = if is_hub_camera(key) { self.cameras.picture(key) } else { self.people.picture(&w.camera).cloned() }?;
        Some(Picture { width: p.width, height: p.height, rgba: p.rgba, counter: p.counter })
    }

    /// Once a frame while the window is open: runs the dots.
    pub(crate) fn camera_align_tick(&mut self, w: &mut CameraAlign) {
        self.cameras.align = Some(w.camera.clone());
        self.pmask.paused = vec![w.projector];
        self.people.touch_camera = (w.mode == AlignMode::Touch).then(|| w.camera.clone());
        if w.mode == AlignMode::Touch {
            self.touch_tick(w);
            return;
        }
        if w.mode == AlignMode::Light {
            self.light_tick(w);
            return;
        }
        if !(w.running && w.mode == AlignMode::Dots) {
            return;
        }
        let pic = self.align_picture(w);
        let setup = self.st.project.people.camera(w.camera.as_deref());
        if let Some(points) = w.step(self.now, pic.as_ref(), |uv| setup.tracking_point(uv)) {
            self.finish_align(w, points);
        }
    }

    /// One frame of Touch the dots: the hands the people pipeline sees on this camera.
    fn touch_tick(&mut self, w: &mut CameraAlign) {
        use lumencast_core::touch_align::TouchEvent;
        let cam = self.people.frame().camera(w.camera.as_deref()).cloned();
        let Some(t) = w.touch.as_mut() else { return };
        match t.step(cam.as_ref(), self.now) {
            TouchEvent::Nothing => {}
            TouchEvent::Captured(i) => {
                w.message = Some((false, format!("Target {} touched.", i + 1)));
                chime();
            }
            TouchEvent::Refused(why) => w.message = Some((true, why)),
            TouchEvent::Done => {
                let points = t.align.points.clone();
                self.finish_align(w, points);
            }
        }
    }

    /// A click in the camera picture (as tracking sees it) during Click 4 corners.
    pub(crate) fn camera_align_click(&mut self, w: &mut CameraAlign, uv: Vec2) {
        if w.mode != AlignMode::Clicks || w.clicks.len() >= 4 {
            return;
        }
        w.clicks.push(uv);
        chime();
        if w.clicks.len() == 4 {
            let points = w.clicks.iter().zip(CORNERS).map(|(c, p)| AlignPoint { camera: *c, projector: p }).collect();
            self.finish_align(w, points);
        }
    }

    /// Solves from `points` and saves the alignment (one undo step), or says what went wrong.
    fn finish_align(&mut self, w: &mut CameraAlign, points: Vec<AlignPoint>) {
        let Some(p) = self.st.project.projector(w.projector) else { return };
        let size = (p.width, p.height);
        let total = if w.mode == AlignMode::Clicks { 4 } else { w.targets.len() };
        if points.len() < MIN_ALIGN_POINTS {
            w.message = Some((
                true,
                format!(
                    "Found only {} of {total} dots. Point the camera at the projection, dim the room, then Retry \
                     (or Click 4 corners).",
                    points.len()
                ),
            ));
            return;
        }
        let mut a = CameraAlignment::new(w.projector, w.camera.clone());
        a.points = points;
        match a.solve(size) {
            Ok(err) => {
                let n = a.points.len();
                w.errors = a.point_errors(size);
                self.st.checkpoint();
                self.st.project.space.set_alignment(a);
                let (quality, poor) = lumencast_core::people_mask::rating(err);
                let what = match w.mode {
                    AlignMode::Dots | AlignMode::Light => format!("{n} of {total} dots"),
                    AlignMode::Clicks => "4 corners".into(),
                    AlignMode::Touch => format!("{n} touches"),
                };
                let next = if self.st.project.people.mask(w.projector).is_some_and(|m| m.ignore_projection) {
                    " Now learn how the projection looks."
                } else {
                    ""
                };
                w.message = Some((poor, format!("Aligned with {what}: {err:.1} px error ({quality}).{next}")));
                self.st.status = format!("Camera aligned to P{}", w.projector);
                chime();
            }
            Err(e) => w.message = Some((true, format!("Could not align: {e}."))),
        }
    }
}

#[cfg(test)]
#[path = "camera_align_tests.rs"]
mod tests;
