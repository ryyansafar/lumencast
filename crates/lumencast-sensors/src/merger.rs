//! One list of people from every source, with stable ids.
//!
//! Each [`PeopleMerger::update`]:
//! 1. Takes the frames that are new since the last call (a source's frame is used once, so
//!    calling every render frame with the same snapshot is fine).
//! 2. Associates each observation with the nearest track on the floor (x, z), measured from
//!    the track's position predicted to the observation's time, within the gate (0.5 m,
//!    growing while a track is unseen). A track takes at most one observation per source:
//!    two people a source tells apart stay two people.
//! 3. Observations left over start tentative tracks (several sources seeing the same new
//!    person start one); a track gets an id after `confirm` observations.
//! 4. Each track keeps the newest observation of each source for `hold` seconds and fuses
//!    them, weighted by source kind and confidence, each moved along the track's velocity to
//!    now (so a 10 Hz radar and a 30 fps camera agree). Velocity comes from consecutive
//!    observations of the same source, so sources that disagree by a few centimetres do not
//!    make it jitter.
//! 5. Unseen tracks coast on their velocity for `linger` seconds, then go. Two confirmed
//!    tracks fed by different sources that meet are one person seen twice: the older id
//!    stays.
//! 6. One-euro smoothing, then the primary viewer is chosen.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::filter::{Filter3, OneEuro};
use crate::state::PeopleFrame;
use crate::types::{RoomPerson, SourceId, SourceKind};

/// Weight of a new velocity measurement in the velocity average.
const VELOCITY_GAIN: f32 = 0.35;
/// Velocity kept per 1/30 s while a track is unseen.
const COAST_DAMPING: f32 = 0.92;
/// Faster than this (m/s) is a measurement error, not a person.
const MAX_SPEED: f32 = 6.0;
/// Observations weighing less than this are ignored.
const MIN_WEIGHT: f32 = 0.02;
/// Sources not heard from for this long are forgotten.
const FORGET_SOURCE: Duration = Duration::from_secs(10);

/// How much each kind of source counts when several see the same person (0..1, multiplied by
/// each observation's confidence).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourceWeights {
    pub tracker: f32,
    pub pose: f32,
    pub radar: f32,
    pub depth: f32,
    pub external: f32,
}

impl Default for SourceWeights {
    fn default() -> Self {
        Self { tracker: 0.5, pose: 0.9, radar: 0.8, depth: 1.0, external: 0.7 }
    }
}

impl SourceWeights {
    pub fn get(&self, kind: SourceKind) -> f32 {
        match kind {
            SourceKind::Tracker => self.tracker,
            SourceKind::Pose => self.pose,
            SourceKind::Radar => self.radar,
            SourceKind::Depth => self.depth,
            SourceKind::External => self.external,
        }
    }
}

/// Merger settings. Times are seconds, distances metres. Every field has a default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MergerConfig {
    /// Furthest an observation may be from a track's predicted floor position to belong to it.
    pub gate: f32,
    pub weights: SourceWeights,
    pub smoothing: OneEuro,
    /// How far ahead [`PeopleMerger::predicted`] looks, to hide camera and projector latency.
    pub predict_ahead: f32,
    /// How long an unseen person is kept, coasting.
    pub linger: f32,
    /// Observations before a new person gets an id.
    pub confirm: u32,
    /// How long a source's newest observation of a person keeps counting between its frames.
    pub hold: f32,
    /// Where the illusion looks right, on the floor: (x, z).
    pub sweet_spot: Vec2,
    /// People further than this from the sweet spot are never the primary viewer.
    pub viewer_range: f32,
    /// How long someone must be clearly closer to the sweet spot to take over as primary viewer.
    pub dwell: f32,
    /// How much closer (metres) counts as clearly closer.
    pub switch_margin: f32,
}

impl Default for MergerConfig {
    fn default() -> Self {
        Self {
            gate: 0.5,
            weights: SourceWeights::default(),
            smoothing: OneEuro::default(),
            predict_ahead: 0.08,
            linger: 0.6,
            confirm: 3,
            hold: 0.35,
            sweet_spot: Vec2::new(2.0, 2.5),
            viewer_range: 4.0,
            dwell: 1.0,
            switch_margin: 0.3,
        }
    }
}

/// One source's newest observation of a track.
#[derive(Clone, Debug)]
struct Contrib {
    source: SourceId,
    feet: Vec3,
    head: Option<Vec3>,
    hands: [Option<Vec3>; 2],
    weight: f32,
    at: Instant,
}

