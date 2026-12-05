//! Image and camera sources, React to movement, and image paths in project files.

use std::path::{Path, PathBuf};

use crate::source::{check_image_path, file_name, resolve_media, store_media};
use crate::{Command, CoreError, Pattern, Project, React, ReactTarget, SourceKind};

/// Written by the build before sources existed (format 2, patterns only).
const OLD_FILE: &str = include_str!("fixtures/format2_patterns_only.ron");

fn run(p: &mut Project, line: &str) -> Result<String, CoreError> {
    Command::parse(line).and_then(|c| c.apply(p))
}

fn kind(p: &Project, id: u32) -> SourceKind {
    p.surface(id).unwrap().source.kind.clone()
}

fn react(p: &Project, id: u32) -> Option<React> {
    p.surface(id).unwrap().react.clone()
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lumencast-sources-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn files_from_before_sources_load_as_patterns_and_keep_their_settings() {
    let p = Project::from_ron(OLD_FILE).unwrap();
    assert_eq!(p.surface_count(), 2);
    for s in p.surfaces() {
        assert_eq!(s.source.kind, SourceKind::Pattern, "S{}", s.id);
        assert_eq!(s.react, None, "S{}", s.id);
    }
    let s1 = p.surface(1).unwrap();
    assert_eq!((s1.source.pattern, s1.opacity), (Pattern::TestCard, 0.75));
    let s2 = p.surface(2).unwrap();
    assert_eq!((s2.source.pattern, s2.source.color_a, s2.source.speed), (Pattern::Plasma, [1.0, 0.5, 0.0], 2.0));
    assert!(p.cameras_in_use().is_empty());
    let again = Project::from_ron(&p.to_ron().unwrap()).unwrap();
    assert_eq!(again, p, "an old file survives a save and reload unchanged");
}

#[test]
fn image_camera_and_react_round_trip_through_the_file() {
    let mut p = Project::default();
    let a = p.projectors[0].surfaces[0].id;
    let b = p.add_quad(p.projectors[0].id, "Cam", crate::Shape::default_quad_corners()).unwrap();
    run(&mut p, &format!("source {a} image media/poster.png")).unwrap();
    run(&mut p, &format!("source {b} camera FaceTime HD Camera")).unwrap();
    run(&mut p, &format!("mirror {b} off")).unwrap();
    run(&mut p, &format!("react {b} on brightness")).unwrap();
    run(&mut p, &format!("sensitivity {b} 0.8")).unwrap();
    run(&mut p, &format!("rest {b} 0.1")).unwrap();
    let text = p.to_ron().unwrap();
    assert!(text.contains("kind: Image(") && text.contains("path: \"media/poster.png\""), "{text}");
    assert!(text.contains("device: Some(\"FaceTime HD Camera\")") && text.contains("mirror: false"), "{text}");
    assert!(text.contains("target: Brightness") && text.contains("sensitivity: 0.8"), "{text}");
    assert_eq!(Project::from_ron(&text).unwrap(), p);
}

#[test]
fn source_command_switches_between_pattern_image_and_camera() {
    let mut p = Project::default();
    let id = p.projectors[0].surfaces[0].id;
    run(&mut p, &format!("pattern {id} rings")).unwrap();
    run(&mut p, &format!("source S{id} image \"My  Poster.JPG\"")).unwrap();
    assert_eq!(kind(&p, id), SourceKind::Image { path: "My  Poster.JPG".into() }, "spacing kept, quotes removed");
    run(&mut p, &format!("source {id} camera")).unwrap();
    assert_eq!(kind(&p, id), SourceKind::Camera { device: None, mirror: true });
    run(&mut p, &format!("mirror {id} off")).unwrap();
    run(&mut p, &format!("source {id} camera 'USB Camera'")).unwrap();
    assert_eq!(kind(&p, id), SourceKind::Camera { device: Some("USB Camera".into()), mirror: false }, "mirror kept");
    run(&mut p, &format!("source {id} camera default")).unwrap();
    assert_eq!(kind(&p, id), SourceKind::Camera { device: None, mirror: false });
    run(&mut p, &format!("source {id} pattern")).unwrap();
    assert_eq!(kind(&p, id), SourceKind::Pattern);
    assert_eq!(p.surface(id).unwrap().source.pattern, Pattern::Rings, "pattern settings survive");
    run(&mut p, &format!("source {id} camera")).unwrap();
    run(&mut p, &format!("pattern {id} plasma")).unwrap();
    assert_eq!(kind(&p, id), SourceKind::Pattern, "choosing a pattern shows it again");
}

#[test]
fn bad_source_commands_are_rejected_with_clear_errors() {
    let mut p = Project::default();
    let id = p.projectors[0].surfaces[0].id;
    let before = p.clone();
    let err = |p: &mut Project, line: &str| run(p, line).unwrap_err().to_string();
    assert!(err(&mut p, &format!("source {id} image clip.mp4")).contains("PNG or JPEG"));
    assert!(err(&mut p, &format!("source {id} image noextension")).contains("PNG or JPEG"));
    assert!(err(&mut p, &format!("source {id} image")).contains("missing image file"));
    assert!(
        err(&mut p, &format!("source {id} hologram x.mov")).contains("expected pattern, image <file>, video <file>")
    );
    assert!(err(&mut p, &format!("source {id}")).contains("expected pattern"));
    assert!(err(&mut p, &format!("source {id} pattern plasma")).contains(&format!("pattern {id} <name>")));
    assert!(err(&mut p, &format!("mirror {id} on")).contains("does not show a camera"));
    assert!(err(&mut p, &format!("mirror {id} sideways")).contains("expected on or off"));
    assert_eq!(run(&mut p, "source 99 camera"), Err(CoreError::NoSurface(99)));
    assert_eq!(p, before, "rejected commands change nothing");
}

#[test]
fn react_commands_turn_movement_on_and_tune_it() {
    let mut p = Project::default();
    let id = p.projectors[0].surfaces[0].id;
    let err = |p: &mut Project, line: &str| run(p, line).unwrap_err().to_string();
    assert!(err(&mut p, &format!("sensitivity {id} 0.5")).contains(&format!("turn it on first with 'react {id} on'")));
    assert!(err(&mut p, &format!("rest {id} 0.5")).contains("does not react to movement"));
    run(&mut p, &format!("react {id} on")).unwrap();
    assert_eq!(react(&p, id), Some(React::default()));
    run(&mut p, &format!("sensitivity {id} 0.9")).unwrap();
    run(&mut p, &format!("rest {id} 0")).unwrap();
    run(&mut p, &format!("react {id} speed")).unwrap();
    let r = react(&p, id).unwrap();
    assert_eq!((r.target, r.sensitivity, r.rest), (ReactTarget::Speed, 0.9, 0.0), "other settings kept");
    run(&mut p, &format!("react {id} on")).unwrap();
    assert_eq!(react(&p, id).unwrap().target, ReactTarget::Speed, "'on' alone keeps the target");
    run(&mut p, &format!("react {id} on size")).unwrap();
    assert_eq!(react(&p, id).unwrap().target, ReactTarget::Size);
    run(&mut p, &format!("react-camera {id} \"USB Camera\"")).unwrap();
    assert_eq!(react(&p, id).unwrap().device.as_deref(), Some("USB Camera"));
    assert_eq!(p.cameras_in_use(), vec![Some("USB Camera".to_string())]);
    run(&mut p, &format!("react-camera {id} default")).unwrap();
    assert_eq!(p.cameras_in_use(), vec![None]);

    let before = p.clone();
    assert!(err(&mut p, &format!("sensitivity {id} 1.5")).contains("sensitivity must be between 0 and 1, got 1.5"));
    assert!(err(&mut p, &format!("rest {id} -0.1")).contains("rest level must be between 0 and 1"));
    assert!(err(&mut p, &format!("sensitivity {id} nan")).contains("between 0 and 1"));
    assert!(err(&mut p, &format!("react {id} sideways")).contains("use brightness, speed or size"));
    assert!(err(&mut p, &format!("react {id} on loud")).contains("unknown react target 'loud'"));
    assert!(err(&mut p, &format!("react {id}")).contains("expected off, on, brightness, speed or size"));
    assert_eq!(p, before);

    run(&mut p, &format!("react {id} off")).unwrap();
    assert_eq!(react(&p, id), None);
    assert!(p.cameras_in_use().is_empty());
    for line in ["sensitivity 1 0", "sensitivity 1 1", "rest 1 1"] {
        run(&mut p, "react 1 on").unwrap();
        run(&mut p, line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
}

#[test]
fn replies_say_when_react_cannot_show_with_the_current_source() {
    let mut p = Project::default();
    let id = p.projectors[0].surfaces[0].id;
    assert_eq!(run(&mut p, &format!("react {id} speed")).unwrap(), format!("ok surface {id}"));
    assert!(run(&mut p, &format!("source {id} camera")).unwrap().contains("only change patterns"));
    assert!(run(&mut p, &format!("react {id} brightness")).unwrap().ends_with(&format!("surface {id}")));
    let reply = run(&mut p, &format!("source {id} image poster.png")).unwrap();
    assert!(reply.contains("no effect while the surface shows an image"), "{reply}");
    let s = p.surface(id).unwrap();
    assert!(s.react.is_some() && s.active_react().is_none() && s.camera().is_none(), "kept but inactive on images");
}

#[test]
fn surfaces_report_the_camera_they_need() {
    let mut p = Project::default();
    let pid = p.projectors[0].id;
    let a = p.projectors[0].surfaces[0].id;
    let b = p.add_quad(pid, "b", crate::Shape::default_quad_corners()).unwrap();
    let c = p.add_quad(pid, "c", crate::Shape::default_quad_corners()).unwrap();
    assert_eq!(p.surface(a).unwrap().camera(), None);
    run(&mut p, &format!("source {a} camera")).unwrap();
    run(&mut p, &format!("react {a} on")).unwrap();
    run(&mut p, &format!("react-camera {a} Other")).unwrap();
    assert_eq!(p.surface(a).unwrap().camera(), Some(None), "a camera surface reacts to its own camera");
    run(&mut p, &format!("react {b} on")).unwrap();
    run(&mut p, &format!("source {c} camera Desk Cam")).unwrap();
    assert_eq!(p.cameras_in_use(), vec![None, Some("Desk Cam".to_string())], "no duplicates");
}

#[test]
fn listing_shows_sources_and_react() {
    let mut p = Project::default();
    let pid = p.projectors[0].id;
    let b = p.add_quad(pid, "Cam", crate::Shape::default_quad_corners()).unwrap();
    run(&mut p, "source 1 image shows/poster.png").unwrap();
    run(&mut p, &format!("source {b} camera")).unwrap();
    run(&mut p, &format!("react {b} on")).unwrap();
    let text = run(&mut p, "list").unwrap();
    assert!(text.contains("Image poster.png"), "{text}");
    assert!(text.contains("Camera") && text.contains("reacts: brightness (sensitivity 0.50)"), "{text}");
}

#[test]
fn invalid_react_values_in_a_file_are_reported() {
    let mut p = Project::default();
    p.projectors[0].surfaces[0].react = Some(React { sensitivity: 2.0, ..React::default() });
    let err = p.validate().unwrap_err().to_string();
    assert!(err.contains("sensitivity must be between 0 and 1, got 2"), "{err}");
    p.projectors[0].surfaces[0].react = Some(React { rest: f32::NAN, ..React::default() });
    assert!(p.validate().unwrap_err().to_string().contains("rest level"));
    p.projectors[0].surfaces[0].react = None;
    p.projectors[0].surfaces[0].source.kind = SourceKind::Image { path: " ".into() };
    assert!(p.validate().unwrap_err().to_string().contains("empty image path"));
}

#[test]
fn react_level_runs_from_rest_to_full() {
    let r = React { rest: 0.2, ..React::default() };
    assert_eq!(r.level(0.0), 0.2);
    assert_eq!(r.level(1.0), 1.0);
    assert!((r.level(0.5) - 0.6).abs() < 1e-6);
    assert_eq!(r.level(5.0), 1.0, "clamped");
    assert_eq!(r.level(f32::NAN), 0.2, "a broken value counts as no movement");
}

#[test]
fn new_commands_mutate() {
    for line in [
        "source 1 camera",
        "source 1 image a.png",
        "mirror 1 off",
        "react 1 off",
        "sensitivity 1 0.5",
        "rest 1 0.5",
        "react-camera 1 x",
    ] {
        assert!(Command::parse(line).unwrap().mutates(), "{line}");
    }
}

#[test]
fn image_paths_are_checked_by_extension() {
    for ok in ["a.png", "b.JPG", "c d.jpeg", "/abs/x.Png", "C:\\shows\\y.jpg"] {
        assert!(check_image_path(ok).is_ok(), "{ok}");
    }
    for bad in ["a.gif", "b", "", "  ", "x.png\nrm"] {
        assert!(check_image_path(bad).is_err(), "{bad:?}");
    }
    assert_eq!(file_name("media/poster.png"), "poster.png");
    assert_eq!(file_name("C:\\shows\\y.jpg"), "y.jpg");
}

#[test]
fn image_paths_are_stored_relative_to_the_project_folder_when_inside_it() {
    let dir = temp_dir("store");
    let base = dir.as_path();
    assert_eq!(store_media(Some(base), &dir.join("poster.png")), "poster.png");
    assert_eq!(store_media(Some(base), &dir.join("media").join("logo.jpg")), "media/logo.jpg");
    let outside = std::env::temp_dir().join("elsewhere.png");
    assert_eq!(store_media(Some(base), &outside), outside.to_string_lossy(), "outside the folder: absolute");
    assert_eq!(store_media(None, &outside), outside.to_string_lossy(), "untitled project: absolute");
    assert_eq!(resolve_media(Some(base), "media/logo.jpg"), dir.join("media/logo.jpg"));
    assert_eq!(resolve_media(Some(base), &outside.to_string_lossy()), outside);
    assert_eq!(resolve_media(None, "x.png"), Path::new("x.png"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn save_as_elsewhere_keeps_images_pointing_at_the_same_files() {
    let dir = temp_dir("rebase");
    let (show, other) = (dir.join("show"), dir.join("other"));
    std::fs::create_dir_all(show.join("media")).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let mut p = Project::default();
    let id = p.projectors[0].surfaces[0].id;
    run(&mut p, &format!("source {id} image media/poster.png")).unwrap();
    std::fs::write(show.join("media/poster.png"), b"not really a png").unwrap();
    assert!(p.media_warnings(Some(&show)).is_empty());
    let warnings = p.media_warnings(Some(&other));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("media/poster.png") && warnings[0].contains("can't be found"), "{warnings:?}");

    p.rebase_media(Some(&show), &other);
    let SourceKind::Image { path } = kind(&p, id) else { panic!() };
    assert_eq!(Path::new(&path), show.join("media/poster.png"), "moved away: now absolute");
    assert!(p.media_warnings(Some(&other)).is_empty());
    p.rebase_media(Some(&other), &show);
    assert_eq!(kind(&p, id), SourceKind::Image { path: "media/poster.png".into() }, "back inside: relative again");
    std::fs::remove_dir_all(dir).ok();
}
