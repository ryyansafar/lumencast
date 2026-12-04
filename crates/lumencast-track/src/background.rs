//! Background mode: a per-pixel running average of the empty scene, with global brightness
//! compensation, slow absorption of things that stay put, and ghost recovery.
//!
//! - **Compensation.** A projector flash, the house lights or camera auto-exposure scale the
//!   whole picture. The tracker estimates that gain as the median of `frame / background` over
//!   cells that were not people last frame and compares each cell with `gain * background`
//!   (clipped to 255, so cells the flash saturates are not flagged). A gain (not an offset) is
//!   used because light on a surface multiplies its reflectance, also after the sRGB curve.
//! - **Learning.** Cells that are not foreground follow the scene at `learning_rate`;
//!   foreground cells do not learn, so people standing still do not melt away.
//! - **Absorption.** A per-cell counter rises while the cell is foreground and falls (4x
//!   faster) while it is not. Once it reaches `absorb_after_frames`, the cell is blended in at
//!   `absorb_rate` until the counter drops again, so a dropped bag fades after about a minute.
//! - **Ghost recovery.** A second, never-absorbing copy of the empty scene is kept. When a
//!   foreground cell matches it again (the bag was picked up, the person who stood still left),
//!   the background snaps back to it at once instead of showing a ghost for another minute.

use crate::config::TrackConfig;

/// Ratio histogram resolution: bins of 1/256 over 0..4.
pub(crate) const BINS: usize = 1024;
const BIN_SCALE: f32 = 256.0;
/// Cells darker than this in the reference are too noisy for the gain estimate.
const MIN_REF: f32 = 8.0;
/// How much faster the absorb counter falls than it rises.
const COUNT_FALL: u16 = 4;
/// The counter stops this far above `absorb_after_frames`, so absorption ends soon after.
const COUNT_HEADROOM: u32 = 120;

/// Median of `cur / reference` over cells with `skip_a == 0 && skip_b == 0`, falling back to
/// `skip_a` alone when fewer than a quarter of the cells qualify. Clamped to 0.25..4.
pub(crate) fn gain(cur: &[f32], reference: &[f32], skip_a: &[u8], skip_b: &[u8], hist: &mut Vec<u32>) -> f32 {
    hist.resize(BINS, 0);
    let mut fill = |use_b: bool| {
        hist.fill(0);
        let mut n = 0u32;
        for (((&c, &r), &a), &b) in cur.iter().zip(reference).zip(skip_a).zip(skip_b) {
            if a == 0 && (!use_b || b == 0) && r >= MIN_REF {
                hist[((c / r * BIN_SCALE) as usize).min(BINS - 1)] += 1;
                n += 1;
            }
        }
        n
    };
    let mut n = fill(true);
    if (n as usize) * 4 < cur.len() {
        n = fill(false);
    }
    if n == 0 {
        return 1.0;
    }
    let half = n as f32 / 2.0;
    let mut below = 0.0;
    for (i, &count) in hist.iter().enumerate() {
        let c = count as f32;
        if below + c >= half {
            let ratio = (i as f32 + (half - below) / c.max(1.0)) / BIN_SCALE;
            return ratio.clamp(0.25, 4.0);
        }
        below += c;
    }
    1.0
}

pub(crate) struct Background {
    bg: Vec<f32>,
    /// The empty scene as learned, following lighting drift but never absorbing anything.
    reference: Vec<f32>,
    count: Vec<u16>,
    learned: u32,
    learn_target: u32,
    hist: Vec<u32>,
}

impl Background {
    pub fn new(cells: usize, learn_frames: u32) -> Self {
        Self {
            bg: vec![0.0; cells],
            reference: vec![0.0; cells],
            count: vec![0; cells],
            learned: 0,
            learn_target: learn_frames,
            hist: vec![0; BINS],
        }
    }

    /// Averages the next `frames` frames into a fresh empty-scene background.
    pub fn learn_now(&mut self, frames: u32) {
        self.learned = 0;
        self.learn_target = frames;
    }

