//! The strokes of a Drawable wall: hands (or anything that points) paint on one surface, each
//! hand its own stroke, keyed by the tracker's person id and the hand, so several people can draw
//! at once and two hands of one person can both draw.
//!
//! A hand paints at once while it touches the wall (`touching: Some(true)`), or, when touching
//! cannot be measured, after holding still over the surface for the hold time ("Pointer held");
//! a held stroke lifts when the hand is lost, leaves the surface or stays still for
//! [`LIFT_STILL`]. A point that jumps further than [`MAX_JUMP`] in one frame (tracks that crossed
//! and swapped) ends the stroke instead of drawing a line across the wall.

use std::collections::HashMap;

use glam::Vec2;

use crate::effects::DrawPalette;

/// One drawn line piece (content points), new since the renderer last asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub a: Vec2,
    pub b: Vec2,
    /// The paint colour (linear RGB), per stroke.
    pub rgb: [f32; 3],
    pub at: f64,
}

/// One stroke: the points of a hand while it painted.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub points: Vec<Vec2>,
    /// The paint colour (linear RGB) chosen for this stroke.
    pub rgb: [f32; 3],
    pub started: f64,
    pub last: f64,
}

/// One hand this frame, for [`Drawing::update`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandSample {
    /// The person and the hand (0 = left, 1 = right).
    pub person: u64,
    pub hand: u8,
    /// Where it is, in content coordinates (0..1 is on the surface).
    pub at: Vec2,
    /// Room mode: within reach of the wall. `None` in picture mode, where holding still over the
    /// surface for the hold time starts a stroke.
    pub touching: Option<bool>,
}

/// What a frame's hands paint with, besides where they are.
pub struct PaintOpts<'a> {
    /// Picture mode: seconds a hand holds still to start a stroke.
    pub hold: f32,
    /// Spray: lay paint down every frame, even on a spot the hand holds still (build-up).
    pub continuous: bool,
    /// The on-wall palette, if one is shown (a hand over a swatch picks that colour, no stroke).
    pub palette: Option<&'a DrawPalette>,
    /// The two surface colours (colour A, colour B), used until a hand picks from the palette.
    pub fallback: [[f32; 3]; 2],
}

impl Default for PaintOpts<'_> {
    fn default() -> Self {
        Self { hold: 0.3, continuous: false, palette: None, fallback: [[0.1, 0.8, 1.0], [1.0, 0.2, 0.6]] }
    }
}

/// A hand may move this far (content units) while holding still to start a stroke.
pub const HOLD_RADIUS: f32 = 0.035;
/// A stroke gets a new point when the hand moved this far (content units).
pub const MIN_STEP: f32 = 0.004;
/// A hand unseen for longer than this (seconds) ends its stroke.
pub const LOST_HAND: f64 = 0.25;
/// Most strokes kept (the oldest go first).
pub const MAX_STROKES: usize = 400;
/// A held stroke ends when the hand stays within [`HOLD_RADIUS`] this long (seconds).
pub const LIFT_STILL: f64 = 1.5;
/// A stroke never joins two points further apart than this in one frame (content units).
pub const MAX_JUMP: f32 = 0.25;
/// A hand's palette pick (colour and the swatch highlight) is forgotten this long after the hand
/// was last *sampled*, so an old pick stops highlighting a swatch once that hand has left. It is
/// generous because in Held mode a hand resting by the side is not sampled at all: a shorter window
/// would drop a present person's pick during a brief arm-rest. (The exact fix is to key forgetting
/// on the tracked person's presence, not on hand samples — see the round-6 findings.)
pub const PICK_HELD: f64 = 8.0;

struct ActiveStroke {
    index: usize,
    seen: f64,
    /// Held strokes: where the hand has stayed since when (for [`LIFT_STILL`]).
    still: (Vec2, f64),
}

/// The strokes hands paint on one surface this session (never saved with the project).
#[derive(Default)]
pub struct Drawing {
    strokes: Vec<Stroke>,
    active: HashMap<(u64, u8), ActiveStroke>,
    holding: HashMap<(u64, u8), (f64, Vec2, f64)>,
    /// Held strokes lifted by stillness: the hand must move away from here first.
    lifted: HashMap<(u64, u8), Vec2>,
    /// Each hand's current paint colour, picked from the palette (else the fallback is used).
    current: HashMap<(u64, u8), [f32; 3]>,
    /// Each hand's current swatch index, to show which swatch is active on the wall.
    selected: HashMap<(u64, u8), usize>,
    /// When each hand was last seen at all, so a departed hand's pick and highlight are forgotten.
    seen: HashMap<(u64, u8), f64>,
    fresh: Vec<Segment>,
    /// Bumped on [`Drawing::clear`], so the renderer wipes its canvas.
    pub generation: u64,
}

