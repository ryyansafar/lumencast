//! Soft edges of a surface: its light falls off with the distance from its outline, measured in
//! projector pixels at 1080 lines, the same measure a mask's Feather uses ([`crate::mask_edge`]).
//! A stretched quad therefore fades evenly on every side, and a drawn shape with dents fades
//! right into each dent.
//!
//! The geometry stays the plain outline. The surface uniform carries the faded edges as
//! segments in pixels; the surface shader finds each pixel's distance to the nearest one and
//! turns distance / width into light with the chosen curve. Plain distance would crease along
//! the diagonal of every outward corner, so each such corner also carries its inner corner (the
//! point a fade width from both edges): near the corner the distance is measured from that
//! point instead, which rounds the fade like a mask's Feather. A fade wider than the shape is
//! narrowed to the shape's deepest point, so its middle still reaches full light.

use glam::Vec2;
use lumencast_core::soft_edge::REFERENCE_LINES;
use lumencast_core::{FadeShape, SoftEdges, Surface};

/// Most faded edges a surface can have (one per outline point).
pub const MAX_SOFT_EDGES: usize = lumencast_core::command::MAX_POINTS;
/// Samples per side of the grid that looks for a shape's deepest point.
const DEPTH_GRID: usize = 40;

/// Builds a surface shader module: `source` with the soft edge functions appended.
pub fn shader_module(device: &wgpu::Device, label: &str, source: &str) -> wgpu::ShaderModule {
    let wgsl = format!("{source}\n{}", include_str!("shaders/soft_edge.wgsl"));
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(wgsl.into()),
    })
}

/// The pixel grid widths are measured on for an image of `aspect` (width / height): 1080 lines.
pub fn reference_size(aspect: f32) -> Vec2 {
    Vec2::new(aspect.max(0.01) * REFERENCE_LINES, REFERENCE_LINES)
}

/// The soft edge part of a surface's uniforms (`shaders/soft_edge.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SoftUniform {
    /// Curve (0 none, 1 smooth, 2 long fade), width in pixels, number of edges, of corners.
    pub soft: [f32; 4],
    /// The image size in pixels the edges and the width are measured in.
    pub scale: [f32; 4],
    /// Faded edges: start x, y and end x, y in pixels.
    pub edges: [[f32; 4]; MAX_SOFT_EDGES],
    /// Round corners, two entries each: the inner corner x, y and the direction along the
    /// incoming edge towards the corner; the direction along the outgoing edge back towards it
    /// and the rounding radius.
    pub corners: [[f32; 4]; 2 * MAX_SOFT_EDGES],
}

impl SoftUniform {
    /// No soft edges: the shader leaves the light as it is.
    pub fn off() -> Self {
        bytemuck::Zeroable::zeroed()
    }

    pub fn mode(&self) -> f32 {
        self.soft[0]
    }

    pub fn width(&self) -> f32 {
        self.soft[1]
    }

    pub fn edge_count(&self) -> usize {
        self.soft[2] as usize
    }

    pub fn corner_count(&self) -> usize {
        self.soft[3] as usize
    }
}

fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_squared();
    let t = if len2 > 0.0 { ((p - a).dot(ab) / len2).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}

