//! Position smoothing for one point: off, EMA or one-euro (on the 2D point, with the cutoff
//! driven by its speed so both axes are smoothed alike).

use std::f32::consts::TAU;

use glam::Vec2;

use crate::Smoothing;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Filter2 {
    /// Smoothed value and smoothed derivative (per second); `None` before the first sample.
    state: Option<(Vec2, Vec2)>,
}

/// Low-pass blend factor for a cutoff frequency (Hz) and a time step (s).
fn alpha(cutoff: f32, dt: f32) -> f32 {
    let tau = 1.0 / (TAU * cutoff);
    1.0 / (1.0 + tau / dt)
}

impl Filter2 {
    pub fn update(&mut self, x: Vec2, dt: f32, s: &Smoothing) -> Vec2 {
        let Some((prev, dprev)) = self.state else {
            self.state = Some((x, Vec2::ZERO));
            return x;
        };
        let (value, deriv) = match *s {
            Smoothing::Off => (x, Vec2::ZERO),
            Smoothing::Ema { alpha } => (prev.lerp(x, alpha), Vec2::ZERO),
            Smoothing::OneEuro { min_cutoff, beta, d_cutoff } => {
                let d = dprev.lerp((x - prev) / dt, alpha(d_cutoff, dt));
                (prev.lerp(x, alpha(min_cutoff + beta * d.length(), dt)), d)
            }
        };
        self.state = Some((value, deriv));
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    #[test]
    fn off_passes_through_and_ema_converges() {
        let mut f = Filter2::default();
        assert_eq!(f.update(Vec2::ONE, DT, &Smoothing::Off), Vec2::ONE);
        assert_eq!(f.update(Vec2::ZERO, DT, &Smoothing::Off), Vec2::ZERO);
        let ema = Smoothing::Ema { alpha: 0.5 };
        assert_eq!(f.update(Vec2::ONE, DT, &ema), Vec2::splat(0.5));
        let v = (0..30).fold(Vec2::ZERO, |_, _| f.update(Vec2::ONE, DT, &ema));
        assert!((v - Vec2::ONE).length() < 1e-6);
    }

    #[test]
    fn one_euro_smooths_jitter_but_follows_motion() {
        let s = Smoothing::default();
        let mut still = Filter2::default();
        let mut worst: f32 = 0.0;
        for i in 0..120 {
            let jitter = if i % 2 == 0 { 0.002 } else { -0.002 };
            let v = still.update(Vec2::new(0.5 + jitter, 0.5), DT, &s);
            if i > 30 {
                worst = worst.max((v.x - 0.5).abs());
            }
        }
        assert!(worst < 0.0008, "jitter left: {worst}");
        let mut moving = Filter2::default();
        let mut v = Vec2::ZERO;
        for i in 0..60 {
            v = moving.update(Vec2::new(0.1 + 0.01 * i as f32, 0.5), DT, &s);
        }
        assert!((v.x - 0.69).abs() < 0.003, "lag: {}", 0.69 - v.x);
    }
}
