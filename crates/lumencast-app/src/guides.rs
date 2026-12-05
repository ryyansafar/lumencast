//! Projector guides (KantanMapper-style): while editing in Map or Room, every projector output
//! shows what you are touching on the canvas, so it can be lined up with the real wall while
//! looking at it. Never in Show, never during Blackout, never in snapshots unless asked for.
//! The canvas marquee and transform box are never drawn on the projectors.
//!
//! | On the canvas | On the projector |
//! |---|---|
//! | nothing (mouse over the raster) | a full-raster crosshair at the mouse |
//! | hover a surface | its outline goes from dim to full white |
//! | hover a corner / an edge | the corner's ring grows with a short cross / the edge thickens, cross at its middle |
//! | press, drag a corner or an edge | full crosshair, a ring pulse, the edges at it thicken, `X … Y …` readout |
//! | drag whole surfaces | an 18 % accent tint over them and a crosshair at the centre |
//! | transform box drag | the selection outlined, a crosshair at its centre |
//! | selected surfaces | all outlined in accent, the primary brighter and thicker |
//! | masks (not selected) | a dashed outline, since they are black on the wall |
//! | Pen, Rectangle, Mask | a crosshair at the mouse; "close here" ring on the pen's first point |
//! | arrow-key nudge / pick in the list | a 200 ms flash / a 400 ms identify pulse |
//!
//! This module only turns the editor state into plain [`GuideSet`] data; `lumencast-render`
//! draws it (legible on any background, scaled to the projector). Points stay in the same 0..1
//! output coordinates the canvas places its handles with, so the crosshair lands exactly where
//! the canvas handle is. Sizes are reference pixels (see `lumencast_render::guides`).

use eframe::egui::Color32;
use glam::Vec2;
use lumencast_core::{Projector, Shape, Surface};
use lumencast_render::guides::{label_size, unit, Guide, GuideSet, Guides, Rgba};

use crate::guide_fx::{self, Effects, Kind, Target};
use crate::hint::point_name;
use crate::state::{EditorState, Tool, View};
use crate::theme::*;

/// What the mouse is doing in the editor this frame (from the canvas, or the 3D room).
#[derive(Clone, Copy, Debug, Default)]
pub struct Pointer<'a> {
    /// A point being dragged (surface id, point index).
    pub dragging: Option<(u32, usize)>,
    /// An edge being dragged (surface id, edge index).
    pub dragging_edge: Option<(u32, usize)>,
    /// A whole surface being dragged.
    pub moving: Option<u32>,
    /// The selection's transform box is being dragged (scale or rotate).
    pub transforming: bool,
    /// The edit surface's point under the mouse.
    pub hover: Option<(u32, usize)>,
    /// The edit surface's edge handle under the mouse.
    pub hover_edge: Option<(u32, usize)>,
    /// The surface under the mouse.
    pub hover_surface: Option<u32>,
    /// The mouse over the canvas, in 0..1 output coordinates.
    pub cursor: Option<Vec2>,
    /// Points placed so far with the pen.
    pub pen: &'a [Vec2],
    /// The mouse is on the pen's first point: a click closes the shape.
    pub close_ready: bool,
    /// A rectangle being dragged out with the Rectangle tool (start, current corner).
    pub new_rect: Option<(Vec2, Vec2)>,
}

impl Pointer<'_> {
    /// What is pressed (dragged) now, for the press pulse.
    pub fn pressed(&self) -> Option<Target> {
        self.dragging.map(|(s, i)| Target::Point(s, i)).or(self.dragging_edge.map(|(s, e)| Target::Edge(s, e)))
    }
}

/// Everything else a frame of guides depends on.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub fx: &'a Effects,
    /// Seconds, the clock the effects were started with.
    pub now: f64,
    /// The guide size (1 = Medium).
    pub scale: f32,
}

impl Default for Frame<'_> {
    fn default() -> Self {
        Self { fx: &guide_fx::NONE, now: 0.0, scale: 1.0 }
    }
}

