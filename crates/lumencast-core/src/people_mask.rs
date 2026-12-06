//! "Don't light people": a per-projector mask that projects black (or a dim level) where people
//! stand between the projector and the wall, so nobody is dazzled and their shadow becomes a
//! clean cut-out.
//!
//! The mask comes from a camera's person mask (the people pipeline's segmentation, or the
//! tracker's mask). What blocks the light is the person as seen *from the projector*, so the
//! camera picture is mapped onto the projector image by a homography ([`CameraAlignment`]):
//! measured directly (dots projected one at a time and found in the camera picture, or four
//! clicks), or derived from full camera and projector calibrations for a plane at the people's
//! depth ([`calibrated_mapping`]). With the camera right next to the lens both agree; the
//! measured alignment is the more exact one and wins when both exist.
//!
//! Every effect can use the same alignment to land on people where they really are
//! ([`crate::effects::FxSpace::Aligned`]). Picture points are always in the picture the people
//! tracking uses (a mirrored camera's picture flipped back), like camera calibrations.

use glam::{DMat3, DVec2, DVec3, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::people::camera_project;
use crate::space::{CameraCalibration, ProjectorCalibration, Space};
use crate::surface::check_range;

/// Grow in projector pixels at 1080 lines (scaled with the projector's height).
pub const GROW_RANGE: (f32, f32) = (0.0, 200.0);
/// Feather in projector pixels at 1080 lines.
pub const FEATHER_RANGE: (f32, f32) = (0.0, 100.0);
/// The fewest point pairs an alignment is solved from.
pub const MIN_ALIGN_POINTS: usize = 4;
/// The projector height Grow and Feather are given for.
pub const REFERENCE_LINES: f32 = 1080.0;

/// What the mask does where people are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaskMode {
    /// No light at all.
    #[default]
    Black,
    /// Light dimmed to [`PeopleMask::level`].
    Dim,
}

impl MaskMode {
    pub fn label(self) -> &'static str {
        match self {
            MaskMode::Black => "Black",
            MaskMode::Dim => "Dim",
        }
    }
}

/// One projector's "Don't light people" settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PeopleMask {
    pub projector: u32,
    pub enabled: bool,
    /// The camera that sees the people (`None`: the first camera found, or the simulation's
    /// virtual camera while simulating).
    pub camera: Option<String>,
    /// How far the mask reaches past the body, in projector pixels at 1080 lines. Covers the
    /// camera's and the model's delay when people move, and the alignment's error.
    pub grow: f32,
    /// The soft edge outside Grow, in projector pixels at 1080 lines.
    pub feather: f32,
    pub mode: MaskMode,
    /// Dim mode: the share of light that still lands on people (0 = black, 1 = no mask).
    pub level: f32,
    /// "Ignore the projection": the camera also finds people by what does not match the
    /// projected picture (needs the light learned in the Align window), so people lit by the
    /// projection are not camouflaged. Changes the camera's person mask for every effect.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ignore_projection: bool,
}

impl Default for PeopleMask {
    fn default() -> Self {
        Self {
            projector: 1,
            enabled: false,
            camera: None,
            grow: 40.0,
            feather: 20.0,
            mode: MaskMode::Black,
            level: 0.15,
            ignore_projection: false,
        }
    }
}

impl PeopleMask {
    pub fn new(projector: u32) -> Self {
        Self { projector, ..Self::default() }
    }

    /// How much of the light is taken away under the mask: 1 for Black, 1 - level for Dim.
    pub fn strength(&self) -> f32 {
        match self.mode {
            MaskMode::Black => 1.0,
            MaskMode::Dim => 1.0 - self.level.clamp(0.0, 1.0),
        }
    }

    pub fn check(&self) -> Result<(), String> {
        let what = format!("P{} people mask", self.projector);
        check_range(&format!("{what} grow"), self.grow, GROW_RANGE.0, GROW_RANGE.1)?;
        check_range(&format!("{what} feather"), self.feather, FEATHER_RANGE.0, FEATHER_RANGE.1)?;
        check_range(&format!("{what} level"), self.level, 0.0, 1.0)?;
        if self.camera.as_deref().is_some_and(|n| n.trim().is_empty() || n.chars().any(char::is_control)) {
            return Err(format!("{what}: a camera name must not be empty and must be on one line"));
        }
        Ok(())
    }

    /// One line for `list` and `status`.
    pub fn describe(&self) -> String {
        let cam = self.camera.as_deref().unwrap_or("default camera");
        let mode = match self.mode {
            MaskMode::Black => "black".to_string(),
            MaskMode::Dim => format!("dim to {:.2}", self.level),
        };
        let on = if self.enabled { "on" } else { "off" };
        let ignore = if self.ignore_projection { ", ignores the projection" } else { "" };
        format!(
            "P{} people mask {on}: {cam}, grow {:.0} px, feather {:.0} px, {mode}{ignore}",
            self.projector, self.grow, self.feather
        )
    }
}

/// A picture point and the projector image point it shows (both 0..1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlignPoint {
    /// In the camera picture tracking uses (never mirrored).
    pub camera: Vec2,
    pub projector: Vec2,
}

