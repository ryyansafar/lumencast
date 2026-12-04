//! Projector guides (KantanMapper-style): while editing in Map or Room, every projector output
//! shows its surfaces' outlines (every selected one in accent), the points of the surface being
//! edited and a full-raster crosshair through the active point, so corners can be lined up with
//! the real wall while looking at it. Never in Show, never during Blackout, never in snapshots
//! unless asked for. The canvas marquee is never drawn on the projectors.
//!
//! This module only turns the editor state into plain [`GuideSet`] data; `lumencast-render`
//! draws it. Points stay in the same 0..1 output coordinates the canvas places its handles
//! with, so the crosshair lands exactly where the canvas handle is.

use eframe::egui::Color32;
use glam::Vec2;
use lumencast_core::{Projector, Shape, Surface};
use lumencast_render::guides::{Guide, GuideSet, Guides, Rgba};

use crate::hint::{crosses_itself, point_name};
use crate::state::{EditorState, Tool, View};
use crate::theme::*;

/// What the mouse is doing in the editor this frame (from the canvas, or the 3D room).
#[derive(Clone, Copy, Debug, Default)]
pub struct Pointer<'a> {
    /// A point being dragged (surface id, point index).
    pub dragging: Option<(u32, usize)>,
    /// A whole surface being dragged.
    pub moving: Option<u32>,
    /// The edit surface's point under the mouse.
    pub hover: Option<(u32, usize)>,
    /// The mouse over the canvas, in 0..1 output coordinates.
    pub cursor: Option<Vec2>,
    /// Points placed so far with the pen.
    pub pen: &'a [Vec2],
    /// A rectangle being dragged out with the Rectangle tool (start, current corner).
    pub new_rect: Option<(Vec2, Vec2)>,
}

/// Where the crosshair goes this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Active {
    /// A point of a surface: dragged, else under the mouse, else picked with Tab.
    Point { surface: u32, index: usize },
    /// The centre of a surface being dragged as a whole.
    Centroid(u32),
    /// The mouse, while drawing a new surface.
    Cursor(Vec2),
}

fn rgba(c: Color32) -> Rgba {
    c.to_srgba_unmultiplied()
}

/// The crosshair's target this frame, if any.
pub fn active(st: &EditorState, pointer: &Pointer) -> Option<Active> {
    let drawing = st.view == View::Map && st.tool != Tool::Select;
    if drawing {
        return pointer.cursor.or(pointer.pen.last().copied()).map(Active::Cursor);
    }
    if let Some(id) = pointer.moving {
        return Some(Active::Centroid(id));
    }
    let picked = st.edit_surface().zip(st.selected_point());
    let point = pointer.dragging.or(pointer.hover).or(picked).and_then(|(surface, index)| {
        let valid = st.project.surface(surface).is_some_and(|s| index < s.shape.points().len());
        valid.then_some(Active::Point { surface, index })
    });
    // Like KantanMapper: with nothing to point at, the mouse over the canvas is the crosshair, so
    // the projector always shows where you are while you work in the editor.
    let hovering_canvas = (st.view == View::Map).then_some(pointer.cursor).flatten();
    point.or(hovering_canvas.map(Active::Cursor))
}

/// Where an active target is, in 0..1 output coordinates.
pub fn position(st: &EditorState, active: Active) -> Option<Vec2> {
    match active {
        Active::Point { surface, index } => st.project.surface(surface)?.shape.points().get(index).copied(),
        Active::Centroid(id) => Some(st.project.surface(id)?.shape.centroid()),
        Active::Cursor(p) => Some(p),
    }
}

/// True if the outputs show guides right now.
pub fn shown(st: &EditorState) -> bool {
    st.guides && st.view != View::Show && !st.blackout
}

/// The guides of every projector for this frame (empty when they are off).
pub fn build(st: &EditorState, pointer: &Pointer) -> Guides {
    let mut out = Guides::new();
    if !shown(st) {
        return out;
    }
    let active = active(st, pointer);
    for p in st.project.projectors.iter().filter(|p| !st.blacked_out(p)) {
        let set = projector_guides(st, p, pointer, active);
        if !set.is_empty() {
            out.insert(p.id, set);
        }
    }
    out
}

