//! Editing guides drawn over a projector's output (outlines, point rings, labels, fills and
//! crosshairs), so a shape can be lined up with the real wall while looking at it.
//!
//! The host describes the guides as plain data ([`GuideSet`], one per projector) in the same
//! 0..1 output coordinates as surface points; the renderer knows nothing about the editor.
//! [`to_pixels`] is the one mapping from those coordinates to output pixels, the same linear
//! map the editor's canvas uses to place its handles on screen.
//!
//! Legible on any background: every line, ring and crosshair is a bright core inside a dark
//! halo, so the core always has a dark edge next to it (on white the halo stands out, on black
//! the core does, and on busy content the halo separates the two). Labels sit on a solid dark
//! pill. Widths, radii and text are given in *reference pixels* (a 1080-line raster at the
//! Medium guide size) and scaled by [`unit`]: the raster height / 1080 times
//! [`GuideSet::scale`], so guides look the same on every projector and can be made bigger for
//! far walls.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::Vec2;

pub use crate::guide_pass::GuidePass;
pub use crate::guide_shapes::triangulate;
use crate::guide_shapes::{text_cells, text_runs};

/// sRGB colour with straight alpha, e.g. `[255, 255, 255, 255]` for opaque white.
pub type Rgba = [u8; 4];

/// Crosshair core and its dark halo.
pub const CROSSHAIR: Rgba = [255, 255, 255, 255];
pub const HALO: Rgba = [0, 0, 0, 255];
/// The solid backing of labels.
pub const PILL: Rgba = [14, 15, 18, 255];
/// Halo width on each side of a core, in reference pixels.
pub const HALO_PX: f32 = 1.0;
/// Label glyph cell in reference pixels: glyphs are 5 x 7 cells, so 21 px tall at Medium on a
/// 1080-line raster (readable from about 5 m).
pub const LABEL_CELL: f32 = 3.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Guide {
    /// Straight lines through `points`; `closed` also joins the last point to the first.
    /// `width` is the core in reference pixels; `halo` puts a dark edge on both sides.
    Path { points: Vec<Vec2>, closed: bool, width: f32, color: Rgba, halo: bool },
    /// A ring around `at`; `radius` and `width` in reference pixels.
    Ring { at: Vec2, radius: f32, width: f32, color: Rgba, halo: bool },
    /// A full-width and a full-height white line centred on the output pixel that contains
    /// `at` (an odd number of pixels wide, so that pixel is exactly in the middle), with a halo.
    Crosshair { at: Vec2 },
    /// A short crosshair: arms `arm` reference pixels long from `at`, with a halo.
    Cross { at: Vec2, arm: f32, color: Rgba },
    /// Short text on a solid dark pill; the pill's top-left corner is `offset` reference pixels
    /// from `at`, kept inside the output.
    Label { at: Vec2, offset: Vec2, text: String, color: Rgba },
    /// A translucent fill of the closed outline `points` (its outline carries the contrast).
    Fill { points: Vec<Vec2>, color: Rgba },
}

/// Everything drawn over one projector's output, in order (labels always last, on top).
#[derive(Clone, Debug, PartialEq)]
pub struct GuideSet {
    pub guides: Vec<Guide>,
    /// The guide size: 1 is Medium; reference pixels are multiplied by it.
    pub scale: f32,
}

impl Default for GuideSet {
    fn default() -> Self {
        Self { guides: Vec::new(), scale: 1.0 }
    }
}

