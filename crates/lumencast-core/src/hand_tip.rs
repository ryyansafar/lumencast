//! Where a bare hand points, in one camera's picture: the tip of the hand, for touching dots and
//! drawing on the wall without a pen.
//!
//! The pose model (COCO-17) gives wrists and elbows but no fingers, so the tip is found in two
//! ways and the better one is kept:
//! 1. **Mask extremity** (the more exact one): from the wrist, rays fan out in a cone around the
//!    forearm's direction and march through the person's segmentation mask; the farthest point
//!    still inside the person along the forearm is the tip of the hand.
//! 2. **Extrapolation** (the fallback): the wrist moved on along the forearm by a hand length,
//!    [`HAND_RATIO`] times the forearm's length in the picture.
//!
//! Only the segmentation model's mask is used. The tracker's fallback mask comes from the
//! difference with the empty room, so it also contains shadows (dark regions); snapping to it
//! could put the tip at the end of the arm's shadow. Keypoints below a confidence are ignored,
//! and [`TipTracker`] smooths tips (one-euro filter) and holds the last good one through short
//! dropouts, so projected colour flickering on skin does not make the tip jump.
//!
//! Every point is in the picture tracking uses (0..1, never mirrored).

use std::collections::BTreeMap;

use glam::Vec2;

use crate::people::{
    CameraPeople, Mask, Person2D, LEFT_ELBOW, LEFT_HIP, LEFT_SHOULDER, LEFT_WRIST, RIGHT_ELBOW, RIGHT_HIP,
    RIGHT_SHOULDER, RIGHT_WRIST,
};

/// Wrist to fingertip, as a share of the forearm (elbow to wrist): about 19 cm to 26 cm.
pub const HAND_RATIO: f32 = 0.7;
/// A wrist seen with less confidence is not used.
pub const MIN_WRIST_SCORE: f32 = 0.3;
/// An elbow (or shoulder) seen with less confidence gives no direction.
pub const MIN_ELBOW_SCORE: f32 = 0.2;
/// Half the opening of the cone searched around the forearm's direction, degrees.
pub const CONE_DEG: f32 = 25.0;
/// The mask is searched this many hand lengths from the wrist at most (never the whole body).
pub const SNAP_REACH: f32 = 1.6;
/// Mask alpha (0..1) that counts as the person.
pub const MASK_LEVEL: f32 = 0.5;
/// A tip lost for longer than this (seconds) is dropped; shorter gaps keep the last good one.
pub const TIP_HOLD: f64 = 0.2;
/// Rays in the cone.
const RAYS: usize = 9;
/// March steps per hand length.
const STEPS_PER_HAND: f32 = 14.0;

/// One hand's tip in one picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandTip {
    /// The tracker's id of the person (stable while they are followed).
    pub person: u32,
    /// 0 = the person's left hand, 1 = their right.
    pub hand: u8,
    pub at: Vec2,
    /// Found at the end of the mask (else extrapolated from the forearm).
    pub snapped: bool,
    /// The tip is above the hips: a raised hand, not one resting by the side.
    pub raised: bool,
}

impl HandTip {
    /// A key for dwell and stroke state: person and hand.
    pub fn key(&self) -> u64 {
        u64::from(self.person) * 2 + u64::from(self.hand.min(1))
    }
}

/// Maps between picture units (0..1 each way) and a square space where distances are honest.
#[derive(Clone, Copy)]
struct Square(f32);

impl Square {
    fn to(self, v: Vec2) -> Vec2 {
        Vec2::new(v.x * self.0, v.y)
    }
    fn from(self, v: Vec2) -> Vec2 {
        Vec2::new(v.x / self.0, v.y)
    }
}

/// The joints of hand 0 (left) or 1 (right): wrist, elbow, shoulder, hip.
fn joints(hand: u8) -> [usize; 4] {
    if hand == 0 {
        [LEFT_WRIST, LEFT_ELBOW, LEFT_SHOULDER, LEFT_HIP]
    } else {
        [RIGHT_WRIST, RIGHT_ELBOW, RIGHT_SHOULDER, RIGHT_HIP]
    }
}

/// The tip of hand `hand` (0 left, 1 right) of person `p` in a picture `aspect` wide per unit of
/// height, using the segmentation `mask` when given. `None` when the wrist is not seen well.
pub fn tip_of(p: &Person2D, hand: u8, mask: Option<&Mask>, aspect: f32) -> Option<HandTip> {
    let [w, e, s, h] = joints(hand);
    let wrist = p.seen(w).filter(|k| k.score >= MIN_WRIST_SCORE)?.pos();
    let sq = Square(if aspect.is_finite() && aspect > 0.1 { aspect } else { 16.0 / 9.0 });
    let good = |j: usize| p.seen(j).filter(|k| k.score >= MIN_ELBOW_SCORE).map(|k| k.pos());
    // The forearm, or half the whole arm when the elbow is not seen.
    let forearm = good(e)
        .map(|el| sq.to(wrist) - sq.to(el))
        .or_else(|| good(s).map(|sh| (sq.to(wrist) - sq.to(sh)) * 0.5))
        .filter(|f| f.length() > 1e-3);
    let hips = good(h).map(|hp| hp.y).or_else(|| p.seen(joints(1 - hand.min(1))[3]).map(|k| k.y));
    let raised = |at: Vec2| hips.is_none_or(|y| at.y < y);
    let Some(forearm) = forearm else {
        return Some(HandTip { person: p.id, hand, at: wrist, snapped: false, raised: raised(wrist) });
    };
    let dir = forearm.normalize();
    let hand_len = forearm.length() * HAND_RATIO;
    let snapped = mask.and_then(|m| mask_tip(m, sq, sq.to(wrist), dir, hand_len));
    let (at, snapped) = match snapped {
        Some(t) => (sq.from(t), true),
        None => (sq.from(sq.to(wrist) + dir * hand_len), false),
    };
    at.is_finite().then_some(HandTip { person: p.id, hand, at, snapped, raised: raised(at) })
}

