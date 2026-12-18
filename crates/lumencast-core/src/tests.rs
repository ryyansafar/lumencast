use glam::Vec2;

use crate::{Command, CoreError, Pattern, Project, Shape};

fn run(p: &mut Project, line: &str) -> Result<String, CoreError> {
    Command::parse(line).and_then(|c| c.apply(p))
}

fn first_projector(p: &Project) -> u32 {
    p.projectors[0].id
}

fn first_surface(p: &Project) -> u32 {
    p.projectors[0].surfaces[0].id
}

#[test]
fn parsing_and_applying_adversarial_commands_never_panics() {
    // The command language is the editor's and the CLI's main untrusted surface. Feed a wide
    // cross-product of verbs and nasty arguments and require that parsing, and then applying any
    // command that parses, only ever returns Ok/Err — never panics (no slice overrun, no bad
    // cast, no arithmetic overflow). It does not assert what the errors say; `command.rs` and the
    // per-area tests cover the messages. This is the safety net under all of them.
    let verbs = [
        "",
        "list",
        "status",
        "help",
        "?",
        "add-projector",
        "remove-projector",
        "add-quad",
        "add",
        "add-surface",
        "remove",
        "rm",
        "delete",
        "show",
        "enable",
        "hide",
        "disable",
        "lock",
        "opacity",
        "pattern",
        "color",
        "colour",
        "color2",
        "scale",
        "source",
        "scene",
        "viewer",
        "role",
        "mask",
        "size",
        "mirror",
        "react",
        "sensitivity",
        "rest",
        "react-camera",
        "points",
        "output",
        "resolution",
        "speed",
        "corner",
        "point",
        "move",
        "blackout",
        "calibrate",
        "camera-calibration",
        "people",
        "events",
        "soft",
        "outline",
        "shadow-outline",
        "people-mask",
        "align-camera",
        "cue",
        "go",
        "back",
        "release",
        "record",
        "goto",
        "zone",
        "nonsense-verb",
    ];
    let args = [
        "",
        "1",
        "0",
        "-1",
        "P1",
        "S1",
        "p0",
        "S99999999999999999999",
        "2147483648",
        "4294967296",
        "nan",
        "NaN",
        "inf",
        "-inf",
        "1e40",
        "-1e40",
        "0.5",
        "1.5",
        "99999",
        "9999999999999999999999999",
        "0x10",
        "٠٠",
        "😀",
        "\"a name\"",
        "'x'",
        "on",
        "off",
        "maybe",
        "quad",
        "polygon",
        "virtual",
        "display",
        "room",
        "0,0",
        "1.0.0",
        "..",
        "---",
        "0 0 1 0 1 1 0 1",
    ];
    let base = Project::default();
    for v in verbs {
        for a in &args {
            for b in &args {
                for line in [format!("{v} {a} {b}"), format!("{v} {a} {b} {b} {a}")] {
                    if let Ok(cmd) = Command::parse(&line) {
                        let mut p = base.clone();
                        let _ = cmd.apply(&mut p);
                    }
                }
            }
        }
    }
    // A few pathological raw lines (long, ragged point lists, extreme numbers).
    let mut p = base.clone();
    for line in [
        " ",
        "\t",
        "add-surface P1 polygon nan nan nan nan nan nan",
        "points S1",
        "resolution P1 99999999 1",
        "color S1 1 1",
        "move S1 inf inf",
        "corner S1 99999999999999999999 0 0",
        "add-surface P1 quad 0 0 0",
        &format!("add-surface P1 polygon {}", "0.5 0.5 ".repeat(5000)),
        &"opacity S1 ".repeat(2000),
    ] {
        if let Ok(cmd) = Command::parse(line) {
            let _ = cmd.apply(&mut p);
        }
    }
    // The parser still works normally afterwards.
    assert!(Command::parse("list").is_ok());
}