#[derive(Clone, Debug)]
struct Track {
    /// 0 while tentative.
    id: u64,
    hits: u32,
    created: Instant,
    last_seen: Instant,
    /// Fused (raw) position at `t`.
    pos: Vec3,
    head: Option<Vec3>,
    hands: [Option<Vec3>; 2],
    t: Instant,
    vel: Vec3,
    /// Velocity measurements so far.
    vel_samples: u32,
    contribs: Vec<Contrib>,
    confidence: f32,
    source: SourceId,
    smooth_feet: Filter3,
    smooth_head: Filter3,
    out_feet: Vec3,
    out_head: Option<Vec3>,
}

/// `a - b` in seconds, negative when `a` is earlier.
fn secs(a: Instant, b: Instant) -> f32 {
    if a >= b {
        (a - b).as_secs_f32()
    } else {
        -(b - a).as_secs_f32()
    }
}

fn floor(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// Weighted mean of the present points, each moved along `vel` to `now`.
fn weighted(items: impl Iterator<Item = (Option<Vec3>, f32, Instant)>, vel: Vec3, now: Instant) -> Option<Vec3> {
    let (sum, w) = items
        .filter_map(|(p, w, at)| Some(((p? + vel * secs(now, at)) * w, w)))
        .fold((Vec3::ZERO, 0.0), |(s, ws), (p, w)| (s + p, ws + w));
    (w > 0.0).then(|| sum / w)
}

impl Track {
    fn new(o: &Obs, now: Instant) -> Self {
        Self {
            id: 0,
            hits: 0,
            created: now,
            last_seen: now,
            pos: o.person.feet,
            head: None,
            hands: [None; 2],
            t: now,
            vel: Vec3::ZERO,
            vel_samples: 0,
            contribs: Vec::new(),
            confidence: 0.0,
            source: o.source.clone(),
            smooth_feet: Filter3::default(),
            smooth_head: Filter3::default(),
            out_feet: o.person.feet,
            out_head: None,
        }
    }

    /// Where the track is expected at `at`.
    fn predict(&self, at: Instant) -> Vec3 {
        self.pos + self.vel * secs(at, self.t)
    }

    /// Stores new observations, measuring velocity against the same source's previous one.
    fn take(&mut self, new: &[&Obs]) {
        let (mut v_sum, mut v_w) = (Vec3::ZERO, 0.0);
        for o in new {
            let c = Contrib {
                source: o.source.clone(),
                feet: o.person.feet,
                head: o.person.head,
                hands: o.person.hands,
                weight: o.weight,
                at: o.at,
            };
            if let Some(i) = self.contribs.iter().position(|p| p.source == c.source) {
                let prev = self.contribs.swap_remove(i);
                let dt = secs(c.at, prev.at);
                if dt > 1e-3 {
                    v_sum += (c.feet - prev.feet) / dt * c.weight;
                    v_w += c.weight;
                }
            }
            self.contribs.push(c);
        }
        if v_w > 0.0 {
            let v = v_sum / v_w;
            self.vel = if self.vel_samples == 0 { v } else { self.vel.lerp(v, VELOCITY_GAIN) };
            self.vel_samples += 1;
            self.vel = self.vel.clamp_length_max(MAX_SPEED);
        }
    }

    /// Fuses the held observations into the position at `now`.
    fn fuse(&mut self, now: Instant) {
        let vel = self.vel;
        let c = &self.contribs;
        if let Some(feet) = weighted(c.iter().map(|c| (Some(c.feet), c.weight, c.at)), vel, now) {
            self.pos = feet;
        }
        self.head = weighted(c.iter().map(|c| (c.head, c.weight, c.at)), vel, now);
        self.hands = [0, 1].map(|i| weighted(c.iter().map(|c| (c.hands[i], c.weight, c.at)), vel, now));
        self.confidence = 1.0 - c.iter().map(|c| 1.0 - c.weight.min(1.0)).product::<f32>();
        if let Some(best) = c.iter().max_by(|a, b| a.weight.total_cmp(&b.weight)) {
            self.source = best.source.clone();
        }
        self.t = now;
    }

    fn coast(&mut self, now: Instant) {
        let dt = secs(now, self.t).max(0.0);
        let d = self.vel * dt;
        self.pos += d;
        self.head = self.head.map(|h| h + d);
        self.hands = self.hands.map(|h| h.map(|h| h + d));
        self.vel *= COAST_DAMPING.powf(dt * 30.0);
        self.t = now;
    }
}

/// An observation from a frame that is new this update.
struct Obs<'a> {
    person: &'a RoomPerson,
    source: &'a SourceId,
    at: Instant,
    weight: f32,
}

/// Merges people from every source into one list with stable ids. See the module docs.
pub struct PeopleMerger {
    cfg: MergerConfig,
    tracks: Vec<Track>,
    next_id: u64,
    now: Option<Instant>,
    /// The newest frame taken from each source.
    consumed: HashMap<SourceId, Instant>,
    out: Vec<RoomPerson>,
    primary: Option<u64>,
    /// Someone clearly closer to the sweet spot than the primary viewer, since when.
    challenger: Option<(u64, Instant)>,
}

