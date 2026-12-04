//! Stable ids across frames.
//!
//! Each frame:
//! 1. Predict every track with its velocity.
//! 2. Merges: a blob whose box holds the predictions of two or more people seen last frame.
//!    If the blob is clearly bigger than any of them alone, they are a group: each coasts on
//!    its own velocity inside the blob's box instead of fighting over it, so ids survive
//!    crossings. If it is not, the tracks are duplicates of one person (e.g. after a lost
//!    track found its person again): the oldest id keeps the blob, the others are dropped.
//! 3. Match the rest greedily by distance (in frame heights, so x and y weigh the same) from
//!    the prediction or the last position, whichever is closer (so sudden stops and turns
//!    keep their id), within `max_jump`, which grows with the square root of the frames a
//!    person has been missing.
//! 4. Coast unmatched people for `linger` frames; start a tentative track for each unmatched
//!    blob and give it an id after `confirm` consecutive hits.

use glam::Vec2;

use crate::blobs::Blob;
use crate::filter::Filter2;
use crate::{Person, Rect, TrackConfig};

/// Weight of a new velocity measurement in the velocity average.
const VELOCITY_GAIN: f32 = 0.4;
/// Velocity kept per frame while a person is out of sight.
const COAST_DAMPING: f32 = 0.92;
/// A merge longer than this (frames) is given up: the people in it are dropped and get new ids.
const MAX_MERGED: u32 = 900;
/// Grid cells of slack around a blob's box when testing whether a prediction lies in it.
const MERGE_SLACK: f32 = 1.0;
/// Confidence of people who are hidden inside a merged blob.
const MERGED_CONFIDENCE: f32 = 0.7;
/// A blob holding several people must be this much larger than the largest of them alone to
/// count as a group; otherwise the tracks are duplicates of one person.
const GROUP_AREA_RATIO: f32 = 1.15;

#[derive(Clone, Debug)]
struct Track {
    /// 0 while tentative.
    id: u32,
    hits: u32,
    age: u32,
    misses: u32,
    merged_for: u32,
    /// Matched to a blob of its own in the previous frame.
    seen_last: bool,
    /// Raw (or coasted) centroid and velocity in normalized units per second.
    pos: Vec2,
    vel: Vec2,
    pred: Vec2,
    last_meas: Option<(Vec2, f64)>,
    feet_offset: Vec2,
    bbox: Rect,
    area: f32,
    /// Area when last seen on its own (not merged).
    solo_area: f32,
    /// A duplicate of another track; removed at the end of the frame.
    dead: bool,
    smooth_centroid: Filter2,
    smooth_feet: Filter2,
    out_centroid: Vec2,
    out_feet: Vec2,
}

impl Track {
    fn new(b: &Blob, now: f64) -> Self {
        Self {
            id: 0,
            hits: 1,
            age: 0,
            misses: 0,
            merged_for: 0,
            seen_last: true,
            pos: b.centroid,
            vel: Vec2::ZERO,
            pred: b.centroid,
            last_meas: Some((b.centroid, now)),
            feet_offset: b.feet - b.centroid,
            bbox: b.bbox,
            area: b.area,
            solo_area: b.area,
            dead: false,
            smooth_centroid: Filter2::default(),
            smooth_feet: Filter2::default(),
            out_centroid: b.centroid,
            out_feet: b.feet,
        }
    }

    fn observe(&mut self, b: &Blob, now: f64) {
        if let Some((p, t)) = self.last_meas {
            let v = (b.centroid - p) / (now - t).max(1e-3) as f32;
            self.vel = if self.hits > 1 { self.vel.lerp(v, VELOCITY_GAIN) } else { v };
        }
        self.last_meas = Some((b.centroid, now));
        self.pos = b.centroid;
        self.feet_offset = b.feet - b.centroid;
        self.bbox = b.bbox;
        self.area = b.area;
        self.solo_area = b.area;
        self.hits += 1;
        self.misses = 0;
        self.merged_for = 0;
        self.seen_last = true;
    }

    /// Moves to `to`, shifting the remembered box along.
    fn coast_to(&mut self, to: Vec2) {
        let d = to - self.pos;
        self.bbox = Rect { min: self.bbox.min + d, max: self.bbox.max + d };
        self.pos = to;
        self.seen_last = false;
    }
}

#[derive(Default)]
pub(crate) struct Tracker {
    tracks: Vec<Track>,
    next_id: u32,
    now: f64,
    pairs: Vec<(f32, u16, u16)>,
    track_used: Vec<bool>,
    blob_used: Vec<bool>,
    track_blob: Vec<Option<u16>>,
    members: Vec<u16>,
}

impl Tracker {
    pub fn clear(&mut self) {
        self.tracks.clear();
    }

