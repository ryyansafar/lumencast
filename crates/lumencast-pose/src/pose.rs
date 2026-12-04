//! People as COCO-17 keypoints, and the points the room model needs from them (head, feet,
//! hands).

use glam::Vec2;
use serde::{Deserialize, Serialize};

/// Keypoints per person in the COCO-17 layout.
pub const KEYPOINTS: usize = 17;

/// The COCO-17 keypoints, in model output order. "Left" and "right" are the person's own sides,
/// so a person facing the camera has their left wrist on the right of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Joint {
    Nose,
    LeftEye,
    RightEye,
    LeftEar,
    RightEar,
    LeftShoulder,
    RightShoulder,
    LeftElbow,
    RightElbow,
    LeftWrist,
    RightWrist,
    LeftHip,
    RightHip,
    LeftKnee,
    RightKnee,
    LeftAnkle,
    RightAnkle,
}

impl Joint {
    /// Every joint, in COCO-17 order (`Joint::ALL[i].index() == i`).
    pub const ALL: [Joint; KEYPOINTS] = [
        Joint::Nose,
        Joint::LeftEye,
        Joint::RightEye,
        Joint::LeftEar,
        Joint::RightEar,
        Joint::LeftShoulder,
        Joint::RightShoulder,
        Joint::LeftElbow,
        Joint::RightElbow,
        Joint::LeftWrist,
        Joint::RightWrist,
        Joint::LeftHip,
        Joint::RightHip,
        Joint::LeftKnee,
        Joint::RightKnee,
        Joint::LeftAnkle,
        Joint::RightAnkle,
    ];

    /// Position in [`PersonPose::keypoints`].
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The COCO name, e.g. `left_wrist`.
    pub const fn name(self) -> &'static str {
        COCO17_NAMES[self as usize]
    }
}

/// COCO-17 keypoint names in order.
pub const COCO17_NAMES: [&str; KEYPOINTS] = [
    "nose",
    "left_eye",
    "right_eye",
    "left_ear",
    "right_ear",
    "left_shoulder",
    "right_shoulder",
    "left_elbow",
    "right_elbow",
    "left_wrist",
    "right_wrist",
    "left_hip",
    "right_hip",
    "left_knee",
    "right_knee",
    "left_ankle",
    "right_ankle",
];

/// The usual COCO-17 limbs, for drawing skeletons.
pub const COCO17_SKELETON: [(Joint, Joint); 16] = {
    use Joint::*;
    [
        (LeftAnkle, LeftKnee),
        (LeftKnee, LeftHip),
        (RightAnkle, RightKnee),
        (RightKnee, RightHip),
        (LeftHip, RightHip),
        (LeftShoulder, LeftHip),
        (RightShoulder, RightHip),
        (LeftShoulder, RightShoulder),
        (LeftShoulder, LeftElbow),
        (RightShoulder, RightElbow),
        (LeftElbow, LeftWrist),
        (RightElbow, RightWrist),
        (LeftEye, RightEye),
        (Nose, LeftEye),
        (Nose, RightEye),
        (LeftEar, LeftShoulder),
    ]
};

/// Which side of the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Side {
    Left,
    Right,
}

/// One keypoint: position normalized 0..1 in the input picture (x right, y down, as the camera
/// sees it), and a confidence. A score of 0 means the keypoint was not seen (scores under
/// [`crate::PoseConfig::keypoint_threshold`] are reported as 0); its position is then only a
/// guess and should not be used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Keypoint {
    pub x: f32,
    pub y: f32,
    pub score: f32,
}

impl Keypoint {
    pub const fn new(x: f32, y: f32, score: f32) -> Self {
        Self { x, y, score }
    }

    pub fn pos(&self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }

    /// The keypoint was seen (score above 0).
    pub fn seen(&self) -> bool {
        self.score > 0.0
    }

    fn at(p: Vec2, score: f32) -> Self {
        Self { x: p.x, y: p.y, score }
    }
}

