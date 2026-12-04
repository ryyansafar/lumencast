//! Room-space types shared by every input: people, touches, named values and 2D keypoints.
//!
//! Room coordinates are metres: x to the right along the main wall, y up, z out of the wall
//! towards the audience. The origin is the bottom-left of the main wall, on the floor.

use std::fmt;
use std::time::Duration;

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// What kind of input a person or reading came from; picks its default weight in the merger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// The webcam blob tracker (`lumencast-track`).
    Tracker,
    /// Pose keypoints (native or from an external tool) lifted into the room.
    Pose,
    /// A mmWave radar such as the HLK-LD2450.
    Radar,
    /// A depth camera or LiDAR.
    Depth,
    /// Anything else on the open protocol.
    #[default]
    External,
}

impl SourceKind {
    /// A guess from the `kind` a device announces in its `hello` ("ld2450", "mediapipe", ...).
    pub fn from_device_kind(kind: &str) -> SourceKind {
        let k = kind.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| k.contains(w));
        if has(&["ld2450", "ld2410", "radar", "mmwave"]) {
            SourceKind::Radar
        } else if has(&["depth", "lidar", "kinect", "realsense", "tof-camera"]) {
            SourceKind::Depth
        } else if has(&["pose", "mediapipe", "openpose", "movenet", "yolo"]) {
            SourceKind::Pose
        } else if has(&["tracker", "blob"]) {
            SourceKind::Tracker
        } else {
            SourceKind::External
        }
    }
}

/// Where a person came from: the kind of input and the device or tool name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SourceId {
    pub kind: SourceKind,
    /// The device name from the protocol (`radar-1`), or a local name such as `webcam`.
    pub name: String,
}

impl SourceId {
    pub fn new(kind: SourceKind, name: impl Into<String>) -> Self {
        Self { kind, name: name.into() }
    }
}

impl fmt::Display for SourceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.kind {
            SourceKind::Tracker => "tracker",
            SourceKind::Pose => "pose",
            SourceKind::Radar => "radar",
            SourceKind::Depth => "depth",
            SourceKind::External => "external",
        };
        write!(f, "{kind}:{}", self.name)
    }
}

/// One person in the room, in metres.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomPerson {
    /// From a source: its own id for the person. From [`crate::PeopleMerger`]: stable while the
    /// person is tracked; ids start at 1 and are never reused.
    pub id: u64,
    pub source: SourceId,
    /// Where the person stands (y is 0 for someone standing on the floor).
    pub feet: Vec3,
    pub head: Option<Vec3>,
    /// Left and right hand, as seen by the person.
    pub hands: [Option<Vec3>; 2],
    /// Metres per second.
    pub velocity: Vec3,
    /// 0..1.
    pub confidence: f32,
    /// How long the person has been tracked.
    pub age: Duration,
}

impl RoomPerson {
    /// A person standing at `feet`, fully confident, with nothing else known.
    pub fn at(id: u64, source: SourceId, feet: Vec3) -> Self {
        Self { id, source, feet, confidence: 1.0, ..Self::default() }
    }

    /// The position on the floor plane: (x, z).
    pub fn floor(&self) -> Vec2 {
        Vec2::new(self.feet.x, self.feet.z)
    }

    /// The same person `dt` later, moved along their velocity.
    pub fn moved(&self, dt: Duration) -> RoomPerson {
        let d = self.velocity * dt.as_secs_f32();
        RoomPerson {
            feet: self.feet + d,
            head: self.head.map(|h| h + d),
            hands: self.hands.map(|h| h.map(|h| h + d)),
            ..self.clone()
        }
    }
}

/// Where a touch is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchAt {
    /// Normalized 0..1 on a surface: u right, v down.
    Uv(Vec2),
    /// A point in the room, in metres.
    Room(Vec3),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchPhase {
    /// The finger (or hand, or foot) arrived. A one-shot tap only sends this.
    #[default]
    Down,
    Move,
    Up,
}

/// A touch on a surface or in the room.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Touch {
    /// Tells simultaneous touches from the same device apart.
    pub id: u32,
    /// The surface touched (its index in the project), when the device knows it.
    pub surface: Option<u32>,
    pub at: TouchAt,
    /// 0..1 (1 for sensors that only know touched or not).
    pub pressure: f32,
    pub phase: TouchPhase,
}

/// A named number: a distance, a button, a knob.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Value {
    pub name: String,
    pub value: f32,
}

/// Which keypoints a pose has, in which order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeypointLayout {
    /// The 17 COCO keypoints (YOLO-pose, MoveNet, OpenPose body-17).
    #[default]
    Coco17,
    /// The 33 MediaPipe Pose landmarks.
    Mediapipe33,
}

/// Body joints that matter for projection, in either layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Joint {
    Nose,
    LeftShoulder,
    RightShoulder,
    LeftWrist,
    RightWrist,
    LeftHip,
    RightHip,
    LeftAnkle,
    RightAnkle,
}

impl KeypointLayout {
    /// How many keypoints a pose in this layout has.
    pub fn count(self) -> usize {
        match self {
            KeypointLayout::Coco17 => 17,
            KeypointLayout::Mediapipe33 => 33,
        }
    }