/// How a camera's picture maps onto a projector's image for the wall plane.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraAlignment {
    pub projector: u32,
    /// `None`: the first camera found.
    pub camera: Option<String>,
    pub points: Vec<AlignPoint>,
    /// Camera picture → projector image (rows), once solved.
    pub homography: Option<[[f64; 3]; 3]>,
    /// Root-mean-square error of the solve in projector pixels.
    pub error_px: Option<f32>,
}

impl CameraAlignment {
    pub fn new(projector: u32, camera: Option<String>) -> Self {
        Self { projector, camera, ..Self::default() }
    }

    /// Camera picture → projector image.
    pub fn matrix(&self) -> Option<DMat3> {
        let m = DMat3::from_cols_array_2d(self.homography.as_ref()?).transpose();
        (m.is_finite() && m.determinant().abs() > 1e-12).then_some(m)
    }

    /// Solves the homography from the points (4 or more, not three on a line) for a projector
    /// image of `size` pixels. Returns the error in projector pixels.
    pub fn solve(&mut self, size: (u32, u32)) -> Result<f32, String> {
        if self.points.len() < MIN_ALIGN_POINTS {
            return Err(format!(
                "{} of {MIN_ALIGN_POINTS} points: find at least {MIN_ALIGN_POINTS} dots (or click 4 corners)",
                self.points.len()
            ));
        }
        let d = |p: Vec2| DVec2::new(p.x as f64, p.y as f64);
        let src: Vec<DVec2> = self.points.iter().map(|p| d(p.camera)).collect();
        let dst: Vec<DVec2> = self.points.iter().map(|p| d(p.projector)).collect();
        let h = crate::calib::homography(&src, &dst)
            .ok_or("those points are on one line (or repeat); spread them over the picture")?;
        let px = DVec2::new(size.0.max(1) as f64, size.1.max(1) as f64);
        let errors: Vec<f64> = src
            .iter()
            .zip(&dst)
            .map(|(s, t)| apply(&h, *s).map_or(f64::INFINITY, |q| ((q - *t) * px).length()))
            .collect();
        let rms = (errors.iter().map(|e| e * e).sum::<f64>() / errors.len() as f64).sqrt();
        if !rms.is_finite() {
            return Err("the points do not give a usable mapping; try again".into());
        }
        self.homography = Some(h.transpose().to_cols_array_2d());
        self.error_px = Some(rms as f32);
        Ok(rms as f32)
    }

    /// The error of each point through the solved homography, in projector pixels for an image
    /// of `size` (empty before solving).
    pub fn point_errors(&self, size: (u32, u32)) -> Vec<f32> {
        let Some(m) = self.matrix() else { return Vec::new() };
        let px = DVec2::new(size.0.max(1) as f64, size.1.max(1) as f64);
        self.points
            .iter()
            .map(|p| {
                apply(&m, p.camera.as_dvec2())
                    .map_or(f32::INFINITY, |q| ((q - p.projector.as_dvec2()) * px).length() as f32)
            })
            .collect()
    }

    /// Where the wall runs in this camera's picture, when the camera looks along it (see
    /// [`crate::touch_align::WallBand`]): the measured points are all on the wall.
    pub fn wall_band(&self, aspect: f32) -> Option<crate::touch_align::WallBand> {
        let points: Vec<Vec2> = self.points.iter().map(|p| p.camera).collect();
        crate::touch_align::WallBand::fit(&points, aspect)
    }

    /// A short line on the state: "aligned with 9 points, 1.4 px".
    pub fn describe(&self) -> String {
        match self.error_px.filter(|_| self.homography.is_some()) {
            Some(e) => format!("aligned with {} points, {e:.1} px", self.points.len()),
            None => format!("not aligned yet ({} points)", self.points.len()),
        }
    }
}

/// How good an alignment error (projector pixels) is: ("good" | "usable" | "poor: try again",
/// is a problem).
pub fn rating(error_px: f32) -> (&'static str, bool) {
    if error_px < 3.0 {
        ("good", false)
    } else if error_px < 8.0 {
        ("usable", false)
    } else {
        ("poor: try again", true)
    }
}

/// Maps a point through a homography with the perspective divide.
pub fn apply(m: &DMat3, p: DVec2) -> Option<DVec2> {
    let q = *m * DVec3::new(p.x, p.y, 1.0);
    (q.z.abs() > 1e-12).then(|| q.truncate() / q.z).filter(|v| v.is_finite())
}

/// Where a camera → projector mapping comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum MappingSource {
    /// Measured: projected dots or clicks.
    Aligned { points: usize, error_px: Option<f32> },
    /// From the camera's and projector's calibrations, for a plane parallel to the main wall
    /// `depth` metres out from it (0: the wall).
    Calibrated { depth: f32 },
}

