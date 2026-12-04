//! The Mask tool: drag out a rectangle or click points round an object, like Rectangle and
//! Draw shape, and the new surface becomes a mask (pure black over everything on its
//! projector), so the object in front of the wall gets no light.

use eframe::egui;
use lumencast_core::Role;

use super::{Canvas, Drag, Frame};
use crate::state::EditorState;

impl Canvas {
    pub(super) fn mask_tool(&mut self, ui: &egui::Ui, resp: &egui::Response, frame: &Frame, st: &mut EditorState) {
        let before = st.project.next_surface_id;
        // A drag draws a rectangle; clicks place the points of any outline.
        if self.pen.is_empty() {
            self.rect_tool(resp, frame, st);
        }
        if !matches!(self.drag, Some(Drag::NewRect { .. })) {
            self.pen_tool(ui, resp, frame, st);
        }
        // The new surface was added in the same undo step: make it a mask.
        if st.project.next_surface_id != before {
            if let Some(id) = st.selection.primary() {
                made_a_mask(st, id);
            }
        }
    }
}

/// Turns the surface the Mask tool just added into a mask (in the same undo step). Also called
/// by `Canvas::finish_pen`, since Enter finishes the outline through the action registry,
/// outside [`Canvas::mask_tool`].
pub(crate) fn made_a_mask(st: &mut EditorState, id: u32) {
    if let Some(s) = st.project.surface_mut(id) {
        s.role = Role::Mask;
        s.name = format!("Mask {}", s.id);
        st.status = format!("Added mask S{}. It stays black over everything on this projector.", s.id);
    }
}
