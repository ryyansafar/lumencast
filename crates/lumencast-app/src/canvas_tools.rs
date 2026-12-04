//! The drawing tools of the canvas: Rectangle (drag from corner to corner) and Draw shape
//! (click points; click the first point, double-click or Enter to finish, Backspace removes
//! the last point, Esc cancels; the keys come from the action registry).

use eframe::egui::{self, CursorIcon};
use glam::Vec2;
use lumencast_core::clamp_point;

use crate::canvas::{Canvas, Drag, Frame, CLOSE_RADIUS};
use crate::state::{EditorState, Tool};

impl Canvas {
    pub(crate) fn rect_tool(&mut self, resp: &egui::Response, frame: &Frame, st: &mut EditorState) {
        resp.ctx.set_cursor_icon(CursorIcon::Crosshair);
        if resp.drag_started() {
            if let Some(pos) = resp.interact_pointer_pos() {
                self.drag = Some(Drag::NewRect { start: clamp_point(frame.to_norm(pos)) });
            }
        }
        if resp.drag_stopped() {
            if let (Some(Drag::NewRect { start }), Some(pos)) = (self.drag.take(), resp.interact_pointer_pos()) {
                let end = clamp_point(frame.to_norm(pos));
                let (lo, hi) = (start.min(end), start.max(end));
                if (hi - lo).min_element() > 0.01 {
                    st.checkpoint();
                    let corners = [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)];
                    if let Ok(id) = st.project.add_quad(st.projector, "", corners) {
                        st.selection.select_only(id);
                        st.status = format!("Added S{id}. Drag its corners to fit.");
                    }
                    st.tool = Tool::Select;
                }
            }
        }
    }

    pub(crate) fn pen_tool(&mut self, ui: &egui::Ui, resp: &egui::Response, frame: &Frame, st: &mut EditorState) {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        // Enter, Backspace and Esc come through the action registry (PenFinish, PenUndo,
        // PenCancel), so keys typed into a text field are never drawing commands.
        if resp.double_clicked() {
            // The second click of a double-click already added a duplicate point.
            if self.pen.len() >= 2 {
                self.pen.pop();
            }
            self.finish_pen(st);
        } else if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let near_first = self.pen.first().is_some_and(|f| frame.to_screen(*f).distance(pos) < CLOSE_RADIUS);
                if near_first && self.pen.len() >= 3 {
                    self.finish_pen(st);
                } else {
                    self.pen.push(clamp_point(frame.to_norm(pos)));
                }
            }
        }
    }

    /// Enter, a click on the first point or a double-click: the pen's points become a surface
    /// (with at least three of them), a mask with the Mask tool.
    pub(crate) fn finish_pen(&mut self, st: &mut EditorState) {
        if self.pen.len() < 3 {
            return;
        }
        let mask = st.tool == Tool::Mask;
        st.checkpoint();
        if let Ok(id) = st.project.add_polygon(st.projector, "", std::mem::take(&mut self.pen)) {
            if let Some(s) = st.project.surface_mut(id) {
                s.name = format!("Shape {id}");
            }
            st.selection.select_only(id);
            st.tool = Tool::Select;
            st.status = format!("Added S{id}. Drag points to refine it.");
            if mask {
                crate::canvas::mask::made_a_mask(st, id);
            }
        }
    }
}
