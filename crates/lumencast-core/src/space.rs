//! The real room, in metres, and how cameras and projectors sit in it.
//!
//! Room frame (shared by everything that tracks people or calibrates devices):
//! x to the right along the main wall, y up, z out of the wall towards the audience. The main
//! wall is the plane z = 0, the floor is y = 0, the origin is the wall's bottom-left corner on
//! the floor.
//!
//! The 3D practice room of the editor (its "world" coordinates, which projector placements use)
//! has the same axes, shifted: the room frame's origin sits at [`ROOM_ORIGIN`] in it, so the
//! practice room's back wall is the main wall. Use [`world_from_room`] and [`room_from_world`]
//! to go between the two.
//!
//! Camera frame (OpenCV convention): x right, y down, z forward (the viewing direction).
//! Image coordinates are normalised 0..1 (u right, v down) so calibrations survive a change of
//! capture resolution.

use glam::{DVec2, Mat4, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::calib::{self, CalibError, LensPrior, Match};
use crate::project::{Placement, Projector};

/// The main wall's width (metres) when it has not been measured (`Space::wall_size`). The 3D
/// practice room centres a wall this wide ([`ROOM_ORIGIN`]), and the people simulation, the
/// virtual cameras and "Aim at the room" assume it too, so everything lines up.
pub const DEFAULT_ROOM_WALL: f32 = crate::scene::DEFAULT_WALL_WIDTH;
/// Most camera touch alignments a project may keep. A real setup needs one per projector-camera
/// pair; this ceiling stops a looping `align-camera P cam-N point …` client from growing the list
/// without bound.
pub const MAX_ALIGNMENTS: usize = 128;

/// Where the room frame's origin (the main wall's bottom-left corner on the floor) is in the 3D
/// practice room: its back wall (z = -3) is the main wall, and a [`DEFAULT_ROOM_WALL`] wide wall
/// from x = 0 is centred in it.
pub const ROOM_ORIGIN: Vec3 = Vec3::new(-DEFAULT_ROOM_WALL / 2.0, 0.0, -3.0);

/// Where a camera looks to see people in front of a `width` wide main wall: waist height, 1.8 m
/// out from the middle of the wall.
pub fn room_target(width: f32) -> Vec3 {
    Vec3::new(width * 0.5, 0.9, 1.8)
}

/// A room point (metres) in the 3D practice room's world coordinates.
pub fn world_from_room(p: Vec3) -> Vec3 {
    p + ROOM_ORIGIN
}

/// A point of the 3D practice room in room coordinates.
pub fn room_from_world(p: Vec3) -> Vec3 {
    p - ROOM_ORIGIN
}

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

    /// The horizontal field of view in degrees.
    pub fn hfov_degrees(&self) -> f32 {
        (2.0 * (0.5 / self.fx.max(1e-6)).atan()).to_degrees()
    }

    fn size(&self) -> DVec2 {
        DVec2::new(self.width.max(1) as f64, self.height.max(1) as f64)
    }

    /// The lens in pixels (square pixels: the two focal lengths averaged).
    pub fn lens(&self) -> calib::Lens {
        let s = self.size();
        calib::Lens {
            f: 0.5 * (self.fx as f64 * s.x + self.fy as f64 * s.y),
            cx: self.cx as f64 * s.x,
            cy: self.cy as f64 * s.y,
        }
    }

    /// Intrinsics of a `width` × `height` image from a lens in pixels.
    pub fn from_lens(width: u32, height: u32, lens: &calib::Lens) -> Self {
        let (w, h) = (width.max(1) as f64, height.max(1) as f64);
        Self {
            width,
            height,
            fx: (lens.f / w) as f32,
            fy: (lens.f / h) as f32,
            cx: (lens.cx / w) as f32,
            cy: (lens.cy / h) as f32,
        }
    }

    /// A normalised image point in pixels of this image size.
    pub fn to_px(&self, uv: Vec2) -> DVec2 {
        DVec2::new(uv.x as f64, uv.y as f64) * self.size()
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

    /// The viewing direction in the room.
    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::Z
    }

    fn from_solution(s: &calib::Solution) -> Self {
        let r = s.rotation.as_mat3();
        let p = s.position.as_vec3();
        Self { rotation: Quat::from_mat3(&r).normalize(), position: p }
    }
}

