//! Soft edges: a surface fades to black towards its own outline, so its content melts into the
//! dark room with no visible border. A projector's whole image can fade towards its raster edge
//! too (Projector edge fade), which hides the faint grey rectangle a projector shows around
//! content that fills its image.
//!
//! Widths are projector pixels at 1080 lines (scaled with the projector's height), measured on
//! the projector image, so a stretched quad fades evenly on every side. Both are off by default
//! and not written to files while they are at their defaults.

use glam::Vec2;
use serde::{Deserialize, Serialize};

pub use crate::people_mask::REFERENCE_LINES;
use crate::surface::check_range;

/// Soft edge width: 0..400 projector pixels at 1080 lines.
pub const SOFT_WIDTH_RANGE: (f32, f32) = (0.0, 400.0);
/// A new surface's soft edge width.
pub const DEFAULT_SOFT_WIDTH: f32 = 80.0;
/// Projector edge fade width: 0..400 projector pixels at 1080 lines.
pub const PROJECTOR_FADE_RANGE: (f32, f32) = (0.0, 400.0);
/// A projector's default edge fade width.
pub const DEFAULT_PROJECTOR_FADE: f32 = 60.0;

/// How the light falls off across a soft edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FadeShape {
    /// An S-curve: dark at the outline, full at the inner end, smooth at both.
    #[default]
    Smooth,
    /// A gentler curve that stays dim for longer, so the fade looks spread over the whole width.
    Long,
}

impl FadeShape {
    pub const ALL: [FadeShape; 2] = [FadeShape::Smooth, FadeShape::Long];

    pub fn label(self) -> &'static str {
        match self {
            FadeShape::Smooth => "Smooth",
            FadeShape::Long => "Long fade",
        }
    }

    /// The command word: `smooth` or `long`.
    pub fn key(self) -> &'static str {
        match self {
            FadeShape::Smooth => "smooth",
            FadeShape::Long => "long",
        }
    }

    pub fn parse(s: &str) -> Option<FadeShape> {
        match s.trim().to_ascii_lowercase().as_str() {
            "smooth" | "smoothstep" => Some(FadeShape::Smooth),
            "long" | "long-fade" | "longfade" | "gentle" => Some(FadeShape::Long),
            _ => None,
        }
    }

    /// The share of light at `t` (0 at the outline, 1 at the inner end of the fade); the
    /// surface shader computes the same curve.
    pub fn level(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        match self {
            FadeShape::Smooth => smooth,
            FadeShape::Long => smooth.powf(2.2),
        }
    }

    /// Index passed to the surface shader (1 smooth, 2 long; 0 means no soft edge).
    pub fn shader_index(self) -> f32 {
        match self {
            FadeShape::Smooth => 1.0,
            FadeShape::Long => 2.0,
        }
    }
}

/// Which edges of a surface fade.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FadeSides {
    #[default]
    All,
    /// Only the top and bottom edges (those closer to horizontal on the projector image).
    TopBottom,
    /// Only the left and right edges (those closer to vertical).
    LeftRight,
}

impl FadeSides {
    pub const ALL: [FadeSides; 3] = [FadeSides::All, FadeSides::TopBottom, FadeSides::LeftRight];

    pub fn label(self) -> &'static str {
        match self {
            FadeSides::All => "All",
            FadeSides::TopBottom => "Top and bottom",
            FadeSides::LeftRight => "Left and right",
        }
    }

    /// The command word: `all`, `top-bottom` or `left-right`.
    pub fn key(self) -> &'static str {
        match self {
            FadeSides::All => "all",
            FadeSides::TopBottom => "top-bottom",
            FadeSides::LeftRight => "left-right",
        }
    }

    pub fn parse(s: &str) -> Option<FadeSides> {
        let key = s.trim().to_ascii_lowercase().replace(['_', '+', ' '], "-");
        match key.as_str() {
            "all" => Some(FadeSides::All),
            "top-bottom" | "topbottom" | "top-and-bottom" | "vertical" => Some(FadeSides::TopBottom),
            "left-right" | "leftright" | "left-and-right" | "sides" | "horizontal" => Some(FadeSides::LeftRight),
            _ => None,
        }
    }

    /// True if an edge running along `dir` (in pixels) fades.
    pub fn fades(self, dir: Vec2) -> bool {
        match self {
            FadeSides::All => true,
            FadeSides::TopBottom => dir.x.abs() >= dir.y.abs(),
            FadeSides::LeftRight => dir.y.abs() > dir.x.abs(),
        }
    }
}