#[test]
fn default_project_is_valid_and_round_trips() {
    let p = Project::default();
    p.validate().unwrap();
    assert_eq!(p.projectors.len(), 1);
    assert_eq!(p.surface_count(), 1);
    let back = Project::from_ron(&p.to_ron().unwrap()).unwrap();
    assert_eq!(p, back);
}

#[test]
fn save_and_load_file() {
    let dir = std::env::temp_dir().join(format!("lumencast-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("show.ron");
    let mut p = Project::default();
    let pid = p.add_projector();
    p.add_polygon(pid, "Window", vec![Vec2::new(0.2, 0.2), Vec2::new(0.4, 0.25), Vec2::new(0.3, 0.5)]).unwrap();
    p.save(&path).unwrap();
    assert_eq!(Project::load(&path).unwrap(), p);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn rejects_bad_projects() {
    let mut p = Project::default();
    p.projectors[0].width = 10;
    assert!(matches!(p.validate(), Err(CoreError::Invalid(_))));
    assert!(Project::from_ron("not ron at all").is_err());
    let p = Project { format: 99, ..Project::default() };
    assert!(p.validate().is_err());
    let mut p = Project::default();
    p.projectors.clear();
    assert!(p.validate().is_err());
}

#[test]
fn polygon_needs_three_points() {
    let mut p = Project::default();
    let pid = first_projector(&p);
    assert!(p.add_polygon(pid, "x", vec![Vec2::ZERO, Vec2::ONE]).is_err());
}

#[test]
fn projectors_and_surfaces_are_numbered_separately_from_1() {
    let mut p = Project::default();
    assert_eq!((first_projector(&p), first_surface(&p)), (1, 1));
    assert_eq!(p.projectors[0].surfaces[0].name, "Surface 1");
    let p2 = p.add_projector();
    assert_eq!(p2, 2);
    assert_eq!(p.projectors[1].name, "Projector 2");
    let a = p.add_quad(p2, "", Shape::default_quad_corners()).unwrap();
    assert_eq!(a, 2);
    assert_eq!(p.surface(a).unwrap().name, "Surface 2");
    p.remove_surface(a);
    let c = p.add_quad(p2, "c", Shape::default_quad_corners()).unwrap();
    assert_eq!(c, 3, "ids are never reused");
    assert_eq!(p.owner_of(c), Some(p2));
    // The console's own example works on a fresh project.
    run(&mut p, "pattern 1 plasma").unwrap();
    run(&mut p, "pattern S1 rings").unwrap();
    run(&mut p, "blackout on P2").unwrap();
    assert!(p.projectors[1].blackout);
}

#[test]
fn old_files_with_a_shared_id_counter_still_load() {
    // Format before separate counters: one `next_id`, projectors 1 and 3, surfaces 2 and 4,
    // and a saved blackout that must be ignored.
    let mut p = Project::default();
    p.add_projector();
    p.projectors[1].id = 3;
    p.projectors[0].surfaces[0].id = 2;
    p.add_quad(3, "b", Shape::default_quad_corners()).unwrap();
    p.projectors[1].surfaces[0].id = 4;
    let text = p
        .to_ron()
        .unwrap()
        .lines()
        .filter(|l| !l.trim_start().starts_with("next_"))
        .collect::<Vec<_>>()
        .join("\n")
        .replace("room: (", "next_id: 5, room: (")
        .replace("target: Virtual,", "target: Virtual, blackout: true,");
    assert!(text.contains("next_id") && !text.contains("next_surface_id") && text.contains("blackout: true"), "{text}");
    let mut old = Project::from_ron(&text).unwrap();
    assert!(old.projectors.iter().all(|p| !p.blackout));
    assert_eq!(old.add_projector(), 4);
    assert_eq!(old.add_quad(1, "", Shape::default_quad_corners()).unwrap(), 5);
}

#[test]
fn blackout_is_never_saved() {
    let dir = std::env::temp_dir().join(format!("lumencast-test-blackout-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("show.ron");
    let mut p = Project::default();
    p.add_projector();
    run(&mut p, "blackout on").unwrap();
    assert!(p.projectors.iter().all(|p| p.blackout));
    p.save(&path).unwrap();
    assert!(!std::fs::read_to_string(&path).unwrap().contains("blackout"));
    let back = Project::load(&path).unwrap();
    assert!(back.projectors.iter().all(|p| !p.blackout));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn blackout_survives_undo_and_reload_via_keep_blackout_from() {
    let mut live = Project::default();
    let older = live.clone();
    run(&mut live, "blackout on 1").unwrap();
    let mut restored = older;
    restored.keep_blackout_from(&live);
    assert!(restored.projectors[0].blackout);
}

#[test]
fn blackout_reply_names_what_it_affected() {
    let mut p = Project::default();
    p.add_projector();
    assert_eq!(run(&mut p, "blackout on").unwrap(), "blackout on: all projectors");
    assert_eq!(run(&mut p, "blackout off 2").unwrap(), "blackout off: P2 'Projector 2'");
    assert_eq!(run(&mut p, "blackout on 9"), Err(CoreError::NoProjector(9)));
}

#[test]
fn cannot_remove_last_projector() {
    let mut p = Project::default();
    let only = first_projector(&p);
    assert!(p.remove_projector(only).is_err());
    let second = p.add_projector();
    p.remove_projector(only).unwrap();
    assert_eq!(p.projectors[0].id, second);
}

#[test]
fn second_projector_is_placed_beside_the_first() {
    let mut p = Project::default();
    p.add_projector();
    let x0 = p.projectors[0].placement.position[0];
    let x1 = p.projectors[1].placement.position[0];
    assert!((x1 - x0).abs() > 0.5);
}

#[test]
fn hit_test_returns_topmost() {
    let mut p = Project::default();
    let pid = first_projector(&p);
    let top = p.add_quad(pid, "top", Shape::default_quad_corners()).unwrap();
    assert_eq!(p.projectors[0].hit_test(Vec2::splat(0.5)), Some(top));
    assert_eq!(p.projectors[0].hit_test(Vec2::new(0.01, 0.01)), None);
}

#[test]
fn commands_parse_and_apply() {
    let mut p = Project::default();
    let id = first_surface(&p);
    run(&mut p, &format!("opacity {id} 0.25")).unwrap();
    run(&mut p, &format!("pattern {id} plasma")).unwrap();
    run(&mut p, &format!("corner {id} 0 0.2 0.3")).unwrap();
    run(&mut p, &format!("move {id} 0.1 0")).unwrap();
    run(&mut p, "blackout on").unwrap();
    let s = p.surface(id).unwrap();
    assert_eq!(s.opacity, 0.25);
    assert_eq!(s.source.pattern, Pattern::Plasma);
    assert!((s.shape.points()[0] - Vec2::new(0.3, 0.3)).length() < 1e-6);
    assert!(p.projectors.iter().all(|p| p.blackout));
    assert!(run(&mut p, "list").unwrap().contains("Plasma"));
}

#[test]
fn projector_commands() {
    let mut p = Project::default();
    let reply = run(&mut p, "add-projector").unwrap();
    let pid: u32 = reply.rsplit(' ').next().unwrap().parse().unwrap();
    run(&mut p, &format!("add-quad {pid} Facade")).unwrap();
    assert_eq!(p.projector(pid).unwrap().surfaces.len(), 1);
    run(&mut p, &format!("blackout on {pid}")).unwrap();
    assert!(p.projector(pid).unwrap().blackout);
    assert!(!p.projectors[0].blackout);
    run(&mut p, &format!("remove-projector {pid}")).unwrap();
    assert_eq!(p.projectors.len(), 1);
}

#[test]
fn commands_report_errors() {
    let mut p = Project::default();
    let id = first_surface(&p);
    assert!(Command::parse("frobnicate").is_err());
    assert!(Command::parse("opacity x 1").is_err());
    assert!(Command::parse("opacity 1 nan").is_err());
    assert!(Command::parse("pattern 1 nosuch").is_err());
    assert_eq!(run(&mut p, "opacity 42 1"), Err(CoreError::NoSurface(42)));
    assert!(run(&mut p, &format!("corner {id} 9 0 0")).is_err());
    assert_eq!(run(&mut p, "add-quad 999"), Err(CoreError::NoProjector(999)));
}

#[test]
fn out_of_range_values_are_rejected_not_clamped() {
    let mut p = Project::default();
    let id = first_surface(&p);
    let before = p.clone();
    let err = |p: &mut Project, line: &str| run(p, line).unwrap_err().to_string();
    assert!(err(&mut p, &format!("corner {id} 0 99 0")).contains("x must be between -0.5 and 1.5, got 99"));
    assert!(err(&mut p, &format!("opacity {id} 5")).contains("opacity must be between 0 and 1, got 5"));
    assert!(err(&mut p, &format!("opacity {id} -0.1")).contains("between 0 and 1"));
    assert!(err(&mut p, &format!("color {id} 0 2 0")).contains("green must be between 0 and 1, got 2"));
    assert!(err(&mut p, &format!("color2 {id} 0 0 -1")).contains("blue must be between 0 and 1"));
    assert!(err(&mut p, &format!("speed {id} 11")).contains("speed must be between 0 and 10, got 11"));
    assert!(err(&mut p, &format!("scale {id} 0.01")).contains("scale must be between 0.05 and 10, got 0.01"));
    assert!(err(&mut p, &format!("scale {id} 99")).contains("between 0.05 and 10"));
    assert!(err(&mut p, "resolution 1 10 800").contains("between 64 and 8192 pixels, got 10x800"));
    assert!(err(&mut p, &format!("points {id} 0 0 1 0 1 1 0 9")).contains("point 3 y must be between -0.5 and 1.5"));
    assert!(err(&mut p, &format!("move {id} 1 0")).contains("points must stay between -0.5 and 1.5"));
    assert_eq!(p, before, "rejected commands change nothing");
    // The edges of each range are allowed.
    for line in ["opacity 1 0", "opacity 1 1", "speed 1 10", "scale 1 0.05", "scale 1 10", "corner 1 0 -0.5 1.5"] {
        run(&mut p, line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
}

#[test]
fn display_names_lose_their_quotes_and_missing_displays_are_reported() {
    let mut p = Project::default();
    run(&mut p, "output 1 display \"Panasonic PT-RZ\"").unwrap();
    assert_eq!(p.projectors[0].target, crate::OutputTarget::Display { name: "Panasonic PT-RZ".into() });
    run(&mut p, "output 1 display 'EPSON PJ'").unwrap();
    assert_eq!(p.projectors[0].target, crate::OutputTarget::Display { name: "EPSON PJ".into() });
    assert_eq!(
        p.display_warnings(&["Built-in".into()]),
        vec!["display 'EPSON PJ' is not connected right now; P1 will show in a virtual window until it is plugged in"]
    );
    assert!(p.display_warnings(&["EPSON PJ".into()]).is_empty());
    run(&mut p, "output 1 virtual").unwrap();
    assert!(p.display_warnings(&[]).is_empty());
}

#[test]
fn pattern_names_parse() {
    for pat in Pattern::ALL {
        assert_eq!(Pattern::parse(pat.label()), Some(pat));
    }
    assert_eq!(Pattern::parse("test-card"), Some(Pattern::TestCard));
}

#[test]
fn add_surface_command_builds_quads_and_polygons() {
    let mut p = Project::default();
    let pid = first_projector(&p);
    let reply = run(&mut p, &format!("add-surface {pid} polygon 0.1 0.1 0.4 0.1 0.25 0.5 Left window")).unwrap();
    let id: u32 = reply.rsplit(' ').next().unwrap().parse().unwrap();
    let s = p.surface(id).unwrap();
    assert_eq!(s.name, "Left window");
    assert_eq!(
        s.shape,
        Shape::Polygon { points: vec![Vec2::new(0.1, 0.1), Vec2::new(0.4, 0.1), Vec2::new(0.25, 0.5)] }
    );

    let reply = run(&mut p, &format!("add-surface {pid} quad")).unwrap();
    let id: u32 = reply.rsplit(' ').next().unwrap().parse().unwrap();
    assert_eq!(p.surface(id).unwrap().shape, Shape::Quad { corners: Shape::default_quad_corners() });
    assert_eq!(p.surface(id).unwrap().name, format!("Surface {id}"));

    let reply = run(&mut p, &format!("add-surface {pid} quad 0 0 1 0 1 1 0 1 Infinity wall")).unwrap();
    let id: u32 = reply.rsplit(' ').next().unwrap().parse().unwrap();
    assert_eq!(p.surface(id).unwrap().name, "Infinity wall", "non-finite words start the name");
    assert!(run(&mut p, &format!("add-surface {pid} quad 0 0 1 0 1 1")).is_err(), "quad needs 4 points");
    assert!(run(&mut p, &format!("add-surface {pid} polygon 0 0 1 1")).is_err(), "polygon needs 3 points");
    assert!(run(&mut p, &format!("add-surface {pid} polygon 0 0 1 1 0.5")).is_err(), "odd number count");
    assert!(run(&mut p, &format!("add-surface {pid} circle")).is_err());
    assert_eq!(run(&mut p, "add-surface 999 quad"), Err(CoreError::NoProjector(999)));
}

#[test]
fn a_project_caps_its_surface_count() {
    use crate::project::MAX_SURFACES;
    let mut p = Project::default();
    let pid = first_projector(&p);
    let corners = Shape::default_quad_corners();
    while p.surface_count() < MAX_SURFACES {
        p.add_quad(pid, "", corners).unwrap();
    }
    assert_eq!(p.surface_count(), MAX_SURFACES);
    assert!(
        matches!(p.add_quad(pid, "", corners), Err(CoreError::Invalid(_))),
        "adding past the cap is refused, not an unbounded grow or a panic"
    );
}

#[test]
fn removing_a_projector_drops_its_people_settings() {
    let mut p = Project::default();
    let p1 = first_projector(&p);
    let p2 = p.add_projector();
    // People-mask, shadow-outline and drawing-camera settings on both projectors.
    p.people.mask_mut(p1);
    p.people.mask_mut(p2);
    p.people.outline_mut(p2);
    p.people.draw_mut(p2, None);
    p.remove_projector(p2).unwrap();
    assert!(p.people.masks.iter().all(|m| m.projector != p2), "the removed projector's mask is gone");
    assert!(p.people.outlines.iter().all(|o| o.projector != p2), "its shadow outline is gone");
    assert!(p.people.drawing.iter().all(|d| d.projector != p2), "its drawing camera is gone");
    assert!(p.people.masks.iter().any(|m| m.projector == p1), "the surviving projector keeps its own mask");
}

#[test]
fn removing_a_projector_also_drops_its_sim_camera_and_alignments() {
    let mut p = Project::default();
    let p1 = first_projector(&p);
    let p2 = p.add_projector();
    run(&mut p, &format!("simulate at-projector {p2}")).unwrap();
    p.space.alignments.push(crate::people_mask::CameraAlignment::new(p2, None));
    p.space.alignments.push(crate::people_mask::CameraAlignment::new(p1, None));
    assert!(p.people.sim.cameras.iter().any(|c| c.name == format!("At P{p2}")), "the sim camera exists first");
    p.remove_projector(p2).unwrap();
    assert!(p.people.sim.cameras.iter().all(|c| c.name != format!("At P{p2}")), "the At P2 sim camera is gone");
    assert!(p.space.alignments.iter().all(|a| a.projector != p2), "P2's touch alignment is gone");
    assert!(p.space.alignments.iter().any(|a| a.projector == p1), "P1's alignment stays");
    assert!(p.validate().is_ok(), "the project is still valid");
}

#[test]
fn aiming_a_camera_straight_down_stays_a_saveable_camera() {
    // A projector pointing at the floor gives a near-vertical aim; the pitch must be kept off the
    // pole so the virtual camera validates and does not block the next save.
    let mut cam = crate::people_setup::VirtualCamera {
        name: "At P1".into(),
        position: glam::Vec3::new(0.0, 3.0, 0.0),
        ..Default::default()
    };
    cam.aim_at(glam::Vec3::ZERO);
    assert!(cam.pitch_deg.abs() <= 89.0, "pitch is clamped off the pole, got {}", cam.pitch_deg);
    assert!(cam.check().is_ok(), "and the camera validates: {:?}", cam.check());
}

#[test]
fn a_project_caps_its_camera_count() {
    use crate::people_setup::MAX_CAMERAS;
    let mut p = Project::default();
    for i in 0..MAX_CAMERAS {
        p.people.camera_mut(Some(&format!("cam-{i}")));
    }
    assert!(p.validate().is_ok(), "at the cap it is still valid");
    p.people.camera_mut(Some("one-too-many"));
    assert!(p.validate().is_err(), "past the cap validation refuses it, not an unbounded grow");
}

#[test]
fn a_project_caps_its_camera_alignments() {
    use crate::space::MAX_ALIGNMENTS;
    let mut p = Project::default();
    let pid = first_projector(&p);
    for i in 0..MAX_ALIGNMENTS {
        run(&mut p, &format!("align-camera {pid} cam-{i} point 0.1 0.1 0.1 0.1")).unwrap();
    }
    assert_eq!(p.space.alignments.len(), MAX_ALIGNMENTS, "exactly the cap");
    assert!(
        run(&mut p, &format!("align-camera {pid} cam-over point 0.1 0.1 0.1 0.1")).is_err(),
        "a new alignment past the cap is refused"
    );
    assert!(
        run(&mut p, &format!("align-camera {pid} cam-0 point 0.2 0.2 0.2 0.2")).is_ok(),
        "but adding a point to an existing alignment still works"
    );
}

#[test]
fn loading_a_project_heals_orphan_people_settings() {
    let mut p = Project::default();
    let p2 = p.add_projector();
    p.people.mask_mut(p2);
    p.people.outline_mut(p2);
    // Drop the projector WITHOUT the pruning path, as an older save or a hand edit would, leaving
    // the mask and outline orphaned.
    p.projectors.retain(|x| x.id != p2);
    let text = p.to_ron().unwrap();
    assert!(text.contains("masks"), "the orphan mask is in the written file");
    let loaded = Project::from_ron(&text).unwrap();
    assert!(loaded.people.masks.iter().all(|m| m.projector != p2), "loading drops the orphan mask");
    assert!(loaded.people.outlines.iter().all(|o| o.projector != p2), "and the orphan outline");
}

#[test]
fn points_command_replaces_the_outline() {
    let mut p = Project::default();
    let id = first_surface(&p);
    run(&mut p, &format!("points {id} 0 0 0.5 0 0.5 0.5 0 0.5")).unwrap();
    assert_eq!(p.surface(id).unwrap().shape.points()[2], Vec2::new(0.5, 0.5));
    assert!(run(&mut p, &format!("points {id} 0 0 1 0 1 1 0 1 0.5 0.5")).is_err(), "a quad keeps 4 points");
    assert!(run(&mut p, &format!("points {id} 0 0 1 x")).is_err());
    let pid = first_projector(&p);
    let poly = run(&mut p, &format!("add-surface {pid} polygon 0 0 1 0 1 1")).unwrap();
    let poly: u32 = poly.rsplit(' ').next().unwrap().parse().unwrap();
    run(&mut p, &format!("points {poly} 0 0 1 0 1 1 0 1 0.5 1.5")).unwrap();
    assert_eq!(p.surface(poly).unwrap().shape.points().len(), 5);
    assert_eq!(p.surface(poly).unwrap().shape.points()[4], Vec2::new(0.5, 1.5));
    assert!(run(&mut p, &format!("points {poly} 0 0 1 0 1 1 0 1 0.5 9")).is_err(), "out of range, not clamped");
}

#[test]
fn look_and_projector_commands() {
    let mut p = Project::default();
    let id = first_surface(&p);
    let pid = first_projector(&p);
    run(&mut p, &format!("color2 {id} 0 0.5 1")).unwrap();
    run(&mut p, &format!("scale {id} 9.5")).unwrap();
    assert_eq!(p.surface(id).unwrap().source.color_b, [0.0, 0.5, 1.0]);
    assert_eq!(p.surface(id).unwrap().source.scale, 9.5);

    run(&mut p, &format!("output {pid} display Epson Projector")).unwrap();
    assert_eq!(p.projectors[0].target, crate::OutputTarget::Display { name: "Epson Projector".into() });
    run(&mut p, &format!("output {pid} room")).unwrap();
    assert_eq!(p.projectors[0].target, crate::OutputTarget::RoomOnly);
    run(&mut p, &format!("output {pid} virtual")).unwrap();
    assert_eq!(p.projectors[0].target, crate::OutputTarget::Virtual);
    assert!(run(&mut p, &format!("output {pid} display")).is_err());
    assert!(run(&mut p, &format!("output {pid} moon")).is_err());

    run(&mut p, &format!("resolution {pid} 1280 800")).unwrap();
    assert_eq!((p.projectors[0].width, p.projectors[0].height), (1280, 800));
    assert!(run(&mut p, &format!("resolution {pid} 10 800")).is_err());
    assert_eq!(run(&mut p, "resolution 999 1280 720"), Err(CoreError::NoProjector(999)));
    p.validate().unwrap();
}

#[test]
fn only_read_commands_do_not_mutate() {
    for line in ["list", "status", "help"] {
        assert!(!Command::parse(line).unwrap().mutates(), "{line}");
    }
    for line in ["add-projector", "opacity 1 0.5", "blackout on", "scale 1 2"] {
        assert!(Command::parse(line).unwrap().mutates(), "{line}");
    }
}

#[test]
fn lock_command_is_saved_and_older_files_load_unlocked() {
    let mut p = Project::default();
    let id = first_surface(&p);
    assert!(!p.surface(id).unwrap().locked, "new surfaces are unlocked");
    assert_eq!(run(&mut p, &format!("lock S{id} on")).unwrap(), format!("ok surface {id}"));
    assert!(p.surface(id).unwrap().locked);
    assert!(run(&mut p, "list").unwrap().contains("(locked)"));
    let back = Project::from_ron(&p.to_ron().unwrap()).unwrap();
    assert!(back.surface(id).unwrap().locked, "the lock is part of the project file");
    run(&mut p, &format!("lock {id} off")).unwrap();
    assert!(!p.surface(id).unwrap().locked);
    assert!(run(&mut p, &format!("lock {id} maybe")).is_err());
    assert!(matches!(run(&mut p, "lock 99 on"), Err(CoreError::NoSurface(99))));
    let old = include_str!("fixtures/format2_patterns_only.ron");
    assert!(Project::from_ron(old).unwrap().surfaces().all(|s| !s.locked), "files without the field load unlocked");
}

#[test]
fn folded_and_collapsed_outlines_are_found() {
    use crate::ShapeProblem;
    let v = Vec2::new;
    let quad = |c: [Vec2; 4]| Shape::Quad { corners: c };
    assert_eq!(quad(Shape::default_quad_corners()).problem(), None);
    // Priya's mistyped order: TL, BR, TR, BL makes a bow-tie with no net area.
    let bow = quad([v(0.1, 0.1), v(0.4, 0.4), v(0.4, 0.1), v(0.1, 0.4)]);
    assert_eq!(bow.problem(), Some(ShapeProblem::Folded));
    assert_eq!(quad([Vec2::ZERO; 4]).problem(), Some(ShapeProblem::Collapsed));
    let line = Shape::Polygon { points: vec![v(0.1, 0.5), v(0.5, 0.5), v(0.9, 0.5)] };
    assert_eq!(line.problem(), Some(ShapeProblem::Collapsed));
    let sliver = quad([v(0.0, 0.5), v(1.0, 0.5), v(1.0, 0.50001), v(0.0, 0.50001)]);
    assert_eq!(sliver.problem(), Some(ShapeProblem::Collapsed), "0.01 px tall");
    let small = quad([v(0.5, 0.5), v(0.51, 0.5), v(0.51, 0.52), v(0.5, 0.52)]);
    assert_eq!(small.problem(), None, "a 19 x 22 px surface is fine");
    assert!((quad(Shape::default_quad_corners()).area() - 0.64).abs() < 1e-6);
}

#[test]
fn commands_refuse_collapsed_and_warn_on_folded_outlines() {
    let mut p = Project::default();
    let s = first_surface(&p);
    let before = p.clone();
    let err = run(&mut p, &format!("points {s} 0 0 0 0 0 0 0 0")).unwrap_err().to_string();
    assert!(err.contains("would not show") && err.contains("almost no area"), "{err}");
    let err = run(&mut p, "add-surface 1 polygon 0.1 0.5 0.5 0.5 0.9 0.5").unwrap_err().to_string();
    assert!(err.contains("the new surface would not show"), "{err}");
    assert_eq!(p, before, "nothing changed");
    let reply = run(&mut p, &format!("points {s} 0.1 0.1 0.4 0.4 0.4 0.1 0.1 0.4")).unwrap();
    assert!(reply.starts_with(&format!("ok surface {s} (warning: the outline crosses itself")), "{reply}");
    let reply = run(&mut p, "add-surface 1 quad 0.1 0.1 0.4 0.4 0.4 0.1 0.1 0.4 Bow").unwrap();
    assert!(reply.contains("(warning: the outline crosses itself"), "{reply}");
    assert_eq!(p.shape_warnings().len(), 2);
    assert!(p.shape_warnings()[0].starts_with(&format!("S{s} 'Surface 1': the outline crosses itself")));
    let reply = run(&mut p, &format!("points {s} 0.1 0.1 0.9 0.1 0.9 0.9 0.1 0.9")).unwrap();
    assert_eq!(reply, format!("ok surface {s}"));
    let reply = run(&mut p, &format!("corner {s} 2 0.5 0.5")).unwrap();
    assert_eq!(reply, format!("ok surface {s}"), "a dented quad is still a shape");
    let reply = run(&mut p, &format!("corner {s} 2 0.1 0.1")).unwrap();
    assert!(reply.contains("warning: the outline encloses almost no area"), "one point at a time is kept: {reply}");
}

#[test]
fn only_projects_with_a_box_have_one_in_the_room() {
    use crate::project::RoomBox;
    assert_eq!(Project::default().room.room_box, None);
    assert!(!Project::default().to_ron().unwrap().contains("room_box"), "older readers see nothing new");
    let sample = crate::sample::boxes_and_wall();
    assert!(sample.room.room_box.is_some(), "the sample's box faces have their box");
    assert_eq!(Project::from_ron(&sample.to_ron().unwrap()).unwrap(), sample);
    let mut bad = sample.clone();
    bad.room.room_box = Some(RoomBox { size: [0.0, 1.0, 1.0], ..RoomBox::default() });
    assert!(bad.validate().unwrap_err().to_string().contains("room box size"));
}