/// The farthest point of the mask from `wrist` (square space) along `dir`, inside the cone,
/// reached without leaving the person for more than one step. `None` when the mask does not go
/// on past the wrist (then the extrapolation is better).
fn mask_tip(m: &Mask, sq: Square, wrist: Vec2, dir: Vec2, hand_len: f32) -> Option<Vec2> {
    if m.alpha.is_empty() || hand_len <= 0.0 {
        return None;
    }
    let step = hand_len / STEPS_PER_HAND;
    let steps = (SNAP_REACH * STEPS_PER_HAND).floor() as usize;
    let mut best: Option<(f32, Vec2)> = None;
    for i in 0..RAYS {
        let a = (i as f32 / (RAYS - 1) as f32 * 2.0 - 1.0) * CONE_DEG.to_radians();
        let d = Vec2::from_angle(a).rotate(dir);
        let mut last = None;
        let mut misses = 0;
        for k in 1..=steps {
            let p = wrist + d * (k as f32 * step);
            if m.at(sq.from(p)) >= MASK_LEVEL {
                last = Some(p);
                misses = 0;
            } else {
                misses += 1;
                if misses > 1 {
                    break;
                }
            }
        }
        if let Some(p) = last {
            let along = (p - wrist).dot(dir);
            if best.is_none_or(|(b, _)| along > b) {
                best = Some((along, p));
            }
        }
    }
    best.filter(|(along, _)| *along >= 0.25 * hand_len).map(|(_, p)| p)
}

/// Every hand tip one camera sees now (people being predicted are left out by the tracker's
/// lower scores). `raised_only` keeps hands above the hips: a hand resting by the side never
/// touches a dot or starts a stroke by holding still.
pub fn hand_tips(cam: &CameraPeople, raised_only: bool) -> Vec<HandTip> {
    let mask = cam.mask.as_ref().filter(|_| !cam.mask_is_fallback);
    let mut out = Vec::new();
    for p in &cam.people {
        for hand in [0u8, 1] {
            if let Some(t) = tip_of(p, hand, mask, cam.aspect).filter(|t| t.raised || !raised_only) {
                out.push(t);
            }
        }
    }
    out
}

/// A one-euro filter on a point: little smoothing when the point moves fast (no lag while
/// drawing), more when it is nearly still (no jitter while holding).
#[derive(Clone, Copy, Debug)]
pub struct OneEuro {
    value: Vec2,
    speed: Vec2,
    last: f64,
}

/// Cut-off for a still point, Hz.
pub const EURO_MIN_CUTOFF: f32 = 1.5;
/// How much faster movement opens the filter (per picture unit per second).
pub const EURO_BETA: f32 = 8.0;
const EURO_SPEED_CUTOFF: f32 = 1.0;

fn alpha(cutoff: f32, dt: f32) -> f32 {
    let tau = 1.0 / (std::f32::consts::TAU * cutoff.max(1e-3));
    1.0 / (1.0 + tau / dt.max(1e-4))
}

impl OneEuro {
    pub fn new(at: Vec2, now: f64) -> Self {
        Self { value: at, speed: Vec2::ZERO, last: now }
    }

    /// The filtered point for `at` seen at `now` (seconds).
    pub fn update(&mut self, at: Vec2, now: f64) -> Vec2 {
        let dt = (now - self.last).clamp(1e-4, 0.5) as f32;
        self.last = now;
        let raw_speed = (at - self.value) / dt;
        self.speed = self.speed.lerp(raw_speed, alpha(EURO_SPEED_CUTOFF, dt));
        let cutoff = EURO_MIN_CUTOFF + EURO_BETA * self.speed.length();
        self.value = self.value.lerp(at, alpha(cutoff, dt));
        self.value
    }
}

/// A smoothed tip, possibly held through a short dropout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackedTip {
    pub tip: HandTip,
    /// Not seen in this picture: the last good tip, kept for up to [`TIP_HOLD`].
    pub held: bool,
}

struct Track {
    filter: OneEuro,
    tip: HandTip,
    seen: f64,
}

/// Smooths the tips of every hand, keyed by person and hand, so strokes never jump between
/// people when they cross (the tracker's ids tell them apart).
#[derive(Default)]
pub struct TipTracker {
    tracks: BTreeMap<u64, Track>,
}

impl TipTracker {
    /// Feeds this picture's tips (`now` in seconds); returns the smoothed tips, plus the ones
    /// lost less than [`TIP_HOLD`] ago, in a stable order.
    pub fn update(&mut self, tips: &[HandTip], now: f64) -> Vec<TrackedTip> {
        for t in tips.iter().filter(|t| t.at.is_finite()) {
            let track = self.tracks.entry(t.key()).or_insert_with(|| Track {
                filter: OneEuro::new(t.at, now),
                tip: *t,
                seen: now,
            });
            // A tip that jumps far (a different hand under the same id) starts afresh.
            if track.tip.at.distance(t.at) > 0.2 || now - track.seen > TIP_HOLD {
                track.filter = OneEuro::new(t.at, now);
            }
            let at = track.filter.update(t.at, now);
            track.tip = HandTip { at, ..*t };
            track.seen = now;
        }
        self.tracks.retain(|_, t| now - t.seen <= TIP_HOLD);
        self.tracks.values().map(|t| TrackedTip { tip: t.tip, held: t.seen < now }).collect()
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
    }
}

#[cfg(test)]
#[path = "hand_tip_tests.rs"]
mod tests;