impl Default for PeopleMerger {
    fn default() -> Self {
        Self::new(MergerConfig::default())
    }
}

impl PeopleMerger {
    pub fn new(cfg: MergerConfig) -> Self {
        Self {
            cfg,
            tracks: Vec::new(),
            next_id: 0,
            now: None,
            consumed: HashMap::new(),
            out: Vec::new(),
            primary: None,
            challenger: None,
        }
    }

    pub fn config(&self) -> &MergerConfig {
        &self.cfg
    }

    pub fn set_config(&mut self, cfg: MergerConfig) {
        self.cfg = cfg;
    }

    /// Forgets everyone (ids keep counting up).
    pub fn clear(&mut self) {
        self.tracks.clear();
        self.out.clear();
        self.primary = None;
        self.challenger = None;
    }

    /// Feeds the newest frame of each source (as in [`crate::Snapshot::people`], plus local
    /// sources such as the webcam tracker) and returns the merged people, by id. Call once per
    /// render frame; frames already used are skipped.
    pub fn update(&mut self, frames: &[PeopleFrame], now: Instant) -> &[RoomPerson] {
        let dt = self.now.map_or(1.0 / 60.0, |t| secs(now, t)).clamp(1e-3, 0.5);
        self.now = Some(now);
        let cfg = self.cfg.clone();
        let (linger, hold) = (Duration::from_secs_f32(cfg.linger.max(0.0)), Duration::from_secs_f32(cfg.hold.max(0.0)));

        let mut obs: Vec<Obs> = Vec::new();
        for f in frames {
            let stale = now.saturating_duration_since(f.received) > linger;
            if stale || self.consumed.get(&f.source).is_some_and(|&t| t >= f.received) {
                continue;
            }
            self.consumed.insert(f.source.clone(), f.received);
            let w = cfg.weights.get(f.source.kind);
            for person in &f.people {
                let weight = w * person.confidence.clamp(0.0, 1.0);
                if weight >= MIN_WEIGHT && person.feet.is_finite() {
                    obs.push(Obs { person, source: &f.source, at: f.received, weight });
                }
            }
        }
        self.consumed.retain(|_, t| now.saturating_duration_since(*t) <= FORGET_SOURCE);

        // Nearest-neighbour association, closest pairs first, confirmed tracks winning ties.
        let mut pairs = Vec::new();
        for (ti, t) in self.tracks.iter().enumerate() {
            let gate = cfg.gate * (1.0 + secs(now, t.last_seen)).min(2.0);
            for (oi, o) in obs.iter().enumerate() {
                let d = (floor(t.predict(o.at)) - floor(o.person.feet)).length();
                if d <= gate {
                    pairs.push((d, t.id == 0, ti, oi));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)).then(a.3.cmp(&b.3)));
        let mut got: Vec<Vec<usize>> = vec![Vec::new(); self.tracks.len()];
        let mut used = vec![false; obs.len()];
        for &(_, _, ti, oi) in &pairs {
            if !used[oi] && !got[ti].iter().any(|&o| obs[o].source == obs[oi].source) {
                used[oi] = true;
                got[ti].push(oi);
            }
        }

        // The rest start tentative tracks; the same new person seen by two sources starts one.
        let first_new = self.tracks.len();
        let mut rest: Vec<usize> = (0..obs.len()).filter(|&i| !used[i]).collect();
        rest.sort_by(|&a, &b| obs[b].weight.total_cmp(&obs[a].weight).then(a.cmp(&b)));
        for oi in rest {
            let o = &obs[oi];
            let join = (first_new..self.tracks.len())
                .filter(|&ti| !got[ti].iter().any(|&j| obs[j].source == o.source))
                .map(|ti| (ti, (floor(self.tracks[ti].pos) - floor(o.person.feet)).length()))
                .filter(|&(_, d)| d <= cfg.gate)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match join {
                Some((ti, _)) => got[ti].push(oi),
                None => {
                    self.tracks.push(Track::new(o, now));
                    got.push(vec![oi]);
                }
            }
        }

        for (t, new) in self.tracks.iter_mut().zip(&got) {
            let new: Vec<&Obs> = new.iter().map(|&i| &obs[i]).collect();
            t.take(&new);
            t.contribs.retain(|c| now.saturating_duration_since(c.at) <= hold);
            if !new.is_empty() && !t.contribs.is_empty() {
                t.fuse(now);
                t.last_seen = now;
                t.hits += 1;
            } else {
                t.coast(now);
            }
        }

        self.tracks.retain(|t| {
            let unseen = now.saturating_duration_since(t.last_seen);
            if t.id == 0 {
                unseen <= hold
            } else {
                unseen <= linger
            }
        });
        self.merge_duplicates(cfg.gate * 0.5, now);
        for t in &mut self.tracks {
            if t.id == 0 && t.hits >= cfg.confirm.max(1) {
                self.next_id += 1;
                t.id = self.next_id;
            }
            t.out_feet = t.smooth_feet.update(t.pos, dt, &cfg.smoothing);
            t.out_head = match t.head {
                Some(h) => Some(t.smooth_head.update(h, dt, &cfg.smoothing)),
                None => {
                    t.smooth_head.reset();
                    None
                }
            };
        }
        self.output(now);
        self.choose_primary(now);
        &self.out
    }