/// A surface's soft edges.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoftEdges {
    pub on: bool,
    /// How far in from the outline the fade reaches, projector pixels at 1080 lines.
    pub width: f32,
    pub shape: FadeShape,
    pub sides: FadeSides,
}

impl Default for SoftEdges {
    fn default() -> Self {
        Self { on: false, width: DEFAULT_SOFT_WIDTH, shape: FadeShape::Smooth, sides: FadeSides::All }
    }
}

impl SoftEdges {
    /// Off with the default settings (what older files mean; not written to files).
    pub fn is_default(&self) -> bool {
        *self == SoftEdges::default()
    }

    /// True if the surface fades at all.
    pub fn active(&self) -> bool {
        self.on && self.width > 0.0
    }

    pub fn check(&self) -> Result<(), String> {
        check_range("soft edge width (px)", self.width, SOFT_WIDTH_RANGE.0, SOFT_WIDTH_RANGE.1).map(|_| ())
    }

    /// `soft edges on, 80 px, smooth, all edges`.
    pub fn describe(&self) -> String {
        let state = if self.on { "on" } else { "off" };
        format!("soft edges {state}, {} px, {}, {} edges", self.width, self.shape.key(), self.sides.key())
    }
}

/// A projector's edge fade: its whole image fades to black towards the raster edge.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EdgeFade {
    pub on: bool,
    /// How far in from the image border the fade reaches, projector pixels at 1080 lines.
    pub width: f32,
}

impl Default for EdgeFade {
    fn default() -> Self {
        Self { on: false, width: DEFAULT_PROJECTOR_FADE }
    }
}

impl EdgeFade {
    pub fn is_default(&self) -> bool {
        *self == EdgeFade::default()
    }

    pub fn active(&self) -> bool {
        self.on && self.width > 0.0
    }

    pub fn check(&self) -> Result<(), String> {
        check_range("projector edge fade width (px)", self.width, PROJECTOR_FADE_RANGE.0, PROJECTOR_FADE_RANGE.1)
            .map(|_| ())
    }

    pub fn describe(&self) -> String {
        format!("projector edge fade {}, {} px", if self.on { "on" } else { "off" }, self.width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_curves_run_from_dark_to_full_and_long_stays_dimmer() {
        for shape in FadeShape::ALL {
            assert_eq!(shape.level(0.0), 0.0);
            assert_eq!(shape.level(1.0), 1.0);
            let mut last = 0.0;
            for i in 1..=20 {
                let v = shape.level(i as f32 / 20.0);
                assert!(v >= last, "{shape:?} never gets darker inwards");
                last = v;
            }
        }
        assert!(FadeShape::Long.level(0.3) < FadeShape::Smooth.level(0.3));
    }

    #[test]
    fn sides_pick_edges_by_direction() {
        let flat = Vec2::new(10.0, 1.0);
        let tall = Vec2::new(1.0, 10.0);
        assert!(FadeSides::All.fades(flat) && FadeSides::All.fades(tall));
        assert!(FadeSides::TopBottom.fades(flat) && !FadeSides::TopBottom.fades(tall));
        assert!(!FadeSides::LeftRight.fades(flat) && FadeSides::LeftRight.fades(tall));
        assert_eq!(FadeSides::parse("top+bottom"), Some(FadeSides::TopBottom));
        assert_eq!(FadeSides::parse("Left-Right"), Some(FadeSides::LeftRight));
        assert_eq!(FadeShape::parse("long"), Some(FadeShape::Long));
    }
}