/// Where the crosshair goes this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Active {
    /// A point of a surface: dragged, else under the mouse, else picked with Tab or a click.
    Point { surface: u32, index: usize },
    /// The middle of an edge: dragged, under the mouse, or picked.
    Edge { surface: u32, edge: usize },
    /// The centre of a surface being dragged as a whole.
    Centroid(u32),
    /// The centre of the selection while its transform box is dragged.
    Selection,
    /// The mouse, while drawing a new surface or with nothing else to point at.
    Cursor(Vec2),
}

fn rgba(c: Color32) -> Rgba {
    c.to_srgba_unmultiplied()
}

fn with_alpha(c: Color32, level: f32) -> Rgba {
    let [r, g, b, a] = rgba(c);
    [r, g, b, (f32::from(a) * level.clamp(0.0, 1.0)).round() as u8]
}

/// The crosshair's target this frame, if any.
pub fn active(st: &EditorState, pointer: &Pointer) -> Option<Active> {
    if st.view == View::Map && st.tool != Tool::Select {
        return pointer.cursor.or(pointer.pen.last().copied()).map(Active::Cursor);
    }
    if let Some(id) = pointer.moving {
        return Some(Active::Centroid(id));
    }
    if pointer.transforming {
        return Some(Active::Selection);
    }
    let exists =
        |surface: u32, index: usize| st.project.surface(surface).is_some_and(|s| index < s.shape.points().len());
    let point = |p: Option<(u32, usize)>| {
        p.filter(|(s, i)| exists(*s, *i)).map(|(surface, index)| Active::Point { surface, index })
    };
    let edge = |e: Option<(u32, usize)>| {
        e.filter(|(s, i)| exists(*s, *i)).map(|(surface, edge)| Active::Edge { surface, edge })
    };
    let picked_edge = st.edit_surface().zip(st.picked_edge());
    let picked_point = st.edit_surface().zip(st.selected_point());
    let found = point(pointer.dragging)
        .or(edge(pointer.dragging_edge))
        .or(point(pointer.hover))
        .or(edge(pointer.hover_edge))
        .or(edge(picked_edge))
        .or(point(picked_point));
    // Like KantanMapper: with nothing to point at, the mouse over the canvas is the crosshair, so
    // the projector always shows where you are while you work in the editor.
    let hovering_canvas = (st.view == View::Map).then_some(pointer.cursor).flatten();
    found.or(hovering_canvas.map(Active::Cursor))
}

/// The ends of edge `e` of a shape.
fn edge_of(points: &[Vec2], e: usize) -> Option<(Vec2, Vec2)> {
    let n = points.len();
    (e < n && n >= 2).then(|| (points[e], points[(e + 1) % n]))
}

/// The bounds of the selected surfaces that can move, in 0..1 output coordinates.
pub fn selection_bounds(st: &EditorState) -> Option<(Vec2, Vec2)> {
    let ids = st.movable();
    let pts = ids.iter().filter_map(|id| st.project.surface(*id)).flat_map(|s| s.shape.points().iter().copied());
    pts.fold(None, |acc, p| Some(acc.map_or((p, p), |(lo, hi): (Vec2, Vec2)| (lo.min(p), hi.max(p)))))
}

/// Where an active target is, in 0..1 output coordinates.
pub fn position(st: &EditorState, active: Active) -> Option<Vec2> {
    match active {
        Active::Point { surface, index } => st.project.surface(surface)?.shape.points().get(index).copied(),
        Active::Edge { surface, edge } => {
            edge_of(st.project.surface(surface)?.shape.points(), edge).map(|(a, b)| (a + b) / 2.0)
        }
        Active::Centroid(id) => Some(st.project.surface(id)?.shape.centroid()),
        Active::Selection => selection_bounds(st).map(|(lo, hi)| (lo + hi) / 2.0),
        Active::Cursor(p) => Some(p),
    }
}

/// True if the outputs show guides right now.
pub fn shown(st: &EditorState) -> bool {
    st.guides && st.view != View::Show && !st.blackout
}

/// The guides of every projector for this frame (empty when they are off).
pub fn build(st: &EditorState, pointer: &Pointer, frame: &Frame) -> Guides {
    let mut out = Guides::new();
    if !shown(st) {
        return out;
    }
    let active = active(st, pointer);
    for p in st.project.projectors.iter().filter(|p| !st.blacked_out(p)) {
        let guides = projector_guides(st, p, pointer, active, frame);
        if !guides.is_empty() {
            out.insert(p.id, GuideSet { guides, scale: frame.scale });
        }
    }
    out
}