/// An axis-aligned box, normalized 0..1 in the input picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    pub fn new(min: Vec2, max: Vec2) -> Self {
        Self { min, max }
    }

    pub fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    pub fn size(&self) -> Vec2 {
        (self.max - self.min).max(Vec2::ZERO)
    }

    pub fn area(&self) -> f32 {
        let s = self.size();
        s.x * s.y
    }

    /// Intersection over union (0 for boxes that do not overlap). Unchanged by stretching both
    /// axes, so normalized boxes give the same answer as pixel boxes.
    pub fn iou(&self, other: &Rect) -> f32 {
        let inter = Rect { min: self.min.max(other.min), max: self.max.min(other.max) }.area();
        let union = self.area() + other.area() - inter;
        if union > 0.0 {
            inter / union
        } else {
            0.0
        }
    }

    /// Moved by `d`.
    pub fn shifted(&self, d: Vec2) -> Rect {
        Rect { min: self.min + d, max: self.max + d }
    }

    /// Grown by `by` on every side.
    pub fn grow(&self, by: Vec2) -> Rect {
        Rect { min: self.min - by, max: self.max + by }
    }

    pub fn contains(&self, p: Vec2) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all()
    }
}

/// One person found in a picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PersonPose {
    /// Box around the person, normalized 0..1 and clamped to the picture.
    pub bbox: Rect,
    /// Person confidence 0..1.
    pub score: f32,
    /// COCO-17 keypoints, indexed by [`Joint::index`]; positions may lie slightly outside 0..1
    /// for body parts just out of the picture.
    pub keypoints: [Keypoint; KEYPOINTS],
}

impl PersonPose {
    pub fn keypoint(&self, j: Joint) -> Keypoint {
        self.keypoints[j.index()]
    }

    /// The keypoint, if it was seen.
    pub fn seen(&self, j: Joint) -> Option<Keypoint> {
        Some(self.keypoint(j)).filter(Keypoint::seen)
    }

    pub fn nose(&self) -> Keypoint {
        self.keypoint(Joint::Nose)
    }
    pub fn left_eye(&self) -> Keypoint {
        self.keypoint(Joint::LeftEye)
    }
    pub fn right_eye(&self) -> Keypoint {
        self.keypoint(Joint::RightEye)
    }
    pub fn left_ear(&self) -> Keypoint {
        self.keypoint(Joint::LeftEar)
    }
    pub fn right_ear(&self) -> Keypoint {
        self.keypoint(Joint::RightEar)
    }
    pub fn left_shoulder(&self) -> Keypoint {
        self.keypoint(Joint::LeftShoulder)
    }
    pub fn right_shoulder(&self) -> Keypoint {
        self.keypoint(Joint::RightShoulder)
    }
    pub fn left_elbow(&self) -> Keypoint {
        self.keypoint(Joint::LeftElbow)
    }
    pub fn right_elbow(&self) -> Keypoint {
        self.keypoint(Joint::RightElbow)
    }
    pub fn left_wrist(&self) -> Keypoint {
        self.keypoint(Joint::LeftWrist)
    }
    pub fn right_wrist(&self) -> Keypoint {
        self.keypoint(Joint::RightWrist)
    }
    pub fn left_hip(&self) -> Keypoint {
        self.keypoint(Joint::LeftHip)
    }
    pub fn right_hip(&self) -> Keypoint {
        self.keypoint(Joint::RightHip)
    }
    pub fn left_knee(&self) -> Keypoint {
        self.keypoint(Joint::LeftKnee)
    }
    pub fn right_knee(&self) -> Keypoint {
        self.keypoint(Joint::RightKnee)
    }
    pub fn left_ankle(&self) -> Keypoint {
        self.keypoint(Joint::LeftAnkle)
    }
    pub fn right_ankle(&self) -> Keypoint {
        self.keypoint(Joint::RightAnkle)
    }

