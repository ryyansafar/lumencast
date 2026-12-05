//! The stage: the projector raster in Map view (with the empty state, Identify and the blackout
//! veil), the 3D room in Room view, dropped files, and the projector output windows.

use eframe::egui::{self, Align2, Pos2, Rect, UiBuilder, Vec2};
use lumencast_core::OutputTarget;

use crate::app::App;
use crate::canvas::{self, Look};
use crate::dropfiles;
use crate::menus::{self, MenuTarget};
use crate::output::{OutputEvent, ShowOptions};
use crate::state::{Tool, View};
use crate::testcard::{self, Card};
use crate::theme::*;
use crate::widgets;

/// Really leaving a projector is a normal edit: undoable and saved like choosing the target
/// in the chip. The first Esc never reaches this; it only leaves fullscreen at runtime.
fn leave_projector(st: &mut crate::state::EditorState, id: u32) {
    if st.project.projector(id).is_some_and(|p| p.target != OutputTarget::Virtual) {
        st.checkpoint();
        if let Some(p) = st.project.projector_mut(id) {
            p.target = OutputTarget::Virtual;
            st.status = format!("{}: projector window closed, showing a preview window instead.", p.name);
        }
    }
}

impl App {
    fn identifying(&self, projector: u32) -> bool {
        self.ui.identify.get(&projector).is_some_and(|until| self.now < *until)
    }

    /// The test card a projector's output shows: during Identify, and while it has no surfaces
    /// (so the edges of the throw can be found). Never while it is blacked out.
    pub fn output_card(&self, projector: u32) -> Option<Card> {
        let p = self.st.project.projector(projector)?;
        if self.st.blacked_out(p) || !(self.identifying(projector) || p.surfaces.is_empty()) {
            return None;
        }
        Some(Card::for_projector(p, self.engine.frame()))
    }