impl GuideSet {
    pub fn new(guides: Vec<Guide>) -> Self {
        Self { guides, ..Self::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.guides.is_empty()
    }
}

/// Guides per projector id.
pub type Guides = HashMap<u32, GuideSet>;

/// Output pixels per reference pixel on a raster of `size` at guide size `scale`.
pub fn unit(size: [u32; 2], scale: f32) -> f32 {
    (size[1] as f32 / 1080.0 * scale).max(0.25)
}

/// Output pixel position of a 0..1 output point (y down), as a continuous coordinate.
pub fn to_pixels(p: Vec2, size: [u32; 2]) -> Vec2 {
    p * Vec2::new(size[0] as f32, size[1] as f32)
}

/// The output pixel (column, row) that contains a 0..1 output point, clamped to the output.
/// The crosshair lines run through this pixel.
pub fn pixel_of(p: Vec2, size: [u32; 2]) -> [u32; 2] {
    let px = to_pixels(p, size).floor();
    let clamp = |v: f32, n: u32| if v.is_finite() { v.clamp(0.0, n.saturating_sub(1) as f32) as u32 } else { 0 };
    [clamp(px.x, size[0]), clamp(px.y, size[1])]
}

/// Moving a point by whole output pixels: the 0..1 offset of `dx`, `dy` pixels.
pub fn pixels_to_norm(dx: f32, dy: f32, size: [u32; 2]) -> Vec2 {
    Vec2::new(dx / size[0].max(1) as f32, dy / size[1].max(1) as f32)
}

/// Pixels of the crosshair core on each side of its centre pixel, and of the halo beyond it.
pub fn crosshair_widths(u: f32) -> (u32, u32) {
    (u.floor().max(0.0) as u32, (HALO_PX * u).round().max(1.0) as u32)
}

/// The crosshair core is a ruler: white with a short black tick every `period` pixels, so it
/// never looks like a white line of the content (the test card's grid). Ticks start half a
/// period from the centre pixel, which stays white. Returns (period, tick) in output pixels.
pub fn crosshair_ticks(u: f32) -> (f32, f32) {
    ((16.0 * u).round().max(8.0), (4.0 * u).round().max(2.0))
}

/// True if the core pixel `offset` pixels along the line from the centre pixel is a black tick.
pub fn is_tick(offset: i64, u: f32) -> bool {
    let (period, tick) = crosshair_ticks(u);
    let (period, tick) = (period as i64, tick as i64);
    (offset - period / 2).rem_euclid(period) < tick
}

/// Size in output pixels of a label's pill (text plus padding) at `u` output px per reference px.
pub fn label_size(text: &str, u: f32) -> Vec2 {
    let cell = (LABEL_CELL * u).round().max(1.0);
    text_cells(text) * cell + label_pad(cell) * 2.0
}

fn label_pad(cell: f32) -> Vec2 {
    Vec2::new(cell * 2.5, cell * 1.5).round()
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, PartialEq)]
pub(crate) struct Prim {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub size: [f32; 2],
    pub kind: [f32; 2],
    pub color: [f32; 4],
}

const SEGMENT: f32 = 0.0;
const RING: f32 = 1.0;
const BOX: f32 = 2.0;
const TRIANGLE: f32 = 3.0;