impl Drawing {
    /// Feeds this frame's hands: a touching hand paints at once; a hand whose touching is not
    /// known (`None`) starts painting after holding still over the surface for `hold` seconds and
    /// paints until it is lost, leaves the surface or stays still for [`LIFT_STILL`]. A hand over
    /// an on-wall palette swatch picks that colour and paints nothing.
    pub fn update(&mut self, hands: &[HandSample], now: f64, opts: &PaintOpts) {
        for h in hands.iter().filter(|h| h.at.is_finite()) {
            let key = (h.person, h.hand);
            self.seen.insert(key, now);
            // Picking a colour from the palette: select it, start no stroke, end any in progress.
            // A hand known not to be touching (Touching mode, hand off the wall) does not pick — a
            // passer-by waving in front of the swatches must not change someone's colour; the pick
            // needs a touch, just like painting does. In Held mode (touching unknown) it still picks.
            if h.touching != Some(false) {
                if let Some(i) = opts.palette.and_then(|p| p.hit(h.at)) {
                    if let Some(c) = opts.palette.and_then(|p| p.shown().get(i).copied()) {
                        self.current.insert(key, c);
                        self.selected.insert(key, i);
                    }
                    self.active.remove(&key);
                    self.holding.remove(&key);
                    continue;
                }
            }
            // A render gap (the surface was hidden, blacked out or at zero opacity, so `update`
            // was not called) must not join the pre-gap point to the post-gap one with a line
            // across the wall: drop the stale stroke so the hand starts a fresh one.
            if self.active.get(&key).is_some_and(|a| now - a.seen > LOST_HAND) {
                self.active.remove(&key);
                // A held hand (touching unknown) was mid-stroke before the gap; start a fresh
                // stroke at once rather than making it hold still again to resume. A touching hand
                // falls through and repaints this frame anyway.
                if h.touching.is_none() && inside(h.at) {
                    self.holding.remove(&key);
                    self.paint(key, h, now, opts);
                    continue;
                }
            }
            if self.jumped(key, h.at) || self.lift_if_still(key, h, now) || !self.wants_paint(key, h, now, opts.hold) {
                self.active.remove(&key);
                if !inside(h.at) {
                    self.holding.remove(&key);
                }
                continue;
            }
            self.holding.remove(&key);
            self.paint(key, h, now, opts);
        }
        self.active.retain(|_, a| now - a.seen <= LOST_HAND);
        self.holding.retain(|_, (_, _, seen)| now - *seen <= LOST_HAND);
        let active = &self.active;
        self.lifted.retain(|k, _| !active.contains_key(k));
        // Forget a hand's pick and swatch highlight once it has been gone for `PICK_HELD`, so a
        // swatch stops showing active after the hand that picked it has left.
        self.seen.retain(|_, t| now - *t <= PICK_HELD);
        let seen = &self.seen;
        self.selected.retain(|k, _| seen.contains_key(k));
        self.current.retain(|k, _| seen.contains_key(k));
        // `lifted` is the one per-hand map not tied to `active`; without this a hand that lifts and
        // then vanishes (never returning to clear itself) leaves an entry behind for good.
        self.lifted.retain(|k, _| seen.contains_key(k));
    }

    /// The colour `key` paints with: its palette pick, else the fallback for that hand.
    pub fn current_colour(&self, person: u64, hand: u8, fallback: [[f32; 3]; 2]) -> [f32; 3] {
        self.current.get(&(person, hand)).copied().unwrap_or(fallback[usize::from(hand.min(1))])
    }

    /// Which of `n` swatches is currently picked by some hand (for the on-wall highlight).
    pub fn swatch_active(&self, n: usize) -> Vec<bool> {
        let mut out = vec![false; n];
        for &i in self.selected.values() {
            if i < n {
                out[i] = true;
            }
        }
        out
    }

    /// True if `key`'s stroke would jump to `at` (tracks crossed): the stroke ends here.
    fn jumped(&mut self, key: (u64, u8), at: Vec2) -> bool {
        let Some(a) = self.active.get(&key) else { return false };
        let last = self.strokes[a.index].points.last().copied().unwrap_or(at);
        if last.distance(at) <= MAX_JUMP {
            return false;
        }
        self.active.remove(&key);
        true
    }

    /// A held stroke whose hand stayed still for [`LIFT_STILL`] lifts (true).
    fn lift_if_still(&mut self, key: (u64, u8), h: &HandSample, now: f64) -> bool {
        if h.touching.is_some() {
            return false;
        }
        if let Some(from) = self.lifted.get(&key) {
            if from.distance(h.at) <= 2.0 * HOLD_RADIUS {
                self.holding.remove(&key);
                return true;
            }
            self.lifted.remove(&key);
        }
        let Some(a) = self.active.get_mut(&key) else { return false };
        if a.still.0.distance(h.at) > HOLD_RADIUS {
            a.still = (h.at, now);
            return false;
        }
        if now - a.still.1 < LIFT_STILL {
            return false;
        }
        self.active.remove(&key);
        self.lifted.insert(key, h.at);
        true
    }

