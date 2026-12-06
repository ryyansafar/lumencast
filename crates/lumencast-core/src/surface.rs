//! Surfaces: an outline on a projector's image plus what is shown inside it.
//!
//! All coordinates are normalized output coordinates of the surface's projector: (0,0) is the
//! top-left of the projector image and (1,1) the bottom-right. Points may lie slightly outside
//! 0..1 so a surface can bleed off the edge of the image.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::scene::{QuickPlacement, DEFAULT_WALL_WIDTH};
use crate::soft_edge::SoftEdges;
pub use crate::source::{React, ReactTarget, Source, SourceKind};

pub const COORD_MIN: f32 = -0.5;
pub const COORD_MAX: f32 = 1.5;
/// Allowed animation speed (0 = frozen, 1 = normal).
pub const SPEED_MIN: f32 = 0.0;
pub const SPEED_MAX: f32 = 10.0;
/// Allowed pattern scale (1 = normal).
pub const SCALE_MIN: f32 = 0.05;
pub const SCALE_MAX: f32 = 10.0;

/// A shape enclosing less than this share of its projector's image (1 = the whole image) has
/// collapsed: about 10 × 10 pixels on a 1920 × 1080 projector.
pub const MIN_SHAPE_AREA: f32 = 5e-5;

/// What is wrong with an outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeProblem {
    /// Two edges cross (a bow-tie quad, a polygon with its points in the wrong order): part of
    /// it may not show.
    Folded,
    /// Its points lie on a line or on top of each other: it shows nothing.
    Collapsed,
}

impl ShapeProblem {
    /// `the outline crosses itself (folded), so part of it may not show`.
    pub fn describe(self) -> &'static str {
        match self {
            ShapeProblem::Folded => "the outline crosses itself (folded), so part of it may not show",
            ShapeProblem::Collapsed => {
                "the outline encloses almost no area (its points lie on a line or on top of each other), so it shows nothing"
            }
        }
    }
}

fn cross(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b - a).perp_dot(c - a)
}

/// True if two edges of the closed outline `pts` that do not share a point cross each other
/// (a bow-tie quad or a folded polygon).
pub fn crosses_itself(pts: &[Vec2]) -> bool {
    let n = pts.len();
    if n < 4 {
        return false;
    }
    let edge = |i: usize| (pts[i], pts[(i + 1) % n]);
    for i in 0..n {
        for j in i + 1..n {
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            let ((a, b), (c, d)) = (edge(i), edge(j));
            let (d1, d2) = (cross(a, b, c), cross(a, b, d));
            let (d3, d4) = (cross(c, d, a), cross(c, d, b));
            if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
                return true;
            }
        }
    }
    false
}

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
    /// Content (shows its source) or mask (black over everything). Older files: content.
    #[serde(default)]
    pub role: Role,
    /// Real size and viewer position, used by Scene sources. Older files: the defaults.
    #[serde(default)]
    pub world: QuickPlacement,
    /// A mask's soft edge and how far its edge moves out or in. Older files (and surfaces that
    /// never set it) have none, and it is not written while it is zero.
    #[serde(default, skip_serializing_if = "MaskEdge::is_sharp")]
    pub mask_edge: MaskEdge,
    /// The content fades to black towards the outline (no visible border). Older files have
    /// none (off), and it is not written while it is off with the default settings.
    #[serde(default, skip_serializing_if = "SoftEdges::is_default")]
    pub soft_edges: SoftEdges,
}

/// Feather 0..100 projector pixels (how soft a mask's edge is).
pub const FEATHER_RANGE: (f32, f32) = (0.0, 100.0);
/// Grow -50..50 projector pixels (positive: the mask covers more; negative: less).
pub const GROW_RANGE: (f32, f32) = (-50.0, 50.0);

/// How a mask's edge looks, in projector pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MaskEdge {
    /// Width of the soft edge, centred on the (grown) outline: 0 is a hard edge.
    pub feather: f32,
    /// How far the edge moves out (positive) or in (negative) from the drawn outline.
    pub grow: f32,
}

impl MaskEdge {
    /// A hard edge exactly on the outline (what older files mean).
    pub fn is_sharp(&self) -> bool {
        *self == MaskEdge::default()
    }

    /// Checks both values against their ranges.
    pub fn check(&self, what: &str) -> Result<(), String> {
        check_range(&format!("{what} feather (px)"), self.feather, FEATHER_RANGE.0, FEATHER_RANGE.1)?;
        check_range(&format!("{what} grow (px)"), self.grow, GROW_RANGE.0, GROW_RANGE.1)?;
        Ok(())
    }
}

