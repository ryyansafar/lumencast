//! The real room, in metres, and how cameras and projectors sit in it.
//!
//! Room frame (shared by everything that tracks people or calibrates devices):
//! x to the right along the main wall, y up, z out of the wall towards the audience. The main
//! wall is the plane z = 0, the floor is y = 0, the origin is the wall's bottom-left corner on
//! the floor.
//!
//! Camera frame (OpenCV convention): x right, y down, z forward (the viewing direction).
//! Image coordinates are normalised 0..1 (u right, v down) so calibrations survive a change of
//! capture resolution.

use glam::{DMat3, DVec2, DVec3, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// A ray in the room: `origin + t * dir` for t ≥ 0. `dir` is unit length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
}

impl Ray {
    /// Where the ray meets the plane `dot(n, p) = d`, if in front of the origin.
    pub fn intersect_plane(&self, n: Vec3, d: f32) -> Option<Vec3> {
        let denom = n.dot(self.dir);
        if denom.abs() < 1e-6 {
            return None;
        }
        let t = (d - n.dot(self.origin)) / denom;
        (t > 0.0).then(|| self.origin + self.dir * t)
    }

    /// The floor (y = 0).
    pub fn hit_floor(&self) -> Option<Vec3> {
        self.intersect_plane(Vec3::Y, 0.0)
    }

    /// The main wall (z = 0).
    pub fn hit_wall(&self) -> Option<Vec3> {
        self.intersect_plane(Vec3::Z, 0.0)
    }
}

/// Pinhole lens model in normalised image units (fx = focal length / image width, etc.).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Intrinsics {
    /// Capture size the calibration was made at (for display only; maths is normalised).
    pub width: u32,
    pub height: u32,
    pub fx: f32,
    pub fy: f32,
    pub cx: f32,
    pub cy: f32,
}

impl Intrinsics {
    /// A lens from its horizontal field of view, square pixels, centred principal point.
    pub fn from_hfov(width: u32, height: u32, hfov_degrees: f32) -> Self {
        let fx = 0.5 / (hfov_degrees.to_radians() * 0.5).tan();
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        Self { width, height, fx, fy: fx * aspect, cx: 0.5, cy: 0.5 }
    }

    /// Direction in camera space through a normalised image point (not unit length).
    pub fn unproject(&self, uv: Vec2) -> Vec3 {
        Vec3::new((uv.x - self.cx) / self.fx, (uv.y - self.cy) / self.fy, 1.0)
    }

    /// Normalised image point of a camera-space point, if it is in front of the camera.
    pub fn project(&self, p: Vec3) -> Option<Vec2> {
        (p.z > 1e-6).then(|| Vec2::new(self.cx + self.fx * p.x / p.z, self.cy + self.fy * p.y / p.z))
    }
}

/// Where a device sits: maps device (camera) space to room space.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub rotation: Quat,
    /// The device's optical centre in room metres.
    pub position: Vec3,
}

impl Pose {
    pub fn to_room(&self, p: Vec3) -> Vec3 {
        self.rotation * p + self.position
    }

    pub fn to_device(&self, p: Vec3) -> Vec3 {
        self.rotation.inverse() * (p - self.position)
    }

    /// A device at `position` looking at `target`, with room-up roughly up in the image.
    pub fn look_at(position: Vec3, target: Vec3) -> Self {
        let forward = (target - position).normalize_or(Vec3::NEG_Z);
        let mut right = forward.cross(Vec3::Y);
        if right.length_squared() < 1e-8 {
            right = Vec3::X;
        }
        let right = right.normalize();
        let down = forward.cross(right).normalize();
        let m = glam::Mat3::from_cols(right, down, forward);
        Self { rotation: Quat::from_mat3(&m).normalize(), position }
    }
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
}

impl CameraCalibration {
    fn unmirror(&self, uv: Vec2) -> Vec2 {
        if self.mirrored {
            Vec2::new(1.0 - uv.x, uv.y)
        } else {
            uv
        }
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
}

/// One projector's calibration against the room (true 3D mapping).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectorCalibration {
    pub projector: u32,
    pub intrinsics: Intrinsics,
    pub pose: Pose,
    #[serde(default)]
    pub error_px: Option<f32>,
}

/// A 3D scan of the venue (e.g. iPhone LiDAR exported as GLB/OBJ/PLY) placed in the room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScanRef {
    /// Path to the scan file, relative to the project file when inside its folder.
    pub path: String,
    /// Room-from-scan transform (column-major 4x4), set by aligning floor and wall.
    pub transform: [f32; 16],
}

/// Everything Lumencast knows about the real room. Saved with the project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Space {
    #[serde(default)]
    pub scan: Option<ScanRef>,
    /// Real size of the main wall area in metres (width, height), when measured.
    #[serde(default)]
    pub wall_size: Option<Vec2>,
    #[serde(default)]
    pub cameras: Vec<CameraCalibration>,
    #[serde(default)]
    pub projectors: Vec<ProjectorCalibration>,
    /// Where a viewer stands for illusions when nobody is tracked (eye position).
    #[serde(default = "default_sweet_spot")]
    pub sweet_spot: Vec3,
}