/// A projected calibration dot: where it is in the projector's image and where it landed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dot {
    /// Image point 0..1 (x right, y down), like surface points.
    pub image: Vec2,
    /// Where it lands in the room (metres), once measured.
    #[serde(default)]
    pub room: Option<Vec3>,
}

/// One projector's calibration against the room (true 3D mapping).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectorCalibration {
    pub projector: u32,
    /// The solved lens, or the starting guess from the placement before solving.
    pub intrinsics: Intrinsics,
    /// The solved pose (`None` until solved).
    #[serde(default)]
    pub pose: Option<Pose>,
    #[serde(default)]
    pub error_px: Option<f32>,
    /// The dots it is solved from.
    #[serde(default)]
    pub dots: Vec<Dot>,
}

impl ProjectorCalibration {
    /// A fresh calibration of `p` with `count` dots laid out around its masks.
    pub fn start(p: &Projector, count: usize) -> Self {
        let masks: Vec<_> = p.surfaces.iter().filter(|s| s.is_mask()).map(|s| s.shape.clone()).collect();
        let dots = dot_layout(count, &masks, p.aspect()).into_iter().map(|image| Dot { image, room: None }).collect();
        let (intrinsics, _) = placement_pinhole(&p.placement, p.width, p.height);
        Self { projector: p.id, intrinsics, pose: None, error_px: None, dots }
    }

    /// Dots with a measured room point.
    pub fn measured(&self) -> usize {
        self.dots.iter().filter(|d| d.room.is_some()).count()
    }

    /// Where a room point lands on the projector image (0..1), once solved.
    pub fn project(&self, p: Vec3) -> Option<Vec2> {
        self.intrinsics.project(self.pose?.to_device(p))
    }

    /// The ray of light through a point of the projector image (0..1), once solved.
    pub fn ray(&self, uv: Vec2) -> Option<Ray> {
        let pose = self.pose?;
        let dir = (pose.rotation * self.intrinsics.unproject(uv)).normalize_or_zero();
        (dir != Vec3::ZERO).then_some(Ray { origin: pose.position, dir })
    }

    /// The reprojection error of each dot in pixels (`None`: not measured, or not solved).
    pub fn dot_errors_px(&self) -> Vec<Option<f32>> {
        self.dots
            .iter()
            .map(|d| {
                let got = self.project(d.room?)?;
                Some(self.intrinsics.to_px(got).distance(self.intrinsics.to_px(d.image)) as f32)
            })
            .collect()
    }

    /// Solves the lens and pose from the measured dots. The prior comes from the placement:
    /// its throw ratio as the starting focal length, its lens shift as the principal point.
    /// With every dot on one plane only the focal length is measured.
    pub fn solve(&mut self, placement: &Placement) -> Result<calib::Solution, CalibError> {
        let (w, h) = (self.intrinsics.width.max(1), self.intrinsics.height.max(1));
        let matches: Vec<Match> = self
            .dots
            .iter()
            .filter_map(|d| Some(Match { room: d.room?.as_dvec3(), px: self.intrinsics.to_px(d.image) }))
            .collect();
        let prior = LensPrior::projector((w, h), placement.throw_ratio as f64, placement.lens_shift_v as f64);
        let s = calib::solve_auto(&matches, &prior)?;
        self.intrinsics = Intrinsics::from_lens(w, h, &s.lens);
        self.pose = Some(Pose::from_solution(&s));
        self.error_px = Some(s.rms_px as f32);
        Ok(s)
    }
}

/// A 3D scan of the venue (e.g. iPhone LiDAR exported as GLB/OBJ/PLY) placed in the room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScanRef {
    /// Path to the scan file, relative to the project file when inside its folder.
    pub path: String,
    /// Room-from-scan transform (column-major 4x4), set by aligning floor and wall.
    pub transform: [f32; 16],
    /// Scan units to metres (1: the file is in metres, as iPhone scanning apps export).
    #[serde(default = "one")]
    pub scale: f32,
    /// The points clicked to align it (scan units), so the scale can change afterwards.
    #[serde(default)]
    pub align: Option<ScanAlign>,
}

