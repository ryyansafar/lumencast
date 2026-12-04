//! The 2D canvas: shows the projector image and lets you draw and drag surfaces on it.

use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Sense, Stroke};
use glam::Vec2;
use lumencast_core::{clamp_point, Shape};
use lumencast_render::guides;

use crate::guides::Pointer;
use crate::hint::crosses_itself;
use crate::state::{EditorState, Tool};
use crate::testcard::{self, Card};
use crate::textures::{fit_rect, uv01};
use crate::theme::{self, *};
use crate::widgets::pill_label;

mod mask;

/// Handle ring radius (22 px diameter), on hover 26 px.
const HANDLE_RADIUS: f32 = 11.0;
const HANDLE_HOVER_RADIUS: f32 = 13.0;
/// Hit radius of a handle (32 px target).
const GRAB_RADIUS: f32 = 16.0;
/// The pen's "close the shape" ring (28 px) appears within 14 px of the first point.
const CLOSE_RADIUS: f32 = 14.0;

enum Drag {
    Point { id: u32, index: usize },
    Move { id: u32, last: Vec2 },
    NewRect { start: Vec2 },
}

#[derive(Default)]
pub struct Canvas {
    pen: Vec<Vec2>,
    drag: Option<Drag>,
    /// The corner dragged or nudged last, for the hint row's readout.
    corner: usize,
    /// The selected surface's point under the mouse this frame (the same hit test that grabs it).
    hover_handle: Option<(u32, usize)>,
    /// The mouse over the stage this frame, in 0..1 output coordinates.
    cursor: Option<Vec2>,
}

/// How the raster should look this frame, decided by the app.
pub struct Look<'a> {
    /// The projector is fullscreen on its display (green raster border).
    pub live: bool,
    pub blackout: bool,
    /// A test card over the raster, its brightness and whether it carries its labels
    /// (Identify, or an empty projector).
    pub card: Option<(&'a Card, f32, bool)>,
}

struct Frame {
    rect: Rect,
}

impl Frame {
    fn to_screen(&self, p: Vec2) -> Pos2 {
        self.rect.min + egui::vec2(p.x * self.rect.width(), p.y * self.rect.height())
    }

    fn to_norm(&self, p: Pos2) -> Vec2 {
        let d = p - self.rect.min;
        Vec2::new(d.x / self.rect.width(), d.y / self.rect.height())
    }
}

/// Where the projector image sits inside the stage `avail` (also used to hit-test drops).
pub fn raster_rect(avail: Rect, aspect: f32) -> Rect {
    fit_rect(avail.shrink(STAGE_PADDING), aspect)
}

impl Canvas {
    pub fn is_drawing(&self) -> bool {
        !self.pen.is_empty()
    }

    pub fn pen_points(&self) -> usize {
        self.pen.len()
    }

    pub fn last_corner(&self) -> usize {
        self.corner
    }

    pub fn set_corner(&mut self, index: usize) {
        self.corner = index;
    }

    /// Forgets the mouse and any drag (the canvas is not on screen).
    pub fn forget_pointer(&mut self) {
        self.drag = None;
        self.hover_handle = None;
        self.cursor = None;
    }

