//! Tracking on synthetic frames: stable ids, accuracy, crossings, linger, confirm, standing
//! still and absorption, re-learning and determinism.

mod common;

use common::{nearest, person, Run};
use lumencast_track::{People, TrackConfig, Vec2};

/// x of a person walking from 0.15 to 0.85 over frames 0..60.
fn walk(i: u32) -> f32 {
    0.15 + 0.7 * i as f32 / 59.0
}

#[test]
fn one_person_walking_keeps_one_id_and_is_accurate() {
    let mut run = Run::new(TrackConfig::default());
    run.learn();
    let (mut ids, mut last_x) = (Vec::new(), 0.0);
    for i in 0..60 {
        let truth = Vec2::new(walk(i), 0.5);
        let p = run.step(&[person(truth.x, truth.y)], 1.0, 4);
        assert!(p.people.len() <= 1, "frame {i}: {:?}", p.people);
        let Some(q) = p.people.first() else {
            assert!(i < 2, "frame {i}: person missing");
            continue;
        };
        ids.push(q.id);
        assert!(q.centroid.x >= last_x, "frame {i}: x went back from {last_x} to {}", q.centroid.x);
        last_x = q.centroid.x;
        if i >= 15 {
            let err = (q.centroid - truth) * Vec2::new(320.0, 180.0);
            assert!(err.abs().max_element() <= 1.0, "frame {i}: off by {err:?} grid cells");
            assert!((q.velocity.x - 0.7 / 59.0 * 30.0).abs() < 0.05, "velocity {:?}", q.velocity);
            assert!((q.feet.y - 0.62).abs() < 2.0 / 180.0, "feet {:?}", q.feet);
        }
    }
    assert!(ids.len() >= 55 && ids.iter().all(|&id| id == 1), "{ids:?}");
}

/// Two people crossing (A left to right, B right to left, slightly lower) merge into one blob
/// for several frames. Their predictions coast through the merge, so both keep their ids.
/// Ids can only swap if they also stop or turn while fully overlapping: then nothing in the
/// picture says who is who.
#[test]
fn two_people_crossing_keep_their_ids() {
    let mut run = Run::new(TrackConfig::default());
    run.learn();
    let (mut id_a, mut id_b, mut merged_frames) = (None, None, 0);
    for i in 0..60 {
        let (a, b) = (Vec2::new(walk(i), 0.5), Vec2::new(walk(59 - i), 0.56));
        let p = run.step(&[person(a.x, a.y), person(b.x, b.y)], 1.0, 4);
        if i == 10 {
            assert_eq!(p.people.len(), 2, "{:?}", p.people);
            id_a = nearest(&p, a).map(|q| q.id);
            id_b = nearest(&p, b).map(|q| q.id);
            assert_ne!(id_a, id_b);
        }
        if i > 10 {
            assert_eq!(p.people.len(), 2, "frame {i}: {:?}", p.people);
            merged_frames += usize::from(p.people.iter().any(|q| q.confidence < 1.0));
        }
        if i >= 45 {
            assert_eq!(nearest(&p, a).map(|q| q.id), id_a, "frame {i}: A got another id");
            assert_eq!(nearest(&p, b).map(|q| q.id), id_b, "frame {i}: B got another id");
            assert!((nearest(&p, a).unwrap().centroid - a).length() < 0.02);
        }
    }
    assert!(merged_frames >= 3, "the test must actually merge them ({merged_frames} frames)");
}

#[test]
fn a_person_hidden_for_ten_frames_keeps_their_id() {
    let mut run = Run::new(TrackConfig::default());
    run.learn();
    for i in 0..60 {
        let x = walk(i);
        let hidden = (25..35).contains(&i);
        let shapes = if hidden { vec![] } else { vec![person(x, 0.5)] };
        let p = run.step(&shapes, 1.0, 4);
        if i >= 5 {
            assert_eq!(p.people.len(), 1, "frame {i}: {:?}", p.people);
            assert_eq!(p.people[0].id, 1, "frame {i}");
            assert_eq!(p.people[0].missed_frames > 0, hidden, "frame {i}");
        }
    }
}