    /// Where `joint` is in this layout.
    pub fn index(self, joint: Joint) -> usize {
        use Joint::*;
        match (self, joint) {
            (_, Nose) => 0,
            (KeypointLayout::Coco17, LeftShoulder) => 5,
            (KeypointLayout::Coco17, RightShoulder) => 6,
            (KeypointLayout::Coco17, LeftWrist) => 9,
            (KeypointLayout::Coco17, RightWrist) => 10,
            (KeypointLayout::Coco17, LeftHip) => 11,
            (KeypointLayout::Coco17, RightHip) => 12,
            (KeypointLayout::Coco17, LeftAnkle) => 15,
            (KeypointLayout::Coco17, RightAnkle) => 16,
            (KeypointLayout::Mediapipe33, LeftShoulder) => 11,
            (KeypointLayout::Mediapipe33, RightShoulder) => 12,
            (KeypointLayout::Mediapipe33, LeftWrist) => 15,
            (KeypointLayout::Mediapipe33, RightWrist) => 16,
            (KeypointLayout::Mediapipe33, LeftHip) => 23,
            (KeypointLayout::Mediapipe33, RightHip) => 24,
            (KeypointLayout::Mediapipe33, LeftAnkle) => 27,
            (KeypointLayout::Mediapipe33, RightAnkle) => 28,
        }
    }
}

/// One keypoint in camera pixels (x right, y down, top-left origin).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Keypoint {
    pub x: f32,
    pub y: f32,
    /// 0..1 detection score.
    pub score: f32,
}

/// One person's 2D pose from a camera, as sent by MediaPipe, YOLO-pose or similar.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Keypoints2D {
    /// The camera (or tool) that saw the person, e.g. `mediapipe-0`.
    pub camera: String,
    /// The picture size the pixel coordinates refer to.
    pub width: u32,
    pub height: u32,
    /// The tool's id for the person.
    pub id: u64,
    pub layout: KeypointLayout,
    /// Exactly `layout.count()` points.
    pub points: Vec<Keypoint>,
}

impl Keypoints2D {
    /// The joint, if the tool saw it with at least `min_score`.
    pub fn joint(&self, joint: Joint, min_score: f32) -> Option<Keypoint> {
        self.points.get(self.layout.index(joint)).copied().filter(|k| k.score >= min_score)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_kinds_map_to_sources() {
        assert_eq!(SourceKind::from_device_kind("ld2450"), SourceKind::Radar);
        assert_eq!(SourceKind::from_device_kind("MediaPipe Pose"), SourceKind::Pose);
        assert_eq!(SourceKind::from_device_kind("iphone-lidar"), SourceKind::Depth);
        assert_eq!(SourceKind::from_device_kind("touchdesigner"), SourceKind::External);
        assert_eq!(SourceId::new(SourceKind::Radar, "radar-1").to_string(), "radar:radar-1");
    }

    #[test]
    fn layouts_name_the_same_joints() {
        for layout in [KeypointLayout::Coco17, KeypointLayout::Mediapipe33] {
            for j in [Joint::Nose, Joint::LeftWrist, Joint::RightWrist, Joint::LeftAnkle, Joint::RightAnkle] {
                assert!(layout.index(j) < layout.count());
            }
        }
        let mut pose =
            Keypoints2D { layout: KeypointLayout::Coco17, points: vec![Keypoint::default(); 17], ..Default::default() };
        pose.points[9] = Keypoint { x: 10.0, y: 20.0, score: 0.9 };
        assert_eq!(pose.joint(Joint::LeftWrist, 0.5).map(|k| k.x), Some(10.0));
        assert_eq!(pose.joint(Joint::RightWrist, 0.5), None, "score too low");
    }

    #[test]
    fn people_move_along_their_velocity_and_round_trip_through_serde() {
        let mut p = RoomPerson::at(3, SourceId::new(SourceKind::Radar, "r"), Vec3::new(1.0, 0.0, 2.0));
        p.velocity = Vec3::new(1.0, 0.0, -0.5);
        p.head = Some(Vec3::new(1.0, 1.7, 2.0));
        let q = p.moved(Duration::from_millis(100));
        assert!((q.feet - Vec3::new(1.1, 0.0, 1.95)).length() < 1e-6);
        assert!((q.head.unwrap() - Vec3::new(1.1, 1.7, 1.95)).length() < 1e-6);
        assert_eq!(q.floor(), Vec2::new(q.feet.x, q.feet.z));
        let json = serde_json::to_string(&q).unwrap();
        assert_eq!(serde_json::from_str::<RoomPerson>(&json).unwrap(), q);
        let t = Touch {
            id: 1,
            surface: Some(2),
            at: TouchAt::Uv(Vec2::new(0.5, 0.25)),
            pressure: 1.0,
            phase: TouchPhase::Down,
        };
        assert_eq!(serde_json::from_str::<Touch>(&serde_json::to_string(&t).unwrap()).unwrap(), t);
    }
}