    /// What the mouse is doing on the canvas this frame, for the projector guides.
    pub fn pointer(&self) -> Pointer<'_> {
        let mut p = Pointer { hover: self.hover_handle, cursor: self.cursor, pen: &self.pen, ..Pointer::default() };
        match &self.drag {
            Some(Drag::Point { id, index }) => p.dragging = Some((*id, *index)),
            Some(Drag::Move { id, .. }) => p.moving = Some(*id),
            Some(Drag::NewRect { start }) => p.new_rect = self.cursor.map(|c| (*start, clamp_point(c))),
            None => {}
        }
        p
    }

    pub fn show(&mut self, ui: &mut egui::Ui, st: &mut EditorState, output: egui::TextureId, aspect: f32, look: &Look) {
        let avail = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(avail, Sense::click_and_drag());
        let frame = Frame { rect: raster_rect(avail, aspect) };
        let hover = resp.hover_pos();
        self.cursor = hover.map(|p| frame.to_norm(p));
        self.hover_handle = hover
            .filter(|_| st.tool == Tool::Select && self.drag.is_none())
            .and_then(|p| Self::handle_at(&frame, st, p));
        let painter = ui.painter_at(avail);
        painter.rect_filled(frame.rect, RADIUS_RASTER, RASTER);
        painter.image(output, frame.rect, uv01(), Color32::WHITE);
        if let Some((card, gain, labels)) = look.card {
            testcard::paint(&painter, frame.rect, card, gain, labels);
        }
        if look.blackout {
            painter.rect_filled(frame.rect, 0, Color32::from_black_alpha(178));
            painter.text(frame.rect.center(), egui::Align2::CENTER_CENTER, "BLACKOUT", theme::display(), DANGER);
        }
        let border = if look.live { LIVE } else { LINE_STRONG };
        painter.rect_stroke(frame.rect, RADIUS_RASTER, Stroke::new(STROKE_HAIRLINE, border), egui::StrokeKind::Outside);

        if !matches!(st.tool, Tool::Pen | Tool::Mask) && !self.pen.is_empty() {
            self.pen.clear();
        }
        match st.tool {
            Tool::Select => self.select_tool(ui, &resp, &frame, st),
            Tool::Rect => self.rect_tool(&resp, &frame, st),
            Tool::Pen => self.pen_tool(ui, &resp, &frame, st),
            Tool::Mask => self.mask_tool(ui, &resp, &frame, st),
        }
        self.paint_surfaces(&painter, &frame, st, resp.hover_pos());
        self.paint_previews(&painter, &frame, &resp);
    }

    fn handle_at(frame: &Frame, st: &EditorState, pos: Pos2) -> Option<(u32, usize)> {
        let id = st.selected?;
        let s = st.project.surface(id)?;
        s.shape
            .points()
            .iter()
            .enumerate()
            .map(|(i, p)| (i, frame.to_screen(*p).distance(pos)))
            .filter(|(_, d)| *d <= GRAB_RADIUS)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| (id, i))
    }

    fn select_tool(&mut self, ui: &egui::Ui, resp: &egui::Response, frame: &Frame, st: &mut EditorState) {
        let hover = resp.hover_pos();
        if let Some(pos) = hover {
            let icon = if self.drag.is_some() {
                CursorIcon::Grabbing
            } else if Self::handle_at(frame, st, pos).is_some() {
                CursorIcon::Grab
            } else if st.current().hit_test(frame.to_norm(pos)).is_some() {
                CursorIcon::Move
            } else {
                CursorIcon::Default
            };
            ui.ctx().set_cursor_icon(icon);
        }

        if resp.drag_started() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if let Some((id, index)) = Self::handle_at(frame, st, pos) {
                    st.checkpoint();
                    self.drag = Some(Drag::Point { id, index });
                    self.corner = index;
                    // The arrows then fine-tune the point just dragged.
                    st.point = Some((id, index));
                } else if let Some(id) = st.current().hit_test(frame.to_norm(pos)) {
                    st.checkpoint();
                    st.selected = Some(id);
                    st.point = None;
                    self.drag = Some(Drag::Move { id, last: frame.to_norm(pos) });
                }
            }
        }
        if resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let n = frame.to_norm(pos);
                match &mut self.drag {
                    Some(Drag::Point { id, index }) => {
                        if let Some(p) = st.project.surface_mut(*id).and_then(|s| s.shape.points_mut().get_mut(*index))
                        {
                            *p = clamp_point(n);
                        }
                    }
                    Some(Drag::Move { id, last }) => {
                        let delta = n - *last;
                        *last = n;
                        if let Some(s) = st.project.surface_mut(*id) {
                            s.shape = s.shape.translated(delta);
                        }
                    }
                    _ => {}
                }
            }
        }
        if resp.drag_stopped() {
            self.drag = None;
        }
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                st.selected = st.current().hit_test(frame.to_norm(pos));
            }
        }
        let nothing_focused = ui.ctx().memory(|m| m.focused().is_none());
        if resp.hovered() || resp.has_focus() || nothing_focused {
            if let Some(index) = nudge(ui, st) {
                self.corner = index;
            }
        }
    }

    fn rect_tool(&mut self, resp: &egui::Response, frame: &Frame, st: &mut EditorState) {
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
                        st.selected = Some(id);
                        st.status = format!("Added S{id}. Drag its corners to fit.");
                    }
                    st.tool = Tool::Select;
                }
            }
        }
    }

    fn pen_tool(&mut self, ui: &egui::Ui, resp: &egui::Response, frame: &Frame, st: &mut EditorState) {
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
                st.selected = Some(id);
                st.tool = Tool::Select;
                st.status = format!("Added S{id}. Drag points to refine it.");
            }
        }
    }

    fn paint_surfaces(&self, painter: &egui::Painter, frame: &Frame, st: &EditorState, hover: Option<Pos2>) {
        let hovered = hover.and_then(|p| st.current().hit_test(frame.to_norm(p)));
        for s in &st.current().surfaces {
            let selected = st.selected == Some(s.id);
            let pts: Vec<Pos2> = s.shape.points().iter().map(|p| frame.to_screen(*p)).collect();
            if s.is_mask() {
                crate::masks::paint_mask(painter, &pts);
            }
            let folded = crosses_itself(s.shape.points());
            if selected {
                let color = if folded { WARN } else { OUTLINE };
                painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(STROKE_SELECTION + 2.0, OUTLINE_HALO)));
                painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(STROKE_SELECTION, color)));
            } else {
                let color = if folded {
                    WARN
                } else if s.enabled {
                    Color32::from_white_alpha(90)
                } else {
                    TEXT_3
                };
                painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(STROKE_HAIRLINE, color)));
            }
            if selected || hovered == Some(s.id) {
                let at = frame.to_screen(s.shape.centroid());
                pill_label(painter, at, &s.name, caption(), TEXT_2, Color32::from_black_alpha(153));
            }
            if !selected {
                continue;
            }
            let is_quad = matches!(s.shape, Shape::Quad { .. });
            let picked = st.selected_point();
            for (i, p) in pts.iter().enumerate() {
                let hot = hover.is_some_and(|h| h.distance(*p) <= GRAB_RADIUS) || picked == Some(i);
                let r = if hot { HANDLE_HOVER_RADIUS } else { HANDLE_RADIUS };
                if folded {
                    painter.circle_filled(*p, r + 6.0, WARN.gamma_multiply(0.35));
                }
                if picked == Some(i) {
                    let c = if is_quad { HANDLES[i % 4] } else { OUTLINE };
                    painter.circle_filled(*p, 4.0, OUTLINE_HALO);
                    painter.circle_filled(*p, 3.0, c);
                }
                if is_quad {
                    let c = HANDLES[i % 4];
                    painter.circle_stroke(*p, r, Stroke::new(STROKE_HANDLE + 2.0, OUTLINE_HALO));
                    painter.circle_stroke(*p, r, Stroke::new(STROKE_HANDLE, c));
                } else {
                    painter.circle_stroke(*p, r, Stroke::new(STROKE_HANDLE + 2.0, OUTLINE_HALO));
                    painter.circle_stroke(*p, r, Stroke::new(STROKE_HANDLE, OUTLINE));
                    if i == 0 {
                        painter.circle_filled(*p, 4.0, OUTLINE);
                    }
                    let at = *p + egui::vec2(r + 6.0, -r - 2.0);
                    pill_label(painter, at, &format!("{}", i + 1), mono(), OUTLINE, Color32::from_black_alpha(153));
                }
            }
        }
    }

    fn paint_previews(&self, painter: &egui::Painter, frame: &Frame, resp: &egui::Response) {
        let stroke = Stroke::new(STROKE_SELECTION, OUTLINE);
        if let (Some(Drag::NewRect { start }), Some(pos)) = (&self.drag, resp.interact_pointer_pos()) {
            let r = Rect::from_two_pos(frame.to_screen(*start), pos);
            painter.rect_stroke(r, 0.0, Stroke::new(STROKE_SELECTION + 2.0, OUTLINE_HALO), egui::StrokeKind::Middle);
            painter.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Middle);
        }
        if !self.pen.is_empty() {
            let mut pts: Vec<Pos2> = self.pen.iter().map(|p| frame.to_screen(*p)).collect();
            for (i, p) in pts.iter().enumerate() {
                painter.circle_stroke(*p, 6.0, Stroke::new(2.0, OUTLINE));
                if i == 0 {
                    painter.circle_filled(*p, 3.0, OUTLINE);
                }
            }
            let first = pts[0];
            if let Some(h) = resp.hover_pos() {
                if h.distance(first) < CLOSE_RADIUS && pts.len() >= 3 {
                    painter.circle_stroke(first, CLOSE_RADIUS, Stroke::new(STROKE_SELECTION, OUTLINE));
                }
                pts.push(h);
            }
            painter.add(egui::Shape::line(pts, stroke));
        }
    }
}

