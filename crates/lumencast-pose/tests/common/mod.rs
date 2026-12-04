//! Synthetic people for tracker tests.

#![allow(dead_code)]

use lumencast_pose::{Joint, Keypoint, PersonPose, Rect, Vec2, KEYPOINTS};

pub const ASPECT: f32 = 16.0 / 9.0;
pub const DT: f32 = 1.0 / 30.0;

/// Body layout of a person standing, facing the camera: (joint, x, y) as fractions of their
/// height, x from the body's centre line, y up from the floor.
const BODY: [(Joint, f32, f32); KEYPOINTS] = [
    (Joint::Nose, 0.0, 0.93),
    (Joint::LeftEye, 0.02, 0.95),
    (Joint::RightEye, -0.02, 0.95),
    (Joint::LeftEar, 0.045, 0.94),
    (Joint::RightEar, -0.045, 0.94),
    (Joint::LeftShoulder, 0.11, 0.81),
    (Joint::RightShoulder, -0.11, 0.81),
    (Joint::LeftElbow, 0.14, 0.63),
    (Joint::RightElbow, -0.14, 0.63),
    (Joint::LeftWrist, 0.15, 0.48),
    (Joint::RightWrist, -0.15, 0.48),
    (Joint::LeftHip, 0.07, 0.51),
    (Joint::RightHip, -0.07, 0.51),
    (Joint::LeftKnee, 0.07, 0.27),
    (Joint::RightKnee, -0.07, 0.27),
    (Joint::LeftAnkle, 0.07, 0.04),
    (Joint::RightAnkle, -0.07, 0.04),
];

/// A person `height` tall (fraction of the picture height) standing with their feet centred at
/// `feet` (normalized picture coordinates), in a 16:9 picture.
pub fn person(feet: Vec2, height: f32) -> PersonPose {
    let mut p = PersonPose { score: 0.9, ..Default::default() };
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for (j, x, y) in BODY {
        let pos = feet + Vec2::new(x * height / ASPECT, -y * height);
        p.keypoints[j.index()] = Keypoint::new(pos.x, pos.y, 0.9);
        lo = lo.min(pos);
        hi = hi.max(pos);
    }
    p.bbox = Rect::new(lo - Vec2::new(0.01, 0.03), hi + Vec2::new(0.01, 0.01));
    p
}

/// Deterministic jitter in -1..1.
pub fn noise(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x % 20_001) as f32 / 10_000.0 - 1.0
}

/// `p` with every keypoint moved by up to `amount` at random.
pub fn jittered(mut p: PersonPose, amount: f32, seed: u32) -> PersonPose {
    for (i, k) in p.keypoints.iter_mut().enumerate() {
        let s = seed.wrapping_mul(97).wrapping_add(i as u32 * 2);
        k.x += noise(s) * amount;
        k.y += noise(s + 1) * amount;
    }
    p
}

pub fn feet(p: &PersonPose) -> Vec2 {
    p.feet_point().expect("feet").pos()
}
