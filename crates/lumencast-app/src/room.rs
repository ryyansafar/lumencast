//! The 3D practice room view. Besides orbiting the camera you can edit directly in 3D:
//! drag a surface's points across the walls (the point follows where that projector's beam
//! hits the geometry under the mouse), click projected content to select it, click a lens to
//! select a projector, and Shift-drag a lens to move the projector around the room.

use eframe::egui::{self, Color32, CursorIcon, Pos2, Sense, Stroke};
use glam::{Vec2, Vec3};
use lumencast_core::{clamp_point, Projector, Shape};
use lumencast_render::playground::Playground;
use lumencast_render::projector_model::ProjectorModel;

use crate::state::EditorState;
use crate::textures::uv01;
use crate::theme::{ACCENT, HANDLES, OUTLINE, OUTLINE_HALO, STROKE_HANDLE, STROKE_SELECTION, TEXT_3};

const GRAB_RADIUS: f32 = 14.0;
const LENS_RADIUS: f32 = 9.0;

enum Drag {
    Orbit,
    Point { surface: u32, index: usize },
    Projector { id: u32 },
}

#[derive(Default)]
pub struct RoomEditor {
    drag: Option<Drag>,
    /// The camera stays at the Scene viewer's eye ("View from viewer") until the next orbit.
    pub from_viewer: bool,
}

struct View {
    rect: egui::Rect,
}

impl View {
    fn to_uv(&self, p: Pos2) -> Vec2 {
        let d = p - self.rect.min;
        Vec2::new(d.x / self.rect.width(), d.y / self.rect.height())
    }

    fn to_screen(&self, uv: Vec2) -> Pos2 {
        self.rect.min + egui::vec2(uv.x * self.rect.width(), uv.y * self.rect.height())
    }
}

fn model(p: &Projector) -> ProjectorModel<'_> {
    ProjectorModel { placement: &p.placement, aspect: p.aspect() }
}

