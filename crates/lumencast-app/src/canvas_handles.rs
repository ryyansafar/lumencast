//! The canvas's side handles and transform box (Adjust tool).
//!
//! Side handles: every edge of the surface being edited has a handle at its middle. Dragging it
//! moves both ends of that edge with the mouse (Shift: straight out along the edge's normal),
//! so one side of a surface can be pushed out to a wall edge. Click it, or Tab onto it, to pick
//! the edge for the arrow keys.
//!
//! Transform box: around the selected surfaces that can move, a dashed box (canvas only, never
//! on the projectors) with 8 handles and a rotate handle above the top side. Corners scale
//! (Shift keeps the aspect, Alt scales from the centre), sides scale one axis, the rotate
//! handle turns the selection about its centre (Shift: 15° steps). Every drag is one undo step
//! and is recomputed from where it started, so nothing drifts.

use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Stroke};
use glam::Vec2;
use lumencast_core::Shape;

use crate::canvas::{Canvas, Drag, Frame};
use crate::guides::selection_bounds;
use crate::state::EditorState;
use crate::theme::*;
use crate::transform::{self, BoxHandle};
use crate::widgets::dashed_rect;

/// Hit radius of an edge's middle handle (smaller than a corner's, which wins when they meet).
pub(crate) const EDGE_GRAB_RADIUS: f32 = 12.0;
/// The transform box sits this far outside the selection, so its handles never cover a corner.
pub(crate) const BOX_PAD: f32 = 22.0;
const BOX_HANDLE: f32 = 4.5;
const BOX_GRAB_RADIUS: f32 = 10.0;
/// The rotate handle: this far above the top side.
const ROTATE_OFFSET: f32 = 28.0;

/// The projector's size in pixels, for the math done in pixels.
fn raster_size(st: &EditorState) -> Vec2 {
    Vec2::new(st.current().width as f32, st.current().height as f32)
}

