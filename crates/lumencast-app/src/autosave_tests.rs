use std::time::Duration;

use glam::Vec2;
use lumencast_core::{Pattern, Shape};

use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lumencast-autosave-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn autosave_waits_30_seconds_after_the_first_unsaved_change() {
    let mut clock = AutosaveClock::default();
    assert!(!clock.due(0.0, false));
    assert!(!clock.due(10.0, true), "the first change starts the clock");
    assert!(!clock.due(39.9, true));
    assert!(clock.due(40.0, true), "30 s after the first change");
    assert!(!clock.due(40.1, true), "then the clock starts again");
    assert!(!clock.due(69.0, true));
    assert!(clock.due(70.2, true));
    assert!(!clock.due(80.0, false), "nothing pending (saved): no autosave");
    assert!(!clock.due(105.0, true), "and a new change waits the full 30 s again");
    assert!(clock.due(135.0, true));
}

#[test]
fn autosave_goes_beside_the_project_or_into_the_data_folder() {
    let data = Path::new("/data");
    assert_eq!(autosave_path(Some(Path::new("/shows/gig.ron")), data), Path::new("/shows/gig.ron.autosave"));
    assert_eq!(autosave_path(None, data), Path::new("/data/Untitled.ron.autosave"));
    assert_eq!(backup_dir(Path::new("/shows/gig.ron")), Path::new("/shows/gig.backups"));
}

#[test]
fn autosave_never_touches_the_project_file_and_recovery_needs_a_newer_autosave() {
    let dir = temp_dir("recovery");
    let file = dir.join("gig.ron");
    let saved = Project::default();
    saved.save(&file).unwrap();
    let before = fs::read_to_string(&file).unwrap();
    assert_eq!(find_recovery(Some(&file), &dir), None, "no autosave yet");

    let mut edited = saved.clone();
    edited.projectors[0].surfaces[0].opacity = 0.25;
    std::thread::sleep(Duration::from_millis(20));
    let auto = write_autosave(&edited, Some(&file), &dir).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), before, "the real file is only written by Save");
    let rec = find_recovery(Some(&file), &dir).expect("the autosave is newer than the project");
    assert_eq!(rec.autosave, auto);
    assert_eq!(Project::load(&rec.autosave).unwrap(), edited, "the edit comes back");

    std::thread::sleep(Duration::from_millis(20));
    saved.save(&file).unwrap();
    assert_eq!(find_recovery(Some(&file), &dir), None, "a later Save wins over an old autosave");
    remove_autosave(Some(&file), &dir);
    assert!(!auto.exists());

    assert_eq!(find_recovery(None, &dir), None);
    write_autosave(&edited, None, &dir).unwrap();
    assert!(find_recovery(None, &dir).is_some(), "an untitled autosave can always be restored");
    assert!(!dir.join("Untitled.ron.autosave.tmp").exists(), "no temp file is left behind");
}

#[test]
fn backups_keep_the_newest_30_and_skip_unchanged_files() {
    let dir = temp_dir("backups");
    let file = dir.join("gig.ron");
    assert_eq!(make_backup(&file, "2026-12-15 20-00-00").unwrap(), None, "nothing on disk yet");
    let mut p = Project::default();
    for i in 0..35 {
        p.projectors[0].surfaces[0].opacity = i as f32 / 100.0;
        p.save(&file).unwrap();
        let stamp = format!("2026-12-15 20-{:02}-00", i);
        let made = make_backup(&file, &stamp).unwrap().expect("a changed file is backed up");
        assert_eq!(made, dir.join("gig.backups").join(format!("gig {stamp}.ron")));
        assert_eq!(make_backup(&file, "2026-12-15 23-59-59").unwrap(), None, "same content twice: no new backup");
    }
    let list = list_backups(&file);
    assert_eq!(list.len(), KEEP_BACKUPS);
    assert_eq!(list[0].stamp, "2026-12-15 20-34-00", "newest first");
    assert_eq!(list.last().unwrap().stamp, "2026-12-15 20-05-00", "the oldest five were pruned");
    assert_eq!(list[0].label("2026-12-15"), "20:34");
    assert_eq!(list[0].label("2026-12-16"), "15 Dec 20:34");
    assert_eq!(prune_backups(&file, 10).unwrap(), 20);
    assert_eq!(list_backups(&file).len(), 10);
}

#[test]
fn revert_calibration_restores_only_this_projectors_points() {
    let mut backup = Project::default();
    let p2 = backup.add_projector();
    let s2 = backup.add_quad(p2, "Right", Shape::default_quad_corners()).unwrap();
    let s1 = backup.projectors[0].surfaces[0].id;

    let mut now = backup.clone();
    let bump = Vec2::new(0.07, -0.03);
    for id in [s1, s2] {
        let s = now.surface_mut(id).unwrap();
        s.shape = s.shape.translated(bump);
        s.source.pattern = Pattern::Rings;
        s.opacity = 0.5;
    }
    let s3 = now.add_quad(p2, "New", Shape::default_quad_corners()).unwrap();
    let s3_shape = now.surface(s3).unwrap().shape.translated(bump);
    now.surface_mut(s3).unwrap().shape = s3_shape.clone();

    assert_eq!(revert_calibration(&mut now, &backup, p2), 1);
    let right = now.surface(s2).unwrap();
    assert_eq!(right.shape, backup.surface(s2).unwrap().shape, "P2's points are restored");
    assert_eq!(right.source.pattern, Pattern::Rings, "its source is not");
    assert_eq!(right.opacity, 0.5, "nor its other settings");
    assert_eq!(now.surface(s3).unwrap().shape, s3_shape, "a surface missing from the backup is left alone");
    let left = now.surface(s1).unwrap();
    assert_ne!(left.shape, backup.surface(s1).unwrap().shape, "P1 is untouched");
    assert_eq!(revert_calibration(&mut now, &backup, p2), 0, "already restored");
    assert_eq!(revert_calibration(&mut now, &backup, 99), 0);
}

#[test]
fn summaries_and_errors_read_well() {
    let mut p = Project::default();
    assert_eq!(summary(&p), "1 projector · 1 surface");
    let p2 = p.add_projector();
    p.add_quad(p2, "", Shape::default_quad_corners()).unwrap();
    assert_eq!(summary(&p), "2 projectors · 2 surfaces");
    assert_eq!(describe_io(&io::Error::from(io::ErrorKind::StorageFull)), "disk is full");
    assert_eq!(stamp_now().len(), "2026-12-15 21-03-10".len());
    assert_eq!(clock_now().len(), 5);
}
