//! What the engine hands out: the soft person mask and how it changed since the last frame.

/// A soft person mask: alpha 0 (background) ..255 (person) per pixel, top row first. At the
/// model's resolution or the one chosen in [`crate::PostConfig::output`]; it always covers
/// the whole camera picture (letterbox padding is cut off).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    pub alpha: Vec<u8>,
}

impl Mask {
    /// An empty (all background) mask.
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, alpha: vec![0; width as usize * height as usize] }
    }

    /// Fraction (0..1) of pixels whose alpha is at least `threshold` (0..1).
    pub fn coverage(&self, threshold: f32) -> f32 {
        let t = (threshold.clamp(0.0, 1.0) * 255.0).round() as u8;
        let n = self.alpha.iter().filter(|&&a| a >= t.max(1)).count();
        n as f32 / self.alpha.len().max(1) as f32
    }

    /// Mean alpha (0..1).
    pub fn mean(&self) -> f32 {
        let sum: u64 = self.alpha.iter().map(|&a| u64::from(a)).sum();
        sum as f32 / (255.0 * self.alpha.len().max(1) as f32)
    }

    /// Alpha (0..1) at normalized coordinates (0..1, x right, y down; nearest pixel).
    pub fn at(&self, x: f32, y: f32) -> f32 {
        if self.alpha.is_empty() {
            return 0.0;
        }
        let px = ((x * self.width as f32) as i64).clamp(0, self.width as i64 - 1) as usize;
        let py = ((y * self.height as f32) as i64).clamp(0, self.height as i64 - 1) as usize;
        f32::from(self.alpha[py * self.width as usize + px]) / 255.0
    }

    /// Mean alpha (0..1) over a box in normalized coordinates (`x0..x1`, `y0..y1`).
    pub fn region_mean(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> f32 {
        let (w, h) = (self.width as f32, self.height as f32);
        let xs = (x0 * w).floor().max(0.0) as usize..((x1 * w).ceil() as usize).min(self.width as usize);
        let ys = (y0 * h).floor().max(0.0) as usize..((y1 * h).ceil() as usize).min(self.height as usize);
        let (mut sum, mut n) = (0u64, 0u64);
        for y in ys {
            for x in xs.clone() {
                sum += u64::from(self.alpha[y * self.width as usize + x]);
                n += 1;
            }
        }
        if n == 0 {
            0.0
        } else {
            sum as f32 / (255.0 * n as f32)
        }
    }
}

/// How the (smoothed) mask changed since the previous frame, on a coarse grid
/// ([`crate::PostConfig::motion_size`]), for effects that react to movement: flow speed, wave
/// injection where a limb moves. Mirrored with the mask.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MotionField {
    pub width: u32,
    pub height: u32,
    /// Change of alpha per cell since the previous frame, -1..1: positive where the body
    /// arrived, negative where it left. Top row first.
    pub delta: Vec<f32>,
    /// Mean absolute change of alpha per pixel at the model's resolution (0..1): about 0 when
    /// people stand still, 0.01..0.05 for walking, more for fast moves.
    pub energy: f32,
}

impl MotionField {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, delta: vec![0.0; width as usize * height as usize], energy: 0.0 }
    }

    /// The change at normalized coordinates (nearest cell).
    pub fn at(&self, x: f32, y: f32) -> f32 {
        if self.delta.is_empty() {
            return 0.0;
        }
        let px = ((x * self.width as f32) as i64).clamp(0, self.width as i64 - 1) as usize;
        let py = ((y * self.height as f32) as i64).clamp(0, self.height as i64 - 1) as usize;
        self.delta[py * self.width as usize + px]
    }

    /// The cell that changed most and by how much (absolute), or `None` when nothing moved.
    pub fn peak(&self) -> Option<((f32, f32), f32)> {
        let (i, v) = self.delta.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
        let (w, h) = (self.width as usize, self.height as f32);
        (v.abs() > 0.0).then(|| ((((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h), v.abs()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_coverage_means_and_samples() {
        let mut m = Mask::new(4, 2);
        assert_eq!((m.coverage(0.5), m.mean()), (0.0, 0.0));
        m.alpha = vec![255, 255, 0, 0, 255, 128, 0, 0];
        assert_eq!(m.coverage(0.5), 4.0 / 8.0);
        assert_eq!(m.coverage(0.6), 3.0 / 8.0);
        assert!((m.mean() - (3.0 * 255.0 + 128.0) / (8.0 * 255.0)).abs() < 1e-6);
        assert_eq!(m.at(0.1, 0.1), 1.0);
        assert_eq!(m.at(0.9, 0.9), 0.0);
        assert_eq!(m.at(-1.0, 5.0), 1.0, "clamped to the bottom-left pixel");
        assert_eq!(m.region_mean(0.0, 0.0, 0.5, 0.5), 1.0);
        assert_eq!(m.region_mean(0.5, 0.0, 1.0, 1.0), 0.0);
        assert_eq!(Mask::default().at(0.5, 0.5), 0.0);
    }

    #[test]
    fn finds_the_motion_peak() {
        let mut f = MotionField::new(4, 2);
        assert_eq!(f.peak(), None);
        f.delta[6] = -0.5;
        f.delta[1] = 0.2;
        let ((x, y), v) = f.peak().unwrap();
        assert_eq!((x, y, v), (2.5 / 4.0, 0.75, 0.5));
        assert_eq!(f.at(0.6, 0.9), -0.5);
    }
}
