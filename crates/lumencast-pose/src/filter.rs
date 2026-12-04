//! One-euro smoothing of a 2D point: little lag when it moves fast, little jitter when it holds
//! still (the cutoff rises with its speed).

use std::f32::consts::TAU;

use glam::Vec2;
use serde::{Deserialize, Serialize};

/// One-euro filter settings. Speeds are in normalized picture units per second.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OneEuro {
    /// Cutoff (Hz) at rest: lower = smoother, more lag.
    pub min_cutoff: f32,
    /// How fast the cutoff rises with speed: higher = less lag when moving.
    pub beta: f32,
    /// Cutoff (Hz) for the speed estimate.
    pub d_cutoff: f32,
}

impl Default for OneEuro {
    fn default() -> Self {
        Self { min_cutoff: 1.0, beta: 20.0, d_cutoff: 1.0 }
    }
}

fn alpha(cutoff: f32, dt: f32) -> f32 {
    let tau = 1.0 / (TAU * cutoff);
    1.0 / (1.0 + tau / dt)
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Filter2 {
    /// Smoothed value and smoothed derivative; `None` before the first sample.
    state: Option<(Vec2, Vec2)>,
}

impl Filter2 {
    pub fn update(&mut self, x: Vec2, dt: f32, s: &OneEuro) -> Vec2 {
        let dt = dt.max(1e-4);
        let Some((prev, dprev)) = self.state else {
            self.state = Some((x, Vec2::ZERO));
            return x;
        };
        let d = dprev.lerp((x - prev) / dt, alpha(s.d_cutoff, dt));
        let value = prev.lerp(x, alpha(s.min_cutoff + s.beta * d.length(), dt));
        self.state = Some((value, d));
        value
    }

    /// Moves the smoothed value by `by` (the whole person moved while this point was hidden).
    pub fn shift(&mut self, by: Vec2) {
        if let Some((v, _)) = &mut self.state {
            *v += by;
        }
    }

    pub fn value(&self) -> Option<Vec2> {
        self.state.map(|(v, _)| v)
    }

    pub fn reset(&mut self) {
        self.state = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    #[test]
    fn smooths_jitter_but_follows_motion() {
        let s = OneEuro::default();
        let mut still = Filter2::default();
        let mut worst: f32 = 0.0;
        for i in 0..120 {
            let jitter = if i % 2 == 0 { 0.003 } else { -0.003 };
            let v = still.update(Vec2::new(0.5 + jitter, 0.5), DT, &s);
            if i > 30 {
                worst = worst.max((v.x - 0.5).abs());
            }
        }
        assert!(worst < 0.0015, "jitter left: {worst}");
        let mut moving = Filter2::default();
        let mut v = Vec2::ZERO;
        for i in 0..60 {
            v = moving.update(Vec2::new(0.1 + 0.01 * i as f32, 0.5), DT, &s);
        }
        assert!((v.x - 0.69).abs() < 0.01, "lag: {}", 0.69 - v.x);
    }
}