    pub fn stage(&mut self, ui: &mut egui::Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 0, BG_0);
        self.raster = None;
        ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| match self.st.view {
            View::Room => {
                self.canvas.forget_pointer();
                self.room_view(ui)
            }
            _ => self.map_stage(ui, rect),
        });
    }

    fn map_stage(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let pid = self.st.projector;
        // The canvas draws its own handles, so it shows the image without the projector guides.
        let key = if self.engine.has_guides(pid) { "clean" } else { "output" };
        let Some(out) = self.engine.clean_output(pid) else {
            ui.centered_and_justified(|ui| ui.spinner());
            return;
        };
        let aspect = out.aspect();
        let raster = canvas::raster_rect(rect, aspect);
        self.raster = Some(raster);
        let tex = self.tex.target(&self.rs, (key, pid), out);
        let p = self.st.current().clone();
        let empty = p.surfaces.is_empty();
        let card = Card::for_projector(&p, self.engine.frame());
        let identify = self.identifying(pid);
        let gain = if identify { Some(1.0) } else { empty.then_some(testcard::EMPTY_GAIN) };
        let blackout = self.st.blacked_out(&p);
        let look = Look {
            live: self.out.is_live(&p),
            blackout,
            card: gain.filter(|_| !blackout).map(|g| (&card, g, identify)),
            fx: &self.fx,
            now: self.now,
            people_mask: self.pmask.preview_texture(ui.ctx(), pid),
        };
        let resp = self.canvas.show(ui, &mut self.st, tex, aspect, &look);
        let target = self.canvas.menu_target().filter(|_| !self.canvas.is_drawing());
        self.context_menu(&resp, target);
        if empty && !blackout && !identify && self.st.tool == Tool::Select {
            self.empty_block(ui, raster);
        }
    }

    /// The right-click menu of the canvas or the Room view, for what was under the mouse.
    pub(crate) fn context_menu(&mut self, resp: &egui::Response, target: Option<MenuTarget>) {
        let Some(target) = target else { return };
        let shown = egui::Popup::context_menu(resp).show(|ui| menus::items_for(ui, &self.st, target));
        if let Some(action) = shown.and_then(|r| r.inner) {
            self.run_action(&resp.ctx, action);
        }
    }

    /// The empty-projector block on the raster (§4.7).
    fn empty_block(&mut self, ui: &mut egui::Ui, raster: Rect) {
        let c = raster.center();
        let block = Rect::from_center_size(c, Vec2::new(raster.width().min(520.0), 172.0));
        let p = ui.painter();
        p.rect_filled(block, RADIUS_CHIP, BG_0.gamma_multiply(0.92));
        p.text(Pos2::new(c.x, block.top() + 24.0), Align2::CENTER_TOP, "Draw your first surface", title(), TEXT_1);
        let line = "Drag a rectangle around the wall or object you want to light.";
        p.text(Pos2::new(c.x, block.top() + 68.0), Align2::CENTER_TOP, line, body(), TEXT_2);
        let row = Rect::from_center_size(Pos2::new(c.x, block.bottom() - 40.0), Vec2::new(300.0, CONTROL_H));
        ui.scope_builder(
            UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                if widgets::primary_button(ui, Vec2::new(140.0, CONTROL_H), "Rectangle  R").clicked() {
                    self.st.tool = Tool::Rect;
                }
                if widgets::ghost_button(ui, "Draw shape  P", TEXT_1).clicked() {
                    self.st.tool = Tool::Pen;
                }
            },
        );
    }

    fn room_view(&mut self, ui: &mut egui::Ui) {
        // Render the room at no more than 1.5x to keep the frame rate up on Retina screens.
        let rect = ui.available_rect_before_wrap();
        let scale = ui.ctx().pixels_per_point().min(1.5);
        let size = [(rect.width() * scale) as u32, (rect.height() * scale) as u32];
        self.engine.playground.target.resize(&self.rs.device, size);
        self.engine.playground.selected_projector = Some(self.st.projector);
        let tex = self.tex.target(&self.rs, ("room", 0), &self.engine.playground.target);
        self.room.picking = self.space.wants_room_pick();
        let people = (self.people.frame(), self.people.crowd.as_slice());
        let resp = self.room.show(ui, &mut self.st, &mut self.engine.playground, tex, people);
        if let Some(pick) = self.room.picked.take() {
            self.space_room_pick(pick);
        }
        self.space_room_overlay(ui, rect);
        let target = self.room.menu_target();
        self.context_menu(&resp, target);
        if self.st.blackout {
            let p = ui.painter();
            p.text(rect.center(), Align2::CENTER_CENTER, "BLACKOUT", display(), DANGER);
        }
    }

    /// Highlights where dragged files would land and applies dropped ones (not in Show).
    pub fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let (hovering, dropped) = ctx.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.clone()));
        if !hovering && dropped.is_empty() {
            return;
        }
        if self.st.locked() {
            if !dropped.is_empty() {
                self.st.status = crate::topbar::LOCKED_REASON.into();
            }
            return;
        }
        let raster = self.raster.filter(|_| self.st.view == View::Map);
        let target = dropfiles::target(&self.st, raster, dropfiles::drag_pointer(ctx));
        if let (true, Some(raster)) = (hovering, raster) {
            dropfiles::paint_hint(ctx, &self.st, raster, target, ACCENT);
        }
        if let Some(file) = dropfiles::pick(dropped.iter().map(|f| f.path())) {
            self.st.status = dropfiles::apply(&mut self.st, file, target);
        }
    }

    /// Shows the projector output windows and handles what happened in them.
    pub fn show_outputs(&mut self, ctx: &egui::Context) {
        if !self.output_windows {
            return;
        }
        let mut textures = Vec::new();
        for p in &self.st.project.projectors {
            if let Some(out) = self.engine.output(p.id) {
                textures.push((p.id, self.tex.target(&self.rs, ("output", p.id), out), out.aspect()));
            }
        }
        let lookup = |id: u32| textures.iter().find(|t| t.0 == id).map(|t| (t.1, t.2));
        let cards: std::collections::HashMap<u32, Card> =
            self.st.project.projectors.iter().filter_map(|p| Some((p.id, self.output_card(p.id)?))).collect();
        let cards = |id: u32| cards.get(&id).cloned();
        let opts = ShowOptions { locked: self.st.locked(), card: &cards };
        let projectors = self.st.project.projectors.clone();
        let events = self.out.show(ctx, &projectors, lookup, &opts);
        for event in events {
            match event {
                OutputEvent::ToggleBlackout => self.toggle_blackout(),
                OutputEvent::UnlockKey => self.unlock_key_press(),
                OutputEvent::UnlockKeyDown => self.show.window_key_down = true,
                OutputEvent::LeftFullscreen(id) => {
                    if let Some(p) = self.st.project.projector(id) {
                        self.ui.toasts.push(crate::toasts::Toast::info(format!(
                            "{} left fullscreen — press F on it or click the chip to go back",
                            p.name
                        )));
                    }
                }
                OutputEvent::LeftProjector(id) => leave_projector(&mut self.st, id),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_a_projector_is_an_undoable_project_edit() {
        let mut st = crate::state::EditorState::new(lumencast_core::Project::default(), None);
        let id = st.project.projectors[0].id;
        st.project.projectors[0].target = OutputTarget::Display { name: "EPSON PJ".into() };
        leave_projector(&mut st, id);
        assert_eq!(st.project.projectors[0].target, OutputTarget::Virtual);
        assert!(st.dirty);
        st.undo();
        assert_eq!(st.project.projectors[0].target, OutputTarget::Display { name: "EPSON PJ".into() });
    }
}
