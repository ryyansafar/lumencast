//! Cameras in the room: how one is calibrated, and the rays and floor points it gives.

use glam::{DMat3, DVec3, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::{Intrinsics, Pose, Ray};

/// How a camera was calibrated.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CameraMethod {
    /// Features clicked in the camera picture and on the scan (or the simple room).
    MatchScan,
    /// Dots projected by a calibrated projector, found in the camera picture.
    ProjectedDots,
    /// Four or more marks on the floor at measured positions: a floor homography.
    Floor,
}

impl CameraMethod {
    pub fn label(self) -> &'static str {
        match self {
            CameraMethod::MatchScan => "matched to the scan",
            CameraMethod::ProjectedDots => "projected dots",
            CameraMethod::Floor => "floor marks",
        }
    }
}

/// One correspondence of a camera calibration: a picture point and the room point it shows.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraPoint {
    /// Normalised picture point as the camera sees it (never mirrored).
    pub image: Vec2,
    /// Room metres (floor marks have y = 0).
    pub room: Vec3,
}

/// One camera's calibration against the room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraCalibration {
    /// The camera's name as the capture layer reports it (or a stream URL).
    pub camera: String,
    pub intrinsics: Intrinsics,
    /// Full pose when solved (from a scan, taps or projected dots).
    #[serde(default)]
    pub pose: Option<Pose>,
    /// Image (normalised) → floor (x, z in metres) homography, when only the floor was calibrated.
    #[serde(default)]
    pub floor_homography: Option<[[f64; 3]; 3]>,
    /// The picture is mirrored before it reaches tracking (selfie view).
    #[serde(default)]
    pub mirrored: bool,
    /// Root-mean-square reprojection error of the solve, in pixels of `intrinsics.width`.
    #[serde(default)]
    pub error_px: Option<f32>,
    /// How it was calibrated.
    #[serde(default)]
    pub method: Option<CameraMethod>,
    /// The points it was solved from, so one can be redone and the solve repeated.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<CameraPoint>,
}

impl CameraCalibration {
    /// A camera not calibrated yet: a lens guessed from a typical webcam field of view.
    pub fn new(camera: &str, width: u32, height: u32) -> Self {
        Self {
            camera: camera.to_string(),
            intrinsics: Intrinsics::from_hfov(width, height, DEFAULT_CAMERA_HFOV),
            pose: None,
            floor_homography: None,
            mirrored: false,
            error_px: None,
            method: None,
            points: Vec::new(),
        }
    }

    fn unmirror(&self, uv: Vec2) -> Vec2 {
        if self.mirrored {
            Vec2::new(1.0 - uv.x, uv.y)
        } else {
            uv
        }
    }

    /// True once it maps the picture to the room (a pose or a floor homography).
    pub fn is_calibrated(&self) -> bool {
        self.pose.is_some() || self.floor_homography.is_some()
    }

    /// The ray in the room through an image point, if the pose is known.
    pub fn ray(&self, uv: Vec2) -> Option<Ray> {
        let pose = self.pose?;
        let dir = (pose.rotation * self.intrinsics.unproject(self.unmirror(uv))).normalize_or_zero();
        (dir != Vec3::ZERO).then_some(Ray { origin: pose.position, dir })
    }

    /// Where a room point appears in the image (normalised), if in front of the camera.
    pub fn project(&self, p: Vec3) -> Option<Vec2> {
        let uv = self.intrinsics.project(self.pose?.to_device(p))?;
        Some(self.unmirror(uv))
    }

    /// Where a floor point appears in the image: through the pose, else the inverse floor
    /// homography.
    pub fn project_floor(&self, p: Vec3) -> Option<Vec2> {
        if self.pose.is_some() {
            return self.project(Vec3::new(p.x, 0.0, p.z));
        }
        let h = self.floor_homography?;
        let inv = DMat3::from_cols_array_2d(&h).transpose().inverse();
        let q = inv * DVec3::new(p.x as f64, p.z as f64, 1.0);
        (q.z.abs() > 1e-12 && inv.is_finite()).then(|| self.unmirror(Vec2::new((q.x / q.z) as f32, (q.y / q.z) as f32)))
    }

    /// The floor point under an image point (feet): the pose if known, else the floor homography.
    pub fn floor_point(&self, uv: Vec2) -> Option<Vec3> {
        if let Some(hit) = self.ray(uv).and_then(|r| r.hit_floor()) {
            return Some(hit);
        }
        let h = self.floor_homography?;
        let m = DMat3::from_cols_array_2d(&h).transpose();
        let q = self.unmirror(uv);
        let r = m * DVec3::new(q.x as f64, q.y as f64, 1.0);
        (r.z.abs() > 1e-12).then(|| Vec3::new((r.x / r.z) as f32, 0.0, (r.y / r.z) as f32))
    }

    /// A head (or any body point) seen at `uv`, for a person whose feet are at `feet` on the
    /// floor: the point on the vertical line through the feet closest to the camera ray.
    pub fn point_above(&self, feet: Vec3, uv: Vec2) -> Option<Vec3> {
        let ray = self.ray(uv)?;
        let (a, u) = (Vec3::new(feet.x, 0.0, feet.z), Vec3::Y);
        let w0 = a - ray.origin;
        let b = u.dot(ray.dir);
        let denom = 1.0 - b * b;
        if denom.abs() < 1e-6 {
            return None;
        }
        let s = (b * ray.dir.dot(w0) - u.dot(w0)) / denom;
        Some(a + u * s.max(0.0))
    }

    /// The reprojection error of each stored point, in pixels of `intrinsics.width`.
    pub fn point_errors_px(&self) -> Vec<Option<f32>> {
        let px = |uv: Vec2| self.intrinsics.to_px(uv);
        self.points
            .iter()
            .map(|p| {
                let got = if self.pose.is_some() {
                    self.project(p.room).map(|uv| self.unmirror(uv))
                } else {
                    self.project_floor(p.room).map(|uv| self.unmirror(uv))
                }?;
                Some(px(got).distance(px(p.image)) as f32)
            })
            .collect()
    }
}

/// A typical webcam's horizontal field of view, the starting guess for its lens.
pub const DEFAULT_CAMERA_HFOV: f32 = 70.0;