impl MappingSource {
    pub fn describe(&self) -> String {
        match self {
            MappingSource::Aligned { points, error_px: Some(e) } => format!("aligned ({points} points, {e:.1} px)"),
            MappingSource::Aligned { points, .. } => format!("aligned ({points} points)"),
            MappingSource::Calibrated { depth } if *depth < 0.05 => "from the room calibration (wall)".into(),
            MappingSource::Calibrated { depth } => format!("from the room calibration (people {depth:.1} m out)"),
        }
    }
}

/// A camera picture → projector image mapping in use.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraToProjector {
    pub matrix: DMat3,
    pub source: MappingSource,
}

impl CameraToProjector {
    /// Projector image → camera picture.
    pub fn inverse(&self) -> Option<DMat3> {
        let m = self.matrix.inverse();
        m.is_finite().then_some(m)
    }

    pub fn to_projector(&self, uv: Vec2) -> Option<Vec2> {
        apply(&self.matrix, uv.as_dvec2()).map(|p| p.as_vec2())
    }
}

/// The alignment of `camera` (a frame's camera key) with `projector`: the one saved for exactly
/// that camera, else, for a real camera, the only real-camera alignment of the projector ("the
/// first camera found" and the same webcam by name are one device).
pub fn alignment_for<'a>(space: &'a Space, projector: u32, camera: Option<&str>) -> Option<&'a CameraAlignment> {
    let solved = || space.alignments.iter().filter(move |a| a.projector == projector && a.matrix().is_some());
    if let Some(a) = solved().find(|a| a.camera.as_deref() == camera) {
        return Some(a);
    }
    let virtual_cam = |c: Option<&str>| c.is_some_and(|n| n.starts_with(crate::people_setup::VIRTUAL_CAMERA));
    if virtual_cam(camera) {
        return None;
    }
    let mut real = solved().filter(|a| !virtual_cam(a.camera.as_deref()));
    match (real.next(), real.next()) {
        (Some(a), None) => Some(a),
        _ => None,
    }
}

/// The mapping from full calibrations: projector image points are cast into the room, meet a
/// plane parallel to the main wall `depth` metres out, and are seen by the camera.
pub fn calibrated_mapping(
    projector: &ProjectorCalibration,
    camera: &CameraCalibration,
    depth: f32,
) -> Option<CameraToProjector> {
    projector.pose?;
    camera.pose?;
    let depth = if depth.is_finite() { depth.clamp(0.0, 20.0) } else { 0.0 };
    let mut src = Vec::new();
    let mut dst = Vec::new();
    for j in 0..3 {
        for i in 0..3 {
            let uv = Vec2::new(0.1 + 0.4 * i as f32, 0.1 + 0.4 * j as f32);
            let Some(hit) = projector.ray(uv).and_then(|r| r.intersect_plane(Vec3::Z, depth)) else { continue };
            let Some(cam) = camera_project(camera, hit) else { continue };
            src.push(cam.as_dvec2());
            dst.push(uv.as_dvec2());
        }
    }
    let matrix = crate::calib::homography(&src, &dst)?;
    Some(CameraToProjector { matrix, source: MappingSource::Calibrated { depth } })
}

/// The camera → projector mapping for `camera` on `projector`: a measured alignment, else one
/// from calibrations (`camera_cal`: the camera's calibration in use, e.g. a virtual camera's
/// true one) at the people's `depth` (metres from the wall; `None`: the wall).
pub fn mapping(
    space: &Space,
    projector: u32,
    camera: Option<&str>,
    camera_cal: Option<&CameraCalibration>,
    depth: Option<f32>,
) -> Option<CameraToProjector> {
    if let Some(a) = alignment_for(space, projector, camera) {
        let source = MappingSource::Aligned { points: a.points.len(), error_px: a.error_px };
        return Some(CameraToProjector { matrix: a.matrix()?, source });
    }
    calibrated_mapping(space.projector(projector)?, camera_cal?, depth.unwrap_or(0.0))
}

/// About how many cells of a `work` (columns, rows) camera grid one projector pixel spans
/// (projector `size`), averaged over the image: converts Grow and Feather to the grid.
/// `to_camera` maps the projector image to the camera picture.
pub fn cells_per_projector_px(to_camera: &DMat3, size: (u32, u32), work: (u32, u32)) -> f32 {
    let cells = DVec2::new(work.0 as f64, work.1 as f64);
    let px = DVec2::new(size.0.max(1) as f64, size.1.max(1) as f64);
    let mut sum = 0.0;
    let mut n = 0;
    for j in 0..3 {
        for i in 0..3 {
            let p = DVec2::new(0.2 + 0.3 * i as f64, 0.2 + 0.3 * j as f64);
            let step = 8.0 / px;
            let (Some(a), Some(bx), Some(by)) = (
                apply(to_camera, p),
                apply(to_camera, p + DVec2::new(step.x, 0.0)),
                apply(to_camera, p + DVec2::new(0.0, step.y)),
            ) else {
                continue;
            };
            sum += 0.5 * (((bx - a) * cells).length() + ((by - a) * cells).length()) / 8.0;
            n += 1;
        }
    }
    if n == 0 {
        return 0.0;
    }
    let v = (sum / n as f64) as f32;
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

#[cfg(test)]
#[path = "people_mask_tests.rs"]
mod tests;
