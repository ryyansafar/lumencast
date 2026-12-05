//! The moving parts of the shadow outline that need memory between frames, worked out on the
//! people mask's camera-space grid (the renderer warps everything onto the projector image):
//!
//! * **Sparks**: born on the outline's edge (the band just past the mask's Grow margin, read
//!   from the distance field `people_mask_fx` already computes), thrown outward along the field's
//!   gradient, slowing and fading. The more the body's edge moves (the same edge speed the mask
//!   uses to push its leading edge ahead), the more are born.
//! * **Echo**: the distance field every [`ECHO_STEP_S`], kept for [`ECHO_LAYERS`] steps, so the
//!   renderer can draw the outlines of the last moments fading behind the person.

use std::collections::VecDeque;

use glam::Vec2;

use crate::people::Mask;
use crate::people_mask_fx::{field_cells, MaskFrame};

/// The most sparks alive at once.
pub const MAX_SPARKS: usize = 1024;
/// Past outlines kept for Echo.
pub const ECHO_LAYERS: usize = 8;
/// Time between two kept outlines, seconds (the trail is `ECHO_LAYERS` × this long).
pub const ECHO_STEP_S: f64 = 0.2;
/// Edge speed (grid cells per second) that gives the most sparks.
const BUSY_CELLS_PER_S: f32 = 30.0;
/// How fast the remembered movement dies down, seconds.
const MOTION_DECAY_S: f32 = 0.35;

/// The settings the outline's moving parts need each frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlineParams {
    /// Where the outline starts: grid cells from the body (the mask's Grow margin).
    pub edge_cells: f32,
    /// Grid cells per projector pixel at 1080 lines.
    pub cells_per_px: f32,
    /// Spark size, projector pixels at 1080 lines.
    pub thickness: f32,
    /// 0 holds it still.
    pub speed: f32,
    pub sparks: bool,
    pub echo: bool,
}

/// A spark to draw.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spark {
    /// In the camera picture (0..1).
    pub uv: Vec2,
    /// 0..1.
    pub alpha: f32,
    /// Diameter, projector pixels at 1080 lines.
    pub size: f32,
    /// A colour offset 0..1 (for cycling colours).
    pub hue: f32,
}

/// A past outline: the distance field as it was `age` seconds ago.
#[derive(Clone, Debug)]
pub struct Echo {
    pub field: Mask,
    pub age: f32,
}

#[derive(Clone, Copy, Debug)]
struct Live {
    /// Grid cells.
    pos: Vec2,
    /// Grid cells per second.
    vel: Vec2,
    age: f32,
    life: f32,
    size: f32,
    hue: f32,
    bright: f32,
}

/// One projector's outline state.
pub struct OutlineProcessor {
    rng: u64,
    live: Vec<Live>,
    carry: f32,
    /// Cells on the outline's edge and the outward direction there.
    band: Vec<(Vec2, Vec2)>,
    band_key: (u64, u32),
    grid: (u32, u32),
    motion: f32,
    last: Option<f64>,
    echoes: VecDeque<(f64, Mask)>,
}

impl Default for OutlineProcessor {
    fn default() -> Self {
        Self {
            rng: 0x9E37_79B9_7F4A_7C15,
            live: Vec::new(),
            carry: 0.0,
            band: Vec::new(),
            band_key: (u64::MAX, 0),
            grid: (0, 0),
            motion: 0.0,
            last: None,
            echoes: VecDeque::new(),
        }
    }
}

impl OutlineProcessor {
    pub fn new() -> Self {
        Self::default()
    }

    /// One frame at `now` seconds from the mask processor's newest result.
    pub fn update(&mut self, now: f64, frame: &MaskFrame, p: OutlineParams) {
        let dt = self.last.map_or(0.0, |t| (now - t).clamp(0.0, 0.1) as f32);
        self.last = Some(now);
        let f = &frame.field;
        let grid = (f.width, f.height);
        if grid != self.grid {
            *self = Self { last: self.last, grid, ..Self::default() };
        }
        if grid.0 == 0 || f.alpha.len() < (grid.0 * grid.1) as usize {
            return;
        }
        self.motion = frame.motion.max(self.motion * (-dt / MOTION_DECAY_S).exp());
        if p.sparks {
            self.find_band(f, p.edge_cells);
            self.step_sparks(dt, p);
        } else {
            self.live.clear();
        }
        if p.echo {
            self.keep_echo(now, f);
        } else {
            self.echoes.clear();
        }
    }