fn inside(px: &[Vec2], p: Vec2) -> bool {
    let mut odd = false;
    let mut j = px.len() - 1;
    for i in 0..px.len() {
        let (a, b) = (px[i], px[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
        j = i;
    }
    odd
}

/// About how far the point of the outline `px` furthest from the `segments` lies from them
/// (sampled on a grid over its bounding box); `None` when no sample falls inside.
fn deepest(px: &[Vec2], segments: &[(Vec2, Vec2)]) -> Option<f32> {
    let lo = px.iter().copied().fold(Vec2::splat(f32::MAX), Vec2::min);
    let hi = px.iter().copied().fold(Vec2::splat(f32::MIN), Vec2::max);
    let step = (hi - lo) / DEPTH_GRID as f32;
    let samples = (0..DEPTH_GRID).flat_map(|i| (0..DEPTH_GRID).map(move |j| (i, j)));
    samples
        .map(|(i, j)| lo + step * Vec2::new(i as f32 + 0.5, j as f32 + 0.5))
        .filter(|p| inside(px, *p))
        .map(|p| nearest(p, segments))
        .reduce(f32::max)
}

fn signed_area(p: &[Vec2]) -> f32 {
    (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() * 0.5
}

/// The distance from `p` to the nearest of `segments`.
fn nearest(p: Vec2, segments: &[(Vec2, Vec2)]) -> f32 {
    segments.iter().map(|(a, b)| segment_distance(p, *a, *b)).fold(f32::MAX, f32::min)
}

/// A round corner: its inner corner, the directions along both edges towards the corner (the
/// round part lies between the two perpendiculars from the inner corner to the edges) and its
/// radius.
struct RoundCorner {
    inner: Vec2,
    incoming: Vec2,
    outgoing: Vec2,
    radius: f32,
}

/// Steps of the search for the widest clean rounding of a narrow corner.
const ROUND_STEPS: usize = 10;

/// The outward corners of the outline `px` between two faded edges, each rounded with the
/// largest radius up to `w` whose inner corner (that far from both edges) is a clean point of
/// the shape: inside it and no closer to any other faded edge.
fn round_corners(px: &[Vec2], faded: &[bool], w: f32, segments: &[(Vec2, Vec2)]) -> Vec<RoundCorner> {
    let n = px.len();
    let area = signed_area(px);
    // Inward is to the left of each edge for a positive (y-down) area, to the right otherwise.
    let side = if area >= 0.0 { -1.0 } else { 1.0 };
    let normal = |i: usize| {
        let e = (px[(i + 1) % n] - px[i]).normalize_or_zero();
        Vec2::new(e.y, -e.x) * side
    };
    (0..n)
        .filter_map(|i| {
            let prev = (i + n - 1) % n;
            let (n1, n2) = (normal(prev), normal(i));
            let turn = (px[i] - px[prev]).perp_dot(px[(i + 1) % n] - px[i]);
            let outward = turn * area > 0.0 && faded[prev] && faded[i];
            let bisector = (n1 + n2).normalize_or_zero();
            let reach = bisector.dot(n1);
            if !outward || n1 == Vec2::ZERO || n2 == Vec2::ZERO || reach < 0.05 {
                return None;
            }
            let at = |r: f32| px[i] + bisector * (r / reach);
            let clean = |r: f32| inside(px, at(r)) && nearest(at(r), segments) >= r * 0.98;
            let radius = if clean(w) {
                w
            } else {
                let (mut lo, mut hi) = (0.0f32, w);
                for _ in 0..ROUND_STEPS {
                    let mid = (lo + hi) * 0.5;
                    if clean(mid) {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                lo
            };
            let towards = |from: Vec2| (px[i] - from).normalize_or_zero();
            (radius >= 1.0).then(|| RoundCorner {
                inner: at(radius),
                incoming: towards(px[prev]),
                outgoing: towards(px[(i + 1) % n]),
                radius,
            })
        })
        .take(MAX_SOFT_EDGES)
        .collect()
}

/// The uniform for a surface with outline `points` (normalised) and soft edges `edges` on an
/// image measured as `size` pixels.
pub fn soft_uniform(points: &[Vec2], size: Vec2, edges: &SoftEdges) -> SoftUniform {
    let n = points.len();
    if !edges.active() || n < 3 {
        return SoftUniform::off();
    }
    let px: Vec<Vec2> = points.iter().map(|p| *p * size).collect();
    let faded: Vec<bool> = (0..n).map(|i| edges.sides.fades(px[(i + 1) % n] - px[i])).collect();
    let segments: Vec<(Vec2, Vec2)> =
        (0..n).filter(|i| faded[*i]).map(|i| (px[i], px[(i + 1) % n])).take(MAX_SOFT_EDGES).collect();
    if segments.is_empty() {
        return SoftUniform::off();
    }
    let width = deepest(&px, &segments).map_or(edges.width, |d| edges.width.min(d.max(1.0)));
    let corners = round_corners(&px, &faded, width, &segments);
    let mut u = SoftUniform::off();
    u.soft = [edges.shape.shader_index(), width, segments.len() as f32, corners.len() as f32];
    u.scale = [size.x, size.y, 0.0, 0.0];
    for (slot, (a, b)) in u.edges.iter_mut().zip(&segments) {
        *slot = [a.x, a.y, b.x, b.y];
    }
    for (slots, c) in u.corners.chunks_mut(2).zip(&corners) {
        slots[0] = [c.inner.x, c.inner.y, c.incoming.x, c.incoming.y];
        slots[1] = [c.outgoing.x, c.outgoing.y, c.radius, 0.0];
    }
    u
}

/// The share of light at `p` (normalised) under `u`, as the shader computes it.
pub fn fade_at(u: &SoftUniform, p: Vec2) -> f32 {
    if u.mode() < 0.5 {
        return 1.0;
    }
    let p = p * Vec2::new(u.scale[0], u.scale[1]);
    let mut d = u.edges[..u.edge_count()]
        .iter()
        .map(|e| segment_distance(p, Vec2::new(e[0], e[1]), Vec2::new(e[2], e[3])))
        .fold(f32::MAX, f32::min);
    for c in u.corners[..2 * u.corner_count()].chunks(2) {
        let q = p - Vec2::new(c[0][0], c[0][1]);
        if q.dot(Vec2::new(c[0][2], c[0][3])) > 0.0 && q.dot(Vec2::new(c[1][0], c[1][1])) > 0.0 {
            d = d.min(c[1][2] - q.length());
        }
    }
    let shape = if u.mode() < 1.5 { FadeShape::Smooth } else { FadeShape::Long };
    shape.level(d / u.width())
}

/// A surface's soft edge uniform, rebuilt only when its outline, image size or settings change.
#[derive(Default)]
pub struct SoftCache {
    key: Option<(Vec<Vec2>, Vec2, SoftEdges)>,
    uniform: Option<Box<SoftUniform>>,
}

impl SoftCache {
    /// The uniform for `s` on an image measured as `size` pixels (masks never fade).
    pub fn get(&mut self, s: &Surface, size: Vec2) -> SoftUniform {
        let edges = if s.is_mask() { SoftEdges::default() } else { s.soft_edges };
        let points = s.shape.points();
        let stale = self.key.as_ref().is_none_or(|(p, sz, e)| p != points || *sz != size || *e != edges);
        if stale || self.uniform.is_none() {
            self.uniform = Some(Box::new(soft_uniform(points, size, &edges)));
            self.key = Some((points.to_vec(), size, edges));
        }
        **self.uniform.as_ref().expect("set above")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumencast_core::FadeSides;

    const SIZE: Vec2 = Vec2::new(1920.0, 1080.0);

    fn on(width: f32) -> SoftEdges {
        SoftEdges { on: true, width, ..SoftEdges::default() }
    }

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Vec2> {
        vec![Vec2::new(x0, y0), Vec2::new(x1, y0), Vec2::new(x1, y1), Vec2::new(x0, y1)]
    }

    fn at_px(u: &SoftUniform, x: f32, y: f32) -> f32 {
        fade_at(u, Vec2::new(x, y) / SIZE)
    }

    #[test]
    fn off_leaves_the_light_alone() {
        let u = soft_uniform(&rect(0.1, 0.1, 0.9, 0.9), SIZE, &SoftEdges::default());
        assert_eq!(u.mode(), 0.0);
        assert_eq!(fade_at(&u, Vec2::new(0.1, 0.5)), 1.0);
        let zero = soft_uniform(&rect(0.1, 0.1, 0.9, 0.9), SIZE, &on(0.0));
        assert_eq!(zero.mode(), 0.0, "a width of 0 is off");
    }

    #[test]
    fn the_fade_follows_the_distance_from_the_edge_in_pixels() {
        let u = soft_uniform(&rect(0.25, 0.25, 0.75, 0.75), SIZE, &on(80.0));
        assert_eq!((u.edge_count(), u.width()), (4, 80.0));
        let left = 0.25 * 1920.0;
        assert!(at_px(&u, left + 0.5, 540.0) < 0.01, "dark on the outline");
        assert!((at_px(&u, left + 40.0, 540.0) - 0.5).abs() < 1e-3, "half way at 40 px");
        assert_eq!(at_px(&u, left + 80.0, 540.0), 1.0, "full at 80 px");
        assert!((at_px(&u, 960.0, 270.0 + 40.0) - 0.5).abs() < 1e-3, "the top edge too");
    }

    #[test]
    fn a_stretched_quad_fades_by_the_same_pixels_on_every_side() {
        let pts = vec![Vec2::new(0.05, 0.4), Vec2::new(0.95, 0.35), Vec2::new(0.95, 0.65), Vec2::new(0.05, 0.6)];
        let u = soft_uniform(&pts, SIZE, &on(60.0));
        let left = at_px(&u, 0.05 * 1920.0 + 30.0, 540.0);
        assert!((left - 0.5).abs() < 1e-3, "30 px in from the left edge: {left}");
        // The bottom edge runs from (1824, 702) to (96, 648) px; 30 px above it at x = 960.
        let slope = 54.0f32 / 1728.0;
        let y = 648.0 + (960.0 - 96.0) * slope - 30.0 * (1.0 + slope * slope).sqrt();
        assert!((at_px(&u, 960.0, y) - 0.5).abs() < 1e-3, "30 px from the slanted edge");
    }

    #[test]
    fn outward_corners_come_out_round() {
        let u = soft_uniform(&rect(0.25, 0.25, 0.75, 0.75), SIZE, &on(80.0));
        assert_eq!(u.corner_count(), 4);
        // 20 px in from both edges at the top-left corner: 60 * sqrt 2 = 84.9 px from the inner
        // corner at (560, 350), so beyond the fade: dark.
        assert_eq!(at_px(&u, 480.0 + 20.0, 270.0 + 20.0), 0.0);
        // 50 px in from both: 30 * sqrt 2 = 42.4 px from the inner corner.
        let t = at_px(&u, 480.0 + 50.0, 270.0 + 50.0);
        assert!((t - FadeShape::Smooth.level(1.0 - 30.0 * 2f32.sqrt() / 80.0)).abs() < 1e-3, "{t}");
        // Along the edge, past the corner, it is the plain distance again.
        assert!((at_px(&u, 700.0, 270.0 + 40.0) - 0.5).abs() < 1e-3);
        // Lines of equal light are arcs round the inner corner: no crease on the diagonal.
        let r = 30.0;
        let a = at_px(&u, 560.0 - r, 350.0 - 1.0);
        let b = at_px(&u, 560.0 - r * std::f32::consts::FRAC_1_SQRT_2, 350.0 - r * std::f32::consts::FRAC_1_SQRT_2);
        assert!((a - b).abs() < 0.02, "{a} vs {b}");
    }

    #[test]
    fn a_smooth_drawn_blob_fades_only_near_its_outline() {
        let blob: Vec<Vec2> = (0..48)
            .map(|i| {
                let a = i as f32 / 48.0 * std::f32::consts::TAU;
                let r = 0.17 * (1.0 + 0.18 * (3.0 * a).sin());
                Vec2::new(0.79 + r * a.cos() * 0.5625, 0.5 + r * a.sin())
            })
            .collect();
        let u = soft_uniform(&blob, SIZE, &on(80.0));
        assert!(u.corner_count() > 20);
        let centre = Vec2::new(0.79, 0.5);
        let mut last = 1.0;
        for k in 0..=40 {
            // From the middle out to the outline at point 0 (0.17 * 0.5625 * 1920 = 184 px).
            let t = fade_at(&u, centre + (blob[0] - centre) * (k as f32 / 40.0).min(0.999));
            assert!(t <= last + 1e-4, "never brighter outwards ({k}: {t})");
            last = t;
            if k <= 16 {
                assert_eq!(t, 1.0, "full light more than 80 px in ({k})");
            }
        }
        assert!(last < 0.02, "dark at the outline");
    }

    #[test]
    fn a_thin_shape_keeps_its_corners_clean() {
        let thin = rect(0.1, 0.49, 0.9, 0.51);
        let u = soft_uniform(&thin, SIZE, &on(400.0));
        assert!(u.corner_count() <= 4);
        assert!(fade_at(&u, Vec2::new(0.5, 0.5)) > 0.9);
    }

    #[test]
    fn only_the_chosen_sides_fade() {
        let pts = rect(0.25, 0.25, 0.75, 0.75);
        let tb = soft_uniform(&pts, SIZE, &SoftEdges { sides: FadeSides::TopBottom, ..on(80.0) });
        assert_eq!(tb.edge_count(), 2);
        assert_eq!(at_px(&tb, 482.0, 540.0), 1.0, "the left edge stays sharp");
        assert!(at_px(&tb, 960.0, 272.0) < 0.05, "the top edge fades");
        let lr = soft_uniform(&pts, SIZE, &SoftEdges { sides: FadeSides::LeftRight, ..on(80.0) });
        assert_eq!(at_px(&lr, 960.0, 272.0), 1.0);
        assert!(at_px(&lr, 482.0, 540.0) < 0.05);
    }

    #[test]
    fn a_fade_wider_than_the_shape_narrows_to_its_middle() {
        let thin = rect(0.1, 0.49, 0.9, 0.51); // 21.6 px tall
        let u = soft_uniform(&thin, SIZE, &on(400.0));
        assert!(u.width() < 12.0, "narrowed to about half the height: {}", u.width());
        assert!(fade_at(&u, Vec2::new(0.5, 0.5)) > 0.9, "the middle line reaches full light");
    }

    #[test]
    fn a_drawn_shape_with_a_dent_fades_into_the_dent() {
        // An L: its inner corner at (0.5, 0.5) is a dent.
        let l = vec![
            Vec2::new(0.2, 0.2),
            Vec2::new(0.5, 0.2),
            Vec2::new(0.5, 0.5),
            Vec2::new(0.8, 0.5),
            Vec2::new(0.8, 0.8),
            Vec2::new(0.2, 0.8),
        ];
        let u = soft_uniform(&l, SIZE, &on(60.0));
        assert_eq!(u.width(), 60.0, "a dent does not shrink the fade elsewhere");
        let dent = Vec2::new(0.5, 0.5) * SIZE;
        assert!(at_px(&u, dent.x - 3.0, dent.y + 3.0) < 0.05, "dark right at the dent");
        assert_eq!(at_px(&u, dent.x - 100.0, dent.y + 100.0), 1.0, "full light well inside");
    }

    #[test]
    fn the_cache_follows_the_surface() {
        let mut project = lumencast_core::Project::default();
        let s = &mut project.projectors[0].surfaces[0];
        let mut cache = SoftCache::default();
        assert_eq!(cache.get(s, SIZE).mode(), 0.0);
        s.soft_edges = on(80.0);
        assert_eq!(cache.get(s, SIZE).mode(), 1.0);
        s.role = lumencast_core::Role::Mask;
        assert_eq!(cache.get(s, SIZE).mode(), 0.0, "masks never fade");
    }
}
