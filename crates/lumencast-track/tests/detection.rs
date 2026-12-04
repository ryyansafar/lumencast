//! Detection on synthetic frames: empty scenes, noise, lighting changes, small blobs, ignore
//! zones, motion mode, mirroring and bad input.

mod common;

use common::{blob, mask_fraction, person, Run};
use lumencast_track::{DetectMode, PeopleTracker, TrackConfig, TrackError, Vec2};

#[test]
fn empty_scene_after_learning_has_nobody_and_an_empty_mask() {
    let mut run = Run::new(TrackConfig::default());
    run.learn();
    for _ in 0..90 {
        let p = run.step(&[], 1.0, 4);
        assert!(p.people.is_empty(), "frame {}: {:?}", p.frame, p.people);
        assert!(mask_fraction(&p) < 0.001, "mask {}", mask_fraction(&p));
        assert!(p.motion_amount < 0.001);
    }
}

#[test]
fn heavy_sensor_noise_alone_finds_nobody() {
    let mut run = Run::new(TrackConfig::default());
    run.learn();
    for _ in 0..90 {
        let p = run.step(&[], 1.0, 20);
        assert!(p.people.is_empty(), "frame {}: {:?}", p.frame, p.people);
        assert!(mask_fraction(&p) < 0.002);
    }
}

#[test]
fn slow_brightness_drift_finds_nobody() {
    let mut run = Run::new(TrackConfig::default());
    run.learn();
    for i in 0..=300 {
        let p = run.step(&[], 1.0 + 0.3 * i as f32 / 300.0, 4);
        assert!(p.people.is_empty(), "drift frame {i}: {:?}", p.people);
        assert!(mask_fraction(&p) < 0.002, "drift frame {i}: mask {}", mask_fraction(&p));
    }
    for _ in 0..60 {
        assert!(run.step(&[], 1.3, 4).people.is_empty());
    }
}

#[test]
fn sudden_flash_finds_nobody() {
    let mut run = Run::new(TrackConfig::default());
    run.learn();
    for i in 0..60 {
        let gain = if (20..23).contains(&i) { 1.4 } else { 1.0 };
        let p = run.step(&[], gain, 4);
        assert!(p.people.is_empty(), "frame {i}: {:?}", p.people);
        assert!(mask_fraction(&p) < 0.002, "frame {i}: mask {}", mask_fraction(&p));
    }
}

#[test]
fn flash_with_a_person_keeps_just_that_person() {
    let mut run = Run::new(TrackConfig::default());
    run.learn();
    for i in 0..40 {
        let gain = if (20..23).contains(&i) { 1.4 } else { 1.0 };
        let p = run.step(&[person(0.3, 0.5)], gain, 4);
        if i >= 3 {
            assert_eq!(p.people.len(), 1, "frame {i}: {:?}", p.people);
            assert_eq!(p.people[0].id, 1);
        }
    }
}

#[test]
fn blobs_below_min_area_are_ignored() {
    let mut run = Run::new(TrackConfig::default());
    run.learn();
    // 0.02 x 0.04 of the frame = 0.0008 < min_area 0.002; the second one is above it.
    for _ in 0..30 {
        let p = run.step(&[blob(0.3, 0.5, 0.01, 0.02)], 1.0, 4);
        assert!(p.people.is_empty(), "{:?}", p.people);
        assert!(mask_fraction(&p) > 0.0003, "the blob is in the mask, just too small");
    }
    let mut last = None;
    for _ in 0..10 {
        last = Some(run.step(&[blob(0.7, 0.5, 0.03, 0.04)], 1.0, 4));
    }
    assert_eq!(last.unwrap().people.len(), 1);
}