fn linear(c: Rgba) -> [f32; 4] {
    let ch = |v: u8| {
        let s = f32::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    [ch(c[0]), ch(c[1]), ch(c[2]), f32::from(c[3]) / 255.0]
}

fn segment(a: Vec2, b: Vec2, width: f32, color: Rgba) -> Prim {
    Prim { a: a.into(), b: b.into(), size: [width * 0.5, 0.0], kind: [SEGMENT, 0.0], color: linear(color) }
}

fn ring(at: Vec2, radius: f32, width: f32, color: Rgba) -> Prim {
    Prim { a: at.into(), b: at.into(), size: [width * 0.5, radius], kind: [RING, 0.0], color: linear(color) }
}

/// A box with exact pixel coverage, or rounded with `radius` > 0.
fn rect(lo: Vec2, hi: Vec2, radius: f32, color: Rgba) -> Prim {
    Prim { a: lo.into(), b: hi.into(), size: [radius, 0.0], kind: [BOX, 0.0], color: linear(color) }
}

fn triangle(t: [Vec2; 3], color: Rgba) -> Prim {
    Prim { a: t[0].into(), b: t[1].into(), size: t[2].into(), kind: [TRIANGLE, 0.0], color: linear(color) }
}

fn label(out: &mut Vec<Prim>, origin: Vec2, text: &str, color: Rgba, size: [u32; 2], u: f32) {
    let cell = (LABEL_CELL * u).round().max(1.0);
    let pill = label_size(text, u);
    let max = (Vec2::new(size[0] as f32, size[1] as f32) - pill).max(Vec2::ZERO);
    let origin = origin.clamp(Vec2::ZERO, max).round();
    out.push(rect(origin, origin + pill, pill.y * 0.5, PILL));
    let text_origin = origin + label_pad(cell);
    for (x, y, len) in text_runs(text) {
        let lo = text_origin + Vec2::new(x, y) * cell;
        out.push(rect(lo, lo + Vec2::new(len, 1.0) * cell, 0.0, color));
    }
}

/// The primitives for one projector, in drawing order.
pub(crate) fn primitives(set: &GuideSet, size: [u32; 2]) -> Vec<Prim> {
    let mut out = Vec::new();
    let (w, h) = (size[0] as f32, size[1] as f32);
    let u = unit(size, set.scale);
    let core = |width: f32| (width * u).max(1.0);
    let (k, hp) = crosshair_widths(u);
    let (k, hp) = (k as f32, hp as f32);
    // Labels last, so no line or crosshair ever runs across their text.
    let is_label = |g: &&Guide| matches!(g, Guide::Label { .. });
    for g in set.guides.iter().filter(|g| !is_label(g)).chain(set.guides.iter().filter(is_label)) {
        match g {
            Guide::Path { points, closed, width, color, halo } => {
                let px: Vec<Vec2> = points.iter().map(|p| to_pixels(*p, size)).collect();
                let edges = if *closed { px.len() } else { px.len().saturating_sub(1) };
                let pairs = (0..edges).map(|i| (px[i], px[(i + 1) % px.len()]));
                if *halo {
                    out.extend(pairs.clone().map(|(a, b)| segment(a, b, core(*width) + 2.0 * hp, HALO)));
                }
                out.extend(pairs.map(|(a, b)| segment(a, b, core(*width), *color)));
            }
            Guide::Ring { at, radius, width, color, halo } => {
                let c = to_pixels(*at, size);
                if *halo {
                    out.push(ring(c, radius * u, core(*width) + 2.0 * hp, HALO));
                }
                out.push(ring(c, radius * u, core(*width), *color));
            }
            Guide::Crosshair { at } => {
                let [x, y] = pixel_of(*at, size).map(|v| v as f32);
                let (lo, hi) = (-k, k + 1.0);
                out.push(rect(Vec2::new(0.0, y + lo - hp), Vec2::new(w, y + hi + hp), 0.0, HALO));
                out.push(rect(Vec2::new(x + lo - hp, 0.0), Vec2::new(x + hi + hp, h), 0.0, HALO));
                out.push(rect(Vec2::new(0.0, y + lo), Vec2::new(w, y + hi), 0.0, CROSSHAIR));
                out.push(rect(Vec2::new(x + lo, 0.0), Vec2::new(x + hi, h), 0.0, CROSSHAIR));
                let (period, tick) = crosshair_ticks(u);
                let ticks = |centre: f32, len: f32| {
                    let first = centre + period / 2.0 - ((centre + period / 2.0) / period).floor() * period;
                    (0..).map(move |i| first + i as f32 * period).take_while(move |t| *t < len)
                };
                for t in ticks(x, w).filter(|t| (*t - x).abs() > k + hp) {
                    out.push(rect(Vec2::new(t, y + lo), Vec2::new(t + tick, y + hi), 0.0, HALO));
                }
                for t in ticks(y, h).filter(|t| (*t - y).abs() > k + hp) {
                    out.push(rect(Vec2::new(x + lo, t), Vec2::new(x + hi, t + tick), 0.0, HALO));
                }
            }
            Guide::Cross { at, arm, color } => {
                let c = Vec2::from(pixel_of(*at, size).map(|v| v as f32)) + Vec2::splat(0.5);
                let (arm, width) = (arm * u, 2.0 * k + 1.0);
                for (len, wd, col) in [(arm + hp, width + 2.0 * hp, HALO), (arm, width, *color)] {
                    out.push(segment(c - Vec2::X * len, c + Vec2::X * len, wd, col));
                    out.push(segment(c - Vec2::Y * len, c + Vec2::Y * len, wd, col));
                }
            }
            Guide::Label { at, offset, text, color } => {
                label(&mut out, to_pixels(*at, size) + *offset * u, text, *color, size, u)
            }
            Guide::Fill { points, color } => {
                let px: Vec<Vec2> = points.iter().map(|p| to_pixels(*p, size)).collect();
                out.extend(triangulate(&px).into_iter().map(|t| triangle(t, *color)));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_map_to_the_pixel_that_contains_them() {
        let size = [1920, 1080];
        assert_eq!(to_pixels(Vec2::new(0.5, 0.25), size), Vec2::new(960.0, 270.0));
        assert_eq!(pixel_of(Vec2::new(0.1, 0.1), size), [192, 108]);
        assert_eq!(pixel_of(Vec2::new(1.0, 1.0), size), [1919, 1079], "the far edge stays on the raster");
        assert_eq!(pixel_of(Vec2::new(-0.2, 1.4), size), [0, 1079]);
        let step = pixels_to_norm(1.0, 10.0, size);
        assert!((to_pixels(Vec2::new(0.1, 0.1) + step, size) - Vec2::new(193.0, 118.0)).length() < 1e-3);
    }

    #[test]
    fn sizes_follow_the_raster_height_and_the_guide_size() {
        assert_eq!(unit([1920, 1080], 1.0), 1.0);
        assert_eq!(unit([3840, 2160], 1.0), 2.0, "4K draws twice as wide, so it looks the same");
        assert_eq!(unit([1920, 1080], 1.5), 1.5, "Large");
        assert_eq!(crosshair_widths(1.0), (1, 1), "Medium 1080p: a 3 px core in a 1 px halo");
        assert_eq!(crosshair_widths(0.75), (0, 1), "Small: a 1 px core");
        assert_eq!(crosshair_widths(2.0), (2, 2));
        assert_eq!(crosshair_ticks(1.0), (16.0, 4.0));
        assert!(!is_tick(0, 1.0) && !is_tick(7, 1.0) && is_tick(8, 1.0) && is_tick(-8, 1.0) && !is_tick(-9, 1.0));
        assert!(label_size("TL", 1.0).y - 2.0 * label_pad(3.0).y >= 18.0, "label text at least 18 px tall");
    }

    #[test]
    fn primitives_follow_the_guides() {
        let size = [1920, 1080];
        let path = Guide::Path {
            points: vec![Vec2::ZERO, Vec2::X, Vec2::ONE],
            closed: true,
            width: 2.0,
            color: CROSSHAIR,
            halo: true,
        };
        let set = GuideSet::new(vec![path, Guide::Crosshair { at: Vec2::new(0.5, 0.5) }]);
        let p = primitives(&set, size);
        let ticks = p.len() - (3 + 3 + 4);
        assert!((1920 / 16 + 1080 / 16 - 2..=1920 / 16 + 1080 / 16 + 2).contains(&ticks), "a tick every 16 px");
        assert_eq!(p[3].size[0], 1.0, "a 2 px core is 1 px either side of its centre");
        assert_eq!(p[0].size[0], 2.0, "its halo adds 1 px on each side");
        assert_eq!(p[6].a, [0.0, 538.0], "the horizontal halo starts one row above the core");
        assert_eq!((p[8].a, p[8].b), ([0.0, 539.0], [1920.0, 542.0]), "the core covers rows 539..=541");
        let large = primitives(&GuideSet { scale: 1.5, ..set }, size);
        assert_eq!(large[3].size[0], 1.5, "Large draws a 3 px core");
    }

    #[test]
    fn labels_sit_on_a_pill_inside_the_raster() {
        let mut out = Vec::new();
        label(&mut out, Vec2::new(-50.0, 1000.0), "1?", CROSSHAIR, [400, 300], 1.0);
        let pill = out[0];
        assert!(pill.a[0] >= 0.0 && pill.b[1] <= 300.0, "{pill:?}");
        assert!(pill.size[0] > 0.0, "the backing is rounded");
        assert_eq!(out.len(), 1 + 7, "the pill and the 7 runs of '1'");
    }

    #[test]
    fn fills_and_short_crosses_become_triangles_and_segments() {
        let square = vec![Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
        let set = GuideSet::new(vec![
            Guide::Fill { points: square, color: [0, 200, 255, 46] },
            Guide::Cross { at: Vec2::splat(0.5), arm: 20.0, color: CROSSHAIR },
        ]);
        let p = primitives(&set, [1920, 1080]);
        assert_eq!(p.iter().filter(|q| q.kind[0] == TRIANGLE).count(), 2);
        let arms: Vec<&Prim> = p.iter().filter(|q| q.kind[0] == SEGMENT).collect();
        assert_eq!(arms.len(), 4, "two halo arms, two core arms");
        assert_eq!(arms[2].size[0], 1.5, "an odd 3 px core centred on the pixel");
        assert_eq!(arms[2].a, [940.5, 540.5]);
    }
}
