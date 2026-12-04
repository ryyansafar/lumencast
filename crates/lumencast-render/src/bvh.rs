//! A bounding volume hierarchy over a scan's triangles, so a click lands on the exact triangle
//! under the mouse even on a scan of a million triangles; plus picking a point of a point cloud
//! and fitting a plane to the flat region around a picked spot.

use glam::{DVec3, Vec3};

use crate::raycast::intersect;

/// Triangles per leaf.
const LEAF: u32 = 4;

#[derive(Clone, Copy, Debug)]
struct Node {
    lo: Vec3,
    hi: Vec3,
    /// A leaf: its first triangle in `order`. An inner node: its left child (the right child
    /// follows it).
    first: u32,
    /// Triangles of a leaf; 0 for an inner node.
    count: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Bvh {
    nodes: Vec<Node>,
    order: Vec<u32>,
}

fn triangle(positions: &[Vec3], indices: &[u32], t: u32) -> [Vec3; 3] {
    let i = 3 * t as usize;
    [indices[i], indices[i + 1], indices[i + 2]].map(|k| positions[k as usize])
}

impl Bvh {
    /// Builds the hierarchy (median splits along the longest axis of the triangle centres).
    pub fn build(positions: &[Vec3], indices: &[u32]) -> Self {
        let n = (indices.len() / 3) as u32;
        if n == 0 {
            return Self::default();
        }
        let boxes: Vec<(Vec3, Vec3)> = (0..n)
            .map(|t| {
                let [a, b, c] = triangle(positions, indices, t);
                (a.min(b).min(c), a.max(b).max(c))
            })
            .collect();
        let centre = |t: u32| (boxes[t as usize].0 + boxes[t as usize].1) * 0.5;
        let bounds = |ts: &[u32]| {
            ts.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), t| {
                (lo.min(boxes[*t as usize].0), hi.max(boxes[*t as usize].1))
            })
        };
        let mut order: Vec<u32> = (0..n).collect();
        let (lo, hi) = bounds(&order);
        let mut nodes = vec![Node { lo, hi, first: 0, count: n }];
        let mut todo = vec![0usize];
        while let Some(ni) = todo.pop() {
            let Node { first, count, .. } = nodes[ni];
            if count <= LEAF {
                continue;
            }
            let slice = &mut order[first as usize..(first + count) as usize];
            let (clo, chi) = slice.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), t| {
                (lo.min(centre(*t)), hi.max(centre(*t)))
            });
            let ext = chi - clo;
            if ext.max_element() <= 0.0 {
                continue;
            }
            let axis = if ext.x >= ext.y && ext.x >= ext.z {
                0
            } else if ext.y >= ext.z {
                1
            } else {
                2
            };
            let mid = (count / 2) as usize;
            slice.select_nth_unstable_by(mid, |a, b| centre(*a)[axis].total_cmp(&centre(*b)[axis]));
            let (left, right) = slice.split_at(mid);
            let ((llo, lhi), (rlo, rhi)) = (bounds(left), bounds(right));
            let child = nodes.len() as u32;
            nodes.push(Node { lo: llo, hi: lhi, first, count: mid as u32 });
            nodes.push(Node { lo: rlo, hi: rhi, first: first + mid as u32, count: count - mid as u32 });
            nodes[ni].first = child;
            nodes[ni].count = 0;
            todo.extend([child as usize, child as usize + 1]);
        }
        Self { nodes, order }
    }

    /// The nearest triangle hit along the ray: distance (in units of `dir`'s length) and the
    /// triangle's index.
    pub fn raycast(&self, positions: &[Vec3], indices: &[u32], origin: Vec3, dir: Vec3) -> Option<(f32, u32)> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = Vec3::new(1.0 / dir.x, 1.0 / dir.y, 1.0 / dir.z);
        let enter = |n: &Node| -> Option<f32> {
            let (a, b) = ((n.lo - origin) * inv, (n.hi - origin) * inv);
            let (t0, t1) = (a.min(b), a.max(b));
            let (near, far) = (t0.max_element().max(0.0), t1.min_element());
            (near <= far && !near.is_nan()).then_some(near)
        };
        let mut best: Option<(f32, u32)> = None;
        let mut stack = vec![0usize];
        while let Some(ni) = stack.pop() {
            let node = &self.nodes[ni];
            let Some(near) = enter(node) else { continue };
            if best.is_some_and(|(t, _)| near > t) {
                continue;
            }
            if node.count > 0 {
                for &t in &self.order[node.first as usize..(node.first + node.count) as usize] {
                    let [a, b, c] = triangle(positions, indices, t);
                    if let Some(d) = intersect(origin, dir, a, b, c) {
                        if best.is_none_or(|(bt, _)| d < bt) {
                            best = Some((d, t));
                        }
                    }
                }
            } else {
                let (l, r) = (node.first as usize, node.first as usize + 1);
                // The nearer child is searched first (pushed last).
                let (dl, dr) = (enter(&self.nodes[l]), enter(&self.nodes[r]));
                match (dl, dr) {
                    (Some(a), Some(b)) if a < b => stack.extend([r, l]),
                    (Some(_), Some(_)) => stack.extend([l, r]),
                    (Some(_), None) => stack.push(l),
                    (None, Some(_)) => stack.push(r),
                    (None, None) => {}
                }
            }
        }
        best
    }
}

