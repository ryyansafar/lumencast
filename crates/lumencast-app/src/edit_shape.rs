//! Shape operations on the selection: moving and nudging (the picked points, or else the
//! selected surfaces), Fill the output, Convert to polygon, the point menu (reset, delete, insert,
//! select all points) and New rectangle. Locked surfaces keep their shape; each change is one
//! undo step.

use glam::Vec2;
use lumencast_core::{clamp_point, Shape, Surface};
use lumencast_render::guides::pixels_to_norm;

use crate::edit::plural;
use crate::state::EditorState;

/// Size of "New rectangle here", as a fraction of the projector image.
const NEW_RECT_SIZE: f32 = 0.3;

impl EditorState {
    /// Fill the output: quads get the four corners of the projector image, drawn shapes are
    /// stretched so their outline's bounds fill it.
    pub fn fit_to_raster(&mut self) {
        let ids = self.movable();
        let fit = |s: &mut Surface| match &mut s.shape {
            Shape::Quad { corners } => *corners = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
            Shape::Polygon { points } => {
                let lo = points.iter().copied().fold(Vec2::splat(f32::MAX), Vec2::min);
                let hi = points.iter().copied().fold(Vec2::splat(f32::MIN), Vec2::max);
                let size = (hi - lo).max(Vec2::splat(1e-6));
                points.iter_mut().for_each(|p| *p = (*p - lo) / size);
            }
        };
        if self.change_selected(&ids, fit) {
            self.status = format!("Fitted {} to the projector image", plural(ids.len()));
        }
    }

    /// Quads become four-point drawn shapes (their points can then be added and removed).
    pub fn convert_to_polygon(&mut self) {
        let ids = self.movable();
        let convert = |s: &mut Surface| {
            if let Shape::Quad { corners } = s.shape {
                s.shape = Shape::Polygon { points: corners.to_vec() };
            }
        };
        if self.change_selected(&ids, convert) {
            self.status = "Converted to a drawn shape: right-click a point to add or remove points".into();
        }
    }

    /// Moves the selected points, or else every selected unlocked surface, by `delta` (0..1
    /// output coordinates). No undo step: drags and nudges make their own.
    pub fn move_selection(&mut self, delta: Vec2) {
        let points = self.selected_points();
        if let Some(id) = self.edit_surface().filter(|_| !points.is_empty()) {
            if let Some(s) = self.project.surface_mut(id) {
                let pts = s.shape.points_mut();
                points.iter().for_each(|i| pts[*i] = clamp_point(pts[*i] + delta));
            }
            return;
        }
        for id in self.movable() {
            if let Some(s) = self.project.surface_mut(id) {
                s.shape = s.shape.translated(delta);
            }
        }
    }

    /// Arrow keys: moves the selected points (or else the selected surfaces) by `dx`, `dy`
    /// projector pixels as one undo step. Returns the active point, if a point moved.
    pub fn nudge(&mut self, dx: f32, dy: f32) -> Option<usize> {
        let point = self.selected_point();
        if point.is_none() && self.movable().is_empty() {
            return None;
        }
        let size = [self.current().width, self.current().height];
        self.checkpoint();
        self.move_selection(pixels_to_norm(dx, dy, size));
        point
    }

    /// Reset this point: a quad corner goes back to that corner of the projector image, a point
    /// of a drawn shape to halfway between its neighbours.
    pub fn reset_point(&mut self, id: u32, index: usize) {
        let Some(s) = self.project.surface(id).filter(|s| !s.locked) else { return };
        let pts = s.shape.points();
        let Some(old) = pts.get(index).copied() else { return };
        let to = match &s.shape {
            Shape::Quad { .. } => [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y][index % 4],
            Shape::Polygon { points } => {
                let n = points.len();
                (points[(index + n - 1) % n] + points[(index + 1) % n]) / 2.0
            }
        };
        if to != old {
            self.checkpoint();
            if let Some(p) = self.project.surface_mut(id).and_then(|s| s.shape.points_mut().get_mut(index)) {
                *p = to;
            }
            self.status = "Point reset".into();
        }
    }

    /// Removes a point of a drawn shape (it keeps at least three).
    pub fn delete_point(&mut self, id: u32, index: usize) {
        let ok = self.project.surface(id).is_some_and(|s| {
            !s.locked && matches!(&s.shape, Shape::Polygon { points } if points.len() > 3 && index < points.len())
        });
        if !ok {
            return;
        }
        self.checkpoint();
        if let Some(Shape::Polygon { points }) = self.project.surface_mut(id).map(|s| &mut s.shape) {
            points.remove(index);
        }
        self.selection.clear_points();
        self.status = "Point deleted".into();
    }

    /// Adds a point to a drawn shape halfway along the edge after `index`, and picks it.
    pub fn insert_point_after(&mut self, id: u32, index: usize) {
        let ok = self.project.surface(id).is_some_and(|s| {
            !s.locked
                && matches!(&s.shape, Shape::Polygon { points }
                    if index < points.len() && points.len() < lumencast_core::command::MAX_POINTS)
        });
        if !ok {
            return;
        }
        self.checkpoint();
        if let Some(Shape::Polygon { points }) = self.project.surface_mut(id).map(|s| &mut s.shape) {
            let next = (points[index] + points[(index + 1) % points.len()]) / 2.0;
            points.insert(index + 1, next);
        }
        self.selection.select_point(index + 1);
        self.status = "Point added".into();
    }

    pub fn select_all_points(&mut self) {
        if let Some(n) = self.edit_surface().and_then(|id| self.project.surface(id)).map(|s| s.shape.points().len()) {
            self.selection.set_points(0..n);
        }
    }

    /// New rectangle: centred at `at` (a third of the image, kept inside it), or full size.
    pub fn new_rect(&mut self, at: Option<Vec2>) {
        let (lo, hi) = match at {
            Some(c) => {
                let half = Vec2::splat(NEW_RECT_SIZE / 2.0);
                let c = c.clamp(half, Vec2::ONE - half);
                (c - half, c + half)
            }
            None => (Vec2::ZERO, Vec2::ONE),
        };
        self.checkpoint();
        let corners = [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)];
        if let Ok(id) = self.project.add_quad(self.projector, "", corners) {
            self.selection.select_only(id);
            self.status = format!("Added S{id}. Drag its corners to fit.");
        }
    }
}
