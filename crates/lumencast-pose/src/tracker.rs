//! Stable ids for the people one camera sees, frame after frame.
//!
//! Each frame:
//! 1. Predict every track by its velocity (of the torso, or the box centre).
//! 2. Score every track/detection pair: the mean distance of the keypoints both have seen,
//!    from the prediction or from the last position, whichever is closer (so sudden stops and
//!    turns keep their id), in units of the person's size; with fewer than three shared
//!    keypoints, the distance between box centres. Pairs further apart than
//!    [`TrackerConfig::max_distance`] (growing with the square root of the frames missed) are
//!    never matched.
//! 3. Match greedily, closest pair first.
//! 4. Unmatched people coast on their (damped) velocity for [`TrackerConfig::linger`] frames.
//!    Unmatched detections start a tentative track, which gets an id after
//!    [`TrackerConfig::confirm`] hits in a row; a one-frame blip never gets one.
//! 5. Every keypoint is one-euro smoothed; a keypoint that was hidden for a while starts
//!    afresh when it is seen again instead of sliding in from where it was.
//!
//! Distances are measured with x scaled by the picture's aspect ratio, so they are the same
//! in every direction.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::filter::{Filter2, OneEuro};
use crate::{Joint, PersonPose, PoseError, Rect, KEYPOINTS};

/// Weight of a new velocity measurement in the velocity average.
const VELOCITY_GAIN: f32 = 0.5;
/// Velocity kept per frame while a person is out of sight.
const COAST_DAMPING: f32 = 0.85;
/// A keypoint hidden for more than this many frames restarts its smoothing when seen again.
const KEYPOINT_RESET: u32 = 3;
/// Shared keypoints needed to compare poses keypoint by keypoint.
const MIN_SHARED: usize = 3;
/// Torso keypoints, used for the velocity (steadier than the box, which grows and shrinks as
/// arms and legs move).
const TORSO: [Joint; 4] = [Joint::LeftShoulder, Joint::RightShoulder, Joint::LeftHip, Joint::RightHip];

/// Settings for a [`PoseTracker`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackerConfig {
    /// Furthest a person may move between frames and keep their id, in person sizes (the
    /// geometric mean of box width and height): 0.5 = half a body size.
    pub max_distance: f32,
    /// Hits in a row before a new person gets an id.
    pub confirm: u32,
    /// Frames a person is kept (predicted) after they were last seen.
    pub linger: u32,
    /// Most people tracked at once (tentative ones included).
    pub max_tracks: usize,
    /// Keypoint smoothing; `None` = raw keypoints.
    pub smoothing: Option<OneEuro>,
}

impl Default for TrackerConfig {
    fn default() -> Self {
        Self { max_distance: 0.5, confirm: 3, linger: 15, max_tracks: 24, smoothing: Some(OneEuro::default()) }
    }
}

impl TrackerConfig {
    pub fn validate(&self) -> Result<(), PoseError> {
        let bad = |m: String| Err(PoseError::InvalidConfig(m));
        if !(self.max_distance > 0.0 && self.max_distance <= 10.0) {
            return bad(format!("max_distance must be within 0..10, got {}", self.max_distance));
        }
        if self.confirm == 0 || self.confirm > 100 {
            return bad(format!("confirm must be within 1..100, got {}", self.confirm));
        }
        if self.linger > 1000 {
            return bad(format!("linger must be at most 1000, got {}", self.linger));
        }
        if self.max_tracks == 0 || self.max_tracks > 256 {
            return bad(format!("max_tracks must be within 1..256, got {}", self.max_tracks));
        }
        if let Some(s) = self.smoothing {
            if !(s.min_cutoff > 0.0 && s.d_cutoff > 0.0 && s.beta >= 0.0) {
                return bad(format!("smoothing needs positive cutoffs and beta >= 0, got {s:?}"));
            }
        }
        Ok(())
    }
}

/// A person with a stable id.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackedPose {
    /// Stable while the person is tracked; ids start at 1 and are never reused.
    pub id: u32,
    /// Smoothed pose. While the person is missed it is predicted, with scores lowered.
    pub pose: PersonPose,
    /// Frames since the person was first seen (including the confirm frames).
    pub age: u32,
    /// Frames since the person was last seen: 0 normally, up to [`TrackerConfig::linger`].
    pub missed: u32,
    /// Torso (or box) velocity in normalized units per second.
    pub velocity: Vec2,
}