/// Arrow keys move the point picked with Tab (or else the whole selected surface) by exactly one
/// projector pixel (Shift: ten). Returns the index of the point that moved.
fn nudge(ui: &egui::Ui, st: &mut EditorState) -> Option<usize> {
    if ui.ctx().egui_wants_keyboard_input() {
        return None;
    }
    // Each press counts with its own Shift state (and key repeats count too).
    let (dx, dy) = ui.input(|i| {
        i.events.iter().fold((0.0, 0.0), |(x, y), e| match e {
            egui::Event::Key { key, pressed: true, modifiers, .. } => {
                let px = if modifiers.shift { 10.0 } else { 1.0 };
                match key {
                    egui::Key::ArrowRight => (x + px, y),
                    egui::Key::ArrowLeft => (x - px, y),
                    egui::Key::ArrowDown => (x, y + px),
                    egui::Key::ArrowUp => (x, y - px),
                    _ => (x, y),
                }
            }
            _ => (x, y),
        })
    });
    if dx == 0.0 && dy == 0.0 {
        return None;
    }
    nudge_by(st, dx, dy)
}

/// Moves the picked point (or the whole selected surface) by `dx`, `dy` projector pixels as one
/// undo step. Returns the index of the point that moved.
pub fn nudge_by(st: &mut EditorState, dx: f32, dy: f32) -> Option<usize> {
    let id = st.selected?;
    let point = st.selected_point();
    let size = [st.current().width, st.current().height];
    let delta = guides::pixels_to_norm(dx, dy, size);
    st.checkpoint();
    let s = st.project.surface_mut(id)?;
    match point {
        Some(i) => {
            let p = s.shape.points_mut().get_mut(i)?;
            *p = clamp_point(*p + delta);
        }
        None => s.shape = s.shape.translated(delta),
    }
    point
}