fn projector_guides(st: &EditorState, p: &Projector, pointer: &Pointer, active: Option<Active>) -> GuideSet {
    let mut g = Vec::new();
    for s in p.surfaces.iter().filter(|s| !st.selection.contains(s.id)) {
        let points = s.shape.points().to_vec();
        let (color, width, halo) = (rgba(GUIDE_OTHER), GUIDE_OTHER_OUTLINE, false);
        if s.is_mask() {
            // Masks are black on the wall: a dashed outline shows where they are.
            g.extend(dashes(&points, [p.width, p.height], 10.0, 6.0).map(|points| Guide::Path {
                points,
                closed: false,
                width: GUIDE_OUTLINE,
                color,
                halo: true,
            }));
        } else {
            g.push(Guide::Path { points, closed: true, width, color, halo });
        }
    }
    for s in p.surfaces.iter().filter(|s| st.selection.contains(s.id)) {
        selected_guides(&mut g, s, st.edit_surface() == Some(s.id));
    }
    let editing_here = st.projector == p.id;
    if editing_here && st.view == View::Map {
        drawing_guides(&mut g, st.tool, pointer);
    }
    let here = |id: u32| p.surfaces.iter().any(|s| s.id == id);
    let on_this = match active {
        Some(Active::Point { surface, .. } | Active::Centroid(surface)) => here(surface),
        Some(Active::Cursor(_)) => editing_here,
        None => false,
    };
    if let Some(at) = active.filter(|_| on_this).and_then(|a| position(st, a)) {
        g.push(Guide::Crosshair { at });
        let (radius, width, color) = (GUIDE_ACTIVE_RADIUS, GUIDE_ACTIVE_WIDTH, rgba(OUTLINE));
        g.push(Guide::Ring { at, radius, width, color, halo: true });
    }
    GuideSet { guides: g }
}

