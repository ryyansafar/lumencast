//! A mask's Grow and Feather as plain geometry: the outline is moved out (or in) by Grow, and a
//! Feather wide strip around that edge fades from black to clear through a per-vertex alpha, so
//! the GPU draws a smooth soft edge with no extra pass. Distances are projector pixels.

use glam::Vec2;
use lumencast_core::MaskEdge;

use crate::geometry::triangulate;

/// The longest a corner may be pushed out, as a multiple of the offset (sharp corners would
/// otherwise make long spikes).
const MITER_LIMIT: f32 = 4.0;

/// One mask vertex: x, y in normalised output coordinates and the mask's opacity there.
pub type MaskVertex = [f32; 3];

fn signed_area(p: &[Vec2]) -> f32 {
    (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() * 0.5
}

/// About how far the outline's inside reaches from its edge (the inradius of a convex shape),
/// in pixels: an inward offset past it would turn the shape inside out.
fn reach(px: &[Vec2]) -> f32 {
    let perimeter: f32 = (0..px.len()).map(|i| px[i].distance(px[(i + 1) % px.len()])).sum();
    if perimeter <= 0.0 {
        return 0.0;
    }
    2.0 * signed_area(px).abs() / perimeter
}

/// The closed outline `points` (normalised, on an output of `size` pixels) moved `d` pixels
/// outward (negative: inward), with mitred corners.
pub fn offset_outline(points: &[Vec2], size: Vec2, d: f32) -> Vec<Vec2> {
    let n = points.len();
    if n < 3 || d == 0.0 {
        return points.to_vec();
    }
    let px: Vec<Vec2> = points.iter().map(|p| *p * size).collect();
    // Outward is to the right of each edge for a positive (y-down) area, to the left otherwise.
    let side = if signed_area(&px) >= 0.0 { 1.0 } else { -1.0 };
    let normal = |i: usize| {
        let e = (px[(i + 1) % n] - px[i]).normalize_or_zero();
        Vec2::new(e.y, -e.x) * side
    };
    (0..n)
        .map(|i| {
            let (n1, n2) = (normal((i + n - 1) % n), normal(i));
            let (n1, n2) = match (n1 == Vec2::ZERO, n2 == Vec2::ZERO) {
                (true, _) => (n2, n2),
                (_, true) => (n1, n1),
                _ => (n1, n2),
            };
            let m = (n1 + n2).normalize_or(n1);
            let cos = m.dot(n1).max(1.0 / MITER_LIMIT);
            (px[i] + m * (d / cos)) / size
        })
        .collect()
}

/// The triangles that draw a mask with `edge` on an output of `size` pixels: black at full
/// opacity inside, fading to clear across the feather. Empty when Grow shrinks it away.
pub fn mask_mesh(points: &[Vec2], size: Vec2, edge: MaskEdge) -> Vec<MaskVertex> {
    let vertex = |p: Vec2, a: f32| [p.x, p.y, a];
    let px: Vec<Vec2> = points.iter().map(|p| *p * size).collect();
    let limit = -0.95 * reach(&px);
    let half = edge.feather.max(0.0) * 0.5;
    let outer_d = edge.grow + half;
    if points.len() < 3 || outer_d <= limit {
        return Vec::new();
    }
    if half < 0.25 {
        let shape = offset_outline(points, size, edge.grow);
        return triangulate(&shape).into_iter().map(|p| vertex(p, 1.0)).collect();
    }
    let inner = offset_outline(points, size, (edge.grow - half).max(limit));
    let outer = offset_outline(points, size, outer_d);
    let mut out: Vec<MaskVertex> = triangulate(&inner).into_iter().map(|p| vertex(p, 1.0)).collect();
    let n = points.len();
    for i in 0..n {
        let j = (i + 1) % n;
        out.extend([vertex(inner[i], 1.0), vertex(inner[j], 1.0), vertex(outer[j], 0.0)]);
        out.extend([vertex(inner[i], 1.0), vertex(outer[j], 0.0), vertex(outer[i], 0.0)]);
    }
    out
}

/// Most vertices a mask can need: the filled inside plus two triangles per edge of the strip.
pub const fn max_mask_vertices(points: usize) -> usize {
    3 * points.saturating_sub(2) + 6 * points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Vec<Vec2> {
        vec![Vec2::new(0.25, 0.25), Vec2::new(0.75, 0.25), Vec2::new(0.75, 0.75), Vec2::new(0.25, 0.75)]
    }

    const SIZE: Vec2 = Vec2::new(1000.0, 1000.0);

    #[test]
    fn grow_moves_the_edge_out_or_in_by_pixels_either_winding() {
        for pts in [square(), square().into_iter().rev().collect()] {
            let out = offset_outline(&pts, SIZE, 20.0);
            let (lo, hi) = crate::geometry::bounds(&out).unwrap();
            assert!((lo - Vec2::splat(0.23)).length() < 1e-5 && (hi - Vec2::splat(0.77)).length() < 1e-5);
            let inside = offset_outline(&pts, SIZE, -50.0);
            let (lo, hi) = crate::geometry::bounds(&inside).unwrap();
            assert!((lo - Vec2::splat(0.3)).length() < 1e-5 && (hi - Vec2::splat(0.7)).length() < 1e-5);
        }
    }

    #[test]
    fn feather_fades_from_black_to_clear_across_its_width() {
        let sharp = mask_mesh(&square(), SIZE, MaskEdge::default());
        assert_eq!(sharp.len(), 6, "two triangles, all opaque");
        assert!(sharp.iter().all(|v| v[2] == 1.0));
        let soft = mask_mesh(&square(), SIZE, MaskEdge { feather: 40.0, grow: 10.0 });
        assert!(soft.len() <= max_mask_vertices(4));
        let xs = |a: f32| {
            soft.iter().filter(|v| v[2] == a).map(|v| v[0]).fold((1.0f32, 0.0f32), |(l, h), x| (l.min(x), h.max(x)))
        };
        let (clear_lo, clear_hi) = xs(0.0);
        let (black_lo, black_hi) = xs(1.0);
        assert!((clear_lo - 0.22).abs() < 1e-5 && (clear_hi - 0.78).abs() < 1e-5, "clear at grow + feather / 2");
        assert!((black_lo - 0.26).abs() < 1e-5 && (black_hi - 0.74).abs() < 1e-5, "black from grow - feather / 2");
    }

    #[test]
    fn a_mask_grown_inward_past_its_middle_disappears() {
        let small: Vec<Vec2> = square().iter().map(|p| (*p - Vec2::splat(0.5)) * 0.04 + Vec2::splat(0.5)).collect();
        assert!(
            mask_mesh(&small, SIZE, MaskEdge { feather: 0.0, grow: -50.0 }).is_empty(),
            "a 20 px mask shrunk by 50"
        );
        let soft = mask_mesh(&small, SIZE, MaskEdge { feather: 100.0, grow: 0.0 });
        assert!(!soft.is_empty() && soft.iter().all(|v| v[0].is_finite()), "a wide feather still draws");
    }
}
