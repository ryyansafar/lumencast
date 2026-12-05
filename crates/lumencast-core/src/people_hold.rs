//! Track persistence: people are not dropped the moment the camera loses them.
//!
//! When a tracked person vanishes from one camera's picture (camouflaged by the projection, a
//! missed picture, a fast turn), they are kept for up to [`crate::people_setup::PeopleSetup::hold_s`]
//! (default 1 s) where they were heading: constant velocity, slowing down over
//! [`VELOCITY_DECAY_S`], with their confidence fading. Their last good silhouette is carried
//! along in the person mask, so "Don't light people" keeps covering them and the shadow outline
//! does not flicker. The same happens to a person still tracked whose silhouette suddenly goes
//! missing (the body keypoints still see them, the mask does not): their last good silhouette
//! fills in at their box.
//!
//! A held person is dropped early as soon as someone is seen where they would be (the tracker
//! found them again, maybe under a new id).

use std::collections::HashMap;
use std::sync::Arc;

use glam::Vec2;

use crate::people::{Mask, Person2D};

/// "Hold people for" range, seconds.
pub const HOLD_RANGE: (f32, f32) = (0.0, 3.0);
/// The default hold, seconds.
pub const DEFAULT_HOLD_S: f32 = 1.0;
/// How fast a held person slows down (time constant), seconds.
pub const VELOCITY_DECAY_S: f32 = 0.5;
/// Their silhouette fills in when the mask covers less than this share of what it covered.
const LOST_SHARE: f32 = 0.3;
/// Margin around the person's box kept with the silhouette (share of the box).
const PATCH_MARGIN: f32 = 0.15;

/// A person's last good silhouette: a cut-out of the mask around their box.
#[derive(Clone, Debug)]
struct Patch {
    /// The mask's size it was cut from.
    of: (u32, u32),
    /// Top-left pixel and size of the cut-out.
    at: (i64, i64),
    size: (usize, usize),
    alpha: Vec<u8>,
    /// The box centre when it was cut (picture 0..1).
    centre: Vec2,
    /// Share of the box the mask covered.
    covered: f32,
}

#[derive(Clone, Debug)]
struct Track {
    person: Person2D,
    seen: f64,
    patch: Option<Patch>,
}

/// One camera's held people.
#[derive(Default)]
pub struct PeopleHold {
    tracks: HashMap<u32, Track>,
    last_input: Option<u64>,
    last_output: Option<Mask>,
}

fn centre(p: &Person2D) -> Vec2 {
    (p.bbox[0] + p.bbox[1]) * 0.5
}

/// The share of the box `[lo, hi]` the mask covers (alpha 0.5 or more).
fn box_coverage(m: &Mask, lo: Vec2, hi: Vec2) -> f32 {
    let (x0, y0, x1, y1) = pixel_box(m, lo, hi);
    if x1 <= x0 || y1 <= y0 {
        return 0.0;
    }
    let mut on = 0usize;
    for y in y0..y1 {
        on += m.alpha[y * m.width as usize + x0..y * m.width as usize + x1].iter().filter(|a| **a >= 128).count();
    }
    on as f32 / ((x1 - x0) * (y1 - y0)) as f32
}

fn pixel_box(m: &Mask, lo: Vec2, hi: Vec2) -> (usize, usize, usize, usize) {
    let (w, h) = (m.width as f32, m.height as f32);
    let px = |v: f32, n: f32| (v * n).floor().clamp(0.0, n) as usize;
    (px(lo.x, w), px(lo.y, h), px(hi.x, w).max(px(lo.x, w)), px(hi.y, h).max(px(lo.y, h)))
}

impl Patch {
    fn cut(m: &Mask, p: &Person2D) -> Option<Patch> {
        let pad = (p.bbox[1] - p.bbox[0]) * PATCH_MARGIN;
        let (x0, y0, x1, y1) = pixel_box(m, p.bbox[0] - pad, p.bbox[1] + pad);
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let w = m.width as usize;
        let alpha = (y0..y1).flat_map(|y| m.alpha[y * w + x0..y * w + x1].iter().copied()).collect();
        Some(Patch {
            of: (m.width, m.height),
            at: (x0 as i64, y0 as i64),
            size: (x1 - x0, y1 - y0),
            alpha,
            centre: centre(p),
            covered: box_coverage(m, p.bbox[0], p.bbox[1]),
        })
    }

    /// Pastes it (the brighter wins) with its box centre moved to `to`.
    fn paste(&self, out: &mut [u8], to: Vec2) {
        let (w, h) = (self.of.0 as i64, self.of.1 as i64);
        let dx = ((to.x - self.centre.x) * w as f32).round() as i64;
        let dy = ((to.y - self.centre.y) * h as f32).round() as i64;
        for (j, row) in self.alpha.chunks(self.size.0).enumerate() {
            let y = self.at.1 + j as i64 + dy;
            if !(0..h).contains(&y) {
                continue;
            }
            for (i, a) in row.iter().enumerate() {
                let x = self.at.0 + i as i64 + dx;
                if (0..w).contains(&x) {
                    let o = &mut out[(y * w + x) as usize];
                    *o = (*o).max(*a);
                }
            }
        }
    }
}