/// The point of a cloud under the ray: of the points within `tan_tolerance` (the tangent of the
/// angle) of it, those on the nearest surface (within 3 % of the nearest one's distance), and of
/// them the one closest to the ray. Returns (distance along the ray, index).
pub fn pick_point(points: &[Vec3], origin: Vec3, dir: Vec3, tan_tolerance: f32) -> Option<(f32, u32)> {
    let d = dir.normalize_or_zero();
    let near: Vec<(f32, f32, u32)> = points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let w = *p - origin;
            let t = w.dot(d);
            let off = (w - d * t).length();
            (t > 1e-4 && off <= tan_tolerance * t).then_some((t, off / t, i as u32))
        })
        .collect();
    let nearest = near.iter().map(|n| n.0).fold(f32::MAX, f32::min);
    near.iter()
        .filter(|n| n.0 <= nearest * 1.03)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(t, _, i)| (*t / dir.length().max(1e-12), *i))
}

/// The plane of the flat region around `at` (scan units): the triangles within `radius` whose
/// normals are within 20° of `normal`. Returns a point on the plane and its unit normal (facing
/// like `normal`), or `None` when the region is not flat.
pub fn fit_region(positions: &[Vec3], indices: &[u32], at: Vec3, normal: Vec3, radius: f32) -> Option<(Vec3, Vec3)> {
    let cos = 20f32.to_radians().cos();
    let n0 = normal.normalize_or_zero();
    let mut pts: Vec<DVec3> = Vec::new();
    for t in 0..(indices.len() / 3) as u32 {
        let [a, b, c] = triangle(positions, indices, t);
        let centre = (a + b + c) / 3.0;
        if centre.distance(at) > radius {
            continue;
        }
        let n = (b - a).cross(c - a).normalize_or_zero();
        if n.dot(n0).abs() >= cos {
            pts.extend([a, b, c, centre].map(|p| p.as_dvec3()));
        }
    }
    let plane = lumencast_core::calib::fit_plane(&pts)?;
    let mut n = plane.normal.as_vec3();
    if n.dot(n0) < 0.0 {
        n = -n;
    }
    // Flat means the points stay within 2 % of the radius of the plane.
    (plane.rms <= 0.02 * radius as f64 + 1e-6).then(|| (plane.project(at.as_dvec3()).as_vec3(), n))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Brute force, for comparison.
    fn brute(positions: &[Vec3], indices: &[u32], o: Vec3, d: Vec3) -> Option<(f32, u32)> {
        (0..(indices.len() / 3) as u32)
            .filter_map(|t| {
                let [a, b, c] = triangle(positions, indices, t);
                intersect(o, d, a, b, c).map(|h| (h, t))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// A box room (floor, four walls, ceiling) made of small triangles, plus a few boxes inside.
    fn soup() -> (Vec<Vec3>, Vec<u32>) {
        let (mut p, mut i) = (Vec::new(), Vec::new());
        let mut quad = |c: Vec3, u: Vec3, v: Vec3, n: u32| {
            for b in 0..n {
                for a in 0..n {
                    let base = p.len() as u32;
                    let (fa, fb) = (a as f32 / n as f32, b as f32 / n as f32);
                    let s = 1.0 / n as f32;
                    p.extend([
                        c + u * fa + v * fb,
                        c + u * (fa + s) + v * fb,
                        c + u * (fa + s) + v * (fb + s),
                        c + u * fa + v * (fb + s),
                    ]);
                    i.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                }
            }
        };
        quad(Vec3::ZERO, Vec3::X * 5.0, Vec3::Z * 4.0, 30);
        quad(Vec3::ZERO, Vec3::X * 5.0, Vec3::Y * 3.0, 30);
        quad(Vec3::ZERO, Vec3::Z * 4.0, Vec3::Y * 3.0, 20);
        quad(Vec3::new(5.0, 0.0, 0.0), Vec3::Z * 4.0, Vec3::Y * 3.0, 20);
        quad(Vec3::new(0.0, 3.0, 0.0), Vec3::X * 5.0, Vec3::Z * 4.0, 10);
        quad(Vec3::new(0.0, 0.0, 4.0), Vec3::X * 5.0, Vec3::Y * 3.0, 10);
        for k in 0..6 {
            let c = Vec3::new(0.5 + k as f32 * 0.7, 0.0, 1.0 + (k % 3) as f32 * 0.8);
            quad(c, Vec3::X * 0.4, Vec3::Y * 0.5, 3);
            quad(c + Vec3::Y * 0.5, Vec3::X * 0.4, Vec3::Z * 0.4, 3);
        }
        (p, i)
    }

    #[test]
    fn the_hierarchy_finds_the_same_triangles_as_brute_force() {
        let (p, i) = soup();
        let bvh = Bvh::build(&p, &i);
        let mut seed = 12345u32;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32
        };
        let mut hits = 0;
        for _ in 0..500 {
            let o = Vec3::new(rnd() * 5.0, 0.2 + rnd() * 2.6, 0.2 + rnd() * 3.6);
            let d = Vec3::new(rnd() - 0.5, rnd() - 0.5, rnd() - 0.5).normalize();
            let (a, b) = (bvh.raycast(&p, &i, o, d), brute(&p, &i, o, d));
            assert_eq!(a.map(|h| h.1), b.map(|h| h.1), "from {o} along {d}");
            hits += a.is_some() as u32;
        }
        assert!(hits > 490, "inside a closed room almost every ray hits ({hits})");
        // From outside, pointing away: nothing.
        assert!(bvh.raycast(&p, &i, Vec3::new(2.0, 1.0, 9.0), Vec3::Z).is_none());
        let (t, _) = bvh.raycast(&p, &i, Vec3::new(2.3, 1.2, 3.9), Vec3::NEG_Z).unwrap();
        assert!((t - 3.9).abs() < 1e-4, "the back wall is 3.9 m away ({t})");
    }

    #[test]
    fn point_clouds_and_flat_regions() {
        let pts: Vec<Vec3> = (0..100).map(|k| Vec3::new((k % 10) as f32 * 0.1, (k / 10) as f32 * 0.1, 0.0)).collect();
        let (t, idx) = pick_point(&pts, Vec3::new(0.31, 0.52, 2.0), Vec3::NEG_Z, 0.02).unwrap();
        assert_eq!(pts[idx as usize], Vec3::new(0.3, 0.5, 0.0));
        assert!((t - 2.0).abs() < 1e-3);
        assert!(pick_point(&pts, Vec3::new(5.0, 5.0, 2.0), Vec3::NEG_Z, 0.01).is_none());
        let (p, i) = soup();
        let (on, n) = fit_region(&p, &i, Vec3::new(2.5, 1.5, 0.0), Vec3::Z, 0.6).unwrap();
        assert!(n.distance(Vec3::Z) < 1e-4 && on.z.abs() < 1e-4, "{on} {n}");
        let corner = fit_region(&p, &i, Vec3::new(0.05, 1.5, 0.05), Vec3::Z, 0.6);
        assert!(corner.is_some_and(|(_, n)| n.z > 0.99), "only the triangles facing the same way count");
    }
}