fn path(points: Vec<Vec2>, width: f32, color: Rgba) -> Guide {
    Guide::Path { points, closed: true, width, color, halo: true }
}

fn projector_guides(
    st: &EditorState,
    p: &Projector,
    pointer: &Pointer,
    active: Option<Active>,
    f: &Frame,
) -> Vec<Guide> {
    let mut g = Vec::new();
    let hovered = pointer.hover_surface.filter(|_| pointer.moving.is_none() && !pointer.transforming);
    for s in p.surfaces.iter().filter(|s| !st.selection.contains(s.id)) {
        let (width, color) =
            if hovered == Some(s.id) { (GUIDE_HOVER_OUTLINE, GUIDE_HOVER) } else { (GUIDE_OTHER_OUTLINE, GUIDE_OTHER) };
        let points = s.shape.points().to_vec();
        if s.is_mask() {
            // Masks are black on the wall: a dashed outline shows where they are.
            let u = unit([p.width, p.height], f.scale);
            let width = width.max(GUIDE_OUTLINE);
            g.extend(dashes(&points, [p.width, p.height], 10.0 * u, 6.0 * u).map(|points| Guide::Path {
                points,
                closed: false,
                width,
                color: rgba(color),
                halo: true,
            }));
        } else {
            g.push(path(points, width, rgba(color)));
        }
    }
    // Surfaces being dragged as a whole: tinted, so you see exactly what moves on the wall.
    if pointer.moving.is_some() {
        for s in p.surfaces.iter().filter(|s| st.selection.contains(s.id) && !s.locked) {
            g.push(Guide::Fill { points: s.shape.points().to_vec(), color: rgba(GUIDE_TINT) });
        }
    }
    let primary = st.primary();
    for s in p.surfaces.iter().filter(|s| st.selection.contains(s.id)) {
        selected_outline(&mut g, s, primary == Some(s.id), hovered == Some(s.id));
    }
    flashes(&mut g, p, f);
    if let Some(s) = st.edit_surface().and_then(|id| p.surfaces.iter().find(|s| s.id == id)) {
        handles(&mut g, st, s, pointer, f);
    }
    let editing_here = st.projector == p.id;
    if editing_here && st.view == View::Map {
        drawing_guides(&mut g, st.tool, pointer);
    }
    let here = |id: u32| p.surfaces.iter().any(|s| s.id == id);
    let on_this = match active {
        Some(Active::Point { surface, .. } | Active::Edge { surface, .. } | Active::Centroid(surface)) => here(surface),
        Some(Active::Selection | Active::Cursor(_)) => editing_here,
        None => false,
    };
    if let Some(at) = active.filter(|_| on_this).and_then(|a| position(st, a)) {
        g.push(Guide::Crosshair { at });
        let (radius, width, color) = (GUIDE_ACTIVE_RADIUS, GUIDE_ACTIVE_WIDTH, rgba(OUTLINE));
        g.push(Guide::Ring { at, radius, width, color, halo: true });
        let pressed = match active {
            Some(Active::Point { surface, index }) => Some(Target::Point(surface, index)),
            Some(Active::Edge { surface, edge }) => Some(Target::Edge(surface, edge)),
            _ => None,
        };
        if let Some(t) = pressed.and_then(|t| f.fx.pulse(t, f.now)) {
            let radius = GUIDE_ACTIVE_RADIUS + (GUIDE_PULSE_RADIUS - GUIDE_ACTIVE_RADIUS) * t;
            g.push(Guide::Ring {
                at,
                radius,
                width: GUIDE_HOVER_WIDTH,
                color: with_alpha(OUTLINE, 1.0 - t),
                halo: true,
            });
        }
        if let Some(text) = readout(st, p, pointer, active) {
            g.push(readout_label(st, p, pointer, at, text, f));
        }
    }
    g
}

