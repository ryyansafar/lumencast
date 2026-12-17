//! Turns a camera's person mask into the "Don't light people" mask of one projector, on a small
//! grid in camera space (the renderer warps it onto the projector image):
//!
//! * **Hysteresis**: a cell turns on at alpha 0.5 and only off again below 0.25, so soft edges do
//!   not flicker.
//! * **Latency**: the camera and the model are late, so a moving person is ahead of their mask.
//!   Cells the body arrived in since the previous mask (the same quantity as the segmentation's
//!   motion field, computed here so it also works for the tracker's and simulated masks) are
//!   pushed further ahead by the edge's speed times [`LATENCY_S`]; the masks of the last
//!   [`HOLD_S`] are kept (a temporal maximum) so the trailing edge never uncovers early.
//! * **Grow and Feather**: full strength up to Grow past the body, fading to nothing over
//!   Feather, from an exact distance transform.
//! * **Safety**: when the camera stops delivering, the mask is held at full strength for
//!   [`LOST_HOLD_S`] (so a brief dropout never re-lights a person) and then fades out over
//!   [`FADE_S`]; when it suddenly covers more than [`COVERAGE_CAP`] of the projector image (the
//!   camera sees the projection, or the light changed) it fades out at once and says so, instead
//!   of blacking out the show.

use std::collections::VecDeque;
use std::sync::Arc;

use glam::Vec2;

use crate::people::Mask;

/// Rows of the working grid (columns follow the camera's aspect).
pub const WORK_ROWS: u32 = 180;
/// Camera plus model delay the leading edge is pushed ahead for, seconds.
pub const LATENCY_S: f32 = 0.12;
/// How long past masks are kept (temporal maximum), seconds.
pub const HOLD_S: f64 = 0.15;
/// No new mask for this long: the camera is lost, seconds.
pub const LOST_AFTER_S: f64 = 0.6;
/// Once the camera is lost the mask is held at full strength this much longer before the fade
/// begins, so a brief webcam dropout never re-lights a person. On top of the leading-edge
/// [`HOLD_S`]; the fade still completes if the camera stays gone, so the show never blacks out.
pub const LOST_HOLD_S: f32 = 0.6;
/// How long the mask takes to fade out (camera lost, too much covered), seconds.
pub const FADE_S: f32 = 1.0;
/// How long it takes to come back, seconds.
pub const RISE_S: f32 = 0.2;
/// A mask that jumps past this share of the projector image within [`SUDDEN_S`] (from under
/// half of it) is paused: the camera sees the projection, or the light changed. Someone walking
/// up to the lens grows the mask gradually and is still masked.
pub const COVERAGE_CAP: f32 = 0.6;
/// What "suddenly" means for [`COVERAGE_CAP`], seconds.
pub const SUDDEN_S: f64 = 0.5;
/// A mask covering this much is paused however it got there.
pub const COVERAGE_HARD_CAP: f32 = 0.9;
/// ... and works again once it covers less than this.
pub const COVERAGE_RESUME: f32 = 0.5;
/// The leading edge is pushed at most this far ahead, in grid cells.
const MAX_LEAD_CELLS: f32 = 24.0;
/// [`MaskFrame::field`] holds distances up to this many grid cells (255 = this far or more).
pub const FIELD_RANGE_CELLS: f32 = 64.0;
const ON: f32 = 0.5;
const STAY_ON: f32 = 0.25;

/// What the mask is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MaskHealth {
    /// Waiting for the camera's first mask.
    #[default]
    Waiting,
    Working,
    /// No new mask for a while: faded out.
    CameraLost,
    /// It covered too much of the image: faded out.
    TooMuch,
}

impl MaskHealth {
    /// The Health line (`None` when all is well).
    pub fn warning(self) -> Option<&'static str> {
        match self {
            MaskHealth::Working => None,
            MaskHealth::Waiting => Some("waiting for the camera"),
            MaskHealth::CameraLost => Some("camera lost"),
            MaskHealth::TooMuch => {
                Some("it covered most of the image, so it is paused (does the camera see the projection?)")
            }
        }
    }
}

/// The settings the processor needs each frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaskParams {
    /// Full strength this many grid cells past the body...
    pub grow_cells: f32,
    /// ...fading to nothing over this many more.
    pub feather_cells: f32,
}

