//! Scene sources, Quick placement (real size and viewer) and masks: files, commands, geometry.

use glam::Vec2;

use crate::scene::{QuickPlacement, Viewer, DEFAULT_DEPTH, DEFAULT_LIGHT, DEFAULT_PUNCH};
use crate::{Command, CoreError, Project, Role, ScenePreset, Shape, SourceKind};

/// Written before sources existed, and by the build before scenes and masks.
const PATTERNS_ONLY: &str = include_str!("fixtures/format2_patterns_only.ron");
const BEFORE_SCENES: &str = include_str!("fixtures/format2_before_scenes.ron");

fn run(p: &mut Project, line: &str) -> Result<String, CoreError> {
    Command::parse(line).and_then(|c| c.apply(p))
}

fn err(p: &mut Project, line: &str) -> String {
    run(p, line).unwrap_err().to_string()
}

fn kind(p: &Project, id: u32) -> SourceKind {
    p.surface(id).unwrap().source.kind.clone()
}

#[test]
fn files_from_before_scenes_and_masks_load_unchanged() {
    for text in [PATTERNS_ONLY, BEFORE_SCENES] {
        let p = Project::from_ron(text).unwrap();
        for s in p.surfaces() {
            assert_eq!(s.role, Role::Content, "S{} is content", s.id);
            assert_eq!(s.world, QuickPlacement::default(), "S{} has the default placement", s.id);
        }
        assert_eq!(Project::from_ron(&p.to_ron().unwrap()).unwrap(), p, "survives a save and reload");
    }
    let p = Project::from_ron(BEFORE_SCENES).unwrap();
    assert_eq!(kind(&p, 1), SourceKind::Image { path: "media/poster.png".into() });
    assert_eq!(kind(&p, 2), SourceKind::Camera { device: Some("FaceTime HD Camera".into()), mirror: false });
    let s2 = p.surface(2).unwrap();
    assert_eq!((s2.enabled, s2.opacity, s2.source.scale), (false, 0.5, 1.5));
    assert_eq!(s2.react.as_ref().map(|r| r.sensitivity), Some(0.8));
    assert_eq!(p.projectors[0].target, crate::OutputTarget::Display { name: "EPSON PJ".into() });
}

#[test]
fn scene_viewer_size_and_role_round_trip_through_the_file() {
    let mut p = Project::default();
    let pid = p.projectors[0].id;
    let mask = p.add_quad(pid, "Plant", Shape::default_quad_corners()).unwrap();
    run(&mut p, "source 1 scene tunnel").unwrap();
    run(&mut p, "scene 1 depth 0.8").unwrap();
    run(&mut p, "scene 1 punch 1").unwrap();
    run(&mut p, "scene 1 light 270").unwrap();
    run(&mut p, "viewer 1 5.5 1.7 -0.4").unwrap();
    run(&mut p, "size 1 2.5 1.5").unwrap();
    run(&mut p, &format!("role {mask} mask")).unwrap();
    let text = p.to_ron().unwrap();
    for want in ["Scene(", "preset: Tunnel", "depth: 0.8", "punch: 1.0", "light: 270.0", "role: Mask"] {
        assert!(text.contains(want), "{want} missing from {text}");
    }
    assert!(text.contains("distance: 5.5") && text.contains("offset: -0.4") && text.contains("size: Some((2.5, 1.5))"));
    let back = Project::from_ron(&text).unwrap();
    assert_eq!(back, p);
    let s = back.surface(1).unwrap();
    assert_eq!(s.source.kind, SourceKind::Scene { preset: ScenePreset::Tunnel, depth: 0.8, punch: 1.0, light: 270.0 });
    assert_eq!(s.world.viewer, Viewer { distance: 5.5, height: 1.7, offset: -0.4 });
    assert_eq!(s.world.size, Some([2.5, 1.5]));
    assert!(back.surface(mask).unwrap().is_mask());
}