    /// Whether `h` paints this frame (touching, or held long enough).
    fn wants_paint(&mut self, key: (u64, u8), h: &HandSample, now: f64, hold: f32) -> bool {
        match h.touching {
            Some(touching) => touching && inside(h.at),
            None if !inside(h.at) => false,
            None if self.active.contains_key(&key) => true,
            None => {
                let (since, anchor, _) = *self.holding.entry(key).or_insert((now, h.at, now));
                if anchor.distance(h.at) > HOLD_RADIUS {
                    self.holding.insert(key, (now, h.at, now));
                    false
                } else {
                    self.holding.insert(key, (since, anchor, now));
                    now - since >= f64::from(hold) - 1e-9
                }
            }
        }
    }

    /// Adds `h` to its stroke, or starts one. Spray (`opts.continuous`) keeps depositing a dot on
    /// a spot the hand holds still, so held paint builds up.
    fn paint(&mut self, key: (u64, u8), h: &HandSample, now: f64, opts: &PaintOpts) {
        match self.active.get_mut(&key) {
            Some(a) => {
                a.seen = now;
                let stroke = &mut self.strokes[a.index];
                let last = *stroke.points.last().expect("strokes start with a point");
                let rgb = stroke.rgb;
                if last.distance(h.at) >= MIN_STEP {
                    stroke.points.push(h.at);
                    stroke.last = now;
                    self.fresh.push(Segment { a: last, b: h.at, rgb, at: now });
                } else if opts.continuous {
                    stroke.last = now;
                    self.fresh.push(Segment { a: h.at, b: h.at, rgb, at: now });
                }
            }
            None => {
                if self.strokes.len() >= MAX_STROKES {
                    // Evict the oldest stroke no hand is still painting, so no active hand loses
                    // its stroke or gets aliased onto another. With far fewer live hands than the
                    // cap there is always such a stroke; the fallback keeps us safe if somehow
                    // every stroke is active.
                    let victim =
                        (0..self.strokes.len()).find(|i| self.active.values().all(|a| a.index != *i)).unwrap_or(0);
                    self.strokes.remove(victim);
                    self.active.retain(|_, a| a.index != victim);
                    self.active.values_mut().for_each(|a| {
                        if a.index > victim {
                            a.index -= 1;
                        }
                    });
                }
                let rgb = self.current_colour(key.0, key.1, opts.fallback);
                self.strokes.push(Stroke { points: vec![h.at], rgb, started: now, last: now });
                self.fresh.push(Segment { a: h.at, b: h.at, rgb, at: now });
                let index = self.strokes.len() - 1;
                self.active.insert(key, ActiveStroke { index, seen: now, still: (h.at, now) });
            }
        }
    }

    /// True if this person's hand is painting now.
    pub fn is_painting(&self, person: u64, hand: u8) -> bool {
        self.active.contains_key(&(person, hand))
    }

    /// The pieces drawn since the last call.
    pub fn take_segments(&mut self) -> Vec<Segment> {
        std::mem::take(&mut self.fresh)
    }

    pub fn strokes(&self) -> &[Stroke] {
        &self.strokes
    }

    /// Hands painting right now.
    pub fn painting(&self) -> usize {
        self.active.len()
    }

    /// Forgets every stroke ("Clear drawing"), and resets each hand's palette pick so the colour
    /// and the swatch highlight go together — otherwise a hand keeps painting a now-hidden pick
    /// with no swatch lit.
    pub fn clear(&mut self) {
        self.strokes.clear();
        self.active.clear();
        self.holding.clear();
        self.lifted.clear();
        self.selected.clear();
        self.current.clear();
        self.seen.clear();
        self.fresh.clear();
        self.generation += 1;
    }

    /// Drops strokes that have faded away (`fade` seconds after their last point; 0 = never).
    pub fn forget_faded(&mut self, now: f64, fade: f32) {
        if fade <= 0.0 {
            return;
        }
        let before = self.strokes.len();
        let active: Vec<usize> = self.active.values().map(|a| a.index).collect();
        let mut keep = Vec::with_capacity(before);
        for (i, s) in self.strokes.drain(..).enumerate() {
            keep.push((active.contains(&i) || now - s.last <= f64::from(fade), i, s));
        }
        let mut remap = HashMap::new();
        for (kept, old, s) in keep.into_iter().filter(|k| k.0) {
            let _ = kept;
            remap.insert(old, self.strokes.len());
            self.strokes.push(s);
        }
        self.active.retain(|_, a| match remap.get(&a.index) {
            Some(i) => {
                a.index = *i;
                true
            }
            None => false,
        });
    }
}

fn inside(p: Vec2) -> bool {
    (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y)
}

#[cfg(test)]
#[path = "drawing_tests.rs"]
mod tests;