/// The `X 1152  Y 972` readout of a point or edge being dragged or picked, in projector pixels.
fn readout(st: &EditorState, p: &Projector, pointer: &Pointer, active: Option<Active>) -> Option<String> {
    let at = position(st, active?)?;
    let shown = match active? {
        Active::Point { surface, index } => {
            pointer.dragging == Some((surface, index))
                || (pointer.hover.is_none() && st.selected_point() == Some(index))
        }
        Active::Edge { surface, edge } => {
            pointer.dragging_edge == Some((surface, edge))
                || (pointer.hover_edge.is_none() && st.picked_edge() == Some(edge))
        }
        _ => false,
    };
    let px = (at * Vec2::new(p.width as f32, p.height as f32)).round();
    shown.then(|| format!("X {}  Y {}", px.x, px.y))
}

/// Where a point's name label sits, from the point, in reference pixels (above right of a ring
/// of `radius`).
fn point_label_offset(radius: f32) -> Vec2 {
    Vec2::new(radius + 4.0, -radius - 34.0)
}

/// A box as (top-left, bottom-right), in reference pixels.
type Area = (Vec2, Vec2);

/// The box of a label of `size` at `offset` from `at`, moved inside a `raster` the way the
/// renderer keeps labels on the output.
fn label_area(at: Vec2, offset: Vec2, size: Vec2, raster: Vec2) -> Area {
    let lo = (at + offset).clamp(Vec2::ZERO, (raster - size).max(Vec2::ZERO));
    (lo, lo + size)
}

fn overlaps(a: Area, b: Area, margin: f32) -> bool {
    a.0.x < b.1.x + margin && b.0.x < a.1.x + margin && a.0.y < b.1.y + margin && b.0.y < a.1.y + margin
}

/// True if the segment from `a` to `b` crosses the box `r` grown by `margin`.
fn crosses_area(a: Vec2, b: Vec2, r: Area, margin: f32) -> bool {
    let (lo, hi) = (r.0 - Vec2::splat(margin), r.1 + Vec2::splat(margin));
    let n = ((b - a).length() / 4.0).ceil().clamp(1.0, 1000.0) as usize;
    (0..=n).map(|k| a.lerp(b, k as f32 / n as f32)).any(|q| q.cmpge(lo).all() && q.cmple(hi).all())
}

/// The readout beside `at`, in one of the four quadrants around it (so never on the crosshair
/// or the active ring). It must stay fully on the raster and off the edited surface's labels and
/// rings; then it avoids the surface's edges, stays as close to the point as it can, keeps away
/// from the raster edges, points out of the surface and, all else equal, sits below right.
fn readout_label(st: &EditorState, p: &Projector, pointer: &Pointer, at: Vec2, text: String, f: &Frame) -> Guide {
    const MARGIN: f32 = 4.0;
    let px = Vec2::new(p.width.max(1) as f32, p.height.max(1) as f32);
    let u = unit([p.width, p.height], f.scale);
    let raster = px / u;
    let to_ref = |q: Vec2| q * px / u;
    let here = to_ref(at);
    let size = label_size(&text, 1.0);
    let gap = GUIDE_ACTIVE_RADIUS + 8.0;
    // What the pill must not cover: the edited surface's point labels and rings; what it
    // should not cover: its outline.
    let edit = st.edit_surface().and_then(|id| p.surfaces.iter().find(|s| s.id == id));
    let mut keep_clear: Vec<Area> = Vec::new();
    let mut outline: Vec<(Vec2, Vec2)> = Vec::new();
    let mut centre = here;
    if let Some(s) = edit {
        let pts: Vec<Vec2> = s.shape.points().iter().map(|q| to_ref(*q)).collect();
        let quad = matches!(s.shape, Shape::Quad { .. });
        for (i, q) in pts.iter().enumerate() {
            let hot = pointer.hover == Some((s.id, i)) || pointer.dragging == Some((s.id, i));
            let radius = if hot { GUIDE_HOVER_RADIUS } else { GUIDE_POINT_RADIUS };
            let name = label_size(&point_name(quad, i), 1.0);
            keep_clear.push(label_area(*q, point_label_offset(radius), name, raster));
            keep_clear.push((*q - Vec2::splat(radius + 2.0), *q + Vec2::splat(radius + 2.0)));
            outline.push((*q, pts[(i + 1) % pts.len()]));
        }
        centre = to_ref(s.shape.centroid());
    }
    // Each quadrant, and further out in 20 px steps for when a label is in the way.
    let candidates = (0..4usize).flat_map(|q| {
        (0..16u8).map(move |k| {
            let (ex, ey) = (f32::from(k % 4) * 20.0, f32::from(k / 4) * 20.0);
            let x = if q % 2 == 0 { gap + ex } else { -gap - ex - size.x };
            let y = if q < 2 { gap + ey } else { -gap - ey - size.y };
            (q, k % 4 + k / 4, Vec2::new(x, y))
        })
    });
    let key = |(q, extra, offset): &(usize, u8, Vec2)| {
        let r: Area = (here + *offset, here + *offset + size);
        let room = r.0.x.min(r.0.y).min(raster.x - r.1.x).min(raster.y - r.1.y);
        let inside = room >= MARGIN;
        let clear = !keep_clear.iter().any(|k| overlaps(r, *k, MARGIN));
        let off_outline = !outline.iter().any(|(a, b)| crosses_area(*a, *b, r, MARGIN));
        let outward = (*offset + size / 2.0).dot(here - centre) > 0.0;
        let room = room.min(48.0).floor() as i32;
        (inside, clear, off_outline, std::cmp::Reverse(*extra), room, outward, std::cmp::Reverse(*q))
    };
    let offset = candidates.max_by_key(key).map_or(Vec2::splat(gap), |(_, _, o)| o);
    Guide::Label { at, offset, text, color: rgba(OUTLINE) }
}

