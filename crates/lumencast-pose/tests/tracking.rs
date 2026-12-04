//! The tracker on synthetic pose sequences (no model needed).

mod common;

use common::{feet, jittered, person, ASPECT, DT};
use lumencast_pose::{PoseTracker, TrackerConfig, Vec2};

fn tracker() -> PoseTracker {
    PoseTracker::new(TrackerConfig::default()).unwrap()
}

#[test]
fn a_walking_person_keeps_one_id() {
    let mut t = tracker();
    let mut ids = Vec::new();
    for i in 0..120 {
        let x = 0.15 + 0.7 * i as f32 / 119.0; // across the picture in 4 s
        let p = jittered(person(Vec2::new(x, 0.9), 0.6), 0.004, i);
        let out = t.update(&[p], ASPECT, DT);
        if i < 2 {
            assert!(out.is_empty(), "frame {i}: not confirmed yet");
        } else {
            assert_eq!(out.len(), 1, "frame {i}");
            ids.push(out[0].id);
            assert_eq!(out[0].missed, 0);
        }
    }
    assert!(ids.iter().all(|&id| id == 1), "{ids:?}");
    let last = t.people()[0];
    assert_eq!(last.age, 119);
    assert!(last.velocity.x > 0.1 && last.velocity.y.abs() < 0.05, "velocity {}", last.velocity);
    assert!((feet(&last.pose).x - 0.85).abs() < 0.02, "smoothing keeps up: {}", feet(&last.pose).x);
}

#[test]
fn two_people_crossing_keep_their_ids() {
    let mut t = tracker();
    let (mut a_id, mut b_id) = (None, None);
    for i in 0..90 {
        let s = i as f32 / 89.0;
        let a = person(Vec2::new(0.2 + 0.6 * s, 0.9), 0.6);
        let b = person(Vec2::new(0.8 - 0.6 * s, 0.88), 0.58);
        // While they overlap, the one behind is hidden: only `a` is detected.
        let hidden = (feet(&a).x - feet(&b).x).abs() < 0.06;
        let detections = if hidden { vec![a] } else { vec![b, a] };
        let out = t.update(&detections, ASPECT, DT).to_vec();
        if i == 10 {
            assert_eq!(out.len(), 2);
            let left = out.iter().min_by(|p, q| feet(&p.pose).x.total_cmp(&feet(&q.pose).x)).unwrap();
            let right = out.iter().max_by(|p, q| feet(&p.pose).x.total_cmp(&feet(&q.pose).x)).unwrap();
            (a_id, b_id) = (Some(left.id), Some(right.id));
        }
    }
    let out = t.people();
    assert_eq!(out.len(), 2, "{out:?}");
    let a = out.iter().find(|p| Some(p.id) == a_id).expect("a kept its id");
    let b = out.iter().find(|p| Some(p.id) == b_id).expect("b kept its id");
    assert!(feet(&a.pose).x > 0.7, "a ended on the right: {}", feet(&a.pose).x);
    assert!(feet(&b.pose).x < 0.3, "b ended on the left: {}", feet(&b.pose).x);
    assert_eq!(a.missed + b.missed, 0);
    assert!(a.id <= 2 && b.id <= 2, "no new ids were handed out");
}

#[test]
fn one_and_two_frame_blips_never_get_an_id() {
    let mut t = tracker();
    for i in 0..40 {
        let mut detections = vec![person(Vec2::new(0.3, 0.9), 0.6)];
        if i == 10 || i == 20 || i == 21 {
            detections.push(person(Vec2::new(0.8, 0.7), 0.3)); // a ghost for a frame or two
        }
        let out = t.update(&detections, ASPECT, DT);
        if i >= 2 {
            assert_eq!(out.len(), 1, "frame {i}: {out:?}");
            assert_eq!(out[0].id, 1);
        }
    }
}

#[test]
fn a_hidden_person_lingers_then_is_dropped() {
    let cfg = TrackerConfig::default();
    let linger = cfg.linger;
    let mut t = PoseTracker::new(cfg).unwrap();
    let at = |i: u32| person(Vec2::new(0.2 + 0.005 * i as f32, 0.9), 0.6);
    for i in 0..30 {
        t.update(&[at(i)], ASPECT, DT);
    }
    // Hidden for 10 frames (behind a pillar), then back where walking would have taken them.
    for i in 30..40 {
        let out = t.update(&[], ASPECT, DT);
        assert_eq!(out.len(), 1, "lingers");
        assert_eq!(out[0].missed, i - 29);
        assert!(out[0].pose.score < 0.9, "confidence fades while missed");
        let predicted = feet(&out[0].pose).x;
        let truth = feet(&at(i)).x;
        assert!((predicted - truth).abs() < 0.03, "frame {i}: predicted {predicted}, walking {truth}");
    }
    let out = t.update(&[at(40)], ASPECT, DT);
    assert_eq!((out.len(), out[0].id, out[0].missed), (1, 1, 0), "same id after the gap");

    // Gone for good: kept for `linger` frames, then dropped; a later person is someone new.
    for _ in 0..linger {
        assert_eq!(t.update(&[], ASPECT, DT).len(), 1);
    }
    assert!(t.update(&[], ASPECT, DT).is_empty());
    for _ in 0..3 {
        t.update(&[at(80)], ASPECT, DT);
    }
    assert_eq!(t.people()[0].id, 2);
}

#[test]
fn smoothing_takes_out_keypoint_jitter() {
    let mut t = tracker();
    let still = person(Vec2::new(0.5, 0.9), 0.6);
    let (mut raw, mut smooth) = (0.0f32, 0.0f32);
    for i in 0..90 {
        let p = jittered(still, 0.006, i);
        let out = t.update(&[p], ASPECT, DT);
        if i > 30 {
            let truth = still.left_wrist().pos();
            raw += (p.left_wrist().pos() - truth).length_squared();
            smooth += (out[0].pose.left_wrist().pos() - truth).length_squared();
        }
    }
    let (raw, smooth) = (raw.sqrt(), smooth.sqrt());
    assert!(smooth < raw * 0.5, "RMS error smoothed {smooth} vs raw {raw}");
}

#[test]
fn bad_settings_are_refused() {
    for cfg in [
        TrackerConfig { confirm: 0, ..Default::default() },
        TrackerConfig { max_distance: 0.0, ..Default::default() },
        TrackerConfig { max_tracks: 0, ..Default::default() },
    ] {
        assert!(PoseTracker::new(cfg).is_err());
    }
}
