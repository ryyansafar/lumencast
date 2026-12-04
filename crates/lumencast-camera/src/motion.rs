//! How much is moving in front of the camera, as one smoothed number.
//!
//! Each picture is shrunk to a 64 x 36 greyscale thumbnail. Movement is the mean absolute
//! difference between consecutive thumbnails (0 = identical, 1 = black became white everywhere),
//! smoothed with an exponential moving average that rises quickly and falls more slowly. A noise
//! floor that follows the quietest recent level removes sensor noise, so a still scene reads 0.
//! [`normalize`] turns that into the 0..1 level a surface uses, scaled by its sensitivity.

use std::time::Instant;

pub const THUMB_W: usize = 64;
pub const THUMB_H: usize = 36;

/// Smoothing time constants in seconds: movement shows up fast and fades out more gently.
const ATTACK: f32 = 0.06;
const RELEASE: f32 = 0.35;
/// The noise floor falls to quieter levels within about half a second and rises at most this
/// much per second, up to [`FLOOR_MAX`] (the noise of a dim, grainy webcam), so steady
/// movement is never mistaken for noise.
const FLOOR_FALL: f32 = 0.5;
const FLOOR_RISE: f32 = 0.0005;
const FLOOR_MAX: f32 = 0.004;

/// Greyscale `THUMB_W` x `THUMB_H` thumbnail of a tightly packed RGBA picture (box average).
pub fn thumbnail(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let mut sums = vec![0u32; THUMB_W * THUMB_H];
    let mut counts = vec![0u32; THUMB_W * THUMB_H];
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return vec![0; THUMB_W * THUMB_H];
    }
    let cols: Vec<usize> = (0..w).map(|x| x * THUMB_W / w).collect();
    for (y, row) in rgba.chunks_exact(w * 4).take(h).enumerate() {
        let base = (y * THUMB_H / h) * THUMB_W;
        for (x, p) in row.as_chunks::<4>().0.iter().enumerate() {
            let luma = (u32::from(p[0]) * 77 + u32::from(p[1]) * 150 + u32::from(p[2]) * 29) >> 8;
            sums[base + cols[x]] += luma;
            counts[base + cols[x]] += 1;
        }
    }
    sums.iter().zip(&counts).map(|(s, c)| s.checked_div(*c).unwrap_or(0) as u8).collect()
}

/// Mean absolute difference of two thumbnails, 0..1.
pub fn difference(a: &[u8], b: &[u8]) -> f32 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let total: u64 = a.iter().zip(b).map(|(x, y)| u64::from(x.abs_diff(*y))).sum();
    total as f32 / (n as f32 * 255.0)
}