    /// Confirmed tracks closer than `near` with no source in common are one person: the older
    /// id takes the other's observations.
    fn merge_duplicates(&mut self, near: f32, now: Instant) {
        let mut i = 0;
        while i < self.tracks.len() {
            let dup = (0..self.tracks.len()).find(|&j| {
                let (a, b) = (&self.tracks[i], &self.tracks[j]);
                j != i
                    && a.id != 0
                    && b.id > a.id
                    && (floor(a.pos) - floor(b.pos)).length() < near
                    && !a.contribs.iter().any(|c| b.contribs.iter().any(|d| d.source == c.source))
            });
            if let Some(j) = dup {
                let b = self.tracks.remove(j);
                let a = &mut self.tracks[if j < i { i - 1 } else { i }];
                a.contribs.extend(b.contribs);
                a.last_seen = a.last_seen.max(b.last_seen);
                if !a.contribs.is_empty() {
                    a.fuse(now);
                }
                continue;
            }
            i += 1;
        }
    }

    fn output(&mut self, now: Instant) {
        let (hold, linger) = (self.cfg.hold, self.cfg.linger);
        self.out.clear();
        self.out.extend(self.tracks.iter().filter(|t| t.id != 0).map(|t| {
            let unseen = secs(now, t.last_seen);
            let fade = 1.0 - ((unseen - hold).max(0.0) / (linger - hold).max(1e-3)).clamp(0.0, 1.0);
            RoomPerson {
                id: t.id,
                source: t.source.clone(),
                feet: t.out_feet,
                head: t.out_head,
                hands: t.hands,
                velocity: t.vel,
                confidence: (t.confidence * fade).clamp(0.0, 1.0),
                age: now.saturating_duration_since(t.created),
            }
        }));
        self.out.sort_by_key(|p| p.id);
    }

    fn choose_primary(&mut self, now: Instant) {
        let spot = self.cfg.sweet_spot;
        let dist = |p: &RoomPerson| (p.floor() - spot).length();
        let candidates: Vec<&RoomPerson> = self.out.iter().filter(|p| dist(p) <= self.cfg.viewer_range).collect();
        let closest = |except: Option<u64>| {
            candidates
                .iter()
                .filter(|p| Some(p.id) != except)
                .min_by(|a, b| dist(a).total_cmp(&dist(b)).then(a.id.cmp(&b.id)))
        };
        let Some(current) = self.primary.and_then(|id| candidates.iter().find(|p| p.id == id)) else {
            self.primary = closest(None).map(|p| p.id);
            self.challenger = None;
            return;
        };
        match closest(Some(current.id)) {
            Some(b) if dist(b) + self.cfg.switch_margin < dist(current) => match self.challenger {
                Some((id, since)) if id == b.id => {
                    if secs(now, since) >= self.cfg.dwell {
                        self.primary = Some(b.id);
                        self.challenger = None;
                    }
                }
                _ => self.challenger = Some((b.id, now)),
            },
            _ => self.challenger = None,
        }
    }

    /// The merged people as of the last update (smoothed, at the time of that update).
    pub fn people(&self) -> &[RoomPerson] {
        &self.out
    }

    /// The people `dt` after the last update, moved along their velocities.
    pub fn predict(&self, dt: Duration) -> Vec<RoomPerson> {
        self.out.iter().map(|p| p.moved(dt)).collect()
    }

    /// The people [`MergerConfig::predict_ahead`] after the last update: where they will be
    /// when the projector shows the frame being rendered.
    pub fn predicted(&self) -> Vec<RoomPerson> {
        self.predict(Duration::from_secs_f32(self.cfg.predict_ahead.max(0.0)))
    }

    /// The person single-viewer effects (head-coupled Scene) follow: the one closest to the
    /// sweet spot, kept until someone else has been clearly closer for `dwell` seconds.
    pub fn primary_viewer(&self) -> Option<&RoomPerson> {
        self.primary.and_then(|id| self.out.iter().find(|p| p.id == id))
    }

    pub fn primary_id(&self) -> Option<u64> {
        self.primary_viewer().map(|p| p.id)
    }
}