    /// The sparks alive now.
    pub fn sparks(&self) -> Vec<Spark> {
        let (w, h) = (self.grid.0.max(1) as f32, self.grid.1.max(1) as f32);
        self.live
            .iter()
            .map(|s| {
                let t = (s.age / s.life).clamp(0.0, 1.0);
                Spark {
                    uv: Vec2::new((s.pos.x + 0.5) / w, (s.pos.y + 0.5) / h),
                    alpha: (1.0 - t).powf(1.5) * s.bright,
                    size: s.size * (1.0 - 0.4 * t),
                    hue: s.hue,
                }
            })
            .collect()
    }

    /// The kept outlines, newest first, with their age at `now`.
    pub fn echoes(&self, now: f64) -> Vec<Echo> {
        self.echoes.iter().rev().map(|(t, m)| Echo { field: m.clone(), age: (now - t).max(0.0) as f32 }).collect()
    }

    /// How busy the edge is, 0..1 (the share of the most sparks).
    pub fn busy(&self) -> f32 {
        (self.motion / BUSY_CELLS_PER_S).clamp(0.0, 1.0)
    }

    fn random(&mut self) -> f32 {
        // xorshift64*: plenty for sparks, and the same sequence every run (tests, renders).
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        (self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn find_band(&mut self, f: &Mask, edge: f32) {
        let key = (f.counter, edge.to_bits());
        if key == self.band_key {
            return;
        }
        self.band_key = key;
        self.band.clear();
        let (w, h) = (f.width as usize, f.height as usize);
        let d = |x: usize, y: usize| field_cells(f.alpha[y * w + x]);
        for y in 1..h.saturating_sub(1) {
            for x in 1..w.saturating_sub(1) {
                let v = d(x, y);
                if v < edge || v >= edge + 1.5 {
                    continue;
                }
                let g = Vec2::new(d(x + 1, y) - d(x - 1, y), d(x, y + 1) - d(x, y - 1));
                if g.length_squared() > 1e-6 {
                    self.band.push((Vec2::new(x as f32, y as f32), g.normalize()));
                }
            }
        }
    }

    fn step_sparks(&mut self, dt: f32, p: OutlineParams) {
        let (w, h) = (self.grid.0 as f32, self.grid.1 as f32);
        let drag = (-1.4 * dt).exp();
        for s in &mut self.live {
            s.pos += s.vel * dt;
            s.vel *= drag;
            s.age += dt;
        }
        self.live.retain(|s| s.age < s.life && s.pos.x >= -1.0 && s.pos.y >= -1.0 && s.pos.x <= w && s.pos.y <= h);
        if self.band.is_empty() || p.speed <= 0.0 {
            self.carry = 0.0;
            return;
        }
        let rate = self.band.len() as f32 * (0.05 + 1.1 * self.busy()) * p.speed;
        self.carry += rate * dt;
        let born = (self.carry.floor() as usize).min(MAX_SPARKS.saturating_sub(self.live.len()));
        self.carry -= self.carry.floor();
        for _ in 0..born {
            let spark = self.new_spark(p);
            self.live.push(spark);
        }
    }

    fn new_spark(&mut self, p: OutlineParams) -> Live {
        let i = ((self.random() * self.band.len() as f32) as usize).min(self.band.len() - 1);
        let (cell, normal) = self.band[i];
        let tangent = normal.perp();
        let jitter = Vec2::new(self.random() - 0.5, self.random() - 0.5);
        // Projector pixels per second at 1080 lines, outward, with a little sideways spread.
        let px_speed = (40.0 + 90.0 * self.random()) * (0.6 + 0.6 * self.busy()) * p.speed;
        let side = (self.random() - 0.5) * 0.8;
        let vel = (normal + tangent * side) * px_speed * p.cells_per_px.max(1e-4);
        Live {
            pos: cell + jitter + normal * 0.5,
            vel,
            age: 0.0,
            life: 0.5 + 0.9 * self.random(),
            size: p.thickness * (0.6 + 0.8 * self.random()),
            hue: self.random(),
            bright: 0.6 + 0.4 * self.random(),
        }
    }

    fn keep_echo(&mut self, now: f64, f: &Mask) {
        let due = self.echoes.back().is_none_or(|(t, m)| now - t >= ECHO_STEP_S && m.counter != f.counter);
        if due {
            self.echoes.push_back((now, f.clone()));
        }
        let trail = ECHO_STEP_S * (ECHO_LAYERS + 1) as f64;
        while self.echoes.len() > ECHO_LAYERS || self.echoes.front().is_some_and(|(t, _)| now - t > trail) {
            self.echoes.pop_front();
        }
    }
}

#[cfg(test)]
#[path = "shadow_outline_fx_tests.rs"]
mod tests;
