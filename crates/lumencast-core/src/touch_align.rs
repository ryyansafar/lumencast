//! "Touch the dots": aligning a camera to a projector by touching projected targets with a
//! hand, like calibrating a smart board.
//!
//! The projector shows numbered targets (4 or 9); the person touches the current one and holds
//! still for a second ([`crate::tap::DwellSet`]); the hand's tip in the camera picture
//! ([`crate::hand_tip`]) is paired with the target's projector point. Once 4 touches are in, a
//! provisional camera → projector homography lets the projector show where the camera sees each
//! hand; each new touch refines it. The result is a [`CameraAlignment`], the same as the dots
//! give, so every aligned effect and the people mask use it.
//!
//! The wall is flat, so the homography is exact for anything touching the wall (drawing),
//! whatever the camera's angle; for a body away from the wall it is only approximate. Only
//! keypoints and the person mask are used, never dark regions: shadows are ignored.
//!
//! When the camera looks along the wall at a grazing angle, the touched points also tell where
//! the wall is in its picture ([`WallBand`]): a hand inside that band touches the wall.

use glam::{DMat3, DVec2, Vec2};

use crate::people_mask::{apply, AlignPoint, CameraAlignment, MIN_ALIGN_POINTS};
use crate::tap::DwellSet;

/// The four targets (corners) of a quick touch alignment.
pub const TOUCH4: [Vec2; 4] =
    [Vec2::new(0.15, 0.15), Vec2::new(0.85, 0.15), Vec2::new(0.85, 0.85), Vec2::new(0.15, 0.85)];

/// The targets of `count` touches: 4 corners, or the 3 x 3 grid of the dots. The corners come
/// first, so the first 4 touches already give a mapping (no three of them on a line).
pub fn touch_targets(count: usize) -> Vec<Vec2> {
    let mut out = TOUCH4.to_vec();
    if count > 4 {
        let (lo, mid, hi) = (0.15, 0.5, 0.85);
        out.extend([(mid, mid), (mid, lo), (hi, mid), (mid, hi), (lo, mid)].map(|(x, y)| Vec2::new(x, y)));
    }
    out
}

/// A touch further than this from the current target (projector image units) is refused once
/// a provisional mapping exists.
pub const REJECT_RADIUS: f32 = 0.18;
/// Two touches closer than this in the camera picture are the same spot touched twice.
pub const SAME_SPOT: f32 = 0.025;

/// What a frame of [`TouchAlign::feed`] did.
#[derive(Clone, Debug, PartialEq)]
pub enum TouchEvent {
    Nothing,
    /// Target `i` was touched (0-based).
    Captured(usize),
    /// A hold was refused, and why.
    Refused(String),
    /// The last target was touched.
    Done,
}

/// The touch alignment in progress.
#[derive(Clone, Debug, Default)]
pub struct TouchAlign {
    /// The targets (projector image, 0..1).
    pub targets: Vec<Vec2>,
    /// The touches so far, one per target in order.
    pub points: Vec<AlignPoint>,
    dwell: DwellSet,
    /// Camera → projector from the touches (4 or more).
    provisional: Option<DMat3>,
    /// A saved alignment, the best guess until the touches give their own.
    saved: Option<DMat3>,
}

impl TouchAlign {
    /// `count` targets (4 or 9); `saved`: the alignment saved so far, if any.
    pub fn new(count: usize, saved: Option<DMat3>) -> Self {
        Self { targets: touch_targets(count), saved, ..Self::default() }
    }

    /// The target to touch now, if any are left.
    pub fn current(&self) -> Option<usize> {
        (self.points.len() < self.targets.len()).then_some(self.points.len())
    }

    pub fn is_done(&self) -> bool {
        self.current().is_none()
    }

    /// The best camera → projector mapping now: from the touches, else the saved one.
    pub fn mapping(&self) -> Option<&DMat3> {
        self.provisional.as_ref().or(self.saved.as_ref())
    }

    /// True once the touches themselves give a mapping.
    pub fn has_provisional(&self) -> bool {
        self.provisional.is_some()
    }

    /// Where a camera picture point lands on the projector, through [`Self::mapping`].
    pub fn to_projector(&self, camera: Vec2) -> Option<Vec2> {
        let m = self.mapping()?;
        apply(m, camera.as_dvec2()).map(|p| p.as_vec2())
    }

    /// Where a projector point is seen in the camera picture, through [`Self::mapping`].
    pub fn to_camera(&self, projector: Vec2) -> Option<Vec2> {
        let m = self.mapping()?.inverse();
        apply(&m, projector.as_dvec2()).map(|p| p.as_vec2())
    }

    /// How far the most advanced hold is, 0..1.
    pub fn progress(&self, now: f64) -> f32 {
        self.dwell.progress(now)
    }

