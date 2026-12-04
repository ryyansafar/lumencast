//! The drawing tools of the canvas: Rectangle (drag from corner to corner) and Draw shape
//! (click points; click the first point, double-click or Enter to finish, Backspace removes
//! the last point, Esc cancels).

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
        // Keys typed into a text field (renaming, the console) are not drawing commands.
        let typing = ui.ctx().egui_wants_keyboard_input();
        let (enter, esc, back) = ui.input(|i| {
            (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::Backspace))
        });
        let (enter, esc, back) = (enter && !typing, esc && !typing, back && !typing);
        if esc {
            self.pen.clear();
            st.status = "Drawing cancelled".into();
        }
        if back {
            self.pen.pop();
        }
        let mut finish = enter;
        if resp.double_clicked() {
            // The second click of a double-click already added a duplicate point.
            if self.pen.len() >= 2 {
                self.pen.pop();
            }
            finish = true;
        } else if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let near_first = self.pen.first().is_some_and(|f| frame.to_screen(*f).distance(pos) < CLOSE_RADIUS);
                if near_first && self.pen.len() >= 3 {
                    finish = true;
                } else {
                    self.pen.push(clamp_point(frame.to_norm(pos)));
                }
            }
        }
        if finish && self.pen.len() >= 3 {
            st.checkpoint();
            if let Ok(id) = st.project.add_polygon(st.projector, "", std::mem::take(&mut self.pen)) {
                if let Some(s) = st.project.surface_mut(id) {
                    s.name = format!("Shape {id}");
                }
                st.selection.select_only(id);
                st.tool = Tool::Select;
                st.status = format!("Added S{id}. Drag points to refine it.");
            }
        }
    }
}