/// The processed mask, ready to upload.
#[derive(Clone, Debug, Default)]
pub struct MaskFrame {
    pub mask: Mask,
    /// 0..1: how much of the mask applies now (fades for safety).
    pub envelope: f32,
    pub health: MaskHealth,
    /// Share of the projector image covered (alpha 0.5 or more), 0..1.
    pub coverage: f32,
    /// How far the leading edge is pushed now, in grid cells.
    pub lead_cells: f32,
    /// How far every cell is from the held body (before Grow), in grid cells, as 0..255 for
    /// 0..[`FIELD_RANGE_CELLS`]: the distance field the shadow outline is drawn from.
    pub field: Mask,
    /// How fast the body's edge moves, grid cells per second (0 when it stands still).
    pub motion: f32,
    /// Seconds since the last new mask arrived (0 before the first).
    pub stale_s: f32,
    /// While [`MaskHealth::TooMuch`]: the pause came from a sudden jump past [`COVERAGE_CAP`]
    /// (false: it covered more than [`COVERAGE_HARD_CAP`]).
    pub jumped: bool,
}

impl MaskFrame {
    /// While the camera is lost: how much longer the mask is held at full strength before the
    /// fade begins, seconds (0 once fading).
    pub fn hold_left_s(&self) -> f32 {
        (LOST_AFTER_S as f32 + LOST_HOLD_S - self.stale_s).max(0.0)
    }
}

/// One projector's mask processing state.
#[derive(Default)]
pub struct MaskProcessor {
    size: (u32, u32),
    on: Vec<bool>,
    history: VecDeque<(f64, Vec<bool>)>,
    last_counter: Option<u64>,
    last_new: Option<f64>,
    last_tick: Option<f64>,
    too_much: bool,
    /// (time, coverage) of the masks of the last [`SUDDEN_S`].
    recent: VecDeque<(f64, f32)>,
    /// Grid cells that land on the projector image (all when unknown).
    inside: Vec<bool>,
    inside_key: u64,
    counter: u64,
    out: MaskFrame,
}

impl MaskProcessor {
    pub fn new() -> Self {
        Self::default()
    }

    /// The grid size for a camera mask of `width` x `height`.
    pub fn grid_for(width: u32, height: u32) -> (u32, u32) {
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        (((WORK_ROWS as f32 * aspect).round() as u32).clamp(8, 4 * WORK_ROWS), WORK_ROWS)
    }

    /// The grid in use (columns, rows); `None` before the first mask.
    pub fn grid(&self) -> Option<(u32, u32)> {
        (self.size.0 > 0).then_some(self.size)
    }

