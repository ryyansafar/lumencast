//! The math of the canvas's side handles and transform box, kept free of UI so it is tested on
//! its own. Points are in 0..1 output coordinates; anything that depends on angles or aspect
//! (rotation, the edge normal, keeping the aspect) is done in projector pixels, so a 16:9 raster
//! does not skew shapes. Every result is kept inside the coordinate range (-0.5..1.5).

use glam::Vec2;
use lumencast_core::clamp_point;

/// A handle of the transform box: a corner (TL, TR, BR, BL), a side (top, right, bottom,
/// left) or the rotate handle above the top side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxHandle {
    Corner(usize),
    Side(usize),
    Rotate,
}

/// The box corner (TL, TR, BR, BL) in 0..1 coordinates.
pub fn corner(lo: Vec2, hi: Vec2, i: usize) -> Vec2 {
    [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)][i % 4]
}

/// The middle of a box side (top, right, bottom, left).
pub fn side(lo: Vec2, hi: Vec2, i: usize) -> Vec2 {
    (corner(lo, hi, i) + corner(lo, hi, i + 1)) / 2.0
}

/// Where a handle sits on the box (the rotate handle: the top middle; the canvas draws it
/// above that).
pub fn handle_point(h: BoxHandle, lo: Vec2, hi: Vec2) -> Vec2 {
    match h {
        BoxHandle::Corner(i) => corner(lo, hi, i),
        BoxHandle::Side(i) => side(lo, hi, i),
        BoxHandle::Rotate => side(lo, hi, 0),
    }
}

/// A scale about `anchor` by `factor` (per axis).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub anchor: Vec2,
    pub factor: Vec2,
}

impl Scale {
    pub fn apply(&self, p: Vec2) -> Vec2 {
        clamp_point(self.anchor + (p - self.anchor) * self.factor)
    }
}

/// Smallest scale factor: a drag past the opposite side squashes the box but never flips it.
const MIN_FACTOR: f32 = 0.01;

/// The scale for dragging `handle` of the box `lo..hi` by `delta` (0..1 coordinates). Corners
/// scale both axes (`keep_aspect`: by the same factor), sides only theirs; `from_centre`
/// scales about the centre instead of the opposite corner or side. `size` is the projector's
/// size in pixels.
pub fn scale(
    handle: BoxHandle,
    lo: Vec2,
    hi: Vec2,
    delta: Vec2,
    keep_aspect: bool,
    from_centre: bool,
    size: Vec2,
) -> Scale {
    let grabbed = handle_point(handle, lo, hi);
    let anchor = match handle {
        _ if from_centre => (lo + hi) / 2.0,
        BoxHandle::Corner(i) => corner(lo, hi, i + 2),
        BoxHandle::Side(i) => side(lo, hi, i + 2),
        BoxHandle::Rotate => (lo + hi) / 2.0,
    };
    let from = grabbed - anchor;
    let to = from + delta;
    let axis = |f: f32, t: f32| if f.abs() < 1e-6 { 1.0 } else { (t / f).max(MIN_FACTOR) };
    let mut factor = Vec2::new(axis(from.x, to.x), axis(from.y, to.y));
    match handle {
        BoxHandle::Side(0 | 2) => factor.x = 1.0,
        BoxHandle::Side(_) => factor.y = 1.0,
        BoxHandle::Corner(_) if keep_aspect => {
            // Project the drag onto the box diagonal, in pixels.
            let (f, t) = (from * size, to * size);
            let k = (t.dot(f) / f.length_squared().max(1e-6)).max(MIN_FACTOR);
            factor = Vec2::splat(k);
        }
        _ => {}
    }
    Scale { anchor, factor }
}

/// The rotation (radians, clockwise on screen) of a drag from `grab` to `to` around `centre`,
/// in 15° steps with `snap`.
pub fn rotation(centre: Vec2, grab: Vec2, to: Vec2, snap: bool, size: Vec2) -> f32 {
    let (a, b) = ((grab - centre) * size, (to - centre) * size);
    if a.length_squared() < 1e-6 || b.length_squared() < 1e-6 {
        return 0.0;
    }
    let angle = a.angle_to(b);
    if snap {
        let step = 15f32.to_radians();
        (angle / step).round() * step
    } else {
        angle
    }
}

/// Rotates `p` by `angle` about `centre`, in projector pixels.
pub fn rotate(p: Vec2, centre: Vec2, angle: f32, size: Vec2) -> Vec2 {
    let d = (p - centre) * size;
    clamp_point(centre + Vec2::from_angle(angle).rotate(d) / size)
}