/// Replaces the `(...)` value that follows `key` in RON text.
fn replace_value(text: &str, key: &str, value: &str) -> String {
    let start = text.find(key).unwrap_or_else(|| panic!("{key} not in {text}")) + key.len();
    let mut depth = 0;
    let end = text[start..]
        .char_indices()
        .find_map(|(i, c)| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            (depth == 0 && c == ')').then_some(start + i + 1)
        })
        .expect("balanced");
    format!("{}{value}{}", &text[..start], &text[end..])
}

#[test]
fn hand_written_scenes_get_defaults_for_what_they_leave_out() {
    let text = Project::default().to_ron().unwrap().replace("kind: Pattern", "kind: Scene(preset: Cubes)");
    let text = replace_value(&text, "world: ", "(viewer: (distance: 6.0))");
    let p = Project::from_ron(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
    let s = &p.projectors[0].surfaces[0];
    assert_eq!(
        s.source.kind,
        SourceKind::Scene {
            preset: ScenePreset::Cubes,
            depth: DEFAULT_DEPTH,
            punch: DEFAULT_PUNCH,
            light: DEFAULT_LIGHT
        }
    );
    assert_eq!(s.world.viewer, Viewer { distance: 6.0, ..Viewer::default() });
    assert_eq!(s.world.size, None);
}

#[test]
fn source_and_scene_commands_choose_and_tune_a_scene() {
    let mut p = Project::default();
    run(&mut p, "pattern 1 rings").unwrap();
    run(&mut p, "source S1 scene window").unwrap();
    assert_eq!(kind(&p, 1), SourceKind::scene(ScenePreset::Window));
    run(&mut p, "scene 1 depth 0").unwrap();
    run(&mut p, "scene S1 light 0").unwrap();
    run(&mut p, "source 1 scene Hole").unwrap();
    assert_eq!(
        kind(&p, 1),
        SourceKind::Scene { preset: ScenePreset::Tunnel, depth: 0.0, punch: DEFAULT_PUNCH, light: 0.0 },
        "another scene keeps depth, punch and light"
    );
    run(&mut p, "scene 1 room").unwrap();
    assert!(matches!(kind(&p, 1), SourceKind::Scene { preset: ScenePreset::Room, depth, .. } if depth == 0.0));
    run(&mut p, "source 1 pattern").unwrap();
    assert_eq!(p.surface(1).unwrap().source.pattern, crate::Pattern::Rings, "pattern settings survive");
    for (word, preset) in [("bricks", ScenePreset::Bricks), ("pop-out cubes", ScenePreset::Cubes)] {
        assert_eq!(ScenePreset::parse(word), Some(preset));
    }
    for preset in ScenePreset::ALL {
        assert_eq!(ScenePreset::parse(preset.key()), Some(preset));
        assert_eq!(ScenePreset::parse(preset.label()), Some(preset));
    }
}

#[test]
fn bad_scene_commands_are_rejected_with_clear_errors() {
    let mut p = Project::default();
    let before = p.clone();
    assert!(err(&mut p, "scene 1 depth 0.5").contains("does not show a scene; use 'source 1 scene window' first"));
    assert!(err(&mut p, "source 1 scene").contains("missing scene: window, tunnel, cubes, room or bricks"));
    assert!(err(&mut p, "source 1 scene volcano").contains("unknown scene 'volcano'"));
    assert!(err(&mut p, "source 1 scene window 0.5").contains("'scene 1 depth 0.5'"));
    assert!(err(&mut p, "source 1 hologram").contains("scene <scene>"));
    assert_eq!(p, before, "rejected commands change nothing");
    run(&mut p, "source 1 scene cubes").unwrap();
    let before = p.clone();
    assert!(err(&mut p, "scene 1 depth 1.5").contains("depth must be between 0 and 1, got 1.5"));
    assert!(err(&mut p, "scene 1 punch -0.1").contains("contrast must be between 0 and 1"));
    assert!(err(&mut p, "scene 1 light 361").contains("light (degrees) must be between 0 and 360, got 361"));
    assert!(err(&mut p, "scene 1 light nan").contains("between 0 and 360"));
    assert!(err(&mut p, "scene 1 depth").contains("missing depth"));
    assert!(err(&mut p, "scene 1 glow 2").contains("unknown scene setting 'glow' (use depth, contrast or light"));
    assert!(err(&mut p, "scene 1").contains("expected depth, contrast or light"));
    assert_eq!(run(&mut p, "scene 9 depth 0.5"), Err(CoreError::NoSurface(9)));
    assert_eq!(p, before);
    for line in ["scene 1 depth 0", "scene 1 depth 1", "scene 1 punch 0", "scene 1 light 0", "scene 1 light 360"] {
        run(&mut p, line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
}

#[test]
fn viewer_and_size_commands_are_range_checked() {
    let mut p = Project::default();
    assert!(run(&mut p, "viewer 1 3 1.6").unwrap().contains("used by Scene sources"), "a hint off a scene");
    assert_eq!(p.surface(1).unwrap().world.viewer, Viewer { distance: 3.0, height: 1.6, offset: 0.0 });
    run(&mut p, "source 1 scene window").unwrap();
    assert_eq!(run(&mut p, "viewer 1 4 1.2 0.75").unwrap(), "ok surface 1");
    assert_eq!(p.surface(1).unwrap().world.viewer.offset, 0.75);
    run(&mut p, "viewer 1 4 1.2").unwrap();
    assert_eq!(p.surface(1).unwrap().world.viewer.offset, 0.0, "no offset: centred");
    run(&mut p, "size S1 4 2.25").unwrap();
    assert_eq!(p.surface(1).unwrap().world.size, Some([4.0, 2.25]));
    run(&mut p, "size 1 auto").unwrap();
    assert_eq!(p.surface(1).unwrap().world.size, None);

    let before = p.clone();
    assert!(err(&mut p, "viewer 1 0.1 1.6").contains("viewer distance (m) must be between 0.3 and 30, got 0.1"));
    assert!(err(&mut p, "viewer 1 4 11").contains("eye height (m) must be between -10 and 10, got 11"));
    assert!(err(&mut p, "viewer 1 4 1 31").contains("viewer offset (m) must be between -30 and 30"));
    assert!(err(&mut p, "viewer 1 4").contains("missing eye height (m)"));
    assert!(err(&mut p, "viewer 1 4 1 0 9").contains("an optional offset"));
    assert!(err(&mut p, "viewer 1 far 1").contains("'far' is not a valid viewer distance (m)"));
    assert!(err(&mut p, "size 1 0.05 2").contains("width (m) must be between 0.1 and 50, got 0.05"));
    assert!(err(&mut p, "size 1 3 51").contains("height (m) must be between 0.1 and 50, got 51"));
    let pixels = err(&mut p, "size 1 1920 1080");
    assert!(pixels.contains("between 0.1 and 50") && pixels.contains("'resolution <projector> 1920 1080'"), "{pixels}");
    assert!(err(&mut p, "size 1 3").contains("missing height (m)"));
    assert_eq!(p, before, "rejected commands change nothing");

    run(&mut p, "size P1 1280 800").unwrap();
    assert_eq!((p.projectors[0].width, p.projectors[0].height), (1280, 800), "size P1 is still the resolution");
    for line in ["viewer 1 0.3 -10 -30", "viewer 1 30 10 30", "size 1 0.1 50"] {
        run(&mut p, line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
}

#[test]
fn role_command_makes_masks_and_content() {
    let mut p = Project::default();
    assert!(run(&mut p, "role S1 mask").unwrap().contains("pure black over every content surface"));
    assert!(p.surface(1).unwrap().is_mask());
    assert!(run(&mut p, "source 1 scene cubes").unwrap().contains("is a mask and stays black; 'role 1 normal'"));
    assert!(run(&mut p, "list").unwrap().contains("Mask (black)"));
    assert_eq!(run(&mut p, "role 1 normal").unwrap(), "ok surface 1");
    assert!(!p.surface(1).unwrap().is_mask());
    run(&mut p, "role 1 mask").unwrap();
    assert_eq!(run(&mut p, "role 1 content").unwrap(), "ok surface 1", "the old word still works");
    assert!(!p.surface(1).unwrap().is_mask());
    assert_eq!(run(&mut p, "scene 1 contrast 0.7").unwrap(), "ok surface 1");
    assert_eq!(run(&mut p, "scene 1 punch 0.6").unwrap(), "ok surface 1", "punch is contrast's old name");
    assert!(matches!(p.surface(1).unwrap().source.kind, crate::SourceKind::Scene { punch, .. } if punch == 0.6));
    assert!(err(&mut p, "role 1 hidden").contains("expected mask or normal"));
    assert!(err(&mut p, "role 1").contains("expected mask or normal"));
    for line in ["role 1 mask", "scene 1 depth 0.2", "viewer 1 4 1.3", "size 1 3 2", "source 1 scene room"] {
        assert!(Command::parse(line).unwrap().mutates(), "{line}");
    }
}

#[test]
fn masks_are_hit_first_and_drawn_last_whatever_the_list_order() {
    let mut p = Project::default();
    let pid = p.projectors[0].id;
    let small = [Vec2::new(0.4, 0.4), Vec2::new(0.6, 0.4), Vec2::new(0.6, 0.6), Vec2::new(0.4, 0.6)];
    let mask = p.add_quad(pid, "Mask", small).unwrap();
    let top = p.add_quad(pid, "Top", Shape::default_quad_corners()).unwrap();
    run(&mut p, &format!("role {mask} mask")).unwrap();
    // The mask is listed before `top`, yet it covers it.
    let pr = &p.projectors[0];
    assert_eq!(pr.hit_test(Vec2::splat(0.5)), Some(mask));
    assert_eq!(pr.hit_test_content(Vec2::splat(0.5)), Some(top));
    assert_eq!(pr.hit_test(Vec2::splat(0.2)), Some(top));
    let order: Vec<u32> = pr.draw_order().map(|s| s.id).collect();
    assert_eq!(order, vec![1, top, mask]);
}

#[test]
fn masks_need_no_camera_and_scenes_react_to_movement() {
    let mut p = Project::default();
    run(&mut p, "source 1 scene window").unwrap();
    run(&mut p, "react 1 on speed").unwrap();
    let s = p.surface(1).unwrap();
    assert!(s.active_react().is_some() && s.camera() == Some(None), "a scene watches the first camera");
    assert_eq!(run(&mut p, "react 1 size").unwrap(), "ok surface 1", "speed and size work on scenes");
    run(&mut p, "source 1 camera").unwrap();
    run(&mut p, "role 1 mask").unwrap();
    let s = p.surface(1).unwrap();
    assert!(s.camera().is_none() && s.active_react().is_none(), "a mask never opens a camera");
    assert!(p.cameras_in_use().is_empty());
    run(&mut p, "source 1 image gone.png").unwrap();
    assert!(p.media_warnings(None).is_empty(), "a mask's image is never shown, so never missing");
}

#[test]
fn the_default_size_follows_the_shape_and_the_eye_sits_in_the_surface_frame() {
    let mut p = Project::default();
    let s = p.surface(1).unwrap();
    // 0.8 x 0.8 of a 16:9 image is 16:9 too.
    let [w, h] = s.wall_size(16.0 / 9.0);
    assert!((w - 3.0).abs() < 1e-5 && (h - 3.0 * 9.0 / 16.0).abs() < 1e-4, "{w} x {h}");
    assert_eq!(s.eye(16.0 / 9.0), [0.0, 1.3 - h / 2.0, 4.0]);
    let tall = Shape::Polygon { points: vec![Vec2::new(0.4, 0.0), Vec2::new(0.6, 0.0), Vec2::new(0.5, 1.0)] };
    p.surface_mut(1).unwrap().shape = tall;
    let aspect = p.surface(1).unwrap().image_aspect(16.0 / 9.0);
    assert!((aspect - 0.2 * 16.0 / 9.0).abs() < 1e-4, "{aspect}");
    run(&mut p, "size 1 2 4").unwrap();
    run(&mut p, "viewer 1 3 2.5 -1").unwrap();
    assert_eq!(p.surface(1).unwrap().eye(1.0), [-1.0, 0.5, 3.0]);
    let flat = Shape::Polygon { points: vec![Vec2::ZERO, Vec2::X, Vec2::new(0.5, 0.0)] };
    p.surface_mut(1).unwrap().shape = flat;
    assert_eq!(p.surface(1).unwrap().image_aspect(1.0), 10.0, "degenerate shapes stay in range");
}

#[test]
fn list_shows_scenes_with_their_viewer() {
    let mut p = Project::default();
    run(&mut p, "source 1 scene tunnel").unwrap();
    run(&mut p, "size 1 3 2").unwrap();
    let text = run(&mut p, "list").unwrap();
    assert!(text.contains("Scene: Hole / tunnel"), "{text}");
    assert!(text.contains("wall 3.00 x 2.00 m; viewer 4.00 m away, eyes 1.30 m, offset 0.00 m"), "{text}");
}

#[test]
fn invalid_scene_values_in_a_file_are_reported() {
    let mut p = Project::default();
    p.projectors[0].surfaces[0].source.kind =
        SourceKind::Scene { preset: ScenePreset::Room, depth: 2.0, punch: 0.0, light: 0.0 };
    assert!(p.validate().unwrap_err().to_string().contains("surface 1 scene depth must be between 0 and 1, got 2"));
    p.projectors[0].surfaces[0].source.kind = SourceKind::scene(ScenePreset::Room);
    p.projectors[0].surfaces[0].world.viewer.distance = 0.0;
    assert!(p.validate().unwrap_err().to_string().contains("surface 1 viewer distance (m) must be between 0.3 and 30"));
    p.projectors[0].surfaces[0].world.viewer.distance = 4.0;
    p.projectors[0].surfaces[0].world.size = Some([f32::NAN, 1.0]);
    assert!(p.validate().unwrap_err().to_string().contains("surface 1 width (m)"));
    p.projectors[0].surfaces[0].world.size = Some([3.0, 2.0]);
    p.validate().unwrap();
}

#[test]
fn mask_edges_are_set_by_command_saved_and_optional_in_files() {
    use crate::MaskEdge;
    let mut p = Project::default();
    assert!(!p.to_ron().unwrap().contains("mask_edge"), "a sharp edge is not written");
    run(&mut p, "role 1 mask").unwrap();
    assert_eq!(run(&mut p, "mask S1 feather 20").unwrap(), "ok surface 1");
    assert_eq!(run(&mut p, "mask 1 grow -12.5").unwrap(), "ok surface 1");
    assert_eq!(p.surface(1).unwrap().mask_edge, MaskEdge { feather: 20.0, grow: -12.5 });
    assert!(err(&mut p, "mask 1 feather 101").contains("feather (px) must be between 0 and 100"));
    assert!(err(&mut p, "mask 1 grow 60").contains("grow (px) must be between -50 and 50"));
    assert!(err(&mut p, "mask 1 blur 3").contains("expected 'mask 1 feather <0..100>' or 'mask 1 grow <-50..50>'"));
    let text = p.to_ron().unwrap();
    assert!(text.contains("mask_edge"));
    assert_eq!(Project::from_ron(&text).unwrap(), p, "saved and read back");
    let id = p.add_quad(1, "Wall", crate::Shape::default_quad_corners()).unwrap();
    let reply = run(&mut p, &format!("mask {id} feather 5")).unwrap();
    assert!(reply.contains(&format!("used once surface {id} is a mask")), "{reply}");
    let mut bad = p.clone();
    bad.surface_mut(1).unwrap().mask_edge.feather = 500.0;
    assert!(Project::from_ron(&bad.to_ron().unwrap()).is_err(), "a file with an out-of-range feather is refused");
}
