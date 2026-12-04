//! Tests for `edit.rs`: every operation on many surfaces is one undo step.

use lumencast_core::{sample, Pattern, Project, SourceKind};

use super::*;

fn editor() -> EditorState {
    EditorState::new(sample::boxes_and_wall(), None)
}

fn ids(st: &EditorState) -> Vec<u32> {
    st.surface_ids()
}

#[test]
fn delete_of_many_is_one_undo_step_that_brings_the_selection_back() {
    let mut st = editor();
    st.selection.set([1, 3]);
    assert_eq!(st.delete_selected().as_deref(), Some("2 surfaces deleted"));
    assert_eq!(ids(&st), [2]);
    assert!(st.selection.is_empty());
    st.undo();
    assert_eq!(ids(&st), [1, 2, 3], "one undo brings both back");
    assert_eq!(st.selection.ids(), [1, 3], "and selects them again");
    assert!(!st.can_undo());
    st.selection.set([2]);
    assert_eq!(st.delete_selected().as_deref(), Some("Box front deleted"));
}

#[test]
fn duplicate_and_paste_of_many_are_one_step_each_and_offset_by_ten_pixels() {
    let mut st = editor();
    st.selection.set([2, 3]);
    st.duplicate_selected();
    assert_eq!(ids(&st), [1, 2, 3, 4, 5]);
    assert_eq!(st.selection.ids(), [4, 5], "the copies are selected");
    let px = |a: Vec2, b: Vec2| (b - a) * Vec2::new(1920.0, 1080.0);
    let (orig, copy) = (st.project.surface(2).unwrap(), st.project.surface(4).unwrap());
    assert!((px(orig.shape.points()[0], copy.shape.points()[0]) - Vec2::splat(10.0)).length() < 1e-3);
    assert_eq!((copy.name.as_str(), &copy.source), ("Box front copy", &orig.source));
    st.undo();
    assert_eq!(ids(&st), [1, 2, 3], "one step");
    assert_eq!(st.selection.ids(), [2, 3]);

    assert!(st.copy_selected());
    let depth = st.undo_depth();
    assert_eq!(st.paste(), 2);
    assert_eq!(st.undo_depth(), depth + 1, "paste is one step");
    assert_eq!(st.paste(), 2);
    let second = st.selection.ids().to_vec();
    let first = st.project.surface(second[0]).unwrap().shape.points()[0];
    let orig = st.project.surface(2).unwrap().shape.points()[0];
    assert!((px(orig, first) - Vec2::splat(20.0)).length() < 1e-3, "each paste lands another 10 px away");
    assert_eq!(st.project.surface(second[0]).unwrap().name, "Box front", "pastes keep their names");
    st.undo();
    st.undo();
    assert_eq!(ids(&st), [1, 2, 3]);
}

#[test]
fn the_clipboard_goes_through_text_and_into_another_project() {
    let mut st = editor();
    st.selection.set([1, 2]);
    st.copy_selected();
    let text = st.clipboard.to_text();
    assert!(text.contains("lumencast_clipboard"), "{text}");
    let back = Clipboard::from_text(&text).expect("our own text reads back");
    assert_eq!((back.surfaces.len(), back.look.is_some()), (2, true));
    assert!(Clipboard::from_text("just some words").is_none());
    assert!(Clipboard::from_text("(surfaces: [], look: None)").is_none(), "untagged text is not ours");

    let mut other = EditorState::new(Project::default(), None);
    other.clipboard.adopt(back);
    assert_eq!(other.paste(), 2);
    let names: Vec<String> = other.selected_surfaces().iter().map(|s| s.name.clone()).collect();
    assert_eq!(names, ["Wall", "Box front"]);
    st.replace_project(Project::default(), None);
    assert_eq!(st.clipboard.surfaces.len(), 2, "opening another project keeps the clipboard");
}

#[test]
fn copy_and_paste_look_onto_many_in_one_step() {
    let mut st = editor();
    st.project.surface_mut(1).unwrap().source.pattern = Pattern::Plasma;
    st.project.surface_mut(1).unwrap().opacity = 0.5;
    st.selection.set([1]);
    assert!(st.copy_look());
    st.selection.set([2, 3]);
    let shapes: Vec<Shape> = [2, 3].map(|id| st.project.surface(id).unwrap().shape.clone()).to_vec();
    assert_eq!(st.paste_look(), 2);
    for (id, shape) in [2, 3].into_iter().zip(shapes) {
        let s = st.project.surface(id).unwrap();
        assert_eq!((s.source.pattern, s.opacity), (Pattern::Plasma, 0.5));
        assert_eq!(s.shape, shape, "the shape stays");
    }
    st.undo();
    assert_ne!(st.project.surface(2).unwrap().source.pattern, Pattern::Plasma, "one step");
    assert_eq!(st.paste_look(), 2);
    assert_eq!(st.paste_look(), 0, "nothing changes, no undo step");
}