/// What a surface does on its projector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    /// Shows its source.
    #[default]
    Content,
    /// Pure black, drawn over every content surface of its projector whatever the list order:
    /// keeps light off objects in front of the wall. Its source settings are kept but unused.
    Mask,
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Role::Content => "normal",
            Role::Mask => "mask",
        }
    }

    pub fn parse(s: &str) -> Option<Role> {
        match s.trim().to_ascii_lowercase().as_str() {
            "content" | "surface" | "normal" => Some(Role::Content),
            "mask" => Some(Role::Mask),
            _ => None,
        }
    }
}

impl Surface {
    pub fn is_mask(&self) -> bool {
        self.role == Role::Mask
    }

    /// The camera this surface needs, if any: the camera it shows, or the one that drives React
    /// (React does nothing on images). `Some(None)` means the first camera found. Masks need
    /// none.
    pub fn camera(&self) -> Option<Option<&str>> {
        if self.is_mask() {
            return None;
        }
        match (&self.source.kind, &self.react) {
            (SourceKind::Camera { device, .. }, _) => Some(device.as_deref()),
            (kind, _) if kind.follows_people() => kind.camera_view().map(|v| v.camera.as_deref()),
            (SourceKind::Pattern | SourceKind::Scene { .. } | SourceKind::Video { .. }, Some(r)) => {
                Some(r.device.as_deref())
            }
            _ => None,
        }
    }

    /// React settings that take effect with the current source (none for images and masks).
    pub fn active_react(&self) -> Option<&React> {
        self.react.as_ref().filter(|_| !self.is_mask() && !matches!(self.source.kind, SourceKind::Image { .. }))
    }

    /// Width / height of the surface as drawn on its projector's image (`projector_aspect` is
    /// that image's width / height). Quads average their opposite edges; drawn shapes use their
    /// bounding box. Kept within 0.1..10.
    pub fn image_aspect(&self, projector_aspect: f32) -> f32 {
        let scale = Vec2::new(projector_aspect.max(0.01), 1.0);
        let pts: Vec<Vec2> = self.shape.points().iter().map(|p| *p * scale).collect();
        let (w, h) = match (&self.shape, pts.as_slice()) {
            (Shape::Quad { .. }, [tl, tr, br, bl]) => {
                ((tr.distance(*tl) + br.distance(*bl)) * 0.5, (bl.distance(*tl) + br.distance(*tr)) * 0.5)
            }
            _ => {
                let lo = pts.iter().copied().fold(Vec2::splat(f32::MAX), Vec2::min);
                let hi = pts.iter().copied().fold(Vec2::splat(f32::MIN), Vec2::max);
                (hi.x - lo.x, hi.y - lo.y)
            }
        };
        let aspect = w / h;
        if aspect.is_nan() {
            1.0
        } else {
            aspect.clamp(0.1, 10.0)
        }
    }

    /// The surface's real width and height in metres: the Quick placement size, or 3 m wide
    /// with the height its shape on the projector image suggests.
    pub fn wall_size(&self, projector_aspect: f32) -> [f32; 2] {
        self.world
            .size
            .unwrap_or_else(|| [DEFAULT_WALL_WIDTH, DEFAULT_WALL_WIDTH / self.image_aspect(projector_aspect)])
    }

    /// The viewer's eye in the surface-local frame (see [`crate::scene`]).
    pub fn eye(&self, projector_aspect: f32) -> [f32; 3] {
        self.world.viewer.eye(self.wall_size(projector_aspect))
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

    /// The enclosed area (shoelace) as a share of the projector image.
    pub fn area(&self) -> f32 {
        let pts = self.points();
        let n = pts.len();
        (0..n).map(|i| pts[i].perp_dot(pts[(i + 1) % n])).sum::<f32>().abs() * 0.5
    }

    /// Folded (edges cross) or collapsed (almost no area), if either.
    pub fn problem(&self) -> Option<ShapeProblem> {
        if crosses_itself(self.points()) {
            Some(ShapeProblem::Folded)
        } else if self.area() < MIN_SHAPE_AREA {
            Some(ShapeProblem::Collapsed)
        } else {
            None
        }
    }

    pub fn is_valid(&self) -> bool {
        let pts = self.points();
        pts.len() >= 3 && pts.iter().all(|p| p.is_finite())
    }
}

pub fn clamp_point(p: Vec2) -> Vec2 {
    p.clamp(Vec2::splat(COORD_MIN), Vec2::splat(COORD_MAX))
}
