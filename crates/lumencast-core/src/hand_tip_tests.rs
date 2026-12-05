use std::sync::Arc;

use super::*;
use crate::people::{Keypoint, KEYPOINTS};

const ASPECT: f32 = 16.0 / 9.0;

/// A person whose right arm runs from `elbow` to `wrist` (picture units), hips at y = 0.7.
fn arm(elbow: Vec2, wrist: Vec2, wrist_score: f32) -> Person2D {
    let mut k = [Keypoint::default(); KEYPOINTS];
    k[RIGHT_ELBOW] = Keypoint::new(elbow.x, elbow.y, 0.9);
    k[RIGHT_WRIST] = Keypoint::new(wrist.x, wrist.y, wrist_score);
    k[RIGHT_HIP] = Keypoint::new(0.5, 0.7, 0.9);
    Person2D { id: 3, keypoints: Some(k), ..Default::default() }
}

/// A 320 x 180 mask with a thick line (an arm and a hand) from `a` to `b`, plus `extra` discs.
fn mask(a: Vec2, b: Vec2, extra: &[(Vec2, f32)]) -> Mask {
    let (w, h) = (320usize, 180usize);
    let sq = Square(ASPECT);
    let mut alpha = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let uv = Vec2::new((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let p = sq.to(uv);
            let (pa, pb) = (sq.to(a), sq.to(b));
            let t = ((p - pa).dot(pb - pa) / (pb - pa).length_squared()).clamp(0.0, 1.0);
            let on_arm = p.distance(pa + (pb - pa) * t) < 0.015;
            let on_extra = extra.iter().any(|(c, r)| p.distance(sq.to(*c)) < *r);
            if on_arm || on_extra {
                alpha[y * w + x] = 255;
            }
        }
    }
    Mask { width: w as u32, height: h as u32, alpha: Arc::new(alpha), counter: 1 }
}

#[test]
fn without_a_mask_the_wrist_is_moved_on_along_the_forearm() {
    let p = arm(Vec2::new(0.4, 0.5), Vec2::new(0.5, 0.4), 0.9);
    let t = tip_of(&p, 1, None, ASPECT).unwrap();
    assert!(!t.snapped && t.raised);
    // Forearm in square space: (0.1 * aspect, -0.1); the tip is 0.7 of it past the wrist.
    let sq = Square(ASPECT);
    let expect = sq.from(sq.to(Vec2::new(0.5, 0.4)) + (sq.to(Vec2::new(0.5, 0.4)) - sq.to(Vec2::new(0.4, 0.5))) * 0.7);
    assert!(t.at.distance(expect) < 1e-5, "{} vs {expect}", t.at);
    assert!(tip_of(&arm(Vec2::new(0.4, 0.5), Vec2::new(0.5, 0.4), 0.1), 1, None, ASPECT).is_none(), "unsure wrist");
}

#[test]
fn the_mask_extremity_gives_the_real_fingertip() {
    let (elbow, wrist) = (Vec2::new(0.40, 0.50), Vec2::new(0.50, 0.40));
    // The real finger reaches a bit less far than the extrapolation guesses, slightly bent.
    let finger = Vec2::new(0.555, 0.345);
    let m = mask(elbow, finger, &[]);
    let t = tip_of(&arm(elbow, wrist, 0.9), 1, Some(&m), ASPECT).unwrap();
    assert!(t.snapped);
    let px = ((t.at - finger) * Vec2::new(320.0, 180.0)).length();
    assert!(px < 3.0, "tip {} vs finger {finger}: {px:.1} px", t.at);
}

#[test]
fn the_mask_never_pulls_the_tip_onto_the_body_or_another_person() {
    let (elbow, wrist) = (Vec2::new(0.40, 0.50), Vec2::new(0.50, 0.40));
    // A second person's big blob sideways, outside the cone, and a fist: the mask stops at the wrist.
    let m = mask(elbow, Vec2::new(0.505, 0.395), &[(Vec2::new(0.62, 0.55), 0.08)]);
    let t = tip_of(&arm(elbow, wrist, 0.9), 1, Some(&m), ASPECT).unwrap();
    assert!(!t.snapped, "the mask ends at the wrist: extrapolate");
    // A long blob straight on along the forearm (someone behind): never more than SNAP_REACH hands.
    let far = mask(elbow, Vec2::new(0.9, 0.0), &[]);
    let t = tip_of(&arm(elbow, wrist, 0.9), 1, Some(&far), ASPECT).unwrap();
    let sq = Square(ASPECT);
    let hand = (sq.to(wrist) - sq.to(elbow)).length() * HAND_RATIO;
    assert!((sq.to(t.at) - sq.to(wrist)).length() <= hand * SNAP_REACH + 1e-3);
}

#[test]
fn hands_by_the_side_are_not_raised_and_the_tracker_mask_is_never_used() {
    let low = arm(Vec2::new(0.5, 0.6), Vec2::new(0.5, 0.72), 0.9);
    let cam = CameraPeople { aspect: ASPECT, people: vec![low], ..Default::default() };
    assert!(hand_tips(&cam, true).is_empty(), "resting hand");
    assert_eq!(hand_tips(&cam, false).len(), 1);
    // A shadow in the tracker's mask (it is the difference with the empty room) is ignored.
    let (elbow, wrist) = (Vec2::new(0.40, 0.50), Vec2::new(0.50, 0.40));
    let shadow = mask(elbow, Vec2::new(0.6, 0.3), &[]);
    let cam = CameraPeople {
        aspect: ASPECT,
        people: vec![arm(elbow, wrist, 0.9)],
        mask: Some(shadow),
        mask_is_fallback: true,
        ..Default::default()
    };
    assert!(!hand_tips(&cam, true)[0].snapped);
}

#[test]
fn the_tracker_smooths_holds_through_dropouts_and_keeps_people_apart() {
    let mut tr = TipTracker::default();
    let tip = |person: u32, at: Vec2| HandTip { person, hand: 1, at, snapped: true, raised: true };
    let still = Vec2::new(0.5, 0.5);
    let mut spread = 0.0f32;
    for i in 0..60 {
        let noise = Vec2::new(((i * 7) % 5) as f32 - 2.0, ((i * 3) % 5) as f32 - 2.0) * 0.002;
        let out = tr.update(&[tip(1, still + noise), tip(2, Vec2::new(0.2, 0.2))], i as f64 / 30.0);
        if i > 30 {
            spread = spread.max(out[0].tip.at.distance(still));
        }
    }
    assert!(spread < 0.0025, "jitter of ±0.004 is smoothed: {spread}");
    // Person 1 lost for 0.1 s: held; for 0.3 s: gone. Person 2 stays.
    let out = tr.update(&[tip(2, Vec2::new(0.2, 0.2))], 2.1);
    assert_eq!(out.len(), 2);
    assert!(out.iter().any(|t| t.tip.person == 1 && t.held));
    let out = tr.update(&[tip(2, Vec2::new(0.2, 0.2))], 2.3);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].tip.person, 2, "never mixed up");
    // A moving tip is followed with little lag.
    let mut tr = TipTracker::default();
    let mut last = Vec2::ZERO;
    for i in 0..30 {
        let at = Vec2::new(0.1 + 0.02 * i as f32, 0.5);
        last = tr.update(&[tip(1, at)], i as f64 / 30.0)[0].tip.at;
    }
    assert!((last.x - 0.68).abs() < 0.03, "follows a 0.6 /s stroke: {last}");
}