/// Moving an edge by `delta`: both of its ends move together. With `along_normal` only the part
/// of the drag across the edge counts (Shift), so the edge slides straight out.
pub fn edge_moved(a: Vec2, b: Vec2, delta: Vec2, along_normal: bool, size: Vec2) -> (Vec2, Vec2) {
    let d = if along_normal {
        let dir = ((b - a) * size).normalize_or_zero();
        let n = dir.perp();
        let px = delta * size;
        n * px.dot(n) / size
    } else {
        delta
    };
    (clamp_point(a + d), clamp_point(b + d))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Vec2 = Vec2::new(1920.0, 1080.0);

    fn close(a: Vec2, b: Vec2) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn corners_scale_from_the_opposite_corner_or_the_centre() {
        let (lo, hi) = (Vec2::new(0.2, 0.2), Vec2::new(0.6, 0.4));
        // Drag BR right by 0.2 and down by 0.1: twice as wide, 1.5 times as tall, TL fixed.
        let s = scale(BoxHandle::Corner(2), lo, hi, Vec2::new(0.4, 0.1), false, false, HD);
        assert!(close(s.factor, Vec2::new(2.0, 1.5)));
        assert!(close(s.apply(lo), lo) && close(s.apply(hi), Vec2::new(1.0, 0.5)));
        // Alt: from the centre, both sides move.
        let s = scale(BoxHandle::Corner(2), lo, hi, Vec2::new(0.2, 0.1), false, true, HD);
        assert!(close(s.anchor, Vec2::new(0.4, 0.3)) && close(s.factor, Vec2::new(2.0, 2.0)));
        assert!(close(s.apply(lo), Vec2::new(0.0, 0.1)));
        // Shift: one factor for both axes.
        let s = scale(BoxHandle::Corner(0), lo, hi, Vec2::new(-0.4, 0.0), true, false, HD);
        assert!((s.factor.x - s.factor.y).abs() < 1e-6 && s.factor.x > 1.0, "{:?}", s.factor);
        assert!(close(s.apply(hi), hi), "the opposite corner stays put");
    }

    #[test]
    fn sides_scale_one_axis_and_never_flip() {
        let (lo, hi) = (Vec2::new(0.2, 0.2), Vec2::new(0.6, 0.4));
        let s = scale(BoxHandle::Side(1), lo, hi, Vec2::new(0.2, 0.3), false, false, HD);
        assert!(close(s.factor, Vec2::new(1.5, 1.0)), "the right side: only x, the vertical drag ignored");
        let s = scale(BoxHandle::Side(0), lo, hi, Vec2::new(0.3, -0.2), false, false, HD);
        assert!(close(s.factor, Vec2::new(1.0, 2.0)), "the top side: only y");
        let s = scale(BoxHandle::Side(1), lo, hi, Vec2::new(-1.0, 0.0), false, false, HD);
        assert_eq!(s.factor.x, MIN_FACTOR, "dragged past the other side: squashed, not mirrored");
    }

    #[test]
    fn rotation_is_measured_in_pixels_and_snaps_to_15_degrees() {
        let c = Vec2::new(0.5, 0.5);
        let grab = c + Vec2::new(0.0, -0.2);
        // A quarter turn on screen: from straight up to straight right, in pixels.
        let right = c + Vec2::new(0.2 * 1080.0 / 1920.0, 0.0);
        assert!((rotation(c, grab, right, false, HD) - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        let nearly = c + Vec2::new(0.2 * 1080.0 / 1920.0, -0.02);
        let snapped = rotation(c, grab, nearly, true, HD).to_degrees();
        assert!((snapped - 90.0).abs() < 1e-3 || (snapped - 75.0).abs() < 1e-3, "{snapped}");
        assert!((snapped / 15.0 - (snapped / 15.0).round()).abs() < 1e-4);
        // Rotating a point keeps its distance from the centre in pixels.
        let p = Vec2::new(0.7, 0.5);
        let q = rotate(p, c, std::f32::consts::FRAC_PI_2, HD);
        assert!((((q - c) * HD).length() - ((p - c) * HD).length()).abs() < 1e-2);
        assert!((q.x - 0.5).abs() < 1e-5 && q.y > 0.5, "clockwise on screen (y down): {q}");
    }

    #[test]
    fn an_edge_moves_both_ends_and_shift_keeps_it_on_its_normal() {
        let (a, b) = (Vec2::new(0.6, 0.2), Vec2::new(0.6, 0.8));
        let d = Vec2::new(0.1, 0.05);
        assert_eq!(edge_moved(a, b, d, false, HD), (a + d, b + d), "follows the mouse");
        let (a2, b2) = edge_moved(a, b, d, true, HD);
        assert!(close(a2, Vec2::new(0.7, 0.2)) && close(b2, Vec2::new(0.7, 0.8)), "Shift: straight across");
        let far = edge_moved(a, b, Vec2::new(5.0, 0.0), false, HD);
        assert_eq!(far.0.x, 1.5, "points stay inside -0.5..1.5");
    }
}