/// A selected surface's outline: accent, the primary brighter and thicker, warning colour when
/// it crosses itself or has collapsed.
fn selected_outline(g: &mut Vec<Guide>, s: &Surface, primary: bool, hovered: bool) {
    let points = s.shape.points().to_vec();
    let (mut width, color) = match (s.shape.problem().is_some(), primary) {
        (true, _) => (GUIDE_PRIMARY_OUTLINE, WARN),
        (false, true) => (GUIDE_PRIMARY_OUTLINE, ACCENT),
        (false, false) => (GUIDE_OUTLINE, GUIDE_SELECTED),
    };
    if hovered {
        width += 1.0;
    }
    g.push(path(points, width, rgba(color)));
}

/// Nudge flashes and identify pulses on whole surfaces.
fn flashes(g: &mut Vec<Guide>, p: &Projector, f: &Frame) {
    for (kind, fill) in [(Kind::Nudge, 0.22), (Kind::Identify, 0.35)] {
        for (id, level) in f.fx.surfaces(kind, f.now) {
            let Some(s) = p.surfaces.iter().find(|s| s.id == id) else { continue };
            let points = s.shape.points().to_vec();
            g.push(Guide::Fill { points: points.clone(), color: with_alpha(GUIDE_FLASH, fill * level) });
            g.push(path(points, GUIDE_FLASH_WIDTH, with_alpha(GUIDE_FLASH, level)));
        }
    }
}

