//! The 2D canvas: shows the projector image and lets you draw, select and drag surfaces on it.
//!
//! Adjust tool, like a vector editor: click a surface to select only it; Shift- or
//! Cmd/Ctrl-click adds or removes it; click empty raster to select nothing; drag on empty raster
//! for a marquee (it picks surfaces whose outline it touches, Alt: only those fully inside,
//! Shift: adds to the selection). Dragging a selected surface moves every selected surface.
//! With one surface selected its handles show: click a handle to pick that point, Shift-click
//! for several, drag to move all picked points; each edge has a handle at its middle and the
//! selection a transform box (`canvas_handles.rs`). Locked surfaces let clicks, drags and the
//! marquee through. Right-click opens the menu for what is under the mouse (`menus.rs`). The
//! arrow keys, Tab and the pen's keys come through the action registry (`actions.rs`).

use eframe::egui::{self, CursorIcon, Pos2, Rect, Sense};
use glam::Vec2;
use lumencast_core::clamp_point;

use crate::guide_fx::Effects;
use crate::guides::Pointer;
use crate::menus::MenuTarget;
use crate::selection::{hit_unlocked, marquee};
use crate::state::{EditorState, Tool};
use crate::textures::fit_rect;
use crate::theme::*;
use crate::transform::BoxHandle;

pub(crate) mod mask;

/// Handle ring radius (22 px diameter), on hover 26 px.
pub(crate) const HANDLE_RADIUS: f32 = 11.0;
pub(crate) const HANDLE_HOVER_RADIUS: f32 = 13.0;
/// Hit radius of a handle (32 px target).
pub(crate) const GRAB_RADIUS: f32 = 16.0;
/// The pen's "close the shape" ring (28 px) appears within 14 px of the first point.
pub(crate) const CLOSE_RADIUS: f32 = 14.0;

pub(crate) enum Drag {
    /// The picked points of the edit surface; `index` was grabbed, `offset` keeps it where it
    /// was relative to the mouse.
    Points {
        id: u32,
        index: usize,
        offset: Vec2,
    },
    /// Every selected, unlocked surface; `id` was grabbed.
    Move {
        id: u32,
        last: Vec2,
    },
    /// Both ends of an edge of the edit surface, from where they were (`start`) when the mouse
    /// went down at `grab`.
    Edge {
        id: u32,
        edge: usize,
        grab: Vec2,
        start: (Vec2, Vec2),
    },
    /// A transform box handle; the box was `lo..hi` and the shapes `start` when it was grabbed.
    Transform {
        handle: BoxHandle,
        grab: Vec2,
        lo: Vec2,
        hi: Vec2,
        start: Vec<(u32, lumencast_core::Shape)>,
    },
    NewRect {
        start: Vec2,
    },
    /// Rubber band from `start`; `base` stays selected (Shift), `inside` is Alt.
    Marquee {
        start: Vec2,
        base: Vec<u32>,
        inside: bool,
    },
}

#[derive(Default)]
pub struct Canvas {
    pub(crate) pen: Vec<Vec2>,
    pub(crate) drag: Option<Drag>,
    /// The corner dragged or nudged last, for the hint row's readout.
    corner: usize,
    /// The edit surface's point under the mouse this frame (the same hit test that grabs it).
    pub(crate) hover_handle: Option<(u32, usize)>,
    /// The edit surface's edge handle under the mouse this frame.
    pub(crate) hover_edge: Option<(u32, usize)>,
    /// The surface under the mouse this frame.
    pub(crate) hover_surface: Option<u32>,
    /// The mouse over the stage this frame, in 0..1 output coordinates.
    cursor: Option<Vec2>,
    /// The mouse is on the pen's first point (a click closes the shape).
    close_ready: bool,
    /// The canvas had the mouse or the keyboard focus last frame (the arrows nudge then).
    pub(crate) hot: bool,
    /// What the open right-click menu is about.
    menu: Option<MenuTarget>,
}

