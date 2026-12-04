//! CPU geometry for surfaces: triangulation and the output-to-content mapping matrix.

use glam::{DMat3, DVec2, DVec3, Vec2};
use lumencast_core::homography::{Homography, UNIT_SQUARE};
use lumencast_core::Shape;

/// Triangulates a simple polygon (either winding) with ear clipping.
/// Self-intersecting outlines still produce triangles, just not a perfect fill.
pub fn triangulate(points: &[Vec2]) -> Vec<Vec2> {
    let n = points.len();
    if n < 3 {
        return Vec::new();
    }
    let ccw = signed_area(points) > 0.0;
    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity((n - 2) * 3);
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let ear = (0..m).find(|&i| {
            let (a, b, c) = (points[idx[(i + m - 1) % m]], points[idx[i]], points[idx[(i + 1) % m]]);
            let convex = ((b - a).perp_dot(c - b) > 0.0) == ccw;
            convex
                && !idx.iter().any(|&j| {
                    let p = points[j];
                    p != a && p != b && p != c && in_triangle(p, a, b, c)
                })
        });
        // No ear found (degenerate / self-intersecting): clip the first vertex anyway.
        let i = ear.unwrap_or(0);
        out.extend([points[idx[(i + m - 1) % m]], points[idx[i]], points[idx[(i + 1) % m]]]);
        idx.remove(i);
    }
    out.extend(idx.iter().map(|&i| points[i]));
    out
}

fn signed_area(p: &[Vec2]) -> f32 {
    (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() * 0.5
}

fn in_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let d1 = (b - a).perp_dot(p - a);
    let d2 = (c - b).perp_dot(p - b);
    let d3 = (a - c).perp_dot(p - c);
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

/// Matrix mapping output uv -> homogeneous content uv for a surface, or `None` if the shape
/// is degenerate. Quads use the inverse homography; drawn shapes use their bounding box.
pub fn output_to_content(shape: &Shape) -> Option<Homography> {
    match shape {
        Shape::Quad { corners } => {
            let dst = corners.map(|c| c.as_dvec2());
            let forward = Homography::from_points(&UNIT_SQUARE, &dst)?;
            let inside = forward.apply(DVec2::splat(0.5))?;
            Some(forward.inverse()?.oriented_at(inside))
        }
        Shape::Polygon { points } => {
            let (lo, hi) = bounds(points)?;
            let size = (hi - lo).as_dvec2();
            if size.x < 1e-6 || size.y < 1e-6 {
                return None;
            }
            let lo = lo.as_dvec2();
            Some(Homography(DMat3::from_cols(
                DVec3::new(1.0 / size.x, 0.0, 0.0),
                DVec3::new(0.0, 1.0 / size.y, 0.0),
                DVec3::new(-lo.x / size.x, -lo.y / size.y, 1.0),
            )))
        }
    }
}

pub fn bounds(points: &[Vec2]) -> Option<(Vec2, Vec2)> {
    let first = *points.first()?;
    Some(points.iter().fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(tris: &[Vec2]) -> f32 {
        tris.chunks(3).map(|t| ((t[1] - t[0]).perp_dot(t[2] - t[0]) * 0.5).abs()).sum()
    }

    #[test]
    fn square_makes_two_triangles() {
        let sq = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
        let t = triangulate(&sq);
        assert_eq!(t.len(), 6);
        assert!((area(&t) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn concave_l_shape_area_preserved_both_windings() {
        let l = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(2.0, 1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, 2.0),
            Vec2::new(0.0, 2.0),
        ];
        assert!((area(&triangulate(&l)) - 3.0).abs() < 1e-5);
        let rev: Vec<Vec2> = l.into_iter().rev().collect();
        assert!((area(&triangulate(&rev)) - 3.0).abs() < 1e-5);
    }

    #[test]
    fn polygon_maps_bbox_to_unit_square() {
        let shape = Shape::Polygon { points: vec![Vec2::new(0.2, 0.4), Vec2::new(0.6, 0.4), Vec2::new(0.4, 0.8)] };
        let h = output_to_content(&shape).unwrap();
        assert!((h.apply(DVec2::new(0.2, 0.4)).unwrap() - DVec2::ZERO).length() < 1e-6);
        assert!((h.apply(DVec2::new(0.6, 0.8)).unwrap() - DVec2::ONE).length() < 1e-6);
    }

    #[test]
    fn quad_corners_map_to_content_corners() {
        let shape = Shape::Quad { corners: Shape::default_quad_corners() };
        let h = output_to_content(&shape).unwrap();
        assert!((h.apply(DVec2::new(0.1, 0.1)).unwrap() - DVec2::ZERO).length() < 1e-6);
        assert!((h.apply(DVec2::new(0.9, 0.9)).unwrap() - DVec2::ONE).length() < 1e-6);
    }

    #[test]
    fn degenerate_shapes_are_rejected() {
        let flat = Shape::Polygon { points: vec![Vec2::ZERO, Vec2::X, Vec2::new(2.0, 0.0)] };
        assert!(output_to_content(&flat).is_none());
    }
}
