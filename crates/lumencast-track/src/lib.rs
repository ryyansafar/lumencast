//! lumencast track: finds and follows people in camera frames, for light that follows them.
//!
//! Feed every camera frame to [`PeopleTracker::process`] (tightly packed RGBA8, top row
//! first, any size) and read back [`People`]: each person with a stable id, smoothed position,
//! feet point, box and velocity, plus a silhouette mask. Pure CPU, no camera or GPU code; about
//! a millisecond per 1080p frame.
//!
//! Pipeline: box-filtered greyscale working grid ([`TrackConfig::grid_width`] x
//! [`TrackConfig::grid_height`]) → foreground by background model or motion, with global
//! brightness compensation → ignore zones → 3x3 majority, closing, small-hole filling →
//! connected components → tracking with velocity prediction, merge handling, linger and
//! confirm → one-euro smoothing. [`CameraToProjector`] maps camera positions to the
//! projector output.
//!
//! All coordinates are normalized 0..1 in the camera picture, x right, y down, unmirrored
//! unless [`TrackConfig::mirror`] is set.

mod background;
mod blobs;
mod calibrate;
mod config;
mod downscale;
mod engine;
mod filter;
mod morph;
mod motion;
mod tracker;
mod zones;

pub use calibrate::CameraToProjector;
pub use config::{DetectMode, Smoothing, TrackConfig, TrackError};
pub use engine::PeopleTracker;
pub use glam::Vec2;

use serde::{Deserialize, Serialize};

/// An axis-aligned box in normalized coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    pub fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }

    pub fn contains(&self, p: Vec2) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all()
    }

    /// The box grown by `by` on every side.
    pub fn grow(&self, by: Vec2) -> Rect {
        Rect { min: self.min - by, max: self.max + by }
    }
}

/// One tracked person.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    /// Stable while the person is tracked; ids start at 1 and are never reused.
    pub id: u32,
    /// Smoothed centre of the silhouette.
    pub centroid: Vec2,
    /// Smoothed bottom centre of the silhouette's box: where the person stands, for a camera
    /// looking down at an angle.
    pub feet: Vec2,
    /// Box of the silhouette (raw, not smoothed).
    pub bbox: Rect,
    /// Fraction of the frame the silhouette covers (shared out when people merge).
    pub area: f32,
    /// Normalized units per second (raw, averaged over a few frames).
    pub velocity: Vec2,
    /// Frames since the person was first seen (including the confirm frames).
    pub age_frames: u32,
    /// 0..1: 1 when clearly seen; lower while hidden in a group, missing or tiny.
    pub confidence: f32,
    /// Frames since the person was last seen on their own: 0 normally, up to
    /// [`TrackConfig::linger`] while their position is only predicted.
    pub missed_frames: u32,
}

/// Silhouettes on the working grid, row-major, top row first (mirrored when people are).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    /// 0 or 255 per cell: the cleaned foreground used for tracking.
    pub binary: Vec<u8>,
    /// `binary` blurred by [`TrackConfig::glow_radius`]: 0..255, for silhouette glow effects.
    pub soft: Vec<u8>,
}

/// The result of one frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct People {
    /// Confirmed people, largest first, at most [`TrackConfig::max_people`].
    pub people: Vec<Person>,
    pub mask: Mask,
    /// Fraction (0..1) of the picture that changed since the previous frame, after removing
    /// global brightness changes.
    pub motion_amount: f32,
    /// The empty-scene background is being learned (no people are reported meanwhile).
    pub learning: bool,
    /// Frames processed so far (1 for the first frame).
    pub frame: u64,
}