/// A selected surface: accent outline; for the one being edited also a ring per point in its
/// canvas handle colour, and labels.
fn selected_guides(g: &mut Vec<Guide>, s: &Surface, with_points: bool) {
    let points = s.shape.points();
    let quad = matches!(s.shape, Shape::Quad { .. });
    let outline = if crosses_itself(points) { WARN } else { ACCENT };
    let (width, color) = (GUIDE_OUTLINE, rgba(outline));
    g.push(Guide::Path { points: points.to_vec(), closed: true, width, color, halo: true });
    if !with_points {
        return;
    }
    for (i, at) in points.iter().copied().enumerate() {
        let c = if quad { HANDLES[i % 4] } else { ACCENT };
        let (radius, width, color) = (GUIDE_POINT_RADIUS, GUIDE_POINT_WIDTH, rgba(c));
        g.push(Guide::Ring { at, radius, width, color, halo: true });
        let offset = Vec2::new(GUIDE_POINT_RADIUS + 3.0, -GUIDE_POINT_RADIUS - 12.0);
        g.push(Guide::Label { at, offset, text: point_name(quad, i), color });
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

/// The pen's points and its rubber band to the mouse, or the rectangle being dragged out (the
/// Mask tool does both).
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
        }
        Tool::Rect | Tool::Mask => {
            if let Some((a, b)) = pointer.new_rect {
                let points = vec![a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)];
                g.push(Guide::Path { points, closed: true, width: GUIDE_OUTLINE, color, halo: true });
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use lumencast_core::{sample, Project};

    use super::*;

    fn editor() -> EditorState {
        let mut st = EditorState::new(sample::boxes_and_wall(), None);
        st.selection.set([1]);
        st
    }

    fn crosshairs(g: &Guides) -> Vec<(u32, Vec2)> {
        let mut out: Vec<(u32, Vec2)> = g
            .iter()
            .flat_map(|(id, set)| {
                set.guides.iter().filter_map(move |x| match x {
                    Guide::Crosshair { at } => Some((*id, *at)),
                    _ => None,
                })
            })
            .collect();
        out.sort_by_key(|c| c.0);
        out
    }

    #[test]
    fn the_crosshair_follows_drag_then_hover_then_tab() {
        let mut st = editor();
        let corners = st.project.surface(1).unwrap().shape.points().to_vec();
        let none = Pointer::default();
        assert!(crosshairs(&build(&st, &none)).is_empty(), "no point picked, nothing under the mouse");
        assert_eq!(st.cycle_point(true), Some(0));
        assert_eq!(crosshairs(&build(&st, &none)), vec![(1, corners[0])]);
        assert_eq!(st.cycle_point(false), Some(3), "Shift+Tab wraps around");
        let hover = Pointer { hover: Some((1, 1)), ..Pointer::default() };
        assert_eq!(crosshairs(&build(&st, &hover)), vec![(1, corners[1])], "the mouse beats Tab");
        let drag = Pointer { dragging: Some((1, 2)), ..hover };
        assert_eq!(crosshairs(&build(&st, &drag)), vec![(1, corners[2])], "a drag beats the mouse");
        let moving = Pointer { moving: Some(1), ..Pointer::default() };
        let centre = st.project.surface(1).unwrap().shape.centroid();
        assert_eq!(crosshairs(&build(&st, &moving)), vec![(1, centre)]);
    }

    #[test]
    fn the_mouse_over_the_canvas_is_the_crosshair_when_nothing_else_is_active() {
        let mut st = editor();
        let cursor = Vec2::new(0.62, 0.37);
        let over = Pointer { cursor: Some(cursor), ..Pointer::default() };
        assert_eq!(crosshairs(&build(&st, &over)), vec![(1, cursor)], "select tool, mouse over the canvas");
        let corners = st.project.surface(1).unwrap().shape.points().to_vec();
        let hover = Pointer { hover: Some((1, 2)), ..over };
        assert_eq!(crosshairs(&build(&st, &hover)), vec![(1, corners[2])], "a corner under the mouse wins");
        assert!(crosshairs(&build(&st, &Pointer::default())).is_empty(), "mouse off the canvas");
        st.guides = false;
        assert!(build(&st, &over).is_empty(), "Guides on projector switched off");
        st.guides = true;
        st.view = View::Show;
        assert!(build(&st, &over).is_empty(), "never in Show");
    }

    #[test]
    fn the_pen_shows_its_points_and_a_crosshair_at_the_mouse() {
        let mut st = editor();
        st.tool = Tool::Pen;
        let pen = [Vec2::new(0.2, 0.2), Vec2::new(0.4, 0.2)];
        let cursor = Vec2::new(0.3, 0.5);
        let g = build(&st, &Pointer { pen: &pen, cursor: Some(cursor), ..Pointer::default() });
        assert_eq!(crosshairs(&g), vec![(1, cursor)]);
        let set = &g[&1];
        let band = set.guides.iter().find_map(|x| match x {
            Guide::Path { points, closed: false, .. } => Some(points.clone()),
            _ => None,
        });
        assert_eq!(band, Some(vec![pen[0], pen[1], cursor]), "the rubber band runs to the mouse");
        let rings =
            set.guides.iter().filter(|x| matches!(x, Guide::Ring { radius, .. } if *radius == GUIDE_PEN_RADIUS));
        assert_eq!(rings.count(), 2);
    }

    #[test]
    fn selected_surface_is_outlined_in_accent_with_coloured_corners() {
        let st = editor();
        let g = build(&st, &Pointer::default());
        let set = &g[&1];
        let accent = set.guides.iter().any(
            |x| matches!(x, Guide::Path { color, width, .. } if *color == rgba(ACCENT) && *width == GUIDE_OUTLINE),
        );
        assert!(accent);
        let corners: Vec<Rgba> = set
            .guides
            .iter()
            .filter_map(|x| match x {
                Guide::Ring { color, radius, .. } if *radius == GUIDE_POINT_RADIUS => Some(*color),
                _ => None,
            })
            .collect();
        assert_eq!(corners, HANDLES.map(rgba).to_vec(), "TL TR BR BL like the canvas handles");
        let others = st.current().surfaces.len() - 1;
        let dim = set.guides.iter().filter(|x| matches!(x, Guide::Path { color, .. } if *color == rgba(GUIDE_OTHER)));
        assert_eq!(dim.count(), others, "every other surface gets a dim outline");
    }

    #[test]
    fn every_selected_surface_is_outlined_but_only_the_edited_one_gets_points() {
        let mut st = editor();
        st.selection.set([1, 2, 3]);
        let g = build(&st, &Pointer::default());
        let set = &g[&1];
        let accent = set.guides.iter().filter(|x| matches!(x, Guide::Path { color, .. } if *color == rgba(ACCENT)));
        assert_eq!(accent.count(), 3, "an accent outline per selected surface");
        let points =
            set.guides.iter().filter(|x| matches!(x, Guide::Ring { radius, .. } if *radius == GUIDE_POINT_RADIUS));
        assert_eq!(points.count(), 0, "no point rings while several are selected");
        st.selection.set([2]);
        st.selection.select_point(1);
        let corner = st.project.surface(2).unwrap().shape.points()[1];
        assert_eq!(
            crosshairs(&build(&st, &Pointer::default())),
            vec![(1, corner)],
            "the crosshair on the active point"
        );
    }

    #[test]
    fn guides_never_show_in_show_blackout_or_when_off() {
        let mut st = editor();
        st.cycle_point(true);
        let none = Pointer::default();
        assert!(!build(&st, &none).is_empty());
        st.view = View::Room;
        assert!(!build(&st, &none).is_empty(), "the 3D room shows them too");
        st.view = View::Show;
        assert!(build(&st, &none).is_empty());
        st.view = View::Map;
        st.blackout = true;
        assert!(build(&st, &none).is_empty());
        st.blackout = false;
        st.project.projectors[0].blackout = true;
        assert!(build(&st, &none).is_empty(), "a blacked-out projector stays black");
        st.project.projectors[0].blackout = false;
        st.guides = false;
        assert!(build(&st, &none).is_empty());
    }

    #[test]
    fn masks_get_a_dashed_outline_and_the_mask_tool_shows_what_it_draws() {
        let mut st = editor();
        st.project.surface_mut(2).unwrap().role = lumencast_core::Role::Mask;
        let g = build(&st, &Pointer::default());
        let open: Vec<&Vec<Vec2>> = g[&1]
            .guides
            .iter()
            .filter_map(|x| match x {
                Guide::Path { points, closed: false, .. } => Some(points),
                _ => None,
            })
            .collect();
        assert!(open.len() > 8, "the mask's outline is dashed: {} dashes", open.len());
        let mask = st.project.surface(2).unwrap().shape.points().to_vec();
        let on_outline = |p: &Vec2| {
            (0..mask.len()).any(|i| {
                let (a, b) = (mask[i], mask[(i + 1) % mask.len()]);
                let t = ((*p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                (a + (b - a) * t - *p).length() < 1e-4
            })
        };
        assert!(open.iter().all(|d| d.len() == 2 && d.iter().all(on_outline)), "dashes follow the mask's edges");
        st.tool = Tool::Mask;
        let rect = Pointer { new_rect: Some((Vec2::new(0.2, 0.2), Vec2::new(0.4, 0.5))), ..Pointer::default() };
        let g = build(&st, &rect);
        assert!(g[&1]
            .guides
            .iter()
            .any(|x| matches!(x, Guide::Path { points, closed: true, .. } if points[2] == Vec2::new(0.4, 0.5))));
    }

    #[test]
    fn guides_are_editor_state_only() {
        let mut st = EditorState::new(Project::default(), None);
        assert!(st.guides, "on for every new editor");
        st.guides = false;
        st.replace_project(Project::default(), None);
        assert!(!st.guides, "opening another project keeps the switch");
        let text = st.project.to_ron().unwrap();
        assert!(!text.contains("guides"), "never saved in the project file");
    }
}