impl RoomEditor {
    /// The point being dragged across the walls, for the projector guides.
    pub fn pointer(&self) -> crate::guides::Pointer<'static> {
        let dragging = match self.drag {
            Some(Drag::Point { surface, index }) => Some((surface, index)),
            _ => None,
        };
        crate::guides::Pointer { dragging, ..Default::default() }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, st: &mut EditorState, room: &mut Playground, tex: egui::TextureId) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let view = View { rect };
        let painter = ui.painter_at(rect);
        painter.image(tex, rect, uv01(), Color32::WHITE);
        let spots = crate::room_viewer::spots(&st.project, room);
        if let Some(spot) = spots.iter().flatten().next().filter(|_| self.from_viewer) {
            crate::room_viewer::look_from(room, spot);
        }
        crate::room_viewer::paint(&painter, rect, room, &spots);

        let handles = surface_handles(st, room, &view);
        let lenses = lens_markers(st, room, &view);
        self.interact(ui, &resp, st, room, &view, &handles, &lenses);

        for (pos, id) in &lenses {
            let c = if *id == st.projector { ACCENT } else { TEXT_3 };
            painter.circle(*pos, LENS_RADIUS, c.gamma_multiply(0.4), Stroke::new(2.0, c));
            let label = format!("P{id}");
            painter.text(*pos + egui::vec2(12.0, -12.0), egui::Align2::LEFT_BOTTOM, label, crate::theme::mono(), c);
        }
        if handles.len() > 1 {
            let mut ring: Vec<Pos2> = handles.iter().map(|h| h.0).collect();
            ring.push(ring[0]);
            painter.add(egui::Shape::line(ring.clone(), Stroke::new(STROKE_SELECTION + 2.0, OUTLINE_HALO)));
            painter.add(egui::Shape::line(ring, Stroke::new(STROKE_SELECTION, OUTLINE)));
        }
        for (pos, _, color) in &handles {
            painter.circle_stroke(*pos, 9.0, Stroke::new(STROKE_HANDLE + 2.0, OUTLINE_HALO));
            painter.circle_stroke(*pos, 9.0, Stroke::new(STROKE_HANDLE, *color));
        }
        self.from_viewer = crate::room_viewer::toggle(ui, rect, &spots, self.from_viewer);
    }

    #[allow(clippy::too_many_arguments)]
    fn interact(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        st: &mut EditorState,
        room: &mut Playground,
        view: &View,
        handles: &[(Pos2, usize, Color32)],
        lenses: &[(Pos2, u32)],
    ) {
        let near_handle = |pos: Pos2| handles.iter().find(|h| h.0.distance(pos) < GRAB_RADIUS).map(|h| h.1);
        let near_lens = |pos: Pos2| lenses.iter().find(|l| l.0.distance(pos) < GRAB_RADIUS).map(|l| l.1);

        if let Some(pos) = resp.hover_pos() {
            let icon = match &self.drag {
                Some(Drag::Orbit) => CursorIcon::AllScroll,
                Some(_) => CursorIcon::Grabbing,
                None if near_handle(pos).is_some() || near_lens(pos).is_some() => CursorIcon::Grab,
                None => CursorIcon::Default,
            };
            ui.ctx().set_cursor_icon(icon);
            if resp.hovered() {
                room.camera.zoom(ui.input(|i| i.smooth_scroll_delta.y));
            }
        }

        if resp.drag_started() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let shift = ui.input(|i| i.modifiers.shift);
                self.drag = Some(if let (Some(index), Some(surface)) = (near_handle(pos), st.selected) {
                    st.checkpoint();
                    Drag::Point { surface, index }
                } else if let Some(id) = near_lens(pos) {
                    st.select_projector(id);
                    if shift {
                        st.checkpoint();
                        Drag::Projector { id }
                    } else {
                        Drag::Orbit
                    }
                } else {
                    Drag::Orbit
                });
            }
        }
        if resp.dragged() {
            let pos = resp.interact_pointer_pos();
            match (&self.drag, pos) {
                (Some(Drag::Orbit), _) => {
                    let d = resp.drag_delta();
                    room.camera.orbit(d.x, d.y);
                    self.from_viewer = false;
                }
                (Some(Drag::Point { surface, index }), Some(pos)) => drag_point(st, room, view, pos, *surface, *index),
                (Some(Drag::Projector { id }), Some(pos)) => drag_projector(st, room, view, pos, *id),
                _ => {}
            }
        }
        if resp.drag_stopped() {
            self.drag = None;
        }
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if let Some(id) = near_lens(pos) {
                    // A lens click shows that projector's placement in the left panel.
                    st.select_projector(id);
                    st.selected = None;
                } else {
                    pick_surface(st, room, view, pos);
                }
            }
        }
    }
}

/// Screen positions of the selected surface's points, as they land in the room.
fn surface_handles(st: &EditorState, room: &Playground, view: &View) -> Vec<(Pos2, usize, Color32)> {
    let Some(id) = st.selected else { return Vec::new() };
    let (Some(owner), Some(surface)) =
        (st.project.owner_of(id).and_then(|o| st.project.projector(o)), st.project.surface(id))
    else {
        return Vec::new();
    };
    let is_quad = matches!(surface.shape, Shape::Quad { .. });
    surface
        .shape
        .points()
        .iter()
        .enumerate()
        .filter_map(|(i, uv)| {
            let world = room.image_point_in_room(owner, *uv)?;
            let screen = view.to_screen(room.world_to_view(world)?);
            let color = if is_quad { HANDLES[i % 4] } else { OUTLINE };
            view.rect.contains(screen).then_some((screen, i, color))
        })
        .collect()
}

fn lens_markers(st: &EditorState, room: &Playground, view: &View) -> Vec<(Pos2, u32)> {
    st.project
        .projectors
        .iter()
        .filter_map(|p| room.world_to_view(model(p).pos()).map(|uv| (view.to_screen(uv), p.id)))
        .filter(|(pos, _)| view.rect.contains(*pos))
        .collect()
}

/// Moves a surface point so its projector draws it where the mouse points in the room.
fn drag_point(st: &mut EditorState, room: &Playground, view: &View, pos: Pos2, surface: u32, index: usize) {
    let (o, d) = room.view_ray(view.to_uv(pos));
    let Some(world) = room.hit(o, d) else { return };
    let Some(owner) = st.project.owner_of(surface).and_then(|id| st.project.projector(id)) else { return };
    let Some(uv) = model(owner).world_to_image(world) else { return };
    if let Some(p) = st.project.surface_mut(surface).and_then(|s| s.shape.points_mut().get_mut(index)) {
        *p = clamp_point(uv);
    }
}

