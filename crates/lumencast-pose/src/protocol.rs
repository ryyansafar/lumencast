//! The `pose` message of the open sensor protocol (design/INTERACTIVE_SPACE.md, "Sensor bus and
//! open protocol"), so pose results can travel over the sensor bus like any other source:
//!
//! ```json
//! {"type":"pose","layout":"coco17","source":"FaceTime HD Camera","frame":120,
//!  "t":1765000000.123,"width":1280,"height":720,
//!  "people":[{"id":1,"score":0.93,"bbox":[0.1,0.2,0.3,0.9],
//!             "keypoints":[[0.21,0.25,0.98], ... 17 entries ...]}]}
//! ```
//!
//! - `layout`: `coco17` = 17 keypoints in COCO order ([`crate::COCO17_NAMES`]).
//! - `t`: seconds since the Unix epoch when the picture was taken (sender clock).
//! - `bbox`: `[x0, y0, x1, y1]`; keypoints `[x, y, score]`: all normalized 0..1 in the
//!   picture, x right, y down, unmirrored. Score 0 = not seen.
//! - `id`: stable per `source` while the person is tracked; 0 = untracked detection.
//!
//! Numbers are rounded to 4 decimals (0.13 px at 1280 px). One person is about 500 bytes, so
//! a message with up to 2 people fits one 1500-byte Ethernet frame; more people still fit a
//! UDP datagram (fragmented).

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::{PersonPose, PoseResult};

/// The `layout` value for COCO-17 keypoints.
pub const LAYOUT_COCO17: &str = "coco17";

fn r4(v: f32) -> f64 {
    (f64::from(v) * 1e4).round() / 1e4
}

fn person(id: u32, p: &PersonPose) -> Value {
    let kps: Vec<Value> = p.keypoints.iter().map(|k| json!([r4(k.x), r4(k.y), r4(k.score)])).collect();
    json!({
        "id": id,
        "score": r4(p.score),
        "bbox": [r4(p.bbox.min.x), r4(p.bbox.min.y), r4(p.bbox.max.x), r4(p.bbox.max.y)],
        "keypoints": kps,
    })
}

/// Builds a `pose` message. `people` pairs a tracking id (0 = untracked) with a pose.
pub fn pose_message<'a>(
    source: &str,
    frame: u64,
    time: SystemTime,
    size: (u32, u32),
    people: impl IntoIterator<Item = (u32, &'a PersonPose)>,
) -> Value {
    let t = time.duration_since(UNIX_EPOCH).map_or(0.0, |d| (d.as_secs_f64() * 1e3).round() / 1e3);
    let people: Vec<Value> = people.into_iter().map(|(id, p)| person(id, p)).collect();
    json!({
        "type": "pose",
        "layout": LAYOUT_COCO17,
        "source": source,
        "frame": frame,
        "t": t,
        "width": size.0,
        "height": size.1,
        "people": people,
    })
}

impl PoseResult {
    /// This result's tracked people as one `pose` message (a single JSON line).
    pub fn to_protocol_json(&self, source: &str) -> String {
        let people = self.people.iter().map(|p| (p.id, &p.pose));
        pose_message(source, self.frame, self.wall_time, (self.width, self.height), people).to_string()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use glam::Vec2;

    use super::*;
    use crate::{Keypoint, Rect, TrackedPose, KEYPOINTS};

    #[test]
    fn message_has_the_protocol_shape() {
        let mut pose = PersonPose {
            bbox: Rect::new(Vec2::new(0.1, 0.2), Vec2::new(0.3, 0.9)),
            score: 0.934_56,
            keypoints: [Keypoint::new(0.5, 0.25, 0.8); KEYPOINTS],
        };
        pose.keypoints[3].score = 0.0;
        let result = PoseResult {
            frame: 120,
            timestamp: Instant::now(),
            wall_time: UNIX_EPOCH + Duration::from_millis(1_765_000_000_123),
            width: 1280,
            height: 720,
            inference_ms: 12.0,
            people: vec![TrackedPose { id: 7, pose, age: 30, missed: 0, velocity: Vec2::ZERO }],
            detections: vec![pose],
            dropped: 0,
        };
        let line = result.to_protocol_json("cam");
        assert!(!line.contains('\n'));
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["type"], "pose");
        assert_eq!(v["layout"], "coco17");
        assert_eq!(v["source"], "cam");
        assert_eq!(v["frame"], 120);
        assert_eq!(v["t"], 1_765_000_000.123);
        assert_eq!((v["width"].as_u64(), v["height"].as_u64()), (Some(1280), Some(720)));
        let p = &v["people"][0];
        assert_eq!(p["id"], 7);
        assert_eq!(p["score"], 0.9346);
        assert_eq!(p["bbox"], json!([0.1, 0.2, 0.3, 0.9]));
        assert_eq!(p["keypoints"].as_array().unwrap().len(), 17);
        assert_eq!(p["keypoints"][0], json!([0.5, 0.25, 0.8]));
        assert_eq!(p["keypoints"][3][2], 0.0);
        assert!(line.len() < 700, "{} bytes", line.len());
    }
}