#[test]
fn a_person_turning_around_at_speed_keeps_their_id() {
    let mut run = Run::new(TrackConfig::default());
    run.learn();
    for i in 0..40 {
        // 0.035 of the width per frame (running, about a frame width per second), reversing
        // instantly at frame 20: the prediction then misses by more than `max_jump`.
        let x = 0.15 + 0.035 * i.min(40 - i) as f32;
        let p = run.step(&[person(x, 0.5)], 1.0, 4);
        if i >= 3 {
            assert_eq!(p.people.len(), 1, "frame {i}: {:?}", p.people);
            assert_eq!(p.people[0].id, 1, "frame {i}");
        }
    }
}

#[test]
fn a_person_gone_longer_than_linger_is_dropped() {
    let mut run = Run::new(TrackConfig { linger: 5, ..Default::default() });
    run.learn();
    for _ in 0..10 {
        run.step(&[person(0.5, 0.5)], 1.0, 4);
    }
    let gone: Vec<usize> = (0..8).map(|_| run.step(&[], 1.0, 4).people.len()).collect();
    assert_eq!(gone, [1, 1, 1, 1, 1, 0, 0, 0]);
}

#[test]
fn blips_shorter_than_confirm_never_become_people() {
    let mut run = Run::new(TrackConfig::default());
    run.learn();
    for len in [1, 2] {
        for _ in 0..len {
            assert!(run.step(&[person(0.5, 0.5)], 1.0, 4).people.is_empty());
        }
        for _ in 0..5 {
            assert!(run.step(&[], 1.0, 4).people.is_empty());
        }
    }
    let p: Vec<People> = (0..3).map(|_| run.step(&[person(0.5, 0.5)], 1.0, 4)).collect();
    assert_eq!(p.iter().map(|p| p.people.len()).collect::<Vec<_>>(), [0, 0, 1]);
    assert_eq!(p[2].people[0].id, 1, "blips do not use up ids");
}

/// Default settings at the grid's own size (fast): still tracked after 20 s, absorbed into
/// the background after about a minute, and no ghost when the person finally leaves.
#[test]
fn standing_still_is_tracked_then_absorbed_after_a_minute() {
    let mut run = Run::sized(TrackConfig::default(), 320, 180);
    run.learn();
    let me = [person(0.5, 0.5)];
    for i in 0..600 {
        let p = run.step(&me, 1.0, 4);
        if i >= 2 {
            assert_eq!(p.people.len(), 1, "frame {i}");
            assert_eq!(p.people[0].id, 1);
        }
    }
    let mut gone_at = None;
    for i in 600..2400 {
        let p = run.step(&me, 1.0, 4);
        if i < 1750 {
            assert_eq!(p.people.len(), 1, "frame {i}: absorbed too early");
        }
        if p.people.is_empty() && gone_at.is_none() {
            gone_at = Some(i);
        }
        if gone_at.is_some() {
            assert!(p.people.is_empty(), "frame {i}: came back");
        }
    }
    let gone_at = gone_at.expect("never absorbed");
    assert!((1800..2100).contains(&gone_at), "absorbed at frame {gone_at}");
    for i in 0..60 {
        let p = run.step(&[], 1.0, 4);
        assert!(p.people.is_empty(), "ghost {i} frames after leaving: {:?}", p.people);
    }
}

#[test]
fn learn_background_now_takes_the_current_scene() {
    let mut run = Run::new(TrackConfig::default());
    run.learn();
    let props = [person(0.3, 0.5)];
    for _ in 0..5 {
        run.step(&props, 1.0, 4);
    }
    assert_eq!(run.tracker.people().people.len(), 1);
    run.tracker.learn_background_now();
    for _ in 0..29 {
        assert!(run.step(&props, 1.0, 4).learning);
    }
    for _ in 0..30 {
        assert!(run.step(&props, 1.0, 4).people.is_empty());
    }
}

#[test]
fn results_are_deterministic() {
    let play = || {
        let mut run = Run::new(TrackConfig::default());
        (0..80).map(|i| run.step(&[person(walk(i.min(59)), 0.5), person(0.8, 0.3)], 1.0, 6)).collect::<Vec<_>>()
    };
    assert_eq!(play(), play());
}
