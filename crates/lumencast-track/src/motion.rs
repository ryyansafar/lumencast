//! Motion mode: a cell is foreground when it differs from any of the last `window` frames
//! (each pair compensated for global brightness like the background mode). The engine then
//! dilates the result so the edges of a moving body join into one blob.

use crate::background::gain;

pub(crate) struct Motion {
    /// Ring of previous frames; `filled` of them are valid, `next` is overwritten next.
    history: Vec<Vec<f32>>,
    next: usize,
    filled: usize,
    hist: Vec<u32>,
}

impl Motion {
    pub fn new(cells: usize, window: usize) -> Self {
        Self { history: vec![vec![0.0; cells]; window], next: 0, filled: 0, hist: Vec::new() }
    }

    pub fn reset(&mut self) {
        self.filled = 0;
        self.next = 0;
    }

    /// Writes 255 to `mask` where `cur` moved, 0 elsewhere, then remembers `cur`.
    pub fn detect(&mut self, cur: &[f32], ignore: &[u8], threshold: f32, mask: &mut [u8]) {
        mask.fill(0);
        for prev in &self.history[..self.filled] {
            let g = gain(cur, prev, ignore, ignore, &mut self.hist);
            for (((m, &c), &p), &ign) in mask.iter_mut().zip(cur).zip(prev).zip(ignore) {
                if ign == 0 && (c - (g * p).min(255.0)).abs() > threshold {
                    *m = 255;
                }
            }
        }
        self.history[self.next].copy_from_slice(cur);
        self.next = (self.next + 1) % self.history.len();
        self.filled = (self.filled + 1).min(self.history.len());
    }
}

/// Fraction of non-ignored cells whose brightness-compensated change since `prev` exceeds
/// `threshold`: the frame's "motion amount", reported in both modes.
pub(crate) fn changed_fraction(cur: &[f32], prev: &[f32], ignore: &[u8], threshold: f32, hist: &mut Vec<u32>) -> f32 {
    let g = gain(cur, prev, ignore, ignore, hist);
    let (mut changed, mut total) = (0u32, 0u32);
    for ((&c, &p), &ign) in cur.iter().zip(prev).zip(ignore) {
        if ign == 0 {
            total += 1;
            changed += u32::from((c - (g * p).min(255.0)).abs() > threshold);
        }
    }
    if total == 0 {
        0.0
    } else {
        changed as f32 / total as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_frame_has_no_motion_then_changes_show() {
        let mut m = Motion::new(4, 2);
        let ignore = vec![0u8; 4];
        let mut mask = vec![0u8; 4];
        m.detect(&[100.0; 4], &ignore, 10.0, &mut mask);
        assert_eq!(mask, [0; 4]);
        m.detect(&[100.0, 100.0, 100.0, 200.0], &ignore, 10.0, &mut mask);
        assert_eq!(mask, [0, 0, 0, 255]);
        // Back to the first frame: differs from the second one, so still flagged (OR window).
        m.detect(&[100.0; 4], &ignore, 10.0, &mut mask);
        assert_eq!(mask, [0, 0, 0, 255]);
    }

    #[test]
    fn changed_fraction_ignores_zones() {
        let ignore = [0, 0, 1, 1];
        let f = changed_fraction(&[100.0, 200.0, 200.0, 200.0], &[100.0; 4], &ignore, 10.0, &mut Vec::new());
        assert!((f - 0.5).abs() < 1e-6, "{f}");
    }
}
