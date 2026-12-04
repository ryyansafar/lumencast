//! Tap mode: a person touches (or stands on) a projected target and holds still; whatever finds
//! the hand or the feet in the camera picture (pose keypoints, an AprilTag held on the spot)
//! feeds its points here, and a point that stays inside a small circle for long enough is
//! captured once. It has to leave the circle (or disappear) before it can be captured again.

use glam::Vec2;

/// How long a point must stay still, seconds.
pub const HOLD_SECONDS: f64 = 1.0;
/// How far it may wander while held, in normalised picture units (about 2 % of the width).
pub const HOLD_RADIUS: f32 = 0.02;

/// Watches one tracked point (a wrist, the feet, a tag) for a still hold.
#[derive(Clone, Debug, Default)]
pub struct Dwell {
    /// Where the hold started, when, and the points seen since.
    start: Option<(Vec2, f64)>,
    sum: Vec2,
    count: u32,
    /// Captured, and not yet moved away.
    fired: bool,
}

impl Dwell {
    /// Feeds the point seen at `now` (seconds), or `None` when it is not seen. Returns the
    /// average position the first time it has been held still for [`HOLD_SECONDS`].
    pub fn update(&mut self, point: Option<Vec2>, now: f64) -> Option<Vec2> {
        let Some(p) = point.filter(|p| p.is_finite()) else {
            *self = Self::default();
            return None;
        };
        match self.start {
            Some((anchor, _)) if anchor.distance(p) <= HOLD_RADIUS => {
                self.sum += p;
                self.count += 1;
            }
            Some((anchor, _)) if self.fired && anchor.distance(p) <= 2.0 * HOLD_RADIUS => return None,
            _ => {
                *self = Self { start: Some((p, now)), sum: p, count: 1, fired: false };
                return None;
            }
        }
        let (_, since) = self.start?;
        if self.fired || now - since < HOLD_SECONDS {
            return None;
        }
        self.fired = true;
        Some(self.sum / self.count.max(1) as f32)
    }

    /// 0..1: how far through the hold the point is (for a progress ring).
    pub fn progress(&self, now: f64) -> f32 {
        match self.start {
            Some((_, since)) if !self.fired => ((now - since) / HOLD_SECONDS).clamp(0.0, 1.0) as f32,
            _ => 0.0,
        }
    }
}

/// Several candidate points at once (both wrists, the feet, a tag), each by a key: the first
/// one held still is captured.
#[derive(Clone, Debug, Default)]
pub struct DwellSet {
    watch: Vec<(u64, Dwell)>,
}

impl DwellSet {
    /// Feeds this frame's candidates (key, point). Keys not seen this frame are dropped.
    pub fn update(&mut self, points: &[(u64, Vec2)], now: f64) -> Option<Vec2> {
        self.watch.retain(|(k, _)| points.iter().any(|(p, _)| p == k));
        let mut hit = None;
        for (key, p) in points {
            let i = match self.watch.iter().position(|(k, _)| k == key) {
                Some(i) => i,
                None => {
                    self.watch.push((*key, Dwell::default()));
                    self.watch.len() - 1
                }
            };
            if let Some(found) = self.watch[i].1.update(Some(*p), now) {
                hit = hit.or(Some(found));
            }
        }
        hit
    }

    /// The most advanced hold, 0..1.
    pub fn progress(&self, now: f64) -> f32 {
        self.watch.iter().map(|(_, d)| d.progress(now)).fold(0.0, f32::max)
    }

    pub fn clear(&mut self) {
        self.watch.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_still_point_is_captured_once_after_a_second() {
        let mut d = Dwell::default();
        let at = Vec2::new(0.4, 0.6);
        let mut got = Vec::new();
        for i in 0..40 {
            let t = i as f64 / 30.0;
            let wobble = Vec2::new((i % 3) as f32 * 0.002, 0.0);
            if let Some(p) = d.update(Some(at + wobble), t) {
                got.push((t, p));
            }
        }
        assert_eq!(got.len(), 1, "captured exactly once");
        assert!(got[0].0 >= HOLD_SECONDS && got[0].0 < HOLD_SECONDS + 0.05);
        assert!(got[0].1.distance(at) < 0.003);
        // Still there: nothing more. Moving away and coming back to hold again: a second capture.
        assert!(d.update(Some(at), 2.0).is_none());
        d.update(Some(Vec2::new(0.9, 0.1)), 2.1);
        assert!(d.update(Some(at), 2.2).is_none());
        assert!(d.update(Some(at), 3.3).is_some());
    }

    #[test]
    fn moving_or_disappearing_restarts_the_hold() {
        let mut d = Dwell::default();
        d.update(Some(Vec2::splat(0.5)), 0.0);
        assert!(d.progress(0.5) > 0.4);
        assert!(d.update(Some(Vec2::splat(0.6)), 0.9).is_none(), "moved: starts again");
        assert!(d.update(Some(Vec2::splat(0.6)), 1.5).is_none(), "only 0.6 s at the new place");
        d.update(None, 1.6);
        assert_eq!(d.progress(1.6), 0.0);
        assert!(d.update(Some(Vec2::splat(0.6)), 1.7).is_none());
        assert!(d.update(Some(Vec2::splat(0.6)), 2.75).is_some());
    }

    #[test]
    fn the_first_candidate_held_still_wins() {
        let mut set = DwellSet::default();
        let mut got = None;
        for i in 0..40 {
            let t = i as f64 / 30.0;
            // Key 1 keeps moving (a walking person's ankle), key 2 holds still (a hand on the wall).
            let moving = Vec2::new(0.1 + i as f32 * 0.01, 0.8);
            got = got.or(set.update(&[(1, moving), (2, Vec2::new(0.3, 0.3))], t));
        }
        assert!(got.is_some_and(|p| p.distance(Vec2::new(0.3, 0.3)) < 1e-6), "{got:?}");
    }
}
