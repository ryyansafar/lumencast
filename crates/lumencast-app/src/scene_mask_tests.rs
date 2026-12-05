//! How masks and Scene surfaces work with the selection: the marquee and the hit tests, copy
//! and paste, drags of locked masks, Make mask / Make normal surface and multi-surface Look editing.
//! No GPU needed (the whole-editor checks are in `ui_masks.rs`).

use glam::Vec2;
use lumencast_core::{sample, Command, Role, ScenePreset, SourceKind, Viewer};

use crate::edit::Clipboard;
use crate::look;
use crate::selection::{hit_unlocked, marquee};
use crate::state::EditorState;

/// Boxes and wall with the wall (S1, the bottom of the list) turned into a mask over the box
/// front (S2), and the box front showing a scene.
fn editor() -> EditorState {
    let mut st = EditorState::new(sample::boxes_and_wall(), None);
    for line in ["role 1 mask", "points 1 0.70 0.60 0.90 0.60 0.90 0.80 0.70 0.80", "source 2 scene tunnel"] {
        Command::parse(line).unwrap().apply(&mut st.project).unwrap();
    }
    st
}

#[test]
fn masks_are_hit_first_and_locked_masks_let_clicks_through() {
    let mut st = editor();
    let on_mask = Vec2::new(0.8, 0.7);
    assert_eq!(hit_unlocked(st.current(), on_mask), Some(1), "the mask is drawn on top, so it is hit first");
    st.project.surface_mut(1).unwrap().locked = true;
    assert_eq!(hit_unlocked(st.current(), on_mask), Some(2), "a locked mask lets the click through");
    assert_eq!(st.current().hit_test(on_mask), Some(1), "the plain hit test still finds it (right-click)");
}

#[test]
fn the_marquee_selects_masks_too_but_not_locked_ones() {
    let mut st = editor();
    let (a, b) = (Vec2::new(0.65, 0.5), Vec2::new(0.95, 0.95));
    let hits = marquee(st.current(), a, b, true);
    assert_eq!(hits, [2, 1], "box front and the mask, bottom to top as drawn (masks last)");
    st.selection.set(hits);
    assert_eq!(st.selection.primary(), Some(1), "the mask, drawn last, is the primary");
    st.project.surface_mut(1).unwrap().locked = true;
    assert_eq!(marquee(st.current(), a, b, true), [2], "a locked mask is left out like any locked surface");
}

#[test]
fn a_drag_never_moves_a_locked_mask() {
    let mut st = editor();
    st.project.surface_mut(1).unwrap().locked = true;
    let (mask, front) = (st.project.surface(1).unwrap().shape.clone(), st.project.surface(2).unwrap().shape.clone());
    st.selection.set([1, 2]);
    st.move_selection(Vec2::new(0.05, 0.0));
    assert_eq!(st.project.surface(1).unwrap().shape, mask, "the locked mask stays");
    assert_ne!(st.project.surface(2).unwrap().shape, front, "the unlocked surface moves");
    st.selection.set([1]);
    st.selection.set_points([0, 1]);
    assert!(st.edit_surface().is_none(), "a locked mask has no points to drag");
    st.move_selection(Vec2::new(0.05, 0.0));
    assert_eq!(st.project.surface(1).unwrap().shape, mask);
}

#[test]
fn copy_and_paste_keep_the_role_the_scene_and_its_viewer() {
    let mut st = editor();
    let viewer = Viewer { distance: 2.5, height: 1.1, offset: -0.4 };
    let s = st.project.surface_mut(2).unwrap();
    s.world.viewer = viewer;
    s.world.size = Some([1.2, 0.8]);
    s.locked = true;
    st.selection.set([1, 2]);
    assert!(st.copy_selected());
    // Through the system clipboard text too, as into another Lumencast window.
    let text = st.clipboard.to_text();
    st.clipboard.adopt(Clipboard::from_text(&text).expect("Lumencast clipboard text"));
    assert_eq!(st.paste(), 2);
    let pasted = st.selection.ids().to_vec();
    let (mask, scene) = (st.project.surface(pasted[0]).unwrap(), st.project.surface(pasted[1]).unwrap());
    assert!(mask.is_mask(), "the copied mask stays a mask");
    assert_eq!(scene.source.kind, SourceKind::scene(ScenePreset::Tunnel));
    assert_eq!((scene.world.viewer, scene.world.size), (viewer, Some([1.2, 0.8])), "the viewer placement is kept");
    assert!(scene.locked && !mask.locked, "the lock is copied as it was");
    st.selection.set([2]);
    st.duplicate_selected();
    let dup = st.project.surface(st.selection.primary().unwrap()).unwrap();
    assert_eq!((dup.role, dup.world.viewer), (Role::Content, viewer), "duplicate keeps them as well");
}

#[test]
fn make_mask_and_make_content_apply_to_the_whole_selection() {
    let mut st = editor();
    st.selection.set([1, 2]);
    st.toggle_mask();
    assert!(st.selected_surfaces().iter().all(|s| s.is_mask()), "one content surface selected: all become masks");
    st.toggle_mask();
    assert!(st.selected_surfaces().iter().all(|s| !s.is_mask()), "all masks: all become content");
    st.undo();
    assert!(st.project.surface(1).unwrap().is_mask() && st.project.surface(2).unwrap().is_mask(), "one step");
}

#[test]
fn look_edits_two_scene_surfaces_value_by_value() {
    let mut st = EditorState::new(sample::boxes_and_wall(), None);
    for line in ["source 2 scene tunnel", "source 3 scene cubes", "scene 3 depth 0.8", "viewer 3 6 1.5 0.5"] {
        Command::parse(line).unwrap().apply(&mut st.project).unwrap();
    }
    st.selection.set([3, 2]);
    let mixed = look::mixed(&st.selected_surfaces());
    for label in ["Scene", "Depth", "Viewer"] {
        assert!(mixed.contains(&label), "{label} differs: {mixed:?}");
    }
    for label in ["Source", "Contrast", "Light", "Wall size", "Mask"] {
        assert!(!mixed.contains(&label), "{label} is the same: {mixed:?}");
    }
    // The primary (S2) gets a new punch and viewer distance in the Look section.
    let before = st.project.surface(2).unwrap().clone();
    let mut after = before.clone();
    if let SourceKind::Scene { punch, .. } = &mut after.source.kind {
        *punch = 0.9;
    }
    after.world.viewer.distance = 3.0;
    look::apply_change(&before, &after, st.project.surface_mut(3).unwrap());
    let other = st.project.surface(3).unwrap();
    let SourceKind::Scene { preset, depth, punch, .. } = other.source.kind else { panic!("still a scene") };
    assert_eq!((preset, depth, punch), (ScenePreset::Cubes, 0.8, 0.9), "only the punch is copied");
    assert_eq!(other.world.viewer, Viewer { distance: 3.0, height: 1.5, offset: 0.5 }, "only the distance");
    // A pattern surface in the selection takes the whole scene, as a source change would.
    let mut pattern = st.project.surface(1).unwrap().clone();
    look::apply_change(&before, &after, &mut pattern);
    assert_eq!(pattern.source.kind, after.source.kind);
    // Make normal surface on a mask primary turns the other selected masks back too.
    let mask = lumencast_core::Surface { role: Role::Mask, ..before.clone() };
    let mut other_mask = lumencast_core::Surface { role: Role::Mask, ..st.project.surface(3).unwrap().clone() };
    look::apply_change(&mask, &before, &mut other_mask);
    assert_eq!(other_mask.role, Role::Content);
}
