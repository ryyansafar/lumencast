//! Surfaces: an outline on a projector's image plus what is shown inside it.
//!
//! All coordinates are normalized output coordinates of the surface's projector: (0,0) is the
//! top-left of the projector image and (1,1) the bottom-right. Points may lie slightly outside
//! 0..1 so a surface can bleed off the edge of the image.

use glam::Vec2;
use serde::{Deserialize, Serialize};

pub use crate::source::{React, ReactTarget, Source, SourceKind};

pub const COORD_MIN: f32 = -0.5;
pub const COORD_MAX: f32 = 1.5;
/// Allowed animation speed (0 = frozen, 1 = normal).
pub const SPEED_MIN: f32 = 0.0;
pub const SPEED_MAX: f32 = 10.0;
/// Allowed pattern scale (1 = normal).
pub const SCALE_MIN: f32 = 0.05;
pub const SCALE_MAX: f32 = 10.0;

/// Returns `v` if it is a number within `lo..=hi`, otherwise an error naming the range.
/// Typed and agent input is checked with this instead of being clamped silently.
pub fn check_range(what: &str, v: f32, lo: f32, hi: f32) -> Result<f32, String> {
    if v.is_finite() && (lo..=hi).contains(&v) {
        Ok(v)
    } else {
        Err(format!("{what} must be between {lo} and {hi}, got {v}"))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Surface {
    pub id: u32,
    pub name: String,
    pub enabled: bool,
    pub opacity: f32,
    pub shape: Shape,
    pub source: Source,
    /// Movement seen by a camera drives one look parameter. Older files have none.
    #[serde(default)]
    pub react: Option<React>,
    /// Locked surfaces ignore mouse drags, nudges and the marquee in the editor (they can
    /// still be selected from the list). Older files have none.
    #[serde(default)]
    pub locked: bool,
}

impl Surface {
    /// The camera this surface needs, if any: the camera it shows, or the one that drives React
    /// (React does nothing on images). `Some(None)` means the first camera found.
    pub fn camera(&self) -> Option<Option<&str>> {
        match (&self.source.kind, &self.react) {
            (SourceKind::Camera { device, .. }, _) => Some(device.as_deref()),
            (SourceKind::Pattern, Some(r)) => Some(r.device.as_deref()),
            _ => None,
        }
    }

    /// React settings that take effect with the current source (none for images).
    pub fn active_react(&self) -> Option<&React> {
        self.react.as_ref().filter(|_| !matches!(self.source.kind, SourceKind::Image { .. }))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    /// Four corners in TL, TR, BR, BL order; content is mapped with a perspective warp.
    Quad { corners: [Vec2; 4] },
    /// Freely drawn outline; content fills the polygon's bounding box.
    Polygon { points: Vec<Vec2> },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pattern {
    #[default]
    TestCard,
    Solid,
    Plasma,
    Rings,
    Stripes,
    Pulse,
    Grid,
}

impl Pattern {
    pub const ALL: [Pattern; 7] = [
        Pattern::TestCard,
        Pattern::Solid,
        Pattern::Plasma,
        Pattern::Rings,
        Pattern::Stripes,
        Pattern::Pulse,
        Pattern::Grid,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Pattern::TestCard => "Test card",
            Pattern::Solid => "Solid colour",
            Pattern::Plasma => "Plasma",
            Pattern::Rings => "Rings",
            Pattern::Stripes => "Stripes",
            Pattern::Pulse => "Pulse",
            Pattern::Grid => "Outline grid",
        }
    }

    /// Index passed to the generator shader.
    pub fn shader_index(self) -> u32 {
        Pattern::ALL.iter().position(|p| *p == self).unwrap_or(0) as u32
    }

    pub fn parse(s: &str) -> Option<Pattern> {
        let key = s.trim().to_ascii_lowercase().replace([' ', '_', '-'], "");
        Pattern::ALL.into_iter().find(|p| {
            p.label().to_ascii_lowercase().replace(' ', "") == key || format!("{p:?}").to_ascii_lowercase() == key
        })
    }
}

impl Shape {
    pub fn default_quad_corners() -> [Vec2; 4] {
        [Vec2::new(0.1, 0.1), Vec2::new(0.9, 0.1), Vec2::new(0.9, 0.9), Vec2::new(0.1, 0.9)]
    }

    pub fn points(&self) -> &[Vec2] {
        match self {
            Shape::Quad { corners } => corners,
            Shape::Polygon { points } => points,
        }
    }

    pub fn points_mut(&mut self) -> &mut [Vec2] {
        match self {
            Shape::Quad { corners } => corners,
            Shape::Polygon { points } => points,
        }
    }

    /// Returns a copy moved by `delta`, clamped to the allowed coordinate range.
    pub fn translated(&self, delta: Vec2) -> Shape {
        let mut s = self.clone();
        for p in s.points_mut() {
            *p = clamp_point(*p + delta);
        }
        s
    }

    pub fn centroid(&self) -> Vec2 {
        let pts = self.points();
        pts.iter().copied().sum::<Vec2>() / pts.len().max(1) as f32
    }

    /// Even-odd point-in-polygon test (works for quads too).
    pub fn contains(&self, p: Vec2) -> bool {
        let pts = self.points();
        let mut inside = false;
        let mut j = pts.len().saturating_sub(1);
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[j]);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
            j = i;
        }
        inside
    }

    pub fn is_valid(&self) -> bool {
        let pts = self.points();
        pts.len() >= 3 && pts.iter().all(|p| p.is_finite())
    }
}

pub fn clamp_point(p: Vec2) -> Vec2 {
    p.clamp(Vec2::splat(COORD_MIN), Vec2::splat(COORD_MAX))
}