    /// The wrist on `side`, if seen.
    pub fn wrist(&self, side: Side) -> Option<Keypoint> {
        self.seen(match side {
            Side::Left => Joint::LeftWrist,
            Side::Right => Joint::RightWrist,
        })
    }

    /// The middle of the head, from whatever of the face can be seen:
    /// - both ears: their midpoint, which is the middle of the skull whichever way the person
    ///   faces (from behind, too);
    /// - otherwise the score-weighted mean of the seen nose, eyes and ear;
    /// - with no face keypoint at all: above the shoulders along the hips → shoulders line,
    ///   with half the confidence.
    pub fn head_point(&self) -> Option<Keypoint> {
        if let (Some(l), Some(r)) = (self.seen(Joint::LeftEar), self.seen(Joint::RightEar)) {
            return Some(Keypoint::at((l.pos() + r.pos()) * 0.5, l.score.min(r.score)));
        }
        let face = [Joint::Nose, Joint::LeftEye, Joint::RightEye, Joint::LeftEar, Joint::RightEar];
        let (mut sum, mut weight, mut best) = (Vec2::ZERO, 0.0, 0.0f32);
        for k in face.iter().filter_map(|&j| self.seen(j)) {
            sum += k.pos() * k.score;
            weight += k.score;
            best = best.max(k.score);
        }
        if weight > 0.0 {
            return Some(Keypoint::at(sum / weight, best));
        }
        let shoulders = self.midpoint(Joint::LeftShoulder, Joint::RightShoulder)?;
        let hips = self.midpoint(Joint::LeftHip, Joint::RightHip)?;
        // The head centre sits about 0.45 torso lengths above the shoulder line.
        let up = shoulders.pos() - hips.pos();
        Some(Keypoint::at(shoulders.pos() + up * 0.45, 0.5 * shoulders.score.min(hips.score)))
    }

    /// Where the person stands: the midpoint of the ankles, or the one ankle that is seen.
    pub fn feet_point(&self) -> Option<Keypoint> {
        match (self.seen(Joint::LeftAnkle), self.seen(Joint::RightAnkle)) {
            (Some(l), Some(r)) => Some(Keypoint::at((l.pos() + r.pos()) * 0.5, l.score.min(r.score))),
            (l, r) => l.or(r),
        }
    }

    /// The wrists, `[left, right]`, where seen: the hand points the model gives (COCO-17 has no
    /// fingertips; see [`PersonPose::hand_roi`] for a hand model's crop).
    pub fn hands(&self) -> [Option<Keypoint>; 2] {
        [self.wrist(Side::Left), self.wrist(Side::Right)]
    }

    /// The midpoint of the hips, if both are seen.
    pub fn hips_center(&self) -> Option<Keypoint> {
        self.midpoint(Joint::LeftHip, Joint::RightHip)
    }

    /// A square (in pixels, for a picture of width / height `aspect`) around where the hand on
    /// `side` should be: centred a little past the wrist along the forearm, sized from the
    /// forearm length. This is the crop a hand-landmark model (fingertips) would run on.
    pub fn hand_roi(&self, side: Side, aspect: f32) -> Option<Rect> {
        let (elbow, wrist) = match side {
            Side::Left => (Joint::LeftElbow, Joint::LeftWrist),
            Side::Right => (Joint::RightElbow, Joint::RightWrist),
        };
        let (e, w) = (self.seen(elbow)?.pos(), self.seen(wrist)?.pos());
        let px = Vec2::new(aspect.max(1e-3), 1.0);
        let forearm = (w - e) * px;
        let center = (w * px + forearm * 0.4) / px;
        let half = forearm.length().max(1e-3) * 0.75;
        let half = Vec2::new(half / px.x, half);
        Some(Rect::new(center - half, center + half))
    }