    /// Feeds this picture's candidate hand tips (key, camera point) at `now` (seconds).
    pub fn feed(&mut self, tips: &[(u64, Vec2)], now: f64) -> TouchEvent {
        let Some(i) = self.current() else { return TouchEvent::Nothing };
        let Some(camera) = self.dwell.update(tips, now) else { return TouchEvent::Nothing };
        if self.points.iter().any(|p| p.camera.distance(camera) < SAME_SPOT) {
            return TouchEvent::Refused("That spot was already touched: touch the next target".into());
        }
        let target = self.targets[i];
        if let Some(on) = self.provisional.as_ref().and_then(|m| apply(m, camera.as_dvec2())) {
            if on.as_vec2().distance(target) > REJECT_RADIUS {
                return TouchEvent::Refused(format!(
                    "That touch was far from target {}: touch target {} itself",
                    i + 1,
                    i + 1
                ));
            }
        }
        self.points.push(AlignPoint { camera, projector: target });
        self.refresh();
        if self.is_done() {
            TouchEvent::Done
        } else {
            TouchEvent::Captured(i)
        }
    }

    /// Takes back the last touch.
    pub fn undo(&mut self) {
        self.points.pop();
        self.dwell.clear();
        self.refresh();
    }

    /// Starts again from the first target.
    pub fn restart(&mut self) {
        self.points.clear();
        self.dwell.clear();
        self.provisional = None;
    }

    fn refresh(&mut self) {
        self.provisional = None;
        if self.points.len() >= MIN_ALIGN_POINTS {
            let mut a = CameraAlignment::new(0, None);
            a.points = self.points.clone();
            if a.solve((1920, 1080)).is_ok() {
                self.provisional = a.matrix();
            }
        }
    }
}

/// Where the wall runs in the picture of a camera that looks along it (a grazing angle): the
/// wall's plane is seen almost edge-on, as a thin band. A hand tip inside the band is on the
/// wall; off the wall it leaves the band towards the room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallBand {
    /// A point on the band's centre line and its direction (square picture units).
    origin: Vec2,
    normal: Vec2,
    /// How far from the centre line still counts as touching.
    pub half_width: f32,
    aspect: f32,
}

/// A band is only used when the touched points are this thin (spread across / spread along).
pub const BAND_THIN: f32 = 0.12;
/// Margin added to the touched points' own spread (picture heights).
pub const BAND_MARGIN: f32 = 0.012;

impl WallBand {
    /// The band through `points` (camera picture, on the wall) in a picture `aspect` wide, if
    /// they lie along a thin band (at least 4 of them); `None` for a camera facing the wall.
    pub fn fit(points: &[Vec2], aspect: f32) -> Option<Self> {
        if points.len() < MIN_ALIGN_POINTS {
            return None;
        }
        let sq = |p: Vec2| DVec2::new(f64::from(p.x * aspect), f64::from(p.y));
        let n = points.len() as f64;
        let mean = points.iter().map(|p| sq(*p)).sum::<DVec2>() / n;
        let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
        for p in points {
            let d = sq(*p) - mean;
            xx += d.x * d.x;
            xy += d.x * d.y;
            yy += d.y * d.y;
        }
        // Eigenvalues of the 2x2 covariance.
        let tr = (xx + yy) / n;
        let det = (xx * yy - xy * xy) / (n * n);
        let disc = (tr * tr / 4.0 - det).max(0.0).sqrt();
        let (big, small) = (tr / 2.0 + disc, (tr / 2.0 - disc).max(0.0));
        if big <= 1e-9 || (small / big).sqrt() > f64::from(BAND_THIN) {
            return None;
        }
        let along = if xy.abs() > 1e-12 {
            DVec2::new(big * n - yy, xy).normalize()
        } else if xx >= yy {
            DVec2::X
        } else {
            DVec2::Y
        };
        let normal = DVec2::new(-along.y, along.x);
        let spread = points.iter().map(|p| (sq(*p) - mean).dot(normal).abs()).fold(0.0, f64::max);
        Some(Self { origin: mean.as_vec2(), normal: normal.as_vec2(), half_width: spread as f32 + BAND_MARGIN, aspect })
    }

    /// Distance of a picture point from the band's centre line, in picture heights.
    pub fn distance(&self, p: Vec2) -> f32 {
        (Vec2::new(p.x * self.aspect, p.y) - self.origin).dot(self.normal).abs()
    }

    /// True if a picture point is on the wall.
    pub fn touches(&self, p: Vec2) -> bool {
        self.distance(p) <= self.half_width
    }
}

#[cfg(test)]
#[path = "touch_align_tests.rs"]
mod tests;