fn one() -> f32 {
    1.0
}

/// The clicks that align a scan: three floor points and two points along the bottom of the main
/// wall, in the scan's own units.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScanAlign {
    pub floor: [Vec3; 3],
    pub wall: [Vec3; 2],
}

impl ScanRef {
    /// A scan placed as it is, in metres (aligned later).
    pub fn new(path: String) -> Self {
        Self { path, transform: Mat4::IDENTITY.to_cols_array(), scale: 1.0, align: None }
    }

    pub fn room_from_scan(&self) -> Mat4 {
        Mat4::from_cols_array(&self.transform)
    }

    /// The scan in the 3D practice room's coordinates.
    pub fn world_from_scan(&self) -> Mat4 {
        Mat4::from_translation(ROOM_ORIGIN) * self.room_from_scan()
    }

    /// Sets the transform from the alignment clicks (or, without them, a plain scale) for the
    /// current `scale`. `inside` is a point of the scan inside the room (its centre), which
    /// tells the floor's up side and which way the wall faces. Returns false if the clicks do
    /// not define a frame.
    pub fn update_transform(&mut self, inside: Vec3) -> bool {
        let m = match self.align {
            Some(a) => match crate::align::room_from_scan(&a, self.scale, inside) {
                Some(m) => m,
                None => return false,
            },
            None => Mat4::from_scale(Vec3::splat(self.scale)),
        };
        self.transform = m.to_cols_array();
        true
    }
}

/// A surface drawn on the scan in 3D: its outline in room metres. Its points on the projector
/// image are these projected through the projector's calibration (or its placement), and are
/// computed again whenever the calibration changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceAnchor {
    pub surface: u32,
    pub points: Vec<Vec3>,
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
    /// Surfaces drawn on the scan in 3D.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anchors: Vec<SurfaceAnchor>,
    /// Cameras aligned to projectors (camera picture → projector image for the wall), for the
    /// people mask and the people effects' "Aligned to projector" mapping.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alignments: Vec<crate::people_mask::CameraAlignment>,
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
            anchors: Vec::new(),
            alignments: Vec::new(),
        }
    }
}

impl Space {
    pub fn camera(&self, name: &str) -> Option<&CameraCalibration> {
        self.cameras.iter().find(|c| c.camera == name)
    }

    pub fn camera_mut(&mut self, name: &str) -> Option<&mut CameraCalibration> {
        self.cameras.iter_mut().find(|c| c.camera == name)
    }

    /// Replaces (or adds) a camera's calibration.
    pub fn set_camera(&mut self, cal: CameraCalibration) {
        match self.camera_mut(&cal.camera) {
            Some(c) => *c = cal,
            None => self.cameras.push(cal),
        }
    }

    pub fn projector(&self, id: u32) -> Option<&ProjectorCalibration> {
        self.projectors.iter().find(|p| p.projector == id)
    }

    pub fn projector_mut(&mut self, id: u32) -> Option<&mut ProjectorCalibration> {
        self.projectors.iter_mut().find(|p| p.projector == id)
    }

    /// The alignment saved for exactly this projector and camera.
    pub fn alignment(&self, projector: u32, camera: Option<&str>) -> Option<&crate::people_mask::CameraAlignment> {
        self.alignments.iter().find(|a| a.projector == projector && a.camera.as_deref() == camera)
    }

    /// Replaces (or adds) the alignment of its projector and camera.
    pub fn set_alignment(&mut self, a: crate::people_mask::CameraAlignment) {
        match self.alignments.iter_mut().find(|o| o.projector == a.projector && o.camera == a.camera) {
            Some(o) => *o = a,
            None => self.alignments.push(a),
        }
    }

