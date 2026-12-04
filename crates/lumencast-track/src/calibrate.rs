//! Camera picture to projector output mapping from four point pairs (a planar homography, e.g.
//! for the floor people stand on). Serialised as the eight points; the matrices are rebuilt on
//! load, so a stored calibration can never disagree with its points.

use glam::{DVec2, DVec3, Vec2};
use lumencast_core::homography::Homography;
use serde::{Deserialize, Serialize};

use crate::TrackError;

/// The stored form: four corresponding points, normalized 0..1 (x right, y down).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct CalibrationPoints {
    camera: [Vec2; 4],
    projector: [Vec2; 4],
}

/// Maps normalized camera coordinates (as in [`crate::Person`], unmirrored) to normalized
/// projector output coordinates and back. Use [`crate::Person::feet`] for people on a floor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "CalibrationPoints", into = "CalibrationPoints")]
pub struct CameraToProjector {
    points: CalibrationPoints,
    forward: Homography,
    backward: Homography,
}

impl TryFrom<CalibrationPoints> for CameraToProjector {
    type Error = TrackError;

    fn try_from(p: CalibrationPoints) -> Result<Self, TrackError> {
        Self::new(p.camera, p.projector)
    }
}

impl From<CameraToProjector> for CalibrationPoints {
    fn from(c: CameraToProjector) -> Self {
        c.points
    }
}

/// Maps `p` and rejects points on or beyond the horizon (homogeneous w <= 0).
fn apply(h: &Homography, p: Vec2) -> Option<Vec2> {
    let q = h.0 * DVec3::new(f64::from(p.x), f64::from(p.y), 1.0);
    (q.z > 1e-12).then(|| (q.truncate() / q.z).as_vec2())
}

fn centre(points: &[DVec2; 4]) -> DVec2 {
    points.iter().sum::<DVec2>() / 4.0
}

impl CameraToProjector {
    /// `camera[i]` (where a marker appears in the camera picture) corresponds to
    /// `projector[i]` (where it is in the projector output). Fails when three points of either
    /// set are on one line, or a point is not a number.
    pub fn new(camera: [Vec2; 4], projector: [Vec2; 4]) -> Result<Self, TrackError> {
        if camera.iter().chain(&projector).any(|p| !p.is_finite()) {
            return Err(TrackError::InvalidCalibration("a calibration point is not a number".into()));
        }
        let (src, dst) = (camera.map(|p| p.as_dvec2()), projector.map(|p| p.as_dvec2()));
        let forward = Homography::from_points(&src, &dst).ok_or_else(|| {
            TrackError::InvalidCalibration("three of the four points are on one line; spread them out".into())
        })?;
        let backward = forward
            .inverse()
            .ok_or_else(|| TrackError::InvalidCalibration("the points do not define a reversible mapping".into()))?;
        Ok(Self {
            points: CalibrationPoints { camera, projector },
            forward: forward.oriented_at(centre(&src)),
            backward: backward.oriented_at(centre(&dst)),
        })
    }

    /// Camera point to projector point; `None` beyond the plane's horizon.
    pub fn map(&self, camera: Vec2) -> Option<Vec2> {
        apply(&self.forward, camera)
    }

    /// Projector point to camera point; `None` beyond the horizon.
    pub fn unmap(&self, projector: Vec2) -> Option<Vec2> {
        apply(&self.backward, projector)
    }

    pub fn camera_points(&self) -> [Vec2; 4] {
        self.points.camera
    }

    pub fn projector_points(&self) -> [Vec2; 4] {
        self.points.projector
    }
}