#[derive(Clone, Debug)]
struct Track {
    /// 0 while tentative.
    id: u32,
    hits: u32,
    age: u32,
    misses: u32,
    /// Last seen (or coasted) pose, and its anchor point.
    raw: PersonPose,
    anchor: Vec2,
    vel: Vec2,
    /// Prediction offset for this frame.
    ahead: Vec2,
    /// Frames each keypoint has been hidden.
    hidden: [u32; KEYPOINTS],
    filters: [Filter2; KEYPOINTS],
    out: PersonPose,
}

impl Track {
    fn new(p: &PersonPose) -> Self {
        Self {
            id: 0,
            hits: 1,
            age: 0,
            misses: 0,
            raw: *p,
            anchor: anchor(p),
            vel: Vec2::ZERO,
            ahead: Vec2::ZERO,
            hidden: [0; KEYPOINTS],
            filters: [Filter2::default(); KEYPOINTS],
            out: *p,
        }
    }

    fn observe(&mut self, p: &PersonPose, dt: f32) {
        let a = anchor(p);
        let v = (a - self.anchor) / dt.max(1e-3);
        self.vel = if self.hits > 1 { self.vel.lerp(v, VELOCITY_GAIN) } else { v };
        self.anchor = a;
        self.raw = *p;
        self.hits += 1;
        self.misses = 0;
    }

    fn coast(&mut self) {
        self.raw.bbox = self.raw.bbox.shifted(self.ahead);
        for k in self.raw.keypoints.iter_mut() {
            k.x += self.ahead.x;
            k.y += self.ahead.y;
        }
        self.anchor += self.ahead;
        self.vel *= COAST_DAMPING;
        self.misses += 1;
    }

    /// Writes the smoothed output pose.
    fn smooth(&mut self, dt: f32, smoothing: Option<&OneEuro>, linger: u32) {
        let fade = if self.misses > 0 { 1.0 - self.misses as f32 / (linger as f32 + 1.0) } else { 1.0 };
        let mut out = self.raw;
        for (j, k) in out.keypoints.iter_mut().enumerate() {
            let f = &mut self.filters[j];
            if self.misses > 0 {
                f.shift(self.ahead);
                if let Some(p) = f.value().filter(|_| smoothing.is_some()) {
                    (k.x, k.y) = (p.x, p.y);
                }
            } else if k.seen() {
                if self.hidden[j] > KEYPOINT_RESET {
                    f.reset();
                }
                self.hidden[j] = 0;
                if let Some(s) = smoothing {
                    let p = f.update(k.pos(), dt, s);
                    (k.x, k.y) = (p.x, p.y);
                }
            } else {
                // Not seen: the model's guess is kept as it is (score 0 says not to use it).
                self.hidden[j] += 1;
            }
            k.score *= fade;
        }
        out.score *= fade;
        self.out = out;
    }
}

/// The point a person's velocity is measured at: the mean of the seen torso keypoints, or the
/// box centre with fewer than two.
fn anchor(p: &PersonPose) -> Vec2 {
    let (sum, n) = TORSO.iter().filter_map(|&j| p.seen(j)).fold((Vec2::ZERO, 0), |(s, n), k| (s + k.pos(), n + 1));
    if n >= 2 {
        sum / n as f32
    } else {
        p.bbox.center()
    }
}

/// Person size in aspect-corrected units (`sqrt(width * height)` of the box).
fn size(b: &Rect, aspect: f32) -> f32 {
    let s = b.size();
    (s.x * aspect * s.y).sqrt().max(0.02)
}

/// How far detection `d` is from a track at `t` shifted by `shift`, in person sizes.
fn distance(t: &PersonPose, shift: Vec2, d: &PersonPose, aspect: f32) -> f32 {
    let scale = Vec2::new(aspect, 1.0);
    let s = 0.5 * (size(&t.bbox, aspect) + size(&d.bbox, aspect));
    let (mut sum, mut n) = (0.0, 0);
    for (a, b) in t.keypoints.iter().zip(&d.keypoints).filter(|(a, b)| a.seen() && b.seen()) {
        sum += ((a.pos() + shift - b.pos()) * scale).length();
        n += 1;
    }
    if n >= MIN_SHARED {
        sum / n as f32 / s
    } else {
        ((t.bbox.center() + shift - d.bbox.center()) * scale).length() / s
    }
}

