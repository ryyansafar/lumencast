//! CPU ray casting against the room geometry, used to edit surfaces directly in 3D.

use glam::Vec3;

use crate::scene::MeshData;

/// Distance along the ray to the closest triangle hit (Möller–Trumbore), if any.
pub fn raycast(mesh: &MeshData, origin: Vec3, dir: Vec3) -> Option<f32> {
    let mut best: Option<f32> = None;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| Vec3::from(mesh.vertices[i as usize].pos));
        if let Some(t) = intersect(origin, dir, a, b, c) {
            if best.is_none_or(|b| t < b) {
                best = Some(t);
            }
        }
    }
    best
}

/// Ray–triangle intersection (Möller–Trumbore): the distance along `d` (in units of its
/// length), if the ray hits the triangle in front of `o`.
pub(crate) fn intersect(o: Vec3, d: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    const EPS: f32 = 1e-7;
    let (e1, e2) = (b - a, c - a);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < EPS {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 1e-4).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_back_wall_of_room() {
        let room = MeshData::room();
        // Back wall is the plane z = -3.
        let t = raycast(&room, Vec3::new(0.0, 1.5, 0.0), Vec3::NEG_Z).unwrap();
        assert!((t - 3.0).abs() < 1e-4, "{t}");
    }

    #[test]
    fn misses_when_pointing_away() {
        let room = MeshData::room();
        assert!(raycast(&room, Vec3::new(0.0, 1.5, 0.0), Vec3::Y).is_none());
    }
}
