//! One-euro smoothing (Casiez et al. 2012) of a point in metres: heavy smoothing while still,
//! little lag while moving, with the cutoff driven by the point's speed.

use std::f32::consts::TAU;

use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OneEuro {
    /// Cutoff at rest (Hz): lower is smoother.
    pub min_cutoff: f32,
    /// How fast the cutoff rises with speed (Hz per m/s): higher follows quick moves better.
    pub beta: f32,
    /// Cutoff for the speed estimate (Hz).
    pub d_cutoff: f32,
}

impl Default for OneEuro {
    fn default() -> Self {
        Self { min_cutoff: 1.0, beta: 4.0, d_cutoff: 1.0 }
    }
}

fn alpha(cutoff: f32, dt: f32) -> f32 {
    let tau = 1.0 / (TAU * cutoff.max(1e-3));
    1.0 / (1.0 + tau / dt)
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Filter3 {
    /// Smoothed value and smoothed derivative (per second); `None` before the first sample.
    state: Option<(Vec3, Vec3)>,
}

impl Filter3 {
    pub fn update(&mut self, x: Vec3, dt: f32, p: &OneEuro) -> Vec3 {
        let dt = dt.max(1e-4);
        let Some((prev, dprev)) = self.state else {
            self.state = Some((x, Vec3::ZERO));
            return x;
        };
        let d = dprev.lerp((x - prev) / dt, alpha(p.d_cutoff, dt));
        let value = prev.lerp(x, alpha(p.min_cutoff + p.beta * d.length(), dt));
        self.state = Some((value, d));
        value
    }

    pub fn reset(&mut self) {
        self.state = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn smooths_jitter_but_follows_walking() {
        let p = OneEuro::default();
        let mut still = Filter3::default();
        let mut worst: f32 = 0.0;
        for i in 0..240u32 {
            let jitter = if i.is_multiple_of(2) { 0.03 } else { -0.03 };
            let v = still.update(Vec3::new(1.0 + jitter, 0.0, 2.0), DT, &p);
            if i > 60 {
                worst = worst.max((v.x - 1.0).abs());
            }
        }
        assert!(worst < 0.006, "jitter left: {worst} m of 0.03");
        // Walking at 1.4 m/s: the filter lags by only a few centimetres.
        let mut walk = Filter3::default();
        let mut v = Vec3::ZERO;
        for i in 0..120 {
            v = walk.update(Vec3::new(1.4 * i as f32 * DT, 0.0, 2.0), DT, &p);
        }
        let lag = 1.4 * 119.0 * DT - v.x;
        assert!(lag < 0.06, "lag {lag} m");
    }
}