/// The points (rings in their canvas handle colours, with labels) and edges of the surface
/// being edited, with what the mouse and keyboard are doing to them.
fn handles(g: &mut Vec<Guide>, st: &EditorState, s: &Surface, pointer: &Pointer, f: &Frame) {
    let points = s.shape.points();
    let quad = matches!(s.shape, Shape::Quad { .. });
    let id = s.id;
    let n = points.len();
    // The two edges at a dragged (or picked) point thicken, and so does a hovered, dragged or
    // picked edge.
    let mut thick: Vec<usize> = Vec::new();
    if let Some((_, i)) = pointer.dragging.filter(|(sid, i)| *sid == id && *i < n) {
        thick.extend([(i + n - 1) % n, i]);
    }
    let edge = pointer.dragging_edge.or(pointer.hover_edge).filter(|(sid, _)| *sid == id).map(|(_, e)| e);
    thick.extend(edge.or(st.picked_edge()));
    for e in thick {
        if let Some((a, b)) = edge_of(points, e) {
            g.push(Guide::Path {
                points: vec![a, b],
                closed: false,
                width: GUIDE_DRAG_EDGE,
                color: rgba(OUTLINE),
                halo: true,
            });
        }
    }
    if let Some((a, b)) = pointer.hover_edge.filter(|(sid, _)| *sid == id).and_then(|(_, e)| edge_of(points, e)) {
        g.push(Guide::Cross { at: (a + b) / 2.0, arm: GUIDE_CROSS_ARM, color: rgba(OUTLINE) });
    }
    for (i, at) in points.iter().copied().enumerate() {
        let c = if quad { HANDLES[i % 4] } else { ACCENT };
        let hot = pointer.hover == Some((id, i)) || pointer.dragging == Some((id, i));
        let (radius, width) =
            if hot { (GUIDE_HOVER_RADIUS, GUIDE_HOVER_WIDTH) } else { (GUIDE_POINT_RADIUS, GUIDE_POINT_WIDTH) };
        g.push(Guide::Ring { at, radius, width, color: rgba(c), halo: true });
        if hot {
            g.push(Guide::Cross { at, arm: GUIDE_CROSS_ARM, color: rgba(c) });
        }
        if let Some(level) = f.fx.level(Kind::Nudge, Target::Point(id, i), f.now) {
            let color = with_alpha(GUIDE_FLASH, level);
            g.push(Guide::Ring { at, radius: GUIDE_HOVER_RADIUS + 6.0, width: GUIDE_FLASH_WIDTH, color, halo: true });
        }
        let offset = point_label_offset(radius);
        g.push(Guide::Label { at, offset, text: point_name(quad, i), color: rgba(c) });
    }
    for e in 0..n {
        if let (Some(level), Some((a, b))) = (f.fx.level(Kind::Nudge, Target::Edge(id, e), f.now), edge_of(points, e)) {
            let color = with_alpha(GUIDE_FLASH, level);
            g.push(Guide::Path {
                points: vec![a, b],
                closed: false,
                width: GUIDE_FLASH_WIDTH + 2.0,
                color,
                halo: true,
            });
        }
    }
}

/// The closed outline `points` (0..1 of a `size` output) cut into dashes `dash` output pixels
/// long with `gap` pixels between them.
fn dashes(points: &[Vec2], size: [u32; 2], dash: f32, gap: f32) -> impl Iterator<Item = Vec<Vec2>> + '_ {
    let px = Vec2::new(size[0].max(1) as f32, size[1].max(1) as f32);
    (0..points.len()).flat_map(move |i| {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let len = ((b - a) * px).length();
        let n = (len / (dash + gap)).ceil().max(1.0) as usize;
        (0..n).map(move |k| {
            let t0 = k as f32 * (dash + gap) / len.max(1e-6);
            let t1 = (t0 + dash / len.max(1e-6)).min(1.0);
            vec![a.lerp(b, t0.min(1.0)), a.lerp(b, t1)]
        })
    })
}

/// The pen's points and its rubber band to the mouse (and the "close here" ring on its first
/// point), or the rectangle being dragged out (the Mask tool does both).
fn drawing_guides(g: &mut Vec<Guide>, tool: Tool, pointer: &Pointer) {
    let color = rgba(ACCENT);
    match tool {
        Tool::Pen | Tool::Mask if !pointer.pen.is_empty() => {
            let mut points = pointer.pen.to_vec();
            points.extend(pointer.cursor);
            g.push(Guide::Path { points, closed: false, width: GUIDE_OUTLINE, color, halo: true });
            for at in pointer.pen.iter().copied() {
                g.push(Guide::Ring { at, radius: GUIDE_PEN_RADIUS, width: GUIDE_POINT_WIDTH, color, halo: true });
            }
            if pointer.close_ready {
                let at = pointer.pen[0];
                let width = GUIDE_HOVER_WIDTH;
                g.push(Guide::Ring { at, radius: GUIDE_CLOSE_RADIUS, width, color: rgba(OUTLINE), halo: true });
            }
        }
        Tool::Rect | Tool::Mask => {
            if let Some((a, b)) = pointer.new_rect {
                g.push(path(vec![a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)], GUIDE_OUTLINE, color));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "guides_tests.rs"]
mod tests;