#[test]
fn hide_lock_and_same_source() {
    let mut st = editor();
    st.selection.set([1, 2]);
    st.toggle_hidden();
    assert!(st.selected_surfaces().iter().all(|s| !s.enabled));
    st.toggle_hidden();
    assert!(st.selected_surfaces().iter().all(|s| s.enabled));
    st.project.surface_mut(1).unwrap().locked = true;
    st.toggle_locked();
    assert!(st.selected_surfaces().iter().all(|s| s.locked), "one unlocked: lock them all");
    st.toggle_locked();
    assert!(st.selected_surfaces().iter().all(|s| !s.locked));

    st.project.surface_mut(3).unwrap().source.pattern = Pattern::TestCard;
    st.selection.set([1]);
    st.select_same_source();
    assert_eq!(st.selection.ids(), [3, 1], "both test cards, the primary stays the primary");
    st.project.surface_mut(2).unwrap().source.kind = SourceKind::camera();
    st.selection.set([2]);
    st.select_same_source();
    assert_eq!(st.selection.ids(), [2]);
}

#[test]
fn select_all_and_invert_stay_on_the_projector_being_edited() {
    let mut project = sample::boxes_and_wall();
    let p2 = project.add_projector();
    project.add_quad(p2, "Other", Shape::default_quad_corners()).unwrap();
    let mut st = EditorState::new(project, None);
    st.select_all();
    assert_eq!(st.selection.ids(), [1, 2, 3]);
    st.selection.set([2]);
    st.invert_selection();
    assert_eq!(st.selection.ids(), [1, 3]);
}

#[test]
fn stacking_order_moves_the_selection_together() {
    let mut st = EditorState::new(sample::empty("x"), None);
    for _ in 0..5 {
        st.project.add_quad(st.projector, "", Shape::default_quad_corners()).unwrap();
    }
    st.selection.set([1, 2]);
    st.reorder(Order::Forward);
    assert_eq!(ids(&st), [3, 1, 2, 4, 5]);
    st.reorder(Order::Front);
    assert_eq!(ids(&st), [3, 4, 5, 1, 2]);
    let depth = st.undo_depth();
    st.reorder(Order::Front);
    assert_eq!(st.undo_depth(), depth, "already in front: no undo step");
    st.reorder(Order::Backward);
    assert_eq!(ids(&st), [3, 4, 1, 2, 5]);
    st.reorder(Order::Back);
    assert_eq!(ids(&st), [1, 2, 3, 4, 5]);
}

#[test]
fn shape_operations_skip_locked_surfaces() {
    let mut st = editor();
    st.selection.set([1, 2]);
    st.project.surface_mut(2).unwrap().locked = true;
    let box_front = st.project.surface(2).unwrap().shape.clone();
    st.fit_to_raster();
    assert_eq!(st.project.surface(1).unwrap().shape.points(), [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y]);
    assert_eq!(st.project.surface(2).unwrap().shape, box_front, "locked: not fitted");
    st.nudge(1.0, 0.0);
    assert_eq!(st.project.surface(2).unwrap().shape, box_front, "locked: not nudged");
    st.convert_to_polygon();
    assert!(matches!(st.project.surface(1).unwrap().shape, Shape::Polygon { .. }));
    assert!(matches!(st.project.surface(2).unwrap().shape, Shape::Quad { .. }));
}

#[test]
fn point_operations_on_a_drawn_shape() {
    let mut st = editor();
    st.selection.set([1]);
    st.convert_to_polygon();
    st.insert_point_after(1, 0);
    let pts = st.project.surface(1).unwrap().shape.points().to_vec();
    assert_eq!(pts.len(), 5);
    assert_eq!(pts[1], (pts[0] + pts[2]) / 2.0, "halfway along the edge");
    assert_eq!(st.selected_point(), Some(1), "the new point is picked");
    st.select_all_points();
    assert_eq!(st.selected_points(), [0, 1, 2, 3, 4]);
    st.nudge(10.0, 0.0);
    let moved = st.project.surface(1).unwrap().shape.points().to_vec();
    assert!(moved.iter().zip(&pts).all(|(a, b)| ((*a - *b).x * 1920.0 - 10.0).abs() < 1e-2), "all points moved");
    st.delete_point(1, 1);
    st.delete_point(1, 1);
    assert_eq!(st.project.surface(1).unwrap().shape.points().len(), 3);
    st.delete_point(1, 0);
    assert_eq!(st.project.surface(1).unwrap().shape.points().len(), 3, "a shape keeps three points");
    st.reset_point(1, 0);
    let p = st.project.surface(1).unwrap().shape.points().to_vec();
    assert_eq!(p[0], (p[2] + p[1]) / 2.0);
}

#[test]
fn new_rectangle_here_stays_inside_the_image() {
    let mut st = editor();
    st.new_rect(Some(Vec2::new(0.98, 0.5)));
    let s = st.project.surface(st.selection.primary().unwrap()).unwrap();
    assert!((s.shape.points()[1].x - 1.0).abs() < 1e-5, "pushed back inside the image");
    assert!((s.shape.points()[0].x - 0.7).abs() < 1e-5);
    st.new_rect(None);
    let s = st.project.surface(st.selection.primary().unwrap()).unwrap();
    assert_eq!(s.shape.points(), [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y]);
}