fn default_sweet_spot() -> Vec3 {
    Vec3::new(1.5, 1.6, 4.0)
}

impl Default for Space {
    fn default() -> Self {
        Self {
            scan: None,
            wall_size: None,
            cameras: Vec::new(),
            projectors: Vec::new(),
            sweet_spot: default_sweet_spot(),
        }
    }
}

impl Space {
    pub fn camera(&self, name: &str) -> Option<&CameraCalibration> {
        self.cameras.iter().find(|c| c.camera == name)
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Image → floor homography from four (or more, least-squares on the first four) image points
/// and their floor positions (x, z), using the core homography solver.
pub fn floor_homography(image: &[Vec2; 4], floor_xz: &[Vec2; 4]) -> Option<[[f64; 3]; 3]> {
    let src = image.map(|p| DVec2::new(p.x as f64, p.y as f64));
    let dst = floor_xz.map(|p| DVec2::new(p.x as f64, p.y as f64));
    let h = crate::homography::Homography::from_points(&src, &dst)?;
    Some(h.0.transpose().to_cols_array_2d())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> CameraCalibration {
        CameraCalibration {
            camera: "test".into(),
            intrinsics: Intrinsics::from_hfov(1280, 720, 70.0),
            pose: Some(Pose::look_at(Vec3::new(1.5, 2.0, 5.0), Vec3::new(1.5, 1.0, 0.0))),
            floor_homography: None,
            mirrored: false,
            error_px: None,
        }
    }

    #[test]
    fn project_and_ray_round_trip() {
        let cam = camera();
        for p in [Vec3::new(1.0, 1.5, 0.0), Vec3::new(2.2, 0.3, 1.0), Vec3::new(1.5, 1.0, 0.0)] {
            let uv = cam.project(p).expect("in view");
            let ray = cam.ray(uv).unwrap();
            let closest = ray.origin + ray.dir * (p - ray.origin).dot(ray.dir);
            assert!(closest.distance(p) < 1e-4, "{p:?} → {uv:?} → {closest:?}");
        }
        let centre = cam.project(Vec3::new(1.5, 1.0, 0.0)).unwrap();
        assert!(centre.distance(Vec2::splat(0.5)) < 1e-4, "look_at target is the image centre");
    }

    #[test]
    fn image_up_is_room_up() {
        let cam = camera();
        let high = cam.project(Vec3::new(1.5, 1.8, 0.0)).unwrap();
        let low = cam.project(Vec3::new(1.5, 0.2, 0.0)).unwrap();
        assert!(high.y < low.y, "higher in the room is higher in the picture (smaller v)");
        let left = cam.project(Vec3::new(0.5, 1.0, 0.0)).unwrap();
        assert!(left.x < 0.5, "room left is image left");
    }

    #[test]
    fn feet_on_the_floor_and_head_above_them() {
        let cam = camera();
        let feet = Vec3::new(2.0, 0.0, 2.0);
        let head = Vec3::new(2.0, 1.7, 2.0);
        let got_feet = cam.floor_point(cam.project(feet).unwrap()).unwrap();
        assert!(got_feet.distance(feet) < 1e-3);
        let got_head = cam.point_above(got_feet, cam.project(head).unwrap()).unwrap();
        assert!(got_head.distance(head) < 1e-3, "{got_head:?}");
    }

    #[test]
    fn floor_homography_without_a_pose() {
        let cam = camera();
        let floor = [Vec2::new(0.5, 1.0), Vec2::new(2.5, 1.0), Vec2::new(2.5, 3.0), Vec2::new(0.5, 3.0)];
        let image = floor.map(|f| cam.project(Vec3::new(f.x, 0.0, f.y)).unwrap());
        let h_only =
            CameraCalibration { pose: None, floor_homography: floor_homography(&image, &floor), ..cam.clone() };
        let p = Vec3::new(1.7, 0.0, 2.4);
        let got = h_only.floor_point(cam.project(p).unwrap()).unwrap();
        assert!(got.distance(p) < 1e-3, "{got:?}");
    }

    #[test]
    fn mirrored_cameras_flip_u() {
        let mut cam = camera();
        let p = Vec3::new(0.8, 1.2, 0.5);
        let uv = cam.project(p).unwrap();
        cam.mirrored = true;
        let flipped = cam.project(p).unwrap();
        assert!((flipped.x - (1.0 - uv.x)).abs() < 1e-5);
        assert!(cam.ray(flipped).unwrap().dir.distance(camera().ray(uv).unwrap().dir) < 1e-5);
    }

    #[test]
    fn space_serde_round_trip_and_default() {
        let space = Space { cameras: vec![camera()], wall_size: Some(Vec2::new(3.0, 2.0)), ..Space::default() };
        let text = ron::to_string(&space).unwrap();
        assert_eq!(ron::from_str::<Space>(&text).unwrap(), space);
        assert_eq!(ron::from_str::<Space>("()").unwrap(), Space::default());
    }
}