#[test]
fn ignore_zone_suppresses_a_person_inside_it() {
    let zone = vec![Vec2::new(0.1, 0.2), Vec2::new(0.45, 0.2), Vec2::new(0.45, 0.8), Vec2::new(0.1, 0.8)];
    let mut run = Run::new(TrackConfig { ignore_zones: vec![zone], ..Default::default() });
    run.learn();
    for i in 0..30 {
        let p = run.step(&[person(0.28, 0.5), person(0.75, 0.5)], 1.0, 4);
        if i >= 3 {
            assert_eq!(p.people.len(), 1, "frame {i}: {:?}", p.people);
            assert!(p.people[0].centroid.x > 0.6);
        }
        let in_zone = (0..180).flat_map(|y| (0..320).map(move |x| (x, y))).filter(|&(x, y)| {
            let (u, v) = (x as f32 / 320.0, y as f32 / 180.0);
            (0.11..0.44).contains(&u) && (0.21..0.79).contains(&v) && p.mask.binary[y * 320 + x] != 0
        });
        assert_eq!(in_zone.count(), 0);
    }
}

#[test]
fn motion_mode_sees_a_moving_person_and_not_a_still_one() {
    let mut run = Run::new(TrackConfig { mode: DetectMode::Motion, ..Default::default() });
    let still = person(0.2, 0.5);
    for i in 0..60 {
        let x = 0.4 + 0.008 * i as f32;
        let p = run.step(&[still, person(x, 0.5)], 1.0, 4);
        assert!(!p.learning);
        assert!(p.people.iter().all(|q| q.centroid.x > 0.3), "frame {i}: still person seen: {:?}", p.people);
        if i >= 8 {
            assert_eq!(p.people.len(), 1, "frame {i}: {:?}", p.people);
            assert!((p.people[0].centroid.x - x).abs() < 0.04, "frame {i}: {:?} vs {x}", p.people[0].centroid);
            assert!(p.motion_amount > 0.001);
        }
    }
    // Once it stops, it fades out of motion mode too.
    let mut last = None;
    for _ in 0..40 {
        last = Some(run.step(&[still, person(0.88, 0.5)], 1.0, 4));
    }
    assert!(last.unwrap().people.is_empty());
}

#[test]
fn mirror_flips_x_of_people_and_masks() {
    let mut plain = Run::new(TrackConfig::default());
    let mut mirrored = Run::new(TrackConfig { mirror: true, ..Default::default() });
    plain.learn();
    mirrored.learn();
    for i in 0..20 {
        let shapes = [person(0.25 + 0.005 * i as f32, 0.45)];
        let (a, b) = (plain.step(&shapes, 1.0, 4), mirrored.step(&shapes, 1.0, 4));
        assert_eq!(a.people.len(), b.people.len());
        for (p, q) in a.people.iter().zip(&b.people) {
            assert!((p.centroid.x + q.centroid.x - 1.0).abs() < 1e-6);
            assert!((p.feet.x + q.feet.x - 1.0).abs() < 1e-6);
            assert_eq!(p.centroid.y, q.centroid.y);
            assert!((p.bbox.min.x + q.bbox.max.x - 1.0).abs() < 1e-6);
            assert_eq!(p.velocity.x, -q.velocity.x);
        }
        for y in 0..180 {
            for x in 0..320 {
                assert_eq!(a.mask.binary[y * 320 + x], b.mask.binary[y * 320 + 319 - x]);
            }
        }
    }
    assert!(plain.tracker.people().people[0].centroid.x < 0.5);
}

#[test]
fn bad_frames_and_settings_are_rejected() {
    let mut t = PeopleTracker::new(TrackConfig::default()).unwrap();
    let now = std::time::Instant::now();
    assert!(matches!(t.process(&[0; 15], 2, 2, now), Err(TrackError::InvalidFrame(_))));
    assert!(matches!(t.process(&[], 0, 0, now), Err(TrackError::InvalidFrame(_))));
    assert!(t.process(&[0; 16], 2, 2, now).is_ok(), "a frame smaller than the grid still works");
    let bad = TrackConfig { max_people: 0, ..Default::default() };
    assert!(matches!(PeopleTracker::new(bad.clone()), Err(TrackError::InvalidConfig(_))));
    assert!(t.set_config(bad).is_err());
    assert_eq!(t.config(), &TrackConfig::default());
}
