//! Aligning a 3D scan with the room frame (see [`crate::space`]): three clicks on the floor give
//! the floor plane (y = 0), two clicks along the bottom of the main wall give its direction (x)
//! and the origin (its left end, seen from the room), and the wall faces the room (z out of it).
//! Optionally the wall's top-left and top-right corners give its size.

use glam::{DVec3, Mat4, Vec2, Vec3};

use crate::space::ScanAlign;

/// The room-from-scan transform for these clicks (scan units) and a scale from scan units to
/// metres. `inside` is a point of the scan inside the room (its centre): the floor's up side is
/// towards it. The wall faces the floor clicks (or `inside`), so the order of the two wall
/// clicks does not matter: the origin is always the wall's left end seen from the room.
/// `None` if the floor clicks are on one line or the wall clicks coincide.
pub fn room_from_scan(a: &ScanAlign, scale: f32, inside: Vec3) -> Option<Mat4> {
    if !(scale.is_finite() && scale > 0.0) {
        return None;
    }
    let d = |p: Vec3| p.as_dvec3();
    let [p1, p2, p3] = a.floor.map(d);
    let size = [p1.distance(p2), p2.distance(p3), p3.distance(p1)].into_iter().fold(0.0, f64::max);
    let mut n = (p2 - p1).cross(p3 - p1);
    if !size.is_finite() || size <= 1e-9 || n.length() < 1e-3 * size * size {
        return None;
    }
    n = n.normalize();
    if n.dot(d(inside) - p1) < 0.0 {
        n = -n;
    }
    let on_floor = |q: DVec3| q - n * n.dot(q - p1);
    let (mut origin, mut other) = (on_floor(d(a.wall[0])), on_floor(d(a.wall[1])));
    let along = other - origin;
    if along.length() < 1e-6 * size.max(1e-6) {
        return None;
    }
    let mut x = along.normalize();
    let mut z = x.cross(n);
    let floor_centre = (p1 + p2 + p3) / 3.0;
    let facing = if z.dot(floor_centre - origin).abs() > 0.05 * size { floor_centre } else { d(inside) };
    if z.dot(facing - origin) < 0.0 {
        std::mem::swap(&mut origin, &mut other);
        x = -x;
        z = x.cross(n);
    }
    let s = scale as f64;
    // room = s · R · (p − origin), with the rows of R the room axes in scan coordinates.
    let r = glam::DMat3::from_cols(x, n, z).transpose();
    let t = -(r * origin) * s;
    let m = glam::DMat4::from_cols(
        (r.x_axis * s).extend(0.0),
        (r.y_axis * s).extend(0.0),
        (r.z_axis * s).extend(0.0),
        t.extend(1.0),
    );
    let m = m.as_mat4();
    m.is_finite().then_some(m)
}

/// The main wall's size from its top-left and top-right corners (room metres): the width
/// between them along the wall and their mean height. `None` if it is not a sensible wall.
pub fn wall_size(top_left: Vec3, top_right: Vec3) -> Option<Vec2> {
    let size = Vec2::new((top_right.x - top_left.x).abs(), 0.5 * (top_left.y + top_right.y));
    (size.is_finite() && size.x >= 0.1 && size.y >= 0.1).then_some(size)
}

/// Where a scan goes before it is aligned: as it is (scaled to metres), lifted so its lowest
/// point is on the floor and moved so its middle is 1.5 m along the wall and 2 m out of it.
/// `lo` and `hi` are its bounds in scan units.
pub fn initial_placement(lo: Vec3, hi: Vec3, scale: f32) -> Mat4 {
    let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let centre = (lo + hi) * 0.5 * s;
    let shift = Vec3::new(1.5 - centre.x, -lo.y * s, 2.0 - centre.z);
    Mat4::from_translation(shift) * Mat4::from_scale(Vec3::splat(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scan of a room whose main wall runs from `a` to `b` on a floor tilted and shifted in
    /// scan space: `to_scan` maps room points into the scan's coordinates.
    fn scan_space() -> impl Fn(Vec3) -> Vec3 {
        let m = Mat4::from_translation(Vec3::new(3.0, -1.3, 0.7))
            * Mat4::from_rotation_y(0.9)
            * Mat4::from_rotation_x(0.05)
            * Mat4::from_scale(Vec3::splat(100.0));
        move |p| m.transform_point3(p)
    }

    fn clicks(to_scan: &impl Fn(Vec3) -> Vec3, reversed: bool) -> ScanAlign {
        let floor = [Vec3::new(0.5, 0.0, 1.0), Vec3::new(2.5, 0.0, 1.2), Vec3::new(1.4, 0.0, 3.1)].map(to_scan);
        let mut wall = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0)].map(to_scan);
        if reversed {
            wall.reverse();
        }
        ScanAlign { floor, wall }
    }

    #[test]
    fn floor_and_wall_clicks_give_the_room_frame() {
        let to_scan = scan_space();
        let inside = to_scan(Vec3::new(1.5, 1.2, 2.0));
        for reversed in [false, true] {
            let m = room_from_scan(&clicks(&to_scan, reversed), 0.01, inside).unwrap();
            for room in [Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0), Vec3::new(1.0, 2.5, 0.0), Vec3::new(0.7, 1.1, 3.3)] {
                let back = m.transform_point3(to_scan(room));
                assert!(back.distance(room) < 1e-4, "{room} came back as {back} (reversed {reversed})");
            }
        }
    }

    #[test]
    fn the_scale_and_the_inside_hint_matter() {
        let to_scan = scan_space();
        let a = clicks(&to_scan, false);
        let inside = to_scan(Vec3::new(1.5, 1.2, 2.0));
        let wrong = room_from_scan(&a, 0.02, inside).unwrap();
        assert!((wrong.transform_point3(to_scan(Vec3::new(2.0, 0.0, 0.0))).x - 4.0).abs() < 1e-3, "twice the size");
        let flat = ScanAlign { floor: [a.floor[0], a.floor[1], (a.floor[0] + a.floor[1]) * 0.5], ..a };
        assert!(room_from_scan(&flat, 0.01, inside).is_none(), "floor clicks on one line");
        let same = ScanAlign { wall: [a.wall[0], a.wall[0]], ..a };
        assert!(room_from_scan(&same, 0.01, inside).is_none());
        assert!(room_from_scan(&a, 0.0, inside).is_none());
    }

    #[test]
    fn wall_size_and_first_placement() {
        assert_eq!(wall_size(Vec3::new(0.02, 2.4, 0.0), Vec3::new(3.22, 2.36, 0.01)), Some(Vec2::new(3.2, 2.38)));
        assert_eq!(wall_size(Vec3::new(3.0, 2.0, 0.0), Vec3::new(0.0, 2.0, 0.0)), Some(Vec2::new(3.0, 2.0)));
        assert!(wall_size(Vec3::ZERO, Vec3::new(2.0, 0.0, 0.0)).is_none(), "no height");
        let m = initial_placement(Vec3::new(-2.0, -1.4, -3.0), Vec3::new(2.0, 1.2, 1.0), 1.0);
        let lowest = m.transform_point3(Vec3::new(0.0, -1.4, -1.0));
        assert!((lowest - Vec3::new(1.5, 0.0, 2.0)).length() < 1e-5, "{lowest}");
    }
}