/// Slides a projector across the room at its current height.
fn drag_projector(st: &mut EditorState, room: &Playground, view: &View, pos: Pos2, id: u32) {
    let (o, d) = room.view_ray(view.to_uv(pos));
    let Some(p) = st.project.projector_mut(id) else { return };
    let height = p.placement.position[1];
    if d.y.abs() < 1e-4 {
        return;
    }
    let t = (height - o.y) / d.y;
    if t <= 0.0 {
        return;
    }
    let hit: Vec3 = o + d * t;
    p.placement.position[0] = hit.x.clamp(-6.0, 6.0);
    p.placement.position[2] = hit.z.clamp(-2.5, 8.0);
}

/// Selects the surface whose light lands under the mouse (current projector first).
fn pick_surface(st: &mut EditorState, room: &Playground, view: &View, pos: Pos2) {
    let (o, d) = room.view_ray(view.to_uv(pos));
    let Some(world) = room.hit(o, d) else { return };
    let mut order: Vec<&Projector> = st.project.projectors.iter().collect();
    order.sort_by_key(|p| p.id != st.projector);
    let found = order.iter().find_map(|p| model(p).world_to_image(world).and_then(|uv| p.hit_test(uv)));
    st.select_surface(found);
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumencast_core::Project;
    use lumencast_render::snapshot::headless_device;

    /// Dragging a handle to where a known wall point appears on screen must move the surface
    /// point to exactly that point in the projector's image.
    #[test]
    fn dragging_in_3d_moves_point_to_projector_coordinates() {
        let Ok((_i, _a, device, _q)) = headless_device() else {
            eprintln!("no GPU available; skipping");
            return;
        };
        let mut room = Playground::new(&device);
        room.target.resize(&device, [1280, 720]);
        let mut st = EditorState::new(Project::default(), None);
        let surface = st.selected.unwrap();
        let view = View { rect: egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(1280.0, 720.0)) };

        let target_uv = Vec2::new(0.3, 0.4);
        let projector = st.current().clone();
        let world = room.image_point_in_room(&projector, target_uv).expect("beam hits the room");
        let screen = view.to_screen(room.world_to_view(world).expect("visible from camera"));

        drag_point(&mut st, &room, &view, screen, surface, 0);
        let moved = st.project.surface(surface).unwrap().shape.points()[0];
        assert!((moved - target_uv).length() < 2e-3, "expected {target_uv}, got {moved}");
    }

    #[test]
    fn clicking_projected_content_selects_it() {
        let Ok((_i, _a, device, _q)) = headless_device() else { return };
        let mut room = Playground::new(&device);
        room.target.resize(&device, [1280, 720]);
        let mut st = EditorState::new(Project::default(), None);
        let surface = st.selected.unwrap();
        st.selected = None;
        let view = View { rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0)) };
        let projector = st.current().clone();
        let world = room.image_point_in_room(&projector, Vec2::splat(0.5)).unwrap();
        let screen = view.to_screen(room.world_to_view(world).unwrap());
        pick_surface(&mut st, &room, &view, screen);
        assert_eq!(st.selected, Some(surface));
    }

    #[test]
    fn shift_dragging_moves_projector_on_its_height_plane() {
        let Ok((_i, _a, device, _q)) = headless_device() else { return };
        let mut room = Playground::new(&device);
        room.target.resize(&device, [1280, 720]);
        let mut st = EditorState::new(Project::default(), None);
        let id = st.projector;
        let view = View { rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0)) };
        let goal = Vec3::new(1.0, st.current().placement.position[1], 1.5);
        let screen = view.to_screen(room.world_to_view(goal).unwrap());
        drag_projector(&mut st, &room, &view, screen, id);
        let p = st.current().placement.position;
        assert!((p[0] - 1.0).abs() < 1e-2 && (p[2] - 1.5).abs() < 1e-2, "{p:?}");
    }
}