/// Movement level 0..1 for a surface. `sensitivity` 0 needs about a tenth of the picture to
/// change completely for the full effect; 0.5 a waving hand; 1 the slightest twitch.
pub fn normalize(energy: f32, floor: f32, sensitivity: f32) -> f32 {
    let s = if sensitivity.is_finite() { sensitivity.clamp(0.0, 1.0) } else { 0.5 };
    let gain = 10f32.powf(1.0 + 2.0 * s);
    let signal = energy - floor * 1.5;
    if signal.is_finite() {
        (signal * gain).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Turns a stream of thumbnails into smoothed movement.
#[derive(Clone, Debug, Default)]
pub struct MotionMeter {
    previous: Vec<u8>,
    energy: f32,
    floor: f32,
    /// The first difference has been seen (it primes the average and the noise floor).
    primed: bool,
    last: Option<Instant>,
}

impl MotionMeter {
    /// Adds the thumbnail of a picture taken at `at` and returns the smoothed movement.
    pub fn push(&mut self, thumb: &[u8], at: Instant) -> f32 {
        let dt = self.last.map_or(1.0 / 30.0, |last| at.saturating_duration_since(last).as_secs_f32());
        let dt = dt.clamp(0.001, 0.5);
        self.last = Some(at);
        let first = self.previous.is_empty();
        let raw = if first { 0.0 } else { difference(&self.previous, thumb) };
        self.previous.clear();
        self.previous.extend_from_slice(thumb);
        if first {
            return self.energy;
        }
        if !self.primed {
            // Start from the first measurement so a still scene reads 0 straight away.
            (self.energy, self.floor, self.primed) = (raw, raw.min(FLOOR_MAX), true);
            return self.energy;
        }
        let tau = if raw > self.energy { ATTACK } else { RELEASE };
        self.energy += (raw - self.energy) * (1.0 - (-dt / tau).exp());
        if self.energy < self.floor {
            self.floor += (self.energy - self.floor) * (1.0 - (-dt / FLOOR_FALL).exp());
        } else {
            self.floor = (self.floor + FLOOR_RISE * dt).min(self.energy).min(FLOOR_MAX);
        }
        self.energy
    }

    /// Smoothed mean frame difference, 0..1.
    pub fn energy(&self) -> f32 {
        self.energy
    }

    /// Estimated sensor noise, 0..1.
    pub fn floor(&self) -> f32 {
        self.floor
    }

    /// Movement level 0..1 with the given sensitivity (see [`normalize`]).
    pub fn level(&self, sensitivity: f32) -> f32 {
        normalize(self.energy, self.floor, sensitivity)
    }

    /// Forgets the previous picture (after a reconnect the first new picture is no movement).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// Half of 720p in each direction: every thumbnail cell averages 10 x 10 pixels.
    const W: u32 = 640;
    const H: u32 = 360;
    /// Side of the bright square (about a hand at arm's length).
    const SQ: u32 = 120;

    /// A dark grey picture with deterministic sensor noise (+-4 levels per pixel) and an optional
    /// bright square at the given top-left corner.
    fn picture(seed: u32, square_at: Option<(u32, u32)>) -> Vec<u8> {
        let mut state = seed.wrapping_mul(2_654_435_761) | 1;
        let mut out = Vec::with_capacity((W * H * 4) as usize);
        for y in 0..H {
            for x in 0..W {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                let inside = square_at.is_some_and(|(sx, sy)| (sx..sx + SQ).contains(&x) && (sy..sy + SQ).contains(&y));
                let v = if inside { 230 } else { 36 + (state % 9) as u8 };
                out.extend_from_slice(&[v, v, v, 255]);
            }
        }
        out
    }

    /// Feeds `n` frames 1/30 s apart and returns the meter.
    fn run(n: u32, frame: impl Fn(u32) -> Vec<u8>) -> MotionMeter {
        let mut meter = MotionMeter::default();
        let start = Instant::now();
        for i in 0..n {
            let thumb = thumbnail(&frame(i), W, H);
            meter.push(&thumb, start + Duration::from_secs_f32(i as f32 / 30.0));
        }
        meter
    }

    #[test]
    fn thumbnail_averages_blocks() {
        let mut img = vec![0u8; (W * H * 4) as usize];
        for (i, p) in img.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let v = if (i as u32 % W) < W / 2 { 0 } else { 255 };
            p.copy_from_slice(&[v, v, v, 255]);
        }
        let t = thumbnail(&img, W, H);
        assert_eq!(t.len(), THUMB_W * THUMB_H);
        assert_eq!((t[0], t[THUMB_W - 1], t[THUMB_W * THUMB_H - 1]), (0, 255, 255));
        assert_eq!(thumbnail(&[], 10, 10), vec![0; THUMB_W * THUMB_H], "a broken picture is black, not a panic");
    }

    /// The square sweeps back and forth, 24 px per frame.
    fn moving(i: u32) -> Vec<u8> {
        let span = W - SQ;
        let x = (i * 24) % (2 * span);
        picture(i, Some((if x > span { 2 * span - x } else { x }, (H - SQ) / 2)))
    }

    #[test]
    fn a_still_scene_reads_about_zero() {
        let meter = run(10, |i| picture(i, None));
        assert!(meter.energy() < 0.003, "noise energy {}", meter.energy());
        assert!(meter.level(0.5) < 0.05, "still level {} (floor {})", meter.level(0.5), meter.floor());
        let meter = run(90, |i| picture(i, None));
        assert!(meter.level(0.5) < 0.05, "after 3 s: {} (floor {})", meter.level(0.5), meter.floor());
        assert!(meter.level(1.0) < 0.3, "even the most sensitive setting stays low: {}", meter.level(1.0));
    }

    #[test]
    fn a_moving_square_reads_high_and_fades_after_it_stops() {
        let mut meter = run(60, |i| picture(i, None));
        let start = Instant::now() + Duration::from_secs(3);
        for i in 0..15 {
            meter.push(&thumbnail(&moving(i), W, H), start + Duration::from_secs_f32(i as f32 / 30.0));
        }
        assert!(meter.level(0.5) > 0.7, "moving level {} (energy {})", meter.level(0.5), meter.energy());
        assert!(meter.level(0.0) < meter.level(0.5), "less sensitive, less movement");
        let later = start + Duration::from_secs(1);
        for i in 0..45 {
            let still = picture(1000 + i, Some((100, 60)));
            meter.push(&thumbnail(&still, W, H), later + Duration::from_secs_f32(i as f32 / 30.0));
        }
        assert!(meter.level(0.5) < 0.1, "1.5 s after stopping: {}", meter.level(0.5));
    }

    #[test]
    fn steady_movement_is_not_learned_as_noise() {
        // Long enough for the noise floor to reach its cap.
        let meter = run(30 * 10, moving);
        assert!(meter.floor() <= FLOOR_MAX + 1e-6);
        assert!(meter.level(0.5) > 0.7, "after 10 s of movement: {}", meter.level(0.5));
    }

    #[test]
    fn normalize_handles_edges() {
        assert_eq!(normalize(0.0, 0.0, 0.5), 0.0);
        assert_eq!(normalize(1.0, 0.0, 0.0), 1.0);
        assert_eq!(normalize(f32::NAN, 0.0, 0.5), 0.0);
        assert_eq!(normalize(0.02, 0.0, f32::NAN), normalize(0.02, 0.0, 0.5));
        assert!(normalize(0.005, 0.0, 1.0) > normalize(0.005, 0.0, 0.2));
    }
}