impl Canvas {
    /// The edge handle of the edit surface under `pos`, if any.
    pub(crate) fn edge_at(frame: &Frame, st: &EditorState, pos: Pos2) -> Option<(u32, usize)> {
        let id = st.edit_surface()?;
        let pts = st.project.surface(id)?.shape.points();
        let n = pts.len();
        (0..n)
            .map(|i| (i, frame.to_screen((pts[i] + pts[(i + 1) % n]) / 2.0).distance(pos)))
            .filter(|(_, d)| *d <= EDGE_GRAB_RADIUS)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| (id, i))
    }

    /// The transform box on screen (around the movable selection), if it shows.
    pub(crate) fn box_rect(frame: &Frame, st: &EditorState) -> Option<Rect> {
        let (lo, hi) = selection_bounds(st)?;
        Some(Rect::from_two_pos(frame.to_screen(lo), frame.to_screen(hi)).expand(BOX_PAD))
    }

    /// Where each transform box handle is drawn on screen.
    fn box_handles(r: Rect) -> impl Iterator<Item = (BoxHandle, Pos2)> {
        let (lo, hi) = (Vec2::new(r.left(), r.top()), Vec2::new(r.right(), r.bottom()));
        let p = |v: Vec2| Pos2::new(v.x, v.y);
        let corners = (0..4).map(move |i| (BoxHandle::Corner(i), p(transform::corner(lo, hi, i))));
        let sides = (0..4).map(move |i| (BoxHandle::Side(i), p(transform::side(lo, hi, i))));
        let rotate = std::iter::once((BoxHandle::Rotate, Pos2::new(r.center().x, r.top() - ROTATE_OFFSET)));
        corners.chain(sides).chain(rotate)
    }

    /// The transform box handle under `pos`, if any.
    pub(crate) fn box_handle_at(frame: &Frame, st: &EditorState, pos: Pos2) -> Option<BoxHandle> {
        let r = Self::box_rect(frame, st)?;
        Self::box_handles(r)
            .map(|(h, at)| (h, at.distance(pos)))
            .filter(|(_, d)| *d <= BOX_GRAB_RADIUS)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(h, _)| h)
    }

    /// Starts dragging an edge: picks it and remembers where it was.
    pub(crate) fn start_edge_drag(&mut self, st: &mut EditorState, id: u32, edge: usize, grab: Vec2) {
        let Some(pts) = st.project.surface(id).map(|s| s.shape.points().to_vec()) else { return };
        st.checkpoint();
        st.selection.select_edge(edge, pts.len());
        let start = (pts[edge], pts[(edge + 1) % pts.len()]);
        self.drag = Some(Drag::Edge { id, edge, grab, start });
    }

    /// Starts a transform box drag over every movable selected surface.
    pub(crate) fn start_transform(&mut self, st: &mut EditorState, handle: BoxHandle, grab: Vec2) {
        let Some((lo, hi)) = selection_bounds(st) else { return };
        st.checkpoint();
        st.selection.clear_points();
        let start: Vec<(u32, Shape)> =
            st.movable().into_iter().filter_map(|id| Some((id, st.project.surface(id)?.shape.clone()))).collect();
        self.drag = Some(Drag::Transform { handle, grab, lo, hi, start });
    }

    /// Follows an edge or transform drag to the mouse at `n` (0..1). Returns false for other drags.
    pub(crate) fn drag_handles(&mut self, st: &mut EditorState, n: Vec2, shift: bool, alt: bool) -> bool {
        let size = raster_size(st);
        match &self.drag {
            Some(Drag::Edge { id, edge, grab, start }) => {
                let (a, b) = transform::edge_moved(start.0, start.1, n - *grab, shift, size);
                if let Some(s) = st.project.surface_mut(*id) {
                    let pts = s.shape.points_mut();
                    let len = pts.len();
                    pts[*edge] = a;
                    pts[(*edge + 1) % len] = b;
                }
                true
            }
            Some(Drag::Transform { handle, grab, lo, hi, start }) => {
                let centre = (*lo + *hi) / 2.0;
                let map: Box<dyn Fn(Vec2) -> Vec2> = match handle {
                    BoxHandle::Rotate => {
                        let angle = transform::rotation(centre, *grab, n, shift, size);
                        Box::new(move |p| transform::rotate(p, centre, angle, size))
                    }
                    h => {
                        let s = transform::scale(*h, *lo, *hi, n - *grab, shift, alt, size);
                        Box::new(move |p| s.apply(p))
                    }
                };
                for (id, shape) in start {
                    if let Some(s) = st.project.surface_mut(*id) {
                        let mut next = shape.clone();
                        next.points_mut().iter_mut().for_each(|p| *p = map(*p));
                        s.shape = next;
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// The cursor over an edge or transform handle (resize along its direction, rotate), if any.
    pub(crate) fn handle_cursor(&self, frame: &Frame, st: &EditorState, pos: Pos2) -> Option<CursorIcon> {
        let dragging = match &self.drag {
            Some(Drag::Edge { id, edge, .. }) => Some(Ok((*id, *edge))),
            Some(Drag::Transform { handle, .. }) => Some(Err(*handle)),
            _ => None,
        };
        let hit = dragging.or_else(|| {
            Self::edge_at(frame, st, pos).map(Ok).or_else(|| Self::box_handle_at(frame, st, pos).map(Err))
        })?;
        Some(match hit {
            Ok((id, edge)) => {
                let pts = st.project.surface(id)?.shape.points();
                let (a, b) = (frame.to_screen(pts[edge]), frame.to_screen(pts[(edge + 1) % pts.len()]));
                resize_cursor((b - a).rot90())
            }
            Err(BoxHandle::Corner(i)) => [CursorIcon::ResizeNwSe, CursorIcon::ResizeNeSw][i % 2],
            Err(BoxHandle::Side(i)) => [CursorIcon::ResizeVertical, CursorIcon::ResizeHorizontal][i % 2],
            // There is no rotate cursor on every platform: the canvas paints one instead.
            Err(BoxHandle::Rotate) => CursorIcon::None,
        })
    }

    /// Paints the edge handles of the edit surface (the hovered or picked edge highlighted).
    pub(crate) fn paint_edge_handles(&self, painter: &egui::Painter, frame: &Frame, st: &EditorState) {
        let Some(s) = st.edit_surface().and_then(|id| st.project.surface(id)) else { return };
        let pts = s.shape.points();
        let n = pts.len();
        let hot = match &self.drag {
            Some(Drag::Edge { edge, .. }) => Some(*edge),
            _ => self.hover_edge.map(|(_, e)| e).or(st.picked_edge()),
        };
        for i in 0..n {
            let (a, b) = (frame.to_screen(pts[i]), frame.to_screen(pts[(i + 1) % n]));
            let mid = a + (b - a) / 2.0;
            if hot == Some(i) {
                painter.line_segment([a, b], Stroke::new(STROKE_HANDLE + 2.0, OUTLINE_HALO));
                painter.line_segment([a, b], Stroke::new(STROKE_HANDLE, OUTLINE));
            }
            let r = if hot == Some(i) { 6.0 } else { 4.5 };
            painter.circle_filled(mid, r + 1.5, OUTLINE_HALO);
            painter.circle_filled(mid, r, if hot == Some(i) { ACCENT } else { OUTLINE });
        }
    }

    /// Paints the transform box (dashed, with its handles), unless a point or edge is dragged.
    pub(crate) fn paint_transform_box(
        &self,
        painter: &egui::Painter,
        frame: &Frame,
        st: &EditorState,
        hover: Option<Pos2>,
    ) {
        if matches!(self.drag, Some(Drag::Points { .. } | Drag::Edge { .. } | Drag::Marquee { .. })) {
            return;
        }
        let Some(r) = Self::box_rect(frame, st) else { return };
        dashed_rect(painter, r.expand(1.0), OUTLINE_HALO);
        dashed_rect(painter, r, ACCENT);
        let top = Pos2::new(r.center().x, r.top());
        let rotate = Pos2::new(r.center().x, r.top() - ROTATE_OFFSET);
        painter.line_segment([top, rotate], Stroke::new(STROKE_HAIRLINE, ACCENT));
        for (h, at) in Self::box_handles(r) {
            let hot = hover.is_some_and(|p| p.distance(at) <= BOX_GRAB_RADIUS)
                || matches!(&self.drag, Some(Drag::Transform { handle, .. }) if *handle == h);
            let fill = if hot { ACCENT } else { OUTLINE };
            match h {
                BoxHandle::Rotate => {
                    painter.circle(at, BOX_HANDLE + 1.5, fill, Stroke::new(1.5, OUTLINE_HALO));
                }
                _ => {
                    let sq = Rect::from_center_size(at, egui::Vec2::splat(BOX_HANDLE * 2.0));
                    painter.rect(sq, 1, fill, Stroke::new(1.5, OUTLINE_HALO), egui::StrokeKind::Outside);
                }
            }
        }
        // The rotate cursor (the system one is hidden over the rotate handle).
        let rotating = matches!(&self.drag, Some(Drag::Transform { handle: BoxHandle::Rotate, .. }));
        if let Some(p) = hover.filter(|p| rotating || p.distance(rotate) <= BOX_GRAB_RADIUS) {
            let font = egui::FontId::proportional(18.0);
            painter.text(
                p + egui::vec2(1.0, 1.0),
                egui::Align2::CENTER_CENTER,
                crate::icons::REDO,
                font.clone(),
                Color32::BLACK,
            );
            painter.text(p, egui::Align2::CENTER_CENTER, crate::icons::REDO, font, OUTLINE);
        }
    }
}

/// The resize cursor closest to the direction `d` (on screen).
fn resize_cursor(d: egui::Vec2) -> CursorIcon {
    let angle = d.y.atan2(d.x).to_degrees().rem_euclid(180.0);
    match angle {
        a if !(22.5..157.5).contains(&a) => CursorIcon::ResizeHorizontal,
        a if a < 67.5 => CursorIcon::ResizeNwSe,
        a if a < 112.5 => CursorIcon::ResizeVertical,
        _ => CursorIcon::ResizeNeSw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_cursors_follow_the_edge_normal() {
        assert_eq!(resize_cursor(egui::vec2(1.0, 0.0)), CursorIcon::ResizeHorizontal);
        assert_eq!(resize_cursor(egui::vec2(0.0, -1.0)), CursorIcon::ResizeVertical);
        assert_eq!(resize_cursor(egui::vec2(1.0, 1.0)), CursorIcon::ResizeNwSe, "down-right on screen");
        assert_eq!(resize_cursor(egui::vec2(1.0, -1.0)), CursorIcon::ResizeNeSw);
    }
}