    /// Updates the tracks with this frame's blobs (largest first) and writes the confirmed
    /// people, largest first, at most `max_people`, to `out`. `aspect` is frame width / height,
    /// `cell` the size of one grid cell in normalized units.
    pub fn update(
        &mut self,
        blobs: &[Blob],
        dt: f32,
        aspect: f32,
        cell: Vec2,
        cfg: &TrackConfig,
        out: &mut Vec<Person>,
    ) {
        self.now += f64::from(dt);
        let n = self.tracks.len();
        for t in &mut self.tracks {
            t.pred = t.pos + t.vel * dt;
            t.age += 1;
        }
        self.track_used.clear();
        self.track_used.resize(n, false);
        self.blob_used.clear();
        self.blob_used.resize(blobs.len(), false);
        self.merge(blobs, cell, self.now);
        self.match_greedy(blobs, aspect, cfg);

        let cap = cfg.max_people as usize * 3;
        for (t, &used) in self.tracks.iter_mut().zip(&self.track_used) {
            if !used {
                let to = t.pred.clamp(Vec2::ZERO, Vec2::ONE);
                t.coast_to(to);
                t.vel *= COAST_DAMPING;
                t.misses += 1;
            }
        }
        self.tracks.retain(|t| {
            let keep = if t.id == 0 { t.misses == 0 } else { t.misses <= cfg.linger };
            keep && !t.dead && t.merged_for <= MAX_MERGED
        });
        for (b, _) in blobs.iter().zip(&self.blob_used).filter(|(_, &u)| !u) {
            if self.tracks.len() < cap {
                self.tracks.push(Track::new(b, self.now));
            }
        }
        for t in &mut self.tracks {
            if t.id == 0 && t.hits >= cfg.confirm {
                self.next_id += 1;
                t.id = self.next_id;
            }
            t.out_centroid = t.smooth_centroid.update(t.pos, dt, &cfg.smoothing);
            t.out_feet = t.smooth_feet.update(t.pos + t.feet_offset, dt, &cfg.smoothing);
        }
        self.output(cfg, out);
    }

    /// Blobs holding the predictions of 2+ people seen last frame: those people coast inside it.
    fn merge(&mut self, blobs: &[Blob], cell: Vec2, now: f64) {
        self.track_blob.clear();
        self.members.clear();
        self.members.resize(blobs.len(), 0);
        for t in &self.tracks {
            let eligible = t.id != 0 && (t.seen_last || t.merged_for > 0);
            let hit = blobs.iter().position(|b| eligible && b.bbox.grow(cell * MERGE_SLACK).contains(t.pred));
            if let Some(bi) = hit {
                self.members[bi] += 1;
            }
            self.track_blob.push(hit.map(|bi| bi as u16));
        }
        for (bi, b) in blobs.iter().enumerate().filter(|(bi, _)| self.members[*bi] >= 2) {
            let in_blob = |ti: &usize| self.track_blob[*ti] == Some(bi as u16);
            let largest =
                (0..self.tracks.len()).filter(in_blob).map(|ti| self.tracks[ti].solo_area).fold(0.0, f32::max);
            let group = b.area >= GROUP_AREA_RATIO * largest;
            let oldest = (0..self.tracks.len()).filter(in_blob).min_by_key(|&ti| self.tracks[ti].id);
            for ti in (0..self.tracks.len()).filter(in_blob) {
                let t = &mut self.tracks[ti];
                if group {
                    t.coast_to(t.pred.clamp(b.bbox.min, b.bbox.max));
                    t.area = b.area / f32::from(self.members[bi]);
                    t.misses = 0;
                    t.merged_for += 1;
                } else if Some(ti) == oldest {
                    t.observe(b, now);
                } else {
                    t.dead = true;
                }
                self.track_used[ti] = true;
            }
            self.blob_used[bi] = true;
        }
    }

    fn match_greedy(&mut self, blobs: &[Blob], aspect: f32, cfg: &TrackConfig) {
        self.pairs.clear();
        for (ti, t) in self.tracks.iter().enumerate().filter(|(i, _)| !self.track_used[*i]) {
            let gate = cfg.max_jump * (1.0 + t.misses as f32).sqrt();
            let scale = Vec2::new(aspect, 1.0);
            for (bi, b) in blobs.iter().enumerate().filter(|(i, _)| !self.blob_used[*i]) {
                let from_pred = ((t.pred - b.centroid) * scale).length();
                let dist = from_pred.min(((t.pos - b.centroid) * scale).length());
                if dist <= gate {
                    self.pairs.push((dist, ti as u16, bi as u16));
                }
            }
        }
        // Ties by index, so the result never depends on the sort algorithm.
        self.pairs.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        for &(_, ti, bi) in &self.pairs {
            let (ti, bi) = (usize::from(ti), usize::from(bi));
            if !self.track_used[ti] && !self.blob_used[bi] {
                self.track_used[ti] = true;
                self.blob_used[bi] = true;
                self.tracks[ti].observe(&blobs[bi], self.now);
            }
        }
    }

    fn output(&self, cfg: &TrackConfig, out: &mut Vec<Person>) {
        out.clear();
        let size_full = 4.0 * cfg.min_area;
        out.extend(self.tracks.iter().filter(|t| t.id != 0).map(|t| {
            let seen = if t.misses > 0 {
                1.0 - t.misses as f32 / (cfg.linger as f32 + 1.0)
            } else if t.merged_for > 0 {
                MERGED_CONFIDENCE
            } else {
                1.0
            };
            let size = if size_full > 0.0 { (t.area / size_full).min(1.0) } else { 1.0 };
            Person {
                id: t.id,
                centroid: t.out_centroid,
                feet: t.out_feet,
                bbox: t.bbox,
                area: t.area,
                velocity: t.vel,
                age_frames: t.age,
                confidence: (seen * size).clamp(0.0, 1.0),
                missed_frames: t.misses,
            }
        }));
        out.sort_unstable_by(|a, b| b.area.total_cmp(&a.area).then(a.id.cmp(&b.id)));
        out.truncate(cfg.max_people as usize);
    }
}