/// How the raster should look this frame, decided by the app.
pub struct Look<'a> {
    /// The projector is fullscreen on its display (green raster border).
    pub live: bool,
    pub blackout: bool,
    /// A test card over the raster, its brightness and whether it carries its labels
    /// (Identify, or an empty projector).
    pub card: Option<(&'a crate::testcard::Card, f32, bool)>,
    /// Flashes to mirror on the canvas, and the time.
    pub fx: &'a Effects,
    pub now: f64,
    /// "Show mask": the people mask tinted over the raster (texture, projector → camera map).
    pub people_mask: Option<(egui::TextureId, glam::DMat3)>,
}

pub(crate) struct Frame {
    pub rect: Rect,
}

impl Frame {
    pub fn to_screen(&self, p: Vec2) -> Pos2 {
        self.rect.min + egui::vec2(p.x * self.rect.width(), p.y * self.rect.height())
    }

    pub fn to_norm(&self, p: Pos2) -> Vec2 {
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

    /// What the last right-click landed on (the open menu's subject).
    pub fn menu_target(&self) -> Option<MenuTarget> {
        self.menu
    }

    /// Forgets the mouse and any drag (the canvas is not on screen).
    pub fn forget_pointer(&mut self) {
        self.drag = None;
        self.hover_handle = None;
        self.hover_edge = None;
        self.hover_surface = None;
        self.cursor = None;
        self.close_ready = false;
        self.hot = false;
    }

    /// What the mouse is doing on the canvas this frame, for the projector guides. The marquee
    /// is never shown on the projectors.
    pub fn pointer(&self) -> Pointer<'_> {
        let mut p = Pointer {
            hover: self.hover_handle,
            hover_edge: self.hover_edge,
            hover_surface: self.hover_surface,
            cursor: self.cursor,
            pen: &self.pen,
            close_ready: self.close_ready,
            ..Pointer::default()
        };
        match &self.drag {
            Some(Drag::Points { id, index, .. }) => p.dragging = Some((*id, *index)),
            Some(Drag::Edge { id, edge, .. }) => p.dragging_edge = Some((*id, *edge)),
            Some(Drag::Move { id, .. }) => p.moving = Some(*id),
            Some(Drag::Transform { .. }) => p.transforming = true,
            Some(Drag::NewRect { start }) => p.new_rect = self.cursor.map(|c| (*start, clamp_point(c))),
            Some(Drag::Marquee { .. }) | None => {}
        }
        p
    }