    /// Which grid cells (by their centre, camera picture 0..1) land on the projector image, for
    /// the coverage cap. `key` changes whenever the mapping does.
    pub fn set_inside(&mut self, key: u64, inside: impl Fn(Vec2) -> bool) {
        if key == self.inside_key && self.inside.len() == (self.size.0 * self.size.1) as usize {
            return;
        }
        self.inside_key = key;
        let (w, h) = self.size;
        self.inside = (0..w * h)
            .map(|i| inside(Vec2::new(((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32)))
            .collect();
    }

    /// One frame at `now` seconds: `mask` is the camera's newest person mask (`None`: no camera),
    /// processed again only when its counter changed.
    pub fn update(&mut self, now: f64, mask: Option<&Mask>, params: MaskParams) -> &MaskFrame {
        let dt = self.last_tick.map_or(0.0, |t| (now - t).max(0.0) as f32);
        self.last_tick = Some(now);
        if let Some(m) = mask.filter(|m| m.width > 0 && m.height > 0 && m.alpha.len() >= (m.width * m.height) as usize)
        {
            if self.last_counter != Some(m.counter) {
                self.last_counter = Some(m.counter);
                self.process(now, m, params);
            }
        }
        let lost = self.last_new.is_none_or(|t| now - t > LOST_AFTER_S);
        self.out.stale_s = self.last_new.map_or(0.0, |t| (now - t).max(0.0) as f32);
        self.out.health = match (self.last_new.is_some(), lost, self.too_much) {
            (false, _, _) => MaskHealth::Waiting,
            (true, true, _) => MaskHealth::CameraLost,
            (true, false, true) => MaskHealth::TooMuch,
            _ => MaskHealth::Working,
        };
        // A lost camera holds the mask at full strength for [`LOST_HOLD_S`] before the fade
        // begins, so a brief dropout never re-lights a person. A coverage flood ([`MaskHealth::
        // TooMuch`]) fades at once, since there the camera is still delivering and the mask is
        // wrong, not merely stale.
        let holding = self.out.health == MaskHealth::CameraLost
            && self.last_new.is_some_and(|t| now - t < LOST_AFTER_S + f64::from(LOST_HOLD_S));
        let target = if self.out.health == MaskHealth::Working { 1.0 } else { 0.0 };
        let env = self.out.envelope;
        self.out.envelope = if holding {
            env
        } else if target > env {
            (env + dt / RISE_S).min(target)
        } else {
            (env - dt / FADE_S).max(target)
        };
        &self.out
    }

    /// The newest result.
    pub fn frame(&self) -> &MaskFrame {
        &self.out
    }

    fn process(&mut self, now: f64, m: &Mask, p: MaskParams) {
        let size = Self::grid_for(m.width, m.height);
        if size != self.size {
            *self = Self { size, last_tick: self.last_tick, ..Self::default() };
            self.inside = vec![true; (size.0 * size.1) as usize];
        }
        let (w, h) = (size.0 as usize, size.1 as usize);
        let alpha = resample(m, size);
        let first = self.on.is_empty();
        let prev = std::mem::take(&mut self.on);
        let on: Vec<bool> =
            alpha.iter().enumerate().map(|(i, a)| *a >= ON || (!first && prev[i] && *a >= STAY_ON)).collect();
        // Where the body arrived since the last mask, and how fast its edge moves.
        let mut lead_cells = 0.0;
        let mut motion = 0.0;
        let mut core = on.clone();
        if let (false, Some(t0)) = (first, self.last_new) {
            let arrived: Vec<bool> = on.iter().zip(&prev).map(|(a, b)| *a && !*b).collect();
            let count = arrived.iter().filter(|a| **a).count();
            let edge = front_cells(&arrived, &on, w, h).max(1);
            let dt = (now - t0).clamp(1.0 / 120.0, 0.5) as f32;
            if count > 0 {
                let step = count as f32 / edge as f32;
                motion = step / dt;
                lead_cells = (motion * LATENCY_S).min(MAX_LEAD_CELLS);
                if lead_cells >= 0.5 {
                    let d = distance(&arrived, w, h);
                    for (c, d) in core.iter_mut().zip(&d) {
                        *c |= *d <= lead_cells;
                    }
                }
            }
        }
        self.on = on;
        self.last_new = Some(now);
        self.history.push_back((now, core));
        while self.history.front().is_some_and(|(t, _)| now - *t > HOLD_S) && self.history.len() > 1 {
            self.history.pop_front();
        }
        let mut union = vec![false; w * h];
        for (_, c) in &self.history {
            for (u, c) in union.iter_mut().zip(c) {
                *u |= *c;
            }
        }
        let d = distance(&union, w, h);
        let (grow, feather) = (p.grow_cells.max(0.0), p.feather_cells.max(0.0));
        let out: Vec<u8> = d
            .iter()
            .map(|d| {
                let v = if feather < 1e-3 {
                    if *d <= grow {
                        1.0
                    } else {
                        0.0
                    }
                } else {
                    ((grow + feather - d) / feather).clamp(0.0, 1.0)
                };
                (v * 255.0).round() as u8
            })
            .collect();
        let inside: Vec<bool> =
            if self.inside.len() == out.len() { self.inside.clone() } else { vec![true; out.len()] };
        let cells = inside.iter().filter(|i| **i).count().max(1);
        let covered = out.iter().zip(&inside).filter(|(a, i)| **i && **a >= 128).count();
        self.counter += 1;
        self.out.mask = Mask { width: size.0, height: size.1, alpha: Arc::new(out), counter: self.counter };
        self.out.field =
            Mask { width: size.0, height: size.1, alpha: Arc::new(encode_field(&d)), counter: self.counter };
        self.out.motion = motion;
        let coverage = covered as f32 / cells as f32;
        self.out.coverage = coverage;
        self.out.lead_cells = lead_cells;
        // Sudden jumps past the cap pause it (gradual growth does not); below the resume level
        // it works again.
        let was_low = self.recent.iter().any(|(_, c)| *c < COVERAGE_CAP * 0.5);
        if coverage > COVERAGE_HARD_CAP || (coverage > COVERAGE_CAP && was_low) {
            if !self.too_much {
                self.out.jumped = coverage <= COVERAGE_HARD_CAP;
            }
            self.too_much = true;
        } else if coverage < COVERAGE_RESUME {
            self.too_much = false;
        }
        self.recent.push_back((now, coverage));
        while self.recent.front().is_some_and(|(t, _)| now - *t > SUDDEN_S) {
            self.recent.pop_front();
        }
    }
}

/// Distances in cells as 0..255 for 0..[`FIELD_RANGE_CELLS`].
fn encode_field(d: &[f32]) -> Vec<u8> {
    d.iter().map(|d| (d.min(FIELD_RANGE_CELLS) / FIELD_RANGE_CELLS * 255.0).round() as u8).collect()
}

/// A [`MaskFrame::field`] value back in grid cells.
pub fn field_cells(v: u8) -> f32 {
    f32::from(v) / 255.0 * FIELD_RANGE_CELLS
}

/// `m` averaged down (or sampled up) to `size`, 0..1.
pub fn resample(m: &Mask, size: (u32, u32)) -> Vec<f32> {
    let (sw, sh) = (m.width as usize, m.height as usize);
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut out = vec![0.0; w * h];
    for y in 0..h {
        let y0 = y * sh / h;
        let y1 = ((y + 1) * sh / h).max(y0 + 1).min(sh);
        for x in 0..w {
            let x0 = x * sw / w;
            let x1 = ((x + 1) * sw / w).max(x0 + 1).min(sw);
            let mut sum = 0u32;
            for row in y0..y1 {
                sum += m.alpha[row * sw + x0..row * sw + x1].iter().map(|a| u32::from(*a)).sum::<u32>();
            }
            out[y * w + x] = sum as f32 / (255.0 * ((y1 - y0) * (x1 - x0)) as f32);
        }
    }
    out
}

/// Cells of `cells` with a neighbour that is off in `on`: the length of the front the body
/// arrived through, so the arrived area divided by it is how far the edge moved.
fn front_cells(cells: &[bool], on: &[bool], w: usize, h: usize) -> usize {
    (0..w * h)
        .filter(|&i| {
            let (x, y) = (i % w, i / w);
            cells[i]
                && ((x > 0 && !on[i - 1])
                    || (x + 1 < w && !on[i + 1])
                    || (y > 0 && !on[i - w])
                    || (y + 1 < h && !on[i + w]))
        })
        .count()
}

/// The Euclidean distance (in cells) from every cell to the nearest cell that is on (0 on it;
/// very large when none is), by Felzenszwalb and Huttenlocher's separable transform.
pub fn distance(on: &[bool], w: usize, h: usize) -> Vec<f32> {
    const FAR: f64 = 1e10;
    let mut g: Vec<f64> = on.iter().map(|o| if *o { 0.0 } else { FAR }).collect();
    let mut buf = vec![0.0; w.max(h)];
    let mut col = vec![0.0; h];
    for x in 0..w {
        for y in 0..h {
            col[y] = g[y * w + x];
        }
        edt_1d(&col, &mut buf[..h]);
        for y in 0..h {
            g[y * w + x] = buf[y];
        }
    }
    let mut row = vec![0.0; w];
    for y in 0..h {
        row.copy_from_slice(&g[y * w..(y + 1) * w]);
        edt_1d(&row, &mut buf[..w]);
        g[y * w..(y + 1) * w].copy_from_slice(&buf[..w]);
    }
    g.iter().map(|v| v.sqrt() as f32).collect()
}

/// Squared distance transform of a sampled function (lower envelope of parabolas).
fn edt_1d(f: &[f64], out: &mut [f64]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut v = vec![0usize; n];
    let mut z = vec![0.0f64; n + 1];
    let meet = |q: usize, p: usize| {
        let (qf, pf) = (q as f64, p as f64);
        ((f[q] + qf * qf) - (f[p] + pf * pf)) / (2.0 * (qf - pf))
    };
    let mut k = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..n {
        let mut s = meet(q, v[k]);
        while s <= z[k] {
            k -= 1;
            s = meet(q, v[k]);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    for (q, o) in out.iter_mut().enumerate().take(n) {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let d = q as f64 - v[k] as f64;
        *o = d * d + f[v[k]];
    }
}

#[cfg(test)]
#[path = "people_mask_fx_tests.rs"]
mod tests;