    pub fn anchor(&self, surface: u32) -> Option<&SurfaceAnchor> {
        self.anchors.iter().find(|a| a.surface == surface)
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The main wall's width: measured, or [`DEFAULT_ROOM_WALL`].
    pub fn wall_width(&self) -> f32 {
        self.wall_size.map_or(DEFAULT_ROOM_WALL, |s| s.x)
    }

    /// A few lines on what is calibrated, for `list`, agents and the panel.
    pub fn summary(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(s) = &self.scan {
            let state = if s.align.is_some() { "aligned" } else { "not aligned yet" };
            let scale = if (s.scale - 1.0).abs() > 1e-6 { format!(", scale {}", s.scale) } else { String::new() };
            out.push(format!("scan {} ({state}{scale})", crate::source::file_name(&s.path)));
        }
        if let Some(w) = self.wall_size {
            out.push(format!("main wall {:.2} x {:.2} m", w.x, w.y));
        }
        for p in &self.projectors {
            let state = match (p.pose, p.error_px) {
                (Some(_), Some(e)) => format!("calibrated, {e:.1} px rms"),
                _ => "calibration started".into(),
            };
            out.push(format!("P{}: {state}, {} of {} dots measured", p.projector, p.measured(), p.dots.len()));
        }
        for c in &self.cameras {
            let how = c.method.map_or("", CameraMethod::label);
            let state = match (c.pose.is_some(), c.floor_homography.is_some()) {
                (true, _) => "pose",
                (false, true) => "floor only",
                _ => "not calibrated",
            };
            let err = c.error_px.map_or(String::new(), |e| format!(", {e:.1} px rms"));
            out.push(format!("camera '{}': {state} ({how}, {} points{err})", c.camera, c.points.len()));
        }
        for a in &self.alignments {
            let cam = a.camera.as_deref().unwrap_or("default camera");
            out.push(format!("camera '{cam}' on P{}: {}", a.projector, a.describe()));
        }
        if !self.anchors.is_empty() {
            let ids: Vec<String> = self.anchors.iter().map(|a| format!("S{}", a.surface)).collect();
            out.push(format!("surfaces drawn on the scan: {}", ids.join(" ")));
        }
        out
    }

    /// Projects every surface drawn on the scan onto its projector again (after a calibration
    /// or a placement change). Anchors of surfaces that are gone are dropped. Returns the ids of
    /// the surfaces whose points changed.
    pub fn sync_anchors(project: &mut crate::Project) -> Vec<u32> {
        let mut changed = Vec::new();
        let space = std::mem::take(&mut project.space);
        let mut kept = Vec::new();
        for a in &space.anchors {
            let Some(owner) = project.owner_of(a.surface) else { continue };
            kept.push(a.clone());
            let Some(p) = project.projector(owner) else { continue };
            let (k, pose) = match space.projector(owner) {
                Some(ProjectorCalibration { intrinsics, pose: Some(pose), .. }) => (*intrinsics, *pose),
                _ => placement_pinhole(&p.placement, p.width, p.height),
            };
            let uv: Option<Vec<Vec2>> = a.points.iter().map(|q| k.project(pose.to_device(*q))).collect();
            let Some(uv) = uv else { continue };
            let Some(s) = project.surface_mut(a.surface) else { continue };
            let pts = s.shape.points_mut();
            if pts.len() == uv.len() {
                let new: Vec<Vec2> = uv.iter().map(|p| crate::surface::clamp_point(*p)).collect();
                if pts.iter().zip(&new).any(|(a, b)| a.distance(*b) > 1e-6) {
                    pts.copy_from_slice(&new);
                    changed.push(a.surface);
                }
            }
        }
        project.space = Space { anchors: kept, ..space };
        changed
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

/// Image → floor homography from four or more image points and floor positions (x, z), least
/// squares over all of them.
pub fn floor_homography_n(image: &[Vec2], floor_xz: &[Vec2]) -> Option<[[f64; 3]; 3]> {
    if image.len() == 4 && floor_xz.len() == 4 {
        return floor_homography(
            &[image[0], image[1], image[2], image[3]],
            &[floor_xz[0], floor_xz[1], floor_xz[2], floor_xz[3]],
        );
    }
    let d = |p: &Vec2| DVec2::new(p.x as f64, p.y as f64);
    let h = calib::homography(&image.iter().map(d).collect::<Vec<_>>(), &floor_xz.iter().map(d).collect::<Vec<_>>())?;
    Some(h.transpose().to_cols_array_2d())
}

#[path = "space_camera.rs"]
mod camera;
#[path = "space_placement.rs"]
mod placement;

pub use camera::*;
pub use placement::*;

#[cfg(test)]
#[path = "space_tests.rs"]
mod tests;