/// Where a person last seen `dt` seconds ago is now: constant velocity, slowing down.
pub fn coasted(p: &Person2D, dt: f32, hold_s: f32) -> Person2D {
    let travel = VELOCITY_DECAY_S * (1.0 - (-dt / VELOCITY_DECAY_S).exp());
    let d = p.velocity * travel;
    let mut q = p.clone();
    q.centroid += d;
    q.feet += d;
    q.bbox = [p.bbox[0] + d, p.bbox[1] + d];
    if let Some(k) = &mut q.keypoints {
        for kp in k.iter_mut() {
            kp.x += d.x;
            kp.y += d.y;
        }
    }
    q.confidence = p.confidence * (1.0 - dt / hold_s.max(1e-3)).clamp(0.0, 1.0);
    q.velocity = p.velocity * (-dt / VELOCITY_DECAY_S).exp();
    q
}

fn overlaps(a: &Person2D, b: &Person2D) -> bool {
    let c = centre(a);
    let (lo, hi) = (b.bbox[0], b.bbox[1]);
    c.x >= lo.x && c.x <= hi.x && c.y >= lo.y && c.y <= hi.y
}

impl PeopleHold {
    pub fn new() -> Self {
        Self::default()
    }

    /// People held right now (seen earlier, not this frame).
    pub fn held(&self, now: f64) -> usize {
        self.tracks.values().filter(|t| t.seen < now).count()
    }

    /// One frame at `now`: the camera's `people` and person `mask`, returned with held people
    /// added and their silhouettes carried along (the mask is only rebuilt when it is new).
    pub fn update(
        &mut self,
        now: f64,
        people: Vec<Person2D>,
        mask: Option<Mask>,
        hold_s: f32,
    ) -> (Vec<Person2D>, Option<Mask>) {
        if hold_s <= 0.0 {
            self.tracks.clear();
            return (people, mask);
        }
        let new_mask = mask.as_ref().filter(|m| self.last_input != Some(m.counter) && m.width > 0);
        let mut pastes: Vec<(Patch, Vec2)> = Vec::new();
        for p in &people {
            let track = self.tracks.entry(p.id).or_insert_with(|| Track { person: p.clone(), seen: now, patch: None });
            if let Some(m) = new_mask {
                let covered = box_coverage(m, p.bbox[0], p.bbox[1]);
                match track.patch.as_ref().filter(|t| t.of == (m.width, m.height)) {
                    Some(old) if covered < LOST_SHARE * old.covered => pastes.push((old.clone(), centre(p))),
                    _ if covered >= 0.05 => track.patch = Patch::cut(m, p),
                    _ => {}
                }
            }
            track.person = p.clone();
            track.seen = now;
        }
        self.tracks.retain(|_, t| now - t.seen <= f64::from(hold_s));
        let mut out = people.clone();
        for (id, t) in &self.tracks {
            if t.seen >= now || people.iter().any(|p| p.id == *id) {
                continue;
            }
            let q = coasted(&t.person, (now - t.seen) as f32, hold_s);
            if people.iter().any(|p| overlaps(&q, p) || overlaps(p, &q)) {
                continue;
            }
            if let Some(patch) = &t.patch {
                pastes.push((patch.clone(), centre(&q)));
            }
            out.push(q);
        }
        let is_new = new_mask.is_some();
        (out, self.carry(mask, is_new, &pastes))
    }

    /// The mask with the held silhouettes pasted in (rebuilt only for a new input mask).
    fn carry(&mut self, mask: Option<Mask>, is_new: bool, pastes: &[(Patch, Vec2)]) -> Option<Mask> {
        let m = mask?;
        if !is_new {
            return self.last_output.clone().filter(|o| o.width == m.width && o.height == m.height).or(Some(m));
        }
        self.last_input = Some(m.counter);
        let fits: Vec<&(Patch, Vec2)> = pastes.iter().filter(|(p, _)| p.of == (m.width, m.height)).collect();
        let out = if fits.is_empty() {
            m
        } else {
            let mut alpha = (*m.alpha).clone();
            for (patch, to) in fits {
                patch.paste(&mut alpha, *to);
            }
            Mask { alpha: Arc::new(alpha), counter: m.counter ^ (1 << 62), ..m }
        };
        self.last_output = Some(out.clone());
        Some(out)
    }
}

#[cfg(test)]
#[path = "people_hold_tests.rs"]
mod tests;