    pub fn is_learning(&self) -> bool {
        self.learned < self.learn_target
    }

    /// Writes 255 to `mask` where `cur` is foreground, 0 elsewhere (all 0 while learning).
    /// `ignore` (1 = ignored) and `prev_fg` (last frame's cleaned mask) exclude cells from the
    /// brightness estimate; ignored cells are never foreground.
    pub fn detect(&mut self, cur: &[f32], ignore: &[u8], prev_fg: &[u8], cfg: &TrackConfig, mask: &mut [u8]) {
        if self.is_learning() {
            self.learn(cur);
            mask.fill(0);
            return;
        }
        let g = gain(cur, &self.bg, ignore, prev_fg, &mut self.hist);
        let (t, lr, absorb_rate) = (cfg.threshold, cfg.learning_rate, cfg.absorb_rate);
        let absorb = if cfg.absorb_after_frames == 0 { u16::MAX } else { cfg.absorb_after_frames as u16 };
        let cap = (cfg.absorb_after_frames + COUNT_HEADROOM).min(u32::from(u16::MAX) - 1) as u16;
        let cells = self.bg.iter_mut().zip(self.reference.iter_mut()).zip(self.count.iter_mut());
        for ((((b, r), n), (&c, &ign)), m) in cells.zip(cur.iter().zip(ignore)).zip(mask.iter_mut()) {
            let mut fg = ign == 0 && (c - (g * *b).min(255.0)).abs() > t;
            if fg && (c - (g * *r).min(255.0)).abs() <= t {
                // The true empty scene is back: drop whatever had been absorbed here.
                *b = *r;
                *n = 0;
                fg = false;
            }
            *n = if fg { (*n + 1).min(cap) } else { n.saturating_sub(COUNT_FALL) };
            let rate = if *n >= absorb {
                absorb_rate
            } else if fg {
                0.0
            } else {
                lr
            };
            if !fg && (*b - *r).abs() <= t {
                *r += lr * (c - *r);
            }
            *b += rate * (c - *b);
            *m = if fg { 255 } else { 0 };
        }
    }

    fn learn(&mut self, cur: &[f32]) {
        if self.learned == 0 {
            self.bg.copy_from_slice(cur);
        } else {
            let k = 1.0 / (self.learned as f32 + 1.0);
            for (b, &c) in self.bg.iter_mut().zip(cur) {
                *b += (c - *b) * k;
            }
        }
        self.learned += 1;
        if !self.is_learning() {
            self.reference.copy_from_slice(&self.bg);
            self.count.fill(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_is_the_median_ratio() {
        let reference: Vec<f32> = (0..1000).map(|i| 20.0 + (i % 200) as f32).collect();
        let mut cur: Vec<f32> = reference.iter().map(|r| r * 1.4).collect();
        // A tenth of the cells are a bright person: the median ignores them.
        for c in cur.iter_mut().take(100) {
            *c = 250.0;
        }
        let zeros = vec![0u8; 1000];
        let g = gain(&cur, &reference, &zeros, &zeros, &mut Vec::new());
        assert!((g - 1.4).abs() < 0.01, "{g}");
    }

    #[test]
    fn gain_skips_masked_cells_unless_too_few_remain() {
        let reference = vec![100.0; 100];
        let cur: Vec<f32> = (0..100).map(|i| if i < 60 { 200.0 } else { 100.0 }).collect();
        let none = vec![0u8; 100];
        let person: Vec<u8> = (0..100).map(|i| u8::from(i < 60)).collect();
        assert!((gain(&cur, &reference, &none, &person, &mut Vec::new()) - 1.0).abs() < 0.01);
        let almost_all: Vec<u8> = (0..100).map(|i| u8::from(i < 90)).collect();
        assert!(gain(&cur, &reference, &none, &almost_all, &mut Vec::new()) > 1.5);
    }
}
