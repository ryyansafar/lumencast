//! Synthetic camera frames: a textured background with sensor noise and bright, striped
//! "people" (ellipses or rectangles) drawn on top, plus helpers to run a tracker over them.
// Each test file uses a different subset of these helpers.
#![allow(dead_code)]

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use lumencast_track::{People, PeopleTracker, TrackConfig, Vec2};

pub const W: usize = 640;
pub const H: usize = 360;

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Ellipse,
    Rect,
}

/// A shape in normalized coordinates: `center` and half-size `radius`.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub kind: Kind,
    pub center: Vec2,
    pub radius: Vec2,
    /// Base luma; people get vertical stripes of +-15 around it.
    pub luma: u8,
}

/// A person-sized bright ellipse: about 1/12 of the width wide, a quarter of the height tall.
pub fn person(x: f32, y: f32) -> Shape {
    Shape { kind: Kind::Ellipse, center: Vec2::new(x, y), radius: Vec2::new(0.04, 0.12), luma: 220 }
}

pub fn blob(x: f32, y: f32, rx: f32, ry: f32) -> Shape {
    Shape { kind: Kind::Rect, center: Vec2::new(x, y), radius: Vec2::new(rx, ry), luma: 220 }
}

pub struct Scene {
    pub w: usize,
    pub h: usize,
    base: Vec<u8>,
    rng: u64,
}

impl Scene {
    /// A deterministic textured background (luma about 50..150: a gradient, a soft pattern
    /// and fixed fine-grained texture).
    pub fn new(w: usize, h: usize, seed: u64) -> Self {
        let mut rng = seed | 1;
        let base = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
                let pattern = 20.0 * (x * 23.0).sin() * (y * 17.0).cos() + 15.0 * x + 10.0 * y;
                let grain = (xorshift(&mut rng) % 21) as f32 - 10.0;
                (90.0 + pattern + grain).clamp(0.0, 255.0) as u8
            })
            .collect();
        Self { w, h, base, rng: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1 }
    }

    /// One RGBA frame: background and shapes, everything times `gain`, plus uniform noise of
    /// +-`noise` per channel.
    pub fn render(&mut self, shapes: &[Shape], gain: f32, noise: u32) -> Vec<u8> {
        let mut luma = self.base.clone();
        for s in shapes {
            self.draw(&mut luma, s);
        }
        let mut out = Vec::with_capacity(self.w * self.h * 4);
        for &l in &luma {
            let v = l as f32 * gain;
            for tint in [8.0, 0.0, -8.0] {
                let n = if noise > 0 {
                    (xorshift(&mut self.rng) % u64::from(2 * noise + 1)) as f32 - noise as f32
                } else {
                    0.0
                };
                out.push((v + tint + n).round().clamp(0.0, 255.0) as u8);
            }
            out.push(255);
        }
        out
    }

    fn draw(&self, luma: &mut [u8], s: &Shape) {
        let (w, h) = (self.w as f32, self.h as f32);
        let x0 = ((s.center.x - s.radius.x) * w).floor().max(0.0) as usize;
        let x1 = (((s.center.x + s.radius.x) * w).ceil().max(0.0) as usize).min(self.w);
        let y0 = ((s.center.y - s.radius.y) * h).floor().max(0.0) as usize;
        let y1 = (((s.center.y + s.radius.y) * h).ceil().max(0.0) as usize).min(self.h);
        for y in y0..y1 {
            for x in x0..x1 {
                let d = (Vec2::new((x as f32 + 0.5) / w, (y as f32 + 0.5) / h) - s.center) / s.radius;
                let inside = match s.kind {
                    Kind::Ellipse => d.length_squared() <= 1.0,
                    Kind::Rect => d.x.abs() <= 1.0 && d.y.abs() <= 1.0,
                };
                if inside {
                    // Stripes move with the shape, like the pattern on someone's clothes.
                    let rel = ((x as f32 + 0.5 - s.center.x * w) / 6.0).floor() as i32;
                    let stripe = if rel.rem_euclid(2) == 0 { 15 } else { -15 };
                    luma[y * self.w + x] = (s.luma as i32 + stripe).clamp(0, 255) as u8;
                }
            }
        }
    }
}

fn xorshift(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}

/// Timestamp of frame `i` at 30 fps.
pub fn at(i: u32) -> Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    *START.get_or_init(Instant::now) + Duration::from_micros(33_333 * u64::from(i))
}

/// A tracker plus a frame counter, fed by [`Scene`] frames.
pub struct Run {
    pub tracker: PeopleTracker,
    pub scene: Scene,
    pub frame: u32,
}

impl Run {
    pub fn new(config: TrackConfig) -> Self {
        Self::sized(config, W, H)
    }

    pub fn sized(config: TrackConfig, w: usize, h: usize) -> Self {
        Self { tracker: PeopleTracker::new(config).unwrap(), scene: Scene::new(w, h, 7), frame: 0 }
    }

    /// Feeds one frame.
    pub fn step(&mut self, shapes: &[Shape], gain: f32, noise: u32) -> People {
        let rgba = self.scene.render(shapes, gain, noise);
        let (w, h) = (self.scene.w as u32, self.scene.h as u32);
        let t = at(self.frame);
        self.frame += 1;
        self.tracker.process(&rgba, w, h, t).unwrap().clone()
    }

    /// Feeds empty frames until the background is learned.
    pub fn learn(&mut self) {
        loop {
            let p = self.step(&[], 1.0, 4);
            if !p.learning {
                assert!(p.people.is_empty());
                return;
            }
        }
    }
}

pub fn mask_fraction(p: &People) -> f32 {
    p.mask.binary.iter().filter(|&&v| v != 0).count() as f32 / p.mask.binary.len() as f32
}

/// The person nearest to `at` (by centroid).
pub fn nearest(p: &People, at: Vec2) -> Option<&lumencast_track::Person> {
    p.people.iter().min_by(|a, b| (a.centroid - at).length().total_cmp(&(b.centroid - at).length()))
}
