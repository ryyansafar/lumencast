//! The selection: which surfaces are selected, in the order they were picked (the last one is
//! the primary, the one the Look section previews and Rename renames) and, while exactly one
//! surface is selected, which of its points (or which edge: both of its end points). Runtime state only: never saved. Undo and redo
//! bring back the selection each step was made with (see `EditorState::checkpoint`).
//!
//! Also the stage's hit tests: the surface under the mouse (masks first, as they are drawn on
//! top; locked ones are skipped, so clicks and drags go through them) and the marquee (rubber
//! band).

use glam::Vec2;
use lumencast_core::Projector;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    ids: Vec<u32>,
    /// Points of the single selected surface; the last one is the active point (the crosshair,
    /// the readout). Cleared whenever the selected surfaces change.
    points: Vec<usize>,
    /// The picked edge (from point `edge` to the next one); its two end points are `points`.
    edge: Option<usize>,
}

impl Selection {
    pub fn ids(&self) -> &[u32] {
        &self.ids
    }

    /// The surface picked last.
    pub fn primary(&self) -> Option<u32> {
        self.ids.last().copied()
    }

    /// The surface when exactly one is selected.
    pub fn single(&self) -> Option<u32> {
        match self.ids.as_slice() {
            [id] => Some(*id),
            _ => None,
        }
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub fn contains(&self, id: u32) -> bool {
        self.ids.contains(&id)
    }

    fn replace(&mut self, ids: Vec<u32>) {
        if ids != self.ids {
            self.ids = ids;
            self.clear_points();
        }
    }

    /// Selects `ids` in this order (repeats are dropped, the last one becomes the primary).
    pub fn set(&mut self, ids: impl IntoIterator<Item = u32>) {
        let mut out: Vec<u32> = Vec::new();
        for id in ids {
            out.retain(|x| *x != id);
            out.push(id);
        }
        self.replace(out);
    }

    /// Plain click: just this surface. Clicking the only selected surface again lets go of
    /// its points.
    pub fn select_only(&mut self, id: u32) {
        if self.single() == Some(id) {
            self.clear_points();
        }
        self.replace(vec![id]);
    }

    /// Shift- or Cmd/Ctrl-click: adds the surface (as the primary) or removes it.
    pub fn toggle(&mut self, id: u32) {
        let mut ids = self.ids.clone();
        if ids.contains(&id) {
            ids.retain(|x| *x != id);
        } else {
            ids.push(id);
        }
        self.replace(ids);
    }

    /// Adds the surface, or makes it the primary if it is already selected.
    pub fn add(&mut self, id: u32) {
        let mut ids = self.ids.clone();
        ids.retain(|x| *x != id);
        ids.push(id);
        self.replace(ids);
    }

    pub fn clear(&mut self) {
        self.replace(Vec::new());
    }

    /// Keeps the surfaces for which `keep` is true (the order and the primary stay).
    pub fn retain(&mut self, mut keep: impl FnMut(u32) -> bool) {
        let ids = self.ids.iter().copied().filter(|id| keep(*id)).collect();
        self.replace(ids);
    }

    /// Selects every surface of `all` (bottom to top) that is not selected now.
    pub fn invert(&mut self, all: &[u32]) {
        let ids = all.iter().copied().filter(|id| !self.ids.contains(id)).collect();
        self.replace(ids);
    }

    pub fn points(&self) -> &[usize] {
        &self.points
    }

    /// Click on a handle: just this point.
    pub fn select_point(&mut self, index: usize) {
        self.points = vec![index];
        self.edge = None;
    }

    /// Click on an edge handle (or Tab onto it) of a shape with `n` points: both end points.
    pub fn select_edge(&mut self, edge: usize, n: usize) {
        self.points = vec![edge, (edge + 1) % n.max(1)];
        self.edge = Some(edge);
    }

    /// The picked edge, if an edge (rather than points) was picked.
    pub fn edge(&self) -> Option<usize> {
        self.edge
    }

    /// Shift-click on a handle: adds the point (as the active one) or removes it.
    pub fn toggle_point(&mut self, index: usize) {
        self.edge = None;
        if self.points.contains(&index) {
            self.points.retain(|i| *i != index);
        } else {
            self.points.push(index);
        }
    }

    pub fn set_points(&mut self, points: impl IntoIterator<Item = usize>) {
        self.clear_points();
        for i in points {
            self.points.retain(|x| *x != i);
            self.points.push(i);
        }
    }

    pub fn clear_points(&mut self) {
        self.points.clear();
        self.edge = None;
    }
}

/// The topmost unlocked surface under `at` (0..1 output coordinates), masks first since they
/// draw over every content surface. Locked surfaces (masks too) let the mouse through to what
/// lies below.
pub fn hit_unlocked(p: &Projector, at: Vec2) -> Option<u32> {
    p.draw_order().rev().find(|s| !s.locked && s.shape.contains(at)).map(|s| s.id)
}

/// The unlocked surfaces the marquee from `a` to `b` picks, bottom to top as drawn (masks
/// last): those whose outline touches the box or, with `inside_only` (Alt), those that lie
/// completely inside it.
pub fn marquee(p: &Projector, a: Vec2, b: Vec2, inside_only: bool) -> Vec<u32> {
    let (lo, hi) = (a.min(b), a.max(b));
    let inside = |q: Vec2| q.cmpge(lo).all() && q.cmple(hi).all();
    p.draw_order()
        .filter(|s| !s.locked)
        .filter(|s| {
            let pts = s.shape.points();
            if inside_only {
                pts.iter().all(|q| inside(*q))
            } else {
                outline_touches_box(pts, lo, hi)
            }
        })
        .map(|s| s.id)
        .collect()
}

/// True if the closed outline `pts` has a point inside the box `lo..hi` or an edge crossing it.
pub fn outline_touches_box(pts: &[Vec2], lo: Vec2, hi: Vec2) -> bool {
    let n = pts.len();
    (0..n).any(|i| segment_touches_box(pts[i], pts[(i + 1) % n], lo, hi))
}

/// Liang–Barsky: does the segment `p..q` reach into the box `lo..hi`?
fn segment_touches_box(p: Vec2, q: Vec2, lo: Vec2, hi: Vec2) -> bool {
    let d = q - p;
    let (mut t0, mut t1) = (0.0_f32, 1.0_f32);
    for (delta, start, min, max) in [(d.x, p.x, lo.x, hi.x), (d.y, p.y, lo.y, hi.y)] {
        if delta.abs() < f32::EPSILON {
            if start < min || start > max {
                return false;
            }
            continue;
        }
        let (a, b) = ((min - start) / delta, (max - start) / delta);
        let (near, far) = if a < b { (a, b) } else { (b, a) };
        t0 = t0.max(near);
        t1 = t1.min(far);
        if t0 > t1 {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use lumencast_core::sample;

    use super::*;

    #[test]
    fn click_toggle_and_primary() {
        let mut s = Selection::default();
        s.select_only(1);
        assert_eq!((s.ids(), s.primary(), s.single()), (&[1][..], Some(1), Some(1)));
        s.toggle(3);
        s.toggle(2);
        assert_eq!(s.ids(), [1, 3, 2]);
        assert_eq!(s.primary(), Some(2), "the surface clicked last is the primary");
        assert_eq!(s.single(), None);
        s.toggle(3);
        assert_eq!(s.ids(), [1, 2], "a second Shift-click removes it");
        s.add(1);
        assert_eq!(s.ids(), [2, 1], "adding a selected surface makes it the primary");
        s.select_only(2);
        assert_eq!(s.ids(), [2]);
        s.set([4, 5, 4]);
        assert_eq!(s.ids(), [5, 4], "repeats are dropped, the last mention wins");
        s.clear();
        assert!(s.is_empty() && s.primary().is_none());
    }

    #[test]
    fn invert_selects_the_others_bottom_to_top() {
        let mut s = Selection::default();
        s.set([2]);
        s.invert(&[1, 2, 3, 4]);
        assert_eq!(s.ids(), [1, 3, 4]);
        s.invert(&[1, 2, 3, 4]);
        assert_eq!(s.ids(), [2]);
        s.clear();
        s.invert(&[1, 2]);
        assert_eq!(s.ids(), [1, 2], "inverting nothing selects everything");
    }

    #[test]
    fn points_belong_to_the_single_surface() {
        let mut s = Selection::default();
        s.set([1]);
        s.select_point(2);
        s.toggle_point(0);
        assert_eq!(s.points(), [2, 0], "the last one picked is the active point");
        s.toggle_point(2);
        assert_eq!(s.points(), [0]);
        s.retain(|_| true);
        assert_eq!(s.points(), [0], "an unchanged selection keeps its points");
        s.toggle(2);
        assert!(s.points().is_empty(), "another surface lets go of the points");
        s.select_only(1);
        s.set_points([0, 1, 2, 3]);
        s.select_only(1);
        assert!(s.points().is_empty(), "clicking inside the surface again lets go of its points");
        s.select_edge(3, 4);
        assert_eq!((s.points(), s.edge()), (&[3, 0][..], Some(3)), "the last edge wraps to the first point");
        s.select_point(1);
        assert_eq!(s.edge(), None, "picking a point lets go of the edge");
        s.select_edge(0, 4);
        s.toggle(2);
        assert_eq!((s.points(), s.edge()), (&[][..], None));
    }

    #[test]
    fn marquee_touches_or_contains_and_skips_locked() {
        let mut p = sample::boxes_and_wall();
        let pr = &mut p.projectors[0];
        let v = Vec2::new;
        // Wall 0.06..0.60 x 0.08..0.90, Box front 0.68..0.92 x 0.52..0.88, Box top above it.
        assert_eq!(marquee(pr, v(0.5, 0.0), v(0.7, 0.6), false), [1, 2, 3], "touching is enough");
        assert_eq!(marquee(pr, v(0.7, 0.6), v(0.5, 0.0), false), [1, 2, 3], "any drag direction");
        assert!(marquee(pr, v(0.5, 0.0), v(0.7, 0.6), true).is_empty(), "Alt: nothing lies fully inside");
        assert_eq!(marquee(pr, v(0.65, 0.3), v(1.0, 1.0), true), [2, 3]);
        assert!(marquee(pr, v(0.2, 0.3), v(0.4, 0.5), false).is_empty(), "a box inside the wall misses its outline");
        assert_eq!(marquee(pr, v(0.0, 0.7), v(1.0, 0.71), false), [1, 2], "a thin box crossing edges");
        pr.surfaces[1].locked = true;
        assert_eq!(marquee(pr, v(0.5, 0.0), v(0.7, 0.6), false), [1, 3], "locked surfaces are not picked");
        assert_eq!(marquee(pr, v(0.65, 0.3), v(1.0, 1.0), true), [3]);
    }

    #[test]
    fn clicks_pass_through_locked_surfaces() {
        let mut p = sample::boxes_and_wall();
        let pr = &mut p.projectors[0];
        let on_box_front = Vec2::new(0.8, 0.7);
        assert_eq!(hit_unlocked(pr, on_box_front), Some(2));
        pr.surfaces[1].locked = true;
        assert_eq!(hit_unlocked(pr, on_box_front), None);
        assert_eq!(pr.hit_test(on_box_front), Some(2), "the plain hit test still finds it (right-click)");
        let on_wall = Vec2::new(0.3, 0.5);
        pr.surfaces[0].locked = true;
        assert_eq!(hit_unlocked(pr, on_wall), None);
    }
}