/// Gives the people one camera sees stable ids across frames, and smooths their keypoints.
/// Allocation-free once the number of people stops growing.
#[derive(Debug)]
pub struct PoseTracker {
    cfg: TrackerConfig,
    tracks: Vec<Track>,
    next_id: u32,
    pairs: Vec<(f32, u16, u16)>,
    track_used: Vec<bool>,
    det_used: Vec<bool>,
    out: Vec<TrackedPose>,
}

impl PoseTracker {
    pub fn new(cfg: TrackerConfig) -> Result<Self, PoseError> {
        cfg.validate()?;
        Ok(Self {
            cfg,
            tracks: Vec::new(),
            next_id: 0,
            pairs: Vec::new(),
            track_used: Vec::new(),
            det_used: Vec::new(),
            out: Vec::new(),
        })
    }

    pub fn config(&self) -> &TrackerConfig {
        &self.cfg
    }

    /// Forgets everyone (ids keep counting up).
    pub fn clear(&mut self) {
        self.tracks.clear();
        self.out.clear();
    }

    /// The people from the last [`PoseTracker::update`].
    pub fn people(&self) -> &[TrackedPose] {
        &self.out
    }

    /// Updates the tracks with one frame's detections. `aspect` is the picture's width /
    /// height, `dt` the seconds since the previous frame. Returns the confirmed people, oldest
    /// id first.
    pub fn update(&mut self, poses: &[PersonPose], aspect: f32, dt: f32) -> &[TrackedPose] {
        let (aspect, dt) = (aspect.max(1e-3), dt.clamp(1e-3, 1.0));
        for t in &mut self.tracks {
            t.ahead = t.vel * dt;
            t.age += 1;
        }
        self.match_greedy(poses, aspect, dt);

        for (t, &used) in self.tracks.iter_mut().zip(&self.track_used) {
            if !used {
                t.coast();
            }
        }
        let linger = self.cfg.linger;
        self.tracks.retain(|t| if t.id == 0 { t.misses == 0 } else { t.misses <= linger });
        for (p, _) in poses.iter().zip(&self.det_used).filter(|(_, &u)| !u) {
            if self.tracks.len() < self.cfg.max_tracks {
                self.tracks.push(Track::new(p));
            }
        }
        for t in &mut self.tracks {
            if t.id == 0 && t.hits >= self.cfg.confirm {
                self.next_id += 1;
                t.id = self.next_id;
            }
            t.smooth(dt, self.cfg.smoothing.as_ref(), linger);
        }
        self.out.clear();
        self.out.extend(self.tracks.iter().filter(|t| t.id != 0).map(|t| TrackedPose {
            id: t.id,
            pose: t.out,
            age: t.age,
            missed: t.misses,
            velocity: t.vel,
        }));
        self.out.sort_unstable_by_key(|p| p.id);
        &self.out
    }

    fn match_greedy(&mut self, poses: &[PersonPose], aspect: f32, dt: f32) {
        self.track_used.clear();
        self.track_used.resize(self.tracks.len(), false);
        self.det_used.clear();
        self.det_used.resize(poses.len(), false);
        self.pairs.clear();
        for (ti, t) in self.tracks.iter().enumerate() {
            let gate = self.cfg.max_distance * (1.0 + t.misses as f32).sqrt();
            for (di, d) in poses.iter().enumerate() {
                let dist = distance(&t.raw, t.ahead, d, aspect).min(distance(&t.raw, Vec2::ZERO, d, aspect));
                if dist <= gate {
                    self.pairs.push((dist, ti as u16, di as u16));
                }
            }
        }
        // Ties by index, so the result never depends on the sort algorithm.
        self.pairs.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        for &(_, ti, di) in &self.pairs {
            let (ti, di) = (usize::from(ti), usize::from(di));
            if !self.track_used[ti] && !self.det_used[di] {
                self.track_used[ti] = true;
                self.det_used[di] = true;
                self.tracks[ti].observe(&poses[di], dt);
            }
        }
    }
}