    /// Draws the canvas and handles the mouse. Returns its response, so the caller can show the
    /// right-click menu for [`Canvas::menu_target`].
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        st: &mut EditorState,
        output: egui::TextureId,
        aspect: f32,
        look: &Look,
    ) -> egui::Response {
        let avail = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(avail, Sense::click_and_drag());
        let frame = Frame { rect: raster_rect(avail, aspect) };
        let hover = resp.hover_pos();
        self.cursor = hover.map(|p| frame.to_norm(p));
        let selecting = hover.filter(|_| st.tool == Tool::Select && self.drag.is_none());
        self.hover_handle = selecting.and_then(|p| Self::handle_at(&frame, st, p));
        self.hover_edge = selecting.filter(|_| self.hover_handle.is_none()).and_then(|p| Self::edge_at(&frame, st, p));
        self.hover_surface = selecting.and_then(|p| st.current().hit_test(frame.to_norm(p)));
        self.close_ready = matches!(st.tool, Tool::Pen | Tool::Mask)
            && self.pen.len() >= 3
            && hover.is_some_and(|h| frame.to_screen(self.pen[0]).distance(h) < CLOSE_RADIUS);
        self.hot = resp.hovered() || resp.has_focus();
        let painter = ui.painter_at(avail);
        self.paint_raster(&painter, &frame, output, look);

        if !matches!(st.tool, Tool::Pen | Tool::Mask) && !self.pen.is_empty() {
            self.pen.clear();
        }
        match st.tool {
            Tool::Select => self.select_tool(ui, &resp, &frame, st),
            Tool::Rect => self.rect_tool(&resp, &frame, st),
            Tool::Pen => self.pen_tool(ui, &resp, &frame, st),
            Tool::Mask => self.mask_tool(ui, &resp, &frame, st),
        }
        if resp.secondary_clicked() {
            self.menu = resp.interact_pointer_pos().map(|pos| Self::right_click(&frame, st, pos));
        }
        // The transform box goes under the surfaces, so their point rings and labels stay on top.
        if st.tool == Tool::Select {
            self.paint_transform_box(&painter, &frame, st, resp.hover_pos());
        }
        self.paint_surfaces(&painter, &frame, st, resp.hover_pos(), look);
        if st.tool == Tool::Select {
            self.paint_edge_handles(&painter, &frame, st);
        }
        self.paint_previews(&painter, &frame, &resp);
        resp
    }

    /// The handle of the edit surface under `pos`, if any.
    pub(crate) fn handle_at(frame: &Frame, st: &EditorState, pos: Pos2) -> Option<(u32, usize)> {
        let id = st.edit_surface()?;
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

    /// Right-click: picks what the menu is about, selecting it first if it was not selected.
    /// Locked surfaces count here, so they can be unlocked from the canvas.
    fn right_click(frame: &Frame, st: &mut EditorState, pos: Pos2) -> MenuTarget {
        if st.tool == Tool::Select {
            if let Some((id, index)) = Self::handle_at(frame, st, pos) {
                if !st.selected_points().contains(&index) {
                    st.selection.select_point(index);
                }
                return MenuTarget::Point(id, index);
            }
        }
        let at = frame.to_norm(pos);
        match st.current().hit_test(at) {
            Some(id) => {
                if !st.selection.contains(id) {
                    st.selection.select_only(id);
                }
                MenuTarget::Surface(id)
            }
            None => MenuTarget::Empty(clamp_point(at).clamp(Vec2::ZERO, Vec2::ONE)),
        }
    }

    fn select_tool(&mut self, ui: &egui::Ui, resp: &egui::Response, frame: &Frame, st: &mut EditorState) {
        let mods = ui.input(|i| i.modifiers);
        let toggle = mods.shift || mods.command;
        if let Some(pos) = resp.hover_pos() {
            let point = Self::handle_at(frame, st, pos).is_some();
            let icon = match &self.drag {
                Some(Drag::Marquee { .. }) => CursorIcon::Crosshair,
                Some(Drag::Edge { .. } | Drag::Transform { .. }) => {
                    self.handle_cursor(frame, st, pos).unwrap_or(CursorIcon::Grabbing)
                }
                Some(Drag::Move { .. }) => CursorIcon::Move,
                Some(_) => CursorIcon::Grabbing,
                None if point => CursorIcon::Grab,
                None => match self.handle_cursor(frame, st, pos) {
                    Some(icon) => icon,
                    None if hit_unlocked(st.current(), frame.to_norm(pos)).is_some() => CursorIcon::Move,
                    None => CursorIcon::Default,
                },
            };
            ui.ctx().set_cursor_icon(icon);
        }

        if resp.drag_started_by(egui::PointerButton::Primary) {
            // Where the button went down, not where the drag was recognised a few pixels later.
            let origin = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos());
            if let Some(pos) = origin {
                self.start_drag(frame, st, pos, toggle, mods.alt);
            }
        }
        if resp.dragged_by(egui::PointerButton::Primary) {
            if let Some(pos) = resp.interact_pointer_pos() {
                let n = frame.to_norm(pos);
                if !self.drag_handles(st, n, mods.shift, mods.alt) {
                    self.drag_to(st, n, mods.alt);
                }
            }
        }
        if resp.drag_stopped() {
            if let Some(Drag::Marquee { .. }) = self.drag {
                let n = st.selection.len();
                st.status = format!("Selected {n} surface{}", if n == 1 { "" } else { "s" });
            }
            self.drag = None;
        }
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                self.click(frame, st, pos, toggle);
            }
        }
        if resp.double_clicked() {
            if let Some(id) = resp.interact_pointer_pos().and_then(|p| hit_unlocked(st.current(), frame.to_norm(p))) {
                if Self::handle_at(frame, st, resp.interact_pointer_pos().unwrap_or_default()).is_none() {
                    st.selection.select_only(id);
                    let name = st.project.surface(id).map(|s| s.name.clone()).unwrap_or_default();
                    st.status = format!("Editing the points of {name}: drag one, or click it and use the arrows");
                }
            }
        }
    }

    fn start_drag(&mut self, frame: &Frame, st: &mut EditorState, pos: Pos2, toggle: bool, inside: bool) {
        let n = frame.to_norm(pos);
        if let Some((id, index)) = Self::handle_at(frame, st, pos) {
            st.checkpoint();
            if !st.selected_points().contains(&index) {
                if toggle {
                    st.selection.toggle_point(index);
                } else {
                    st.selection.select_point(index);
                }
            }
            let at = st.project.surface(id).map_or(n, |s| s.shape.points()[index]);
            self.drag = Some(Drag::Points { id, index, offset: at - n });
            self.corner = index;
        } else if let Some((id, edge)) = Self::edge_at(frame, st, pos) {
            self.start_edge_drag(st, id, edge, n);
        } else if let Some(handle) = Self::box_handle_at(frame, st, pos) {
            self.start_transform(st, handle, n);
        } else if let Some(id) = hit_unlocked(st.current(), n) {
            st.checkpoint();
            if !st.selection.contains(id) {
                if toggle {
                    st.selection.add(id);
                } else {
                    st.selection.select_only(id);
                }
            }
            st.selection.clear_points();
            self.drag = Some(Drag::Move { id, last: n });
        } else {
            let base = if toggle { st.selection.ids().to_vec() } else { Vec::new() };
            self.drag = Some(Drag::Marquee { start: n, base, inside });
        }
    }

    fn drag_to(&mut self, st: &mut EditorState, n: Vec2, alt: bool) {
        match &mut self.drag {
            Some(Drag::Points { id, index, offset }) => {
                let Some(at) = st.project.surface(*id).and_then(|s| s.shape.points().get(*index).copied()) else {
                    return;
                };
                st.move_selection(clamp_point(n + *offset) - at);
            }
            Some(Drag::Move { last, .. }) => {
                let delta = n - *last;
                *last = n;
                st.move_selection(delta);
            }
            Some(Drag::Marquee { start, base, inside }) => {
                *inside = alt;
                let hits = marquee(st.current(), *start, n, alt);
                st.selection.set(base.iter().copied().chain(hits));
            }
            _ => {}
        }
    }

    fn click(&mut self, frame: &Frame, st: &mut EditorState, pos: Pos2, toggle: bool) {
        if let Some((_, index)) = Self::handle_at(frame, st, pos) {
            if toggle {
                st.selection.toggle_point(index);
            } else {
                st.selection.select_point(index);
            }
            self.corner = index;
        } else if let Some((id, edge)) = Self::edge_at(frame, st, pos) {
            let n = st.project.surface(id).map_or(0, |s| s.shape.points().len());
            st.selection.select_edge(edge, n);
        } else if Self::box_handle_at(frame, st, pos).is_some() {
            // A click on the transform box keeps the selection.
        } else if let Some(id) = hit_unlocked(st.current(), frame.to_norm(pos)) {
            if toggle {
                st.selection.toggle(id);
            } else {
                st.selection.select_only(id);
            }
        } else if !toggle {
            st.selection.clear();
        }
    }
}
