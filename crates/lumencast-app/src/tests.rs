//! Headless UI tests: run the panels without any input and check nothing changes by itself.

use eframe::egui;
use lumencast_camera::Permission;
use lumencast_core::{Command, Project};

use crate::cameras::Cameras;
use crate::source_ui::SourceEnv;
use crate::state::EditorState;
use crate::{look, room_panel, state::View};

fn run_frames(st: &mut EditorState, frames: usize) {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut cameras = Cameras::offline(Permission::NotAsked);
    for _ in 0..frames {
        let mut full = ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut env = SourceEnv { cameras: &mut cameras, image: None };
            look::show(ui, st, None, &mut env);
            room_panel::show(ui, st, "");
        });
        full.textures_delta.clear();
    }
}

#[test]
fn camera_image_and_react_controls_do_not_modify_project_without_input() {
    for lines in [
        ["source 1 camera FaceTime HD Camera", "react 1 on size", "mirror 1 off"],
        ["source 1 image show/poster.png", "react 1 on", "rest 1 0.4"],
        ["react 1 on speed", "react-camera 1 USB Camera", "sensitivity 1 0.9"],
    ] {
        let mut project = Project::default();
        for line in lines {
            Command::parse(line).unwrap().apply(&mut project).unwrap();
        }
        for advanced in [false, true] {
            let mut st = EditorState::new(project.clone(), None);
            st.advanced = advanced;
            run_frames(&mut st, 3);
            assert_eq!(st.project, project, "{lines:?} advanced={advanced}");
            assert!(!st.dirty && !st.can_undo(), "{lines:?}");
        }
    }
}

#[test]
fn panels_do_not_modify_project_without_input() {
    let mut st = EditorState::new(Project::default(), None);
    st.view = View::Room;
    let before = st.project.clone();
    run_frames(&mut st, 3);
    assert_eq!(st.project, before);
    assert!(!st.dirty, "project marked unsaved without any user input");
    assert!(!st.can_undo());
}

#[test]
fn advanced_panels_do_not_modify_project_without_input() {
    let mut st = EditorState::new(Project::default(), None);
    st.advanced = true;
    let before = st.project.clone();
    run_frames(&mut st, 3);
    assert_eq!(st.project, before);
    assert!(!st.dirty);
}

#[test]
fn undo_redo_round_trip() {
    let mut st = EditorState::new(Project::default(), None);
    let original = st.project.clone();
    st.checkpoint();
    st.project.projectors[0].surfaces[0].opacity = 0.3;
    st.undo();
    assert_eq!(st.project, original);
    st.redo();
    assert_eq!(st.project.projectors[0].surfaces[0].opacity, 0.3);
}

#[test]
fn panels_are_stable_with_several_projectors() {
    let mut project = Project::default();
    let p2 = project.add_projector();
    project.add_quad(p2, "Second", lumencast_core::Shape::default_quad_corners()).unwrap();
    let mut st = EditorState::new(project, None);
    st.view = View::Room;
    st.advanced = true;
    st.select_projector(p2);
    let before = st.project.clone();
    run_frames(&mut st, 3);
    assert_eq!(st.project, before);
    assert_eq!(st.projector, p2);
}

#[test]
fn opening_another_project_keeps_live_state_but_leaves_the_show() {
    let mut st = EditorState::new(Project::default(), None);
    st.blackout = true;
    st.advanced = true;
    st.view = View::Show;
    st.replace_project(lumencast_core::sample::boxes_and_wall(), None);
    assert!(st.blackout, "a blackout stays on until someone turns it off");
    assert!(st.advanced);
    assert_eq!(st.view, View::Map);
    assert_eq!(st.status, "Ready");
}

#[test]
fn undo_and_blackout_toggle_never_change_blackout() {
    let mut st = EditorState::new(Project::default(), None);
    st.checkpoint();
    st.project.projectors[0].surfaces[0].opacity = 0.3;
    st.project.projectors[0].blackout = true;
    st.undo();
    assert_eq!(st.project.projectors[0].surfaces[0].opacity, 1.0);
    assert!(st.project.projectors[0].blackout, "undo must not switch a blacked-out projector on");
    st.project.projectors[0].blackout = false;
    st.redo();
    assert!(!st.project.projectors[0].blackout, "redo must not black out");
}

#[test]
fn selecting_a_surface_switches_projector() {
    let mut project = Project::default();
    let p2 = project.add_projector();
    let s2 = project.add_quad(p2, "Second", lumencast_core::Shape::default_quad_corners()).unwrap();
    let mut st = EditorState::new(project, None);
    st.select_surface(Some(s2));
    assert_eq!(st.projector, p2);
    assert_eq!(st.delete_selected().as_deref(), Some("Second deleted"));
    assert!(st.project.surface(s2).is_none());
    assert_eq!(st.projector, p2);
}

#[test]
fn undo_brings_back_the_selection_and_its_projector() {
    let mut project = lumencast_core::sample::boxes_and_wall();
    let p2 = project.add_projector();
    let mut st = EditorState::new(project, None);
    st.selection.set([1, 2]);
    st.checkpoint();
    st.project.surface_mut(1).unwrap().opacity = 0.3;
    st.select_projector(p2);
    assert!(st.selection.is_empty());
    st.undo();
    assert_eq!((st.projector, st.selection.ids()), (1, &[1, 2][..]), "back on P1 with S1 S2 selected");
    st.redo();
    assert_eq!(st.project.surface(1).unwrap().opacity, 0.3);
}

#[test]
fn several_surfaces_are_edited_at_once_and_mixed_values_are_named() {
    let mut st = EditorState::new(lumencast_core::sample::boxes_and_wall(), None);
    st.selection.set([2, 3, 1]);
    let all = st.selected_surfaces();
    assert!(look::mixed(&all).contains(&"Pattern"), "the sample's surfaces show different patterns");
    assert!(!look::mixed(&all).contains(&"Brightness"));
    let before = st.project.surface(1).unwrap().clone();
    let mut after = before.clone();
    after.opacity = 0.4;
    for id in [2, 3] {
        let pattern = st.project.surface(id).unwrap().source.pattern;
        look::apply_change(&before, &after, st.project.surface_mut(id).unwrap());
        let s = st.project.surface(id).unwrap();
        assert_eq!((s.opacity, s.source.pattern), (0.4, pattern), "only the changed value is copied");
    }
}
