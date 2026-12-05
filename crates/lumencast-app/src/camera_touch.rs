//! "Touch the dots" in the Align camera window: the projector shows numbered targets and a
//! person touches each with a hand, holding still for a second. The hands come from the people
//! pipeline on that camera (pose keypoints and the person mask: never dark regions, so shadows
//! are ignored); every hand gets a cursor on the projector, in a colour the guides never use,
//! once a mapping exists (4 touches, or an alignment saved before). The maths is in
//! `lumencast_core::touch_align`.

use glam::{DMat3, Vec2};
use lumencast_core::hand_tip::{hand_tips, TipTracker, TrackedTip};
use lumencast_core::people::CameraPeople;
use lumencast_core::touch_align::{TouchAlign, TouchEvent};
use lumencast_render::guides::{Guide, Rgba};

use crate::space_ui::{target_guides, Target, GOLD};

/// The hand cursor's colour on the projector: magenta, never the guides' white or gold.
pub const HAND: Rgba = [255, 64, 214, 255];

/// The touch alignment in progress, with the hands seen now.
pub struct TouchMode {
    pub align: TouchAlign,
    tips: TipTracker,
    /// The smoothed hand tips seen now (camera picture, as tracking sees it).
    pub hands: Vec<TrackedTip>,
    /// How far the current hold is, 0..1.
    pub hold: f32,
}

impl TouchMode {
    /// `count` targets (4 or 9); `saved`: the alignment saved before, the cursor's first guess.
    pub fn new(count: usize, saved: Option<DMat3>) -> Self {
        Self { align: TouchAlign::new(count, saved), tips: TipTracker::default(), hands: Vec::new(), hold: 0.0 }
    }

    /// One frame with what the camera sees now (`None`: nothing yet).
    pub fn step(&mut self, cam: Option<&CameraPeople>, now: f64) -> TouchEvent {
        let tips = cam.map(|c| hand_tips(c, true)).unwrap_or_default();
        self.hands = self.tips.update(&tips, now);
        let fresh: Vec<(u64, Vec2)> = self.hands.iter().filter(|t| !t.held).map(|t| (t.tip.key(), t.tip.at)).collect();
        let event = self.align.feed(&fresh, now);
        self.hold = self.align.progress(now);
        event
    }

    /// Starts again from target 1.
    pub fn restart(&mut self) {
        self.align.restart();
        self.tips.clear();
        self.hands.clear();
        self.hold = 0.0;
    }

    /// `Touch target 3 of 9 · 2 hands seen`.
    pub fn progress(&self) -> String {
        let n = self.align.targets.len();
        let hands = match self.hands.len() {
            0 => "no hand seen yet".to_string(),
            1 => "1 hand seen".to_string(),
            k => format!("{k} hands seen"),
        };
        match self.align.current() {
            Some(i) if self.hold > 0.0 => format!("Target {} of {n}: hold still ({:.0} %)", i + 1, self.hold * 100.0),
            Some(i) => format!("Touch target {} of {n} · {hands}", i + 1),
            None => format!("All {n} targets touched"),
        }
    }

    /// What the projector shows: black, the numbered targets (the current one big, with a ring
    /// that closes in while the hand holds still) and a cursor for every hand.
    pub fn guides(&self) -> Vec<Guide> {
        let current = self.align.current();
        let targets: Vec<Target> = self
            .align
            .targets
            .iter()
            .enumerate()
            .map(|(i, at)| Target {
                at: *at,
                label: format!("{}", i + 1),
                current: Some(i) == current,
                done: i < self.align.points.len(),
            })
            .collect();
        let mut g = target_guides(&targets, true);
        if let Some(at) = current.map(|i| self.align.targets[i]) {
            g.push(Guide::Ring { at, radius: 70.0 - 44.0 * self.hold, width: 8.0, color: GOLD, halo: true });
        }
        g.extend(self.cursor_guides());
        g
    }

    /// A ring where each hand is (the guides' lettering has digits only, so no label), through the best mapping so far (none
    /// before 4 touches unless an alignment was saved).
    pub fn cursor_guides(&self) -> Vec<Guide> {
        let mut g = Vec::new();
        for t in &self.hands {
            let Some(at) = self.align.to_projector(t.tip.at).filter(|p| p.is_finite()) else { continue };
            if !(-0.1..=1.1).contains(&at.x) || !(-0.1..=1.1).contains(&at.y) {
                continue;
            }
            g.push(Guide::Ring { at, radius: 18.0, width: 7.0, color: HAND, halo: true });
            g.push(Guide::Ring { at, radius: 3.0, width: 6.0, color: HAND, halo: true });
        }
        g
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumencast_core::people::{Keypoint, Person2D, KEYPOINTS, RIGHT_ELBOW, RIGHT_WRIST};

    /// A camera seeing one raised right hand whose tip is at `tip`.
    fn seen(tip: Vec2) -> CameraPeople {
        let mut k = [Keypoint::default(); KEYPOINTS];
        let wrist = tip + Vec2::new(0.0, 0.07);
        k[RIGHT_ELBOW] = Keypoint::new(wrist.x, wrist.y + 0.1, 0.9);
        k[RIGHT_WRIST] = Keypoint::new(wrist.x, wrist.y, 0.9);
        let p = Person2D { id: 5, keypoints: Some(k), ..Default::default() };
        CameraPeople { aspect: 16.0 / 9.0, people: vec![p], ..Default::default() }
    }

    fn cursors(g: &[Guide]) -> usize {
        g.iter().filter(|g| matches!(g, Guide::Ring { color, radius, .. } if *color == HAND && *radius > 10.0)).count()
    }

    #[test]
    fn the_cursor_shows_on_the_projector_once_four_touches_give_a_mapping() {
        // Camera picture = projector image squeezed into the middle: camera = 0.2 + 0.6 * projector.
        let to_cam = |p: Vec2| Vec2::splat(0.2) + p * 0.6;
        let mut w = TouchMode::new(9, None);
        let mut t = 0.0;
        for i in 0..5 {
            w.step(Some(&seen(to_cam(Vec2::new(0.6, 0.35)))), t);
            assert_eq!(w.hands.len(), 1, "the hand is seen in the camera picture");
            assert_eq!(cursors(&w.guides()), usize::from(i >= 4), "touch {i}: cursor only with a mapping");
            t += 1.0 / 30.0;
            let target = w.align.targets[i];
            let mut event = TouchEvent::Nothing;
            for _ in 0..40 {
                let e = w.step(Some(&seen(to_cam(target))), t);
                if e != TouchEvent::Nothing {
                    event = e;
                }
                t += 1.0 / 30.0;
            }
            assert_eq!(event, TouchEvent::Captured(i));
            for _ in 0..10 {
                w.step(None, t);
                t += 1.0 / 30.0;
            }
        }
        w.step(Some(&seen(to_cam(Vec2::new(0.3, 0.6)))), t);
        let ring = w.cursor_guides().into_iter().find_map(|g| match g {
            Guide::Ring { at, .. } => Some(at),
            _ => None,
        });
        assert!(ring.is_some_and(|at| at.distance(Vec2::new(0.3, 0.6)) < 0.01), "{ring:?}");
        assert!(w.progress().starts_with("Touch target 6 of 9"), "{}", w.progress());
    }
}
