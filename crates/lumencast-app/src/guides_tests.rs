use lumencast_core::{sample, Project};

use super::*;
use crate::guide_fx::Effects;
use crate::state::Handle;

fn editor() -> EditorState {
    let mut st = EditorState::new(sample::boxes_and_wall(), None);
    st.selection.set([1]);
    st
}

fn still(st: &EditorState, p: &Pointer) -> Guides {
    build(st, p, &Frame::default())
}

fn at_time(st: &EditorState, p: &Pointer, fx: &Effects, now: f64) -> Vec<Guide> {
    build(st, p, &Frame { fx, now, scale: 1.0 }).remove(&1).map(|s| s.guides).unwrap_or_default()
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

fn rings(g: &[Guide], radius: f32) -> Vec<(Vec2, Rgba)> {
    g.iter()
        .filter_map(|x| match x {
            Guide::Ring { at, radius: r, color, .. } if *r == radius => Some((*at, *color)),
            _ => None,
        })
        .collect()
}

fn crosses(g: &[Guide]) -> Vec<Vec2> {
    g.iter().filter_map(|x| if let Guide::Cross { at, .. } = x { Some(*at) } else { None }).collect()
}

fn labels(g: &[Guide]) -> Vec<String> {
    g.iter().filter_map(|x| if let Guide::Label { text, .. } = x { Some(text.clone()) } else { None }).collect()
}

/// Open two-point paths at least `width` wide (thickened edges and flashes).
fn segments(g: &[Guide], width: f32) -> Vec<(Vec2, Vec2)> {
    g.iter()
        .filter_map(|x| match x {
            Guide::Path { points, closed: false, width: w, .. } if *w >= width && points.len() == 2 => {
                Some((points[0], points[1]))
            }
            _ => None,
        })
        .collect()
}

fn fills(g: &[Guide]) -> Vec<(Vec<Vec2>, Rgba)> {
    g.iter()
        .filter_map(|x| if let Guide::Fill { points, color } = x { Some((points.clone(), *color)) } else { None })
        .collect()
}

fn outlines(g: &[Guide]) -> Vec<(Vec<Vec2>, f32, Rgba)> {
    g.iter()
        .filter_map(|x| match x {
            Guide::Path { points, closed: true, width, color, .. } => Some((points.clone(), *width, *color)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_crosshair_follows_drag_then_hover_then_tab() {
    let mut st = editor();
    let corners = st.project.surface(1).unwrap().shape.points().to_vec();
    let none = Pointer::default();
    assert!(crosshairs(&still(&st, &none)).is_empty(), "no point picked, nothing under the mouse");
    assert_eq!(st.cycle_handle(true), Some(Handle::Point(0)));
    assert_eq!(crosshairs(&still(&st, &none)), vec![(1, corners[0])]);
    assert_eq!(st.cycle_handle(false), Some(Handle::Edge(3)), "Shift+Tab wraps around to the last edge");
    assert_eq!(crosshairs(&still(&st, &none)), vec![(1, (corners[3] + corners[0]) / 2.0)], "at the edge's middle");
    let hover = Pointer { hover: Some((1, 1)), ..Pointer::default() };
    assert_eq!(crosshairs(&still(&st, &hover)), vec![(1, corners[1])], "the mouse beats Tab");
    let drag = Pointer { dragging: Some((1, 2)), ..hover };
    assert_eq!(crosshairs(&still(&st, &drag)), vec![(1, corners[2])], "a drag beats the mouse");
    let moving = Pointer { moving: Some(1), ..Pointer::default() };
    let centre = st.project.surface(1).unwrap().shape.centroid();
    assert_eq!(crosshairs(&still(&st, &moving)), vec![(1, centre)]);
}

#[test]
fn tab_cycles_corners_then_edges() {
    let mut st = editor();
    let seen: Vec<Handle> = (0..9).filter_map(|_| st.cycle_handle(true)).collect();
    use Handle::*;
    assert_eq!(seen, [Point(0), Point(1), Point(2), Point(3), Edge(0), Edge(1), Edge(2), Edge(3), Point(0)]);
    st.cycle_handle(false);
    assert_eq!((st.picked_edge(), st.selected_points()), (Some(3), vec![3, 0]), "an edge picks both its points");
}

#[test]
fn the_mouse_over_the_canvas_is_the_crosshair_when_nothing_else_is_active() {
    let mut st = editor();
    let cursor = Vec2::new(0.62, 0.37);
    let over = Pointer { cursor: Some(cursor), ..Pointer::default() };
    assert_eq!(crosshairs(&still(&st, &over)), vec![(1, cursor)], "select tool, mouse over the canvas");
    let corners = st.project.surface(1).unwrap().shape.points().to_vec();
    let hover = Pointer { hover: Some((1, 2)), ..over };
    assert_eq!(crosshairs(&still(&st, &hover)), vec![(1, corners[2])], "a corner under the mouse wins");
    assert!(crosshairs(&still(&st, &Pointer::default())).is_empty(), "mouse off the canvas");
    st.guides = false;
    assert!(still(&st, &over).is_empty(), "Guides on projector switched off");
    st.guides = true;
    st.view = View::Show;
    assert!(still(&st, &over).is_empty(), "never in Show");
}

#[test]
fn hovering_a_surface_brightens_its_outline_and_a_corner_grows_its_ring() {
    let st = editor();
    let none = at_time(&st, &Pointer::default(), &guide_fx::NONE, 0.0);
    let dim = |g: &[Guide]| outlines(g).iter().filter(|o| o.2 == rgba(GUIDE_OTHER)).count();
    assert_eq!(dim(&none), 2, "the two unselected boxes are dim");
    let hover = Pointer { hover_surface: Some(2), ..Pointer::default() };
    let g = at_time(&st, &hover, &guide_fx::NONE, 0.0);
    assert_eq!(dim(&g), 1);
    let front = st.project.surface(2).unwrap().shape.points().to_vec();
    assert!(outlines(&g).contains(&(front, GUIDE_HOVER_OUTLINE, rgba(GUIDE_HOVER))), "full white the same frame");

    let corner = st.project.surface(1).unwrap().shape.points()[1];
    assert!(rings(&none, GUIDE_HOVER_RADIUS).is_empty() && crosses(&none).is_empty());
    let g = at_time(&st, &Pointer { hover: Some((1, 1)), ..Pointer::default() }, &guide_fx::NONE, 0.0);
    assert_eq!(rings(&g, GUIDE_HOVER_RADIUS), vec![(corner, rgba(HANDLE_TR))], "its ring grows");
    assert_eq!(crosses(&g), vec![corner], "with a short crosshair on it");
    assert!(labels(&g).iter().all(|l| !l.starts_with('X')), "no readout for a mere hover");
}

#[test]
fn pressing_a_corner_pulses_thickens_its_edges_and_shows_the_readout() {
    let st = editor();
    let pts = st.project.surface(1).unwrap().shape.points().to_vec();
    let drag = Pointer { dragging: Some((1, 2)), ..Pointer::default() };
    let mut fx = Effects::default();
    fx.observe_press(drag.pressed(), 5.0);
    let g = at_time(&st, &drag, &fx, 5.0);
    assert_eq!(crosshairs(&still(&st, &drag)), vec![(1, pts[2])], "a full-raster crosshair");
    let mut thick = segments(&g, GUIDE_DRAG_EDGE);
    thick.sort_by(|a, b| a.0.x.total_cmp(&b.0.x).then(a.0.y.total_cmp(&b.0.y)));
    let mut want = vec![(pts[1], pts[2]), (pts[2], pts[3])];
    want.sort_by(|a, b| a.0.x.total_cmp(&b.0.x).then(a.0.y.total_cmp(&b.0.y)));
    assert_eq!(thick, want, "the two edges meeting at BR thicken");
    let p = st.current();
    let px = (pts[2] * Vec2::new(p.width as f32, p.height as f32)).round();
    assert!(labels(&g).contains(&format!("X {}  Y {}", px.x, px.y)), "readout in projector pixels: {:?}", labels(&g));
    let pulse = |g: &[Guide]| {
        g.iter().any(|x| matches!(x, Guide::Ring { radius, .. } if *radius > GUIDE_ACTIVE_RADIUS && *radius <= GUIDE_PULSE_RADIUS))
    };
    assert!(!pulse(&g), "the pulse starts at the ring");
    assert!(pulse(&at_time(&st, &drag, &fx, 5.15)), "and grows");
    fx.observe_press(drag.pressed(), 5.2);
    assert!(!pulse(&at_time(&st, &drag, &fx, 5.31)), "once: over after 300 ms though the drag goes on");
    assert!(labels(&at_time(&st, &drag, &fx, 5.31)).iter().any(|l| l.starts_with("X ")), "the readout stays");
}

#[test]
fn dragging_surfaces_tints_them_with_a_crosshair_at_the_centre() {
    let mut st = editor();
    st.selection.set([2, 3]);
    let moving = Pointer { moving: Some(2), ..Pointer::default() };
    let g = at_time(&st, &moving, &guide_fx::NONE, 0.0);
    let tints = fills(&g);
    assert_eq!(tints.len(), 2, "every surface that moves");
    assert!(tints.iter().all(|(_, c)| *c == rgba(GUIDE_TINT)));
    let alpha = f32::from(rgba(GUIDE_TINT)[3]) / 255.0;
    assert!((0.15..=0.2).contains(&alpha), "15-20 % over the content: {alpha}");
    assert_eq!(crosshairs(&still(&st, &moving)), vec![(1, st.project.surface(2).unwrap().shape.centroid())]);
    assert!(fills(&at_time(&st, &Pointer::default(), &guide_fx::NONE, 0.0)).is_empty(), "no tint at rest");
}

#[test]
fn every_selected_surface_is_outlined_the_primary_brighter() {
    let mut st = editor();
    st.selection.set([1, 2, 3]);
    let g = at_time(&st, &Pointer::default(), &guide_fx::NONE, 0.0);
    let o = outlines(&g);
    let primary = st.project.surface(3).unwrap().shape.points().to_vec();
    assert!(o.contains(&(primary, GUIDE_PRIMARY_OUTLINE, rgba(ACCENT))), "the primary: full accent, thicker");
    assert_eq!(o.iter().filter(|x| x.2 == rgba(GUIDE_SELECTED) && x.1 == GUIDE_OUTLINE).count(), 2);
    assert!(rings(&g, GUIDE_POINT_RADIUS).is_empty(), "no point rings while several are selected");
    st.selection.set([2]);
    st.selection.select_point(1);
    let corner = st.project.surface(2).unwrap().shape.points()[1];
    assert_eq!(crosshairs(&still(&st, &Pointer::default())), vec![(1, corner)], "the crosshair on the active point");
}

#[test]
fn the_edited_surface_shows_coloured_corners_with_labels() {
    let st = editor();
    let g = at_time(&st, &Pointer::default(), &guide_fx::NONE, 0.0);
    let colours: Vec<Rgba> = rings(&g, GUIDE_POINT_RADIUS).iter().map(|r| r.1).collect();
    assert_eq!(colours, HANDLES.map(rgba).to_vec(), "TL TR BR BL like the canvas handles");
    assert_eq!(labels(&g), ["TL", "TR", "BR", "BL"]);
}

#[test]
fn edges_highlight_when_hovered_and_carry_the_crosshair_when_dragged() {
    let st = editor();
    let pts = st.project.surface(1).unwrap().shape.points().to_vec();
    let mid = (pts[1] + pts[2]) / 2.0;
    let hover = Pointer { hover_edge: Some((1, 1)), ..Pointer::default() };
    let g = at_time(&st, &hover, &guide_fx::NONE, 0.0);
    assert_eq!(segments(&g, GUIDE_DRAG_EDGE), vec![(pts[1], pts[2])], "the right edge thickens");
    assert_eq!(crosses(&g), vec![mid], "a short crosshair at its middle");
    assert_eq!(crosshairs(&still(&st, &hover)), vec![(1, mid)]);
    let drag = Pointer { dragging_edge: Some((1, 1)), ..Pointer::default() };
    let g = at_time(&st, &drag, &guide_fx::NONE, 0.0);
    assert_eq!(crosshairs(&still(&st, &drag)), vec![(1, mid)], "the full crosshair at the middle while dragging");
    assert!(labels(&g).iter().any(|l| l.starts_with("X ")), "with the readout");
}

#[test]
fn a_transform_drag_outlines_the_selection_with_a_crosshair_at_its_centre() {
    let mut st = editor();
    st.selection.set([2, 3]);
    let (lo, hi) = selection_bounds(&st).unwrap();
    let t = Pointer { transforming: true, ..Pointer::default() };
    assert_eq!(crosshairs(&still(&st, &t)), vec![(1, (lo + hi) / 2.0)]);
    let g = at_time(&st, &t, &guide_fx::NONE, 0.0);
    assert_eq!(outlines(&g).iter().filter(|o| o.2 == rgba(ACCENT) || o.2 == rgba(GUIDE_SELECTED)).count(), 2);
}

#[test]
fn the_pen_shows_its_points_a_crosshair_at_the_mouse_and_a_close_ring() {
    let mut st = editor();
    st.tool = Tool::Pen;
    let pen = [Vec2::new(0.2, 0.2), Vec2::new(0.4, 0.2), Vec2::new(0.3, 0.4)];
    let cursor = Vec2::new(0.3, 0.5);
    let p = Pointer { pen: &pen, cursor: Some(cursor), ..Pointer::default() };
    let g = still(&st, &p);
    assert_eq!(crosshairs(&g), vec![(1, cursor)]);
    let set = &g[&1];
    let band = set.guides.iter().find_map(|x| match x {
        Guide::Path { points, closed: false, .. } => Some(points.clone()),
        _ => None,
    });
    assert_eq!(band, Some(vec![pen[0], pen[1], pen[2], cursor]), "the rubber band runs to the mouse");
    assert_eq!(rings(&set.guides, GUIDE_PEN_RADIUS).len(), 3);
    assert!(rings(&set.guides, GUIDE_CLOSE_RADIUS).is_empty());
    let close = Pointer { close_ready: true, cursor: Some(pen[0]), ..p };
    assert_eq!(rings(&still(&st, &close)[&1].guides, GUIDE_CLOSE_RADIUS).len(), 1, "close here");
}

#[test]
fn a_nudge_flashes_for_200_ms_and_a_list_pick_pulses_for_400_ms() {
    let mut st = editor();
    let mut fx = Effects::default();
    let flash_rings = |g: &[Guide]| rings(g, GUIDE_HOVER_RADIUS + 6.0).len();
    st.selection.select_point(0);
    fx.start(Target::Point(1, 0), Kind::Nudge, 1.0);
    assert_eq!(flash_rings(&at_time(&st, &Pointer::default(), &fx, 1.0)), 1);
    assert_eq!(flash_rings(&at_time(&st, &Pointer::default(), &fx, 1.19)), 1);
    assert_eq!(flash_rings(&at_time(&st, &Pointer::default(), &fx, 1.2)), 0, "gone after 200 ms");
    fx.start(Target::Edge(1, 2), Kind::Nudge, 2.0);
    assert_eq!(
        segments(&at_time(&st, &Pointer::default(), &fx, 2.1), GUIDE_FLASH_WIDTH + 2.0).len(),
        1,
        "an edge flashes"
    );
    fx.start(Target::Surface(2), Kind::Nudge, 3.0);
    let g = at_time(&st, &Pointer::default(), &fx, 3.05);
    assert_eq!(fills(&g).len(), 1, "a surface flashes as a whole");

    fx.start(Target::Surface(3), Kind::Identify, 4.0);
    let alpha = |fx: &Effects, t: f64| fills(&at_time(&st, &Pointer::default(), fx, t)).first().map_or(0, |f| f.1[3]);
    assert!(alpha(&fx, 4.2) > alpha(&fx, 4.05) && alpha(&fx, 4.2) > alpha(&fx, 4.35), "up and down, like Identify");
    assert_eq!(alpha(&fx, 4.4), 0, "over after 400 ms");
    fx.reduce_motion = true;
    assert_eq!(alpha(&fx, 4.05), alpha(&fx, 4.35), "Reduce motion: steady instead of pulsing");
}

#[test]
fn guides_never_show_in_show_blackout_or_when_off() {
    let mut st = editor();
    st.cycle_handle(true);
    let none = Pointer::default();
    assert!(!still(&st, &none).is_empty());
    st.view = View::Room;
    assert!(!still(&st, &none).is_empty(), "the 3D room shows them too");
    st.view = View::Show;
    assert!(still(&st, &none).is_empty());
    st.view = View::Map;
    st.blackout = true;
    assert!(still(&st, &none).is_empty());
    st.blackout = false;
    st.project.projectors[0].blackout = true;
    assert!(still(&st, &none).is_empty(), "a blacked-out projector stays black");
    st.project.projectors[0].blackout = false;
    st.guides = false;
    assert!(still(&st, &none).is_empty());
}

#[test]
fn guides_follow_the_guide_size_and_are_editor_state_only() {
    let st = editor();
    let g = build(&st, &Pointer::default(), &Frame { scale: 1.5, ..Frame::default() });
    assert_eq!(g[&1].scale, 1.5, "Large");
    let mut st = EditorState::new(Project::default(), None);
    assert!(st.guides, "on for every new editor");
    st.guides = false;
    st.replace_project(Project::default(), None);
    assert!(!st.guides, "opening another project keeps the switch");
    let text = st.project.to_ron().unwrap();
    assert!(!text.contains("guides"), "never saved in the project file");
}

#[test]
fn masks_get_a_dashed_outline_and_the_mask_tool_shows_what_it_draws() {
    let mut st = editor();
    st.project.surface_mut(2).unwrap().role = lumencast_core::Role::Mask;
    let g = still(&st, &Pointer::default());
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
    // Hovering the mask brightens its dashes like any outline.
    let hover = still(&st, &Pointer { hover_surface: Some(2), ..Pointer::default() });
    assert!(hover[&1]
        .guides
        .iter()
        .any(|x| matches!(x, Guide::Path { closed: false, color, .. } if *color == rgba(GUIDE_HOVER))));
    // Selected, it is outlined like any selected surface.
    st.selection.set([2]);
    let sel = still(&st, &Pointer::default());
    assert!(outlines(&sel[&1].guides).iter().any(|(p, _, c)| *p == mask && *c == rgba(ACCENT)));
    st.selection.set([1]);
    st.tool = Tool::Mask;
    let rect = Pointer { new_rect: Some((Vec2::new(0.2, 0.2), Vec2::new(0.4, 0.5))), ..Pointer::default() };
    let g = still(&st, &rect);
    assert!(g[&1]
        .guides
        .iter()
        .any(|x| matches!(x, Guide::Path { points, closed: true, .. } if points[2] == Vec2::new(0.4, 0.5))));
    let pen = [Vec2::new(0.2, 0.2), Vec2::new(0.4, 0.2), Vec2::new(0.4, 0.4)];
    let close = Pointer { pen: &pen, cursor: Some(Vec2::new(0.2, 0.2)), close_ready: true, ..Pointer::default() };
    let g = still(&st, &close);
    assert_eq!(rings(&g[&1].guides, GUIDE_CLOSE_RADIUS).len(), 1, "the Mask tool's points close like the pen's");
}

/// The readout pill, as a box in reference pixels on a `[w, h]` raster at Medium.
fn readout_box(g: &[Guide], size: [u32; 2]) -> (Vec2, Vec2) {
    let px = Vec2::new(size[0] as f32, size[1] as f32) / unit(size, 1.0);
    g.iter()
        .find_map(|x| match x {
            Guide::Label { at, offset, text, .. } if text.starts_with("X ") => {
                let lo = *at * px + *offset;
                Some((lo, lo + label_size(text, 1.0)))
            }
            _ => None,
        })
        .expect("a readout")
}

#[test]
fn the_readout_stays_on_the_raster_and_off_the_points_label_and_ring() {
    let mut st = editor();
    let size = [st.current().width, st.current().height];
    let px = Vec2::new(size[0] as f32, size[1] as f32);
    // Corners pushed close to every raster edge and corner, plus the sample's own corners.
    let spots = [
        [Vec2::new(0.06, 0.08), Vec2::new(0.60, 0.08), Vec2::new(0.60, 0.90), Vec2::new(0.06, 0.90)],
        [Vec2::new(0.01, 0.01), Vec2::new(0.99, 0.01), Vec2::new(0.99, 0.99), Vec2::new(0.01, 0.99)],
        [Vec2::new(0.30, 0.97), Vec2::new(0.70, 0.97), Vec2::new(0.70, 0.995), Vec2::new(0.30, 0.995)],
    ];
    for corners in spots {
        st.project.surface_mut(1).unwrap().shape = Shape::Quad { corners };
        for (i, corner) in corners.iter().enumerate() {
            let drag = Pointer { dragging: Some((1, i)), ..Pointer::default() };
            let g = &still(&st, &drag)[&1].guides;
            let (lo, hi) = readout_box(g, size);
            assert!(lo.cmpge(Vec2::ZERO).all() && hi.cmple(px).all(), "corner {i} at {corner:?}: {lo:?}..{hi:?}");
            let at = *corner * px;
            let name = point_name(true, i);
            let label = g
                .iter()
                .find_map(|x| match x {
                    Guide::Label { offset, text, .. } if *text == name => Some(*offset),
                    _ => None,
                })
                .unwrap();
            let l_lo = (at + label).clamp(Vec2::ZERO, px - label_size(&name, 1.0));
            let l_hi = l_lo + label_size(&name, 1.0);
            let apart = hi.x <= l_lo.x || l_hi.x <= lo.x || hi.y <= l_lo.y || l_hi.y <= lo.y;
            assert!(apart, "corner {i} at {corner:?}: the readout covers its label");
            let nearest = at.clamp(lo, hi);
            assert!((nearest - at).length() > GUIDE_ACTIVE_RADIUS + 2.0, "corner {i}: the readout touches the ring");
        }
    }
    // In the open the pill sits below right, outside the surface.
    st.project.surface_mut(1).unwrap().shape =
        Shape::Quad { corners: [Vec2::new(0.2, 0.2), Vec2::new(0.5, 0.2), Vec2::new(0.5, 0.6), Vec2::new(0.2, 0.6)] };
    let drag = Pointer { dragging: Some((1, 2)), ..Pointer::default() };
    let (lo, _) = readout_box(&still(&st, &drag)[&1].guides, size);
    let at = Vec2::new(0.5, 0.6) * px;
    assert!(lo.x > at.x && lo.y > at.y, "below right of BR: {lo:?}");
}