    fn midpoint(&self, a: Joint, b: Joint) -> Option<Keypoint> {
        let (a, b) = (self.seen(a)?, self.seen(b)?);
        Some(Keypoint::at((a.pos() + b.pos()) * 0.5, a.score.min(b.score)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(points: &[(Joint, f32, f32)]) -> PersonPose {
        let mut p = PersonPose { score: 0.9, ..Default::default() };
        for &(j, x, y) in points {
            p.keypoints[j.index()] = Keypoint::new(x, y, 0.8);
        }
        p
    }

    #[test]
    fn joints_follow_coco_order() {
        for (i, j) in Joint::ALL.iter().enumerate() {
            assert_eq!(j.index(), i);
        }
        assert_eq!(Joint::LeftWrist.name(), "left_wrist");
        assert_eq!(Joint::RightAnkle.index(), 16);
    }

    #[test]
    fn head_prefers_ears_then_face_then_torso() {
        let p = pose(&[(Joint::LeftEar, 0.4, 0.2), (Joint::RightEar, 0.6, 0.2), (Joint::Nose, 0.5, 0.3)]);
        let h = p.head_point().unwrap();
        assert!((h.x - 0.5).abs() < 1e-6 && (h.y - 0.2).abs() < 1e-6);

        let p = pose(&[(Joint::Nose, 0.5, 0.3), (Joint::LeftEye, 0.6, 0.2)]);
        let h = p.head_point().unwrap();
        assert!((h.x - 0.55).abs() < 1e-6 && (h.y - 0.25).abs() < 1e-6);

        let p = pose(&[
            (Joint::LeftShoulder, 0.4, 0.4),
            (Joint::RightShoulder, 0.6, 0.4),
            (Joint::LeftHip, 0.42, 0.6),
            (Joint::RightHip, 0.58, 0.6),
        ]);
        let h = p.head_point().unwrap();
        assert!((h.y - 0.31).abs() < 1e-5, "{h:?}");
        assert!((h.score - 0.4).abs() < 1e-6, "half confidence");
        assert!(PersonPose::default().head_point().is_none());
    }

    #[test]
    fn feet_and_hands() {
        let p = pose(&[(Joint::LeftAnkle, 0.4, 0.9), (Joint::RightAnkle, 0.6, 0.95)]);
        let f = p.feet_point().unwrap();
        assert!((f.x - 0.5).abs() < 1e-6 && (f.y - 0.925).abs() < 1e-6);
        let p = pose(&[(Joint::RightAnkle, 0.6, 0.95), (Joint::LeftWrist, 0.3, 0.5)]);
        assert_eq!(p.feet_point().unwrap().pos(), Vec2::new(0.6, 0.95));
        assert_eq!(p.hands()[0].unwrap().pos(), Vec2::new(0.3, 0.5));
        assert!(p.hands()[1].is_none());
        assert!(PersonPose::default().feet_point().is_none());
    }

    #[test]
    fn hand_roi_lies_past_the_wrist_and_is_square_in_pixels() {
        let p = pose(&[(Joint::LeftElbow, 0.5, 0.5), (Joint::LeftWrist, 0.5, 0.6)]);
        let r = p.hand_roi(Side::Left, 16.0 / 9.0).unwrap();
        assert!(r.center().y > 0.6, "beyond the wrist: {r:?}");
        let s = r.size();
        assert!((s.x * 16.0 / 9.0 - s.y).abs() < 1e-5, "square in pixels: {s:?}");
        assert!(p.hand_roi(Side::Right, 1.0).is_none());
    }

    #[test]
    fn iou() {
        let a = Rect::new(Vec2::ZERO, Vec2::splat(1.0));
        let b = Rect::new(Vec2::new(0.5, 0.0), Vec2::new(1.5, 1.0));
        assert!((a.iou(&b) - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(a.iou(&a.shifted(Vec2::splat(2.0))), 0.0);
        assert_eq!(Rect::default().iou(&Rect::default()), 0.0);
    }
}
