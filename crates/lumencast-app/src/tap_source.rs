//! Tap mode: a picture point captured without a mouse at the camera, for the calibration
//! wizards. The person touches a projected target (or stands on it) and the point comes from:
//!
//! * a pose model: a wrist (touching a wall) or the feet (standing on the floor) held still
//!   for a second inside a small radius;
//! * a printed AprilTag (36h11) held still on the spot for a second;
//! * Space / Capture: the newest candidate right away (the projector wizard), or a frozen
//!   picture to click in (the camera wizard).
//!
//! The pose model here runs only while tap mode asks for it, and only when the people pipeline
//! does not already run one on the same camera: then its results are handed over each frame
//! ([`TapSource::share`]) so one camera never runs two pose models.

use std::sync::Arc;
use std::time::Instant;

use eframe::egui::{self, RichText};
use glam::Vec2;
use lumencast_camera::detect::Luma;
use lumencast_camera::tags::{self, TagFinder};
use lumencast_core::tap::DwellSet;
use lumencast_pose::{PoseConfig, PoseFrame, PoseResult, PoseWorker, TrackedPose, TrackerConfig, WorkerStatus};

use crate::theme::*;

/// A camera picture (RGBA8, as the camera sees it).
#[derive(Clone)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
    pub counter: u64,
}

impl Picture {
    pub fn luma(&self) -> Luma {
        Luma::from_rgba(&self.rgba, self.width, self.height)
    }
}

/// Which body point a pose tap uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapBody {
    /// A wrist raised to touch a wall target.
    Hand,
    /// The feet standing on a floor target.
    Feet,
}

/// The people pipeline's pose model on the camera tap mode watches (it already runs one there).
#[derive(Clone, Debug)]
pub struct SharedPose {
    pub status: WorkerStatus,
    /// Its newest result (`None` while loading).
    pub latest: Option<Arc<PoseResult>>,
}

/// Keys of the candidates, so the dwell tells joints and people apart.
const KEY_TAG: u64 = 1 << 40;

/// The candidate points of tracked people for a tap: a raised wrist (above the hips) or the
/// middle of the feet, keyed by person and joint. People being predicted (not seen in this
/// picture) are left out.
pub fn pose_candidates(people: &[TrackedPose], body: TapBody) -> Vec<(u64, Vec2)> {
    let mut out = Vec::new();
    for t in people.iter().filter(|t| t.missed == 0) {
        let key = |joint: u64| u64::from(t.id) * 4 + joint;
        match body {
            TapBody::Feet => {
                if let Some(k) = t.pose.feet_point() {
                    out.push((key(2), k.pos()));
                }
            }
            TapBody::Hand => {
                let hips = t.pose.hips_center().map(|k| k.pos().y);
                for (j, k) in t.pose.hands().iter().enumerate() {
                    let Some(k) = k else { continue };
                    if hips.is_none_or(|y| k.pos().y < y) {
                        out.push((key(j as u64), k.pos()));
                    }
                }
            }
        }
    }
    out
}

/// The person to follow for the live check: the biggest one seen (usually the nearest).
pub fn primary_feet(people: &[TrackedPose]) -> Option<Vec2> {
    people
        .iter()
        .filter(|t| t.missed == 0)
        .filter_map(|t| Some((t.pose.bbox.area(), t.pose.feet_point()?.pos())))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p)
}

/// Finds tap points in one camera's pictures.
pub struct TapSource {
    pub use_tag: bool,
    pub use_pose: bool,
    pub body: TapBody,
    tags: Option<Result<TagFinder, String>>,
    tag_seen: u64,
    pose: Option<PoseWorker>,
    /// The people pipeline's pose model on this camera this frame, used instead of `pose`.
    shared: Option<SharedPose>,
    pose_submitted: u64,
    pose_frame: u64,
    dwell: DwellSet,
    /// This picture's candidates (tag centres, wrists or feet), as the camera sees them.
    pub candidates: Vec<(u64, Vec2)>,
    /// Tracked people from the pose model (for the live check).
    pub people: Vec<TrackedPose>,
}

impl TapSource {
    pub fn new(body: TapBody) -> Self {
        Self {
            use_tag: false,
            use_pose: false,
            body,
            tags: None,
            tag_seen: 0,
            pose: None,
            shared: None,
            pose_submitted: 0,
            pose_frame: 0,
            dwell: DwellSet::default(),
            candidates: Vec::new(),
            people: Vec::new(),
        }
    }

    /// True if anything watches the pictures.
    pub fn watching(&self) -> bool {
        self.use_tag || self.use_pose
    }

    /// Hands over the people pipeline's pose model on this camera for this frame (`None`: it
    /// runs none there, so tap mode starts its own when it needs one).
    pub fn share(&mut self, shared: Option<SharedPose>) {
        self.shared = shared;
    }

    /// The people the pose model sees right now, for the live check: tap mode's own (or the
    /// people pipeline's, handed over) while finding hands or feet, else the people pipeline's
    /// when it runs pose on this camera anyway. `None` when no pose model watches.
    pub fn tracked(&self) -> Option<&[TrackedPose]> {
        if self.use_pose {
            return Some(&self.people);
        }
        self.shared.as_ref()?.latest.as_deref().map(|r| r.people.as_slice())
    }

    /// Looks at the newest picture; returns a point held still for a second.
    pub fn tick(&mut self, pic: Option<&Picture>, now: f64) -> Option<Vec2> {
        let mut fresh = false;
        if let (true, Some(p)) = (self.use_tag, pic) {
            let finder = self.tags.get_or_insert_with(TagFinder::new);
            if let (Ok(finder), true) = (finder, p.counter != self.tag_seen) {
                self.tag_seen = p.counter;
                let found = finder.find(&p.luma());
                self.candidates.retain(|c| c.0 < KEY_TAG);
                self.candidates
                    .extend(found.iter().map(|t| (KEY_TAG + t.id as u64, Vec2::new(t.centre.0, t.centre.1))));
                fresh = true;
            }
        }
        if self.use_pose {
            fresh |= self.pose_tick(pic);
        } else {
            self.pose = None;
            self.people.clear();
        }
        if !self.watching() {
            self.candidates.clear();
            self.dwell.clear();
            return None;
        }
        if !fresh {
            return None;
        }
        // A capture fires once; the point has to move away before it can fire again.
        self.dwell.update(&self.candidates, now)
    }

    /// Reads the newest pose result (the people pipeline's, else this source's own model, which
    /// gets the picture); true if it is new.
    fn pose_tick(&mut self, pic: Option<&Picture>) -> bool {
        let latest = match &self.shared {
            Some(shared) => {
                // The people pipeline already runs pose on this camera: no second model.
                self.pose = None;
                shared.latest.clone()
            }
            None => {
                let worker = self.pose.get_or_insert_with(|| {
                    PoseWorker::start("calibration", PoseConfig::default(), TrackerConfig::default())
                });
                if let Some(p) = pic.filter(|p| p.counter != self.pose_submitted) {
                    self.pose_submitted = p.counter;
                    worker.submit(PoseFrame {
                        width: p.width,
                        height: p.height,
                        rgba: p.rgba.clone(),
                        counter: p.counter,
                        timestamp: Instant::now(),
                    });
                }
                worker.latest()
            }
        };
        let Some(result) = latest.filter(|r| r.frame != self.pose_frame) else { return false };
        self.pose_frame = result.frame;
        self.people = result.people.clone();
        self.feed(&pose_candidates(&self.people, self.body));
        true
    }

    /// Replaces the pose candidates (from this source's model or the people pipeline's).
    pub fn feed(&mut self, points: &[(u64, Vec2)]) {
        self.candidates.retain(|c| c.0 >= KEY_TAG);
        self.candidates.extend_from_slice(points);
    }

    /// The candidate to take when Space / Capture is pressed.
    pub fn capture_now(&self) -> Option<Vec2> {
        self.candidates.first().map(|c| c.1)
    }

    /// How far a hold has got, 0..1.
    pub fn progress(&self, now: f64) -> f32 {
        self.dwell.progress(now)
    }

    /// The pose model's state in words, when it is on.
    pub fn pose_status(&self) -> Option<String> {
        let (status, whose) = match (&self.shared, &self.pose) {
            (Some(s), _) if self.use_pose => (s.status.clone(), "the people pipeline's"),
            (None, Some(w)) => (w.status(), "running"),
            _ => return None,
        };
        Some(match status {
            WorkerStatus::Loading => "Loading the pose model…".into(),
            WorkerStatus::Ready { ms } => {
                format!("Pose model {whose} ({ms:.0} ms a picture), {} people", self.people.len())
            }
            WorkerStatus::Error(e) => format!("Pose model: {e} (scripts/fetch-models.sh downloads it)"),
        })
    }

    /// The switches and what they see.
    pub fn ui(&mut self, ui: &mut egui::Ui, now: f64, choose_body: bool) {
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.use_pose, "Find a hand or feet").on_hover_text(
                "The pose model watches the camera: hold a hand on the target, or stand on it, still for 1 s",
            );
            ui.add_enabled_ui(tags::AVAILABLE, |ui| {
                ui.checkbox(&mut self.use_tag, "Find a printed tag")
                    .on_hover_text("Hold an AprilTag 36h11 (docs/guide/apriltag-36h11.svg) still on the spot for 1 s");
            });
        });
        if self.use_pose && choose_body {
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.body, TapBody::Hand, "Hand on the wall");
                ui.radio_value(&mut self.body, TapBody::Feet, "Feet on the floor");
            });
        }
        let note = |ui: &mut egui::Ui, text: &str, error: bool| {
            ui.label(RichText::new(text).small().color(if error { DANGER } else { TEXT_2 }));
        };
        if let Some(Err(e)) = &self.tags {
            note(ui, e, true);
        }
        if let Some(s) = self.pose_status() {
            note(ui, &s, s.starts_with("Pose model:"));
        }
        if self.watching() {
            let p = self.progress(now);
            let text = match (p > 0.0, self.candidates.is_empty()) {
                (true, _) => format!("Hold still ({:.0} %)", p * 100.0),
                (false, true) => "Nothing seen yet…".to_string(),
                (false, false) => "Seen: hold still on the target".to_string(),
            };
            note(ui, &text, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumencast_pose::{Joint, Keypoint, PersonPose, Rect};

    fn person(id: u32, at: Vec2, size: f32, wrist_up: bool) -> TrackedPose {
        let mut pose = PersonPose {
            bbox: Rect::new(at - Vec2::splat(size), at + Vec2::splat(size)),
            score: 0.9,
            ..Default::default()
        };
        let mut set = |j: Joint, p: Vec2| pose.keypoints[j.index()] = Keypoint::new(p.x, p.y, 0.9);
        set(Joint::LeftHip, at + Vec2::new(-0.02, 0.0));
        set(Joint::RightHip, at + Vec2::new(0.02, 0.0));
        set(Joint::LeftAnkle, at + Vec2::new(-0.02, 0.2));
        set(Joint::RightAnkle, at + Vec2::new(0.02, 0.2));
        set(Joint::LeftWrist, at + Vec2::new(-0.05, if wrist_up { -0.15 } else { 0.05 }));
        set(Joint::RightWrist, at + Vec2::new(0.05, 0.05));
        TrackedPose { id, pose, age: 10, missed: 0, velocity: Vec2::ZERO }
    }

    #[test]
    fn raised_wrists_and_feet_are_the_candidates() {
        let people = [person(1, Vec2::new(0.3, 0.5), 0.1, true), person(2, Vec2::new(0.7, 0.5), 0.2, false)];
        let hands = pose_candidates(&people, TapBody::Hand);
        assert_eq!(hands.len(), 1, "only the raised wrist: {hands:?}");
        assert!(hands[0].1.distance(Vec2::new(0.25, 0.35)) < 1e-6);
        let feet = pose_candidates(&people, TapBody::Feet);
        assert_eq!(feet.len(), 2);
        assert!(feet[1].1.distance(Vec2::new(0.7, 0.7)) < 1e-6);
        assert_ne!(feet[0].0, feet[1].0, "people are told apart");
        assert_eq!(primary_feet(&people), Some(Vec2::new(0.7, 0.7)), "the biggest person");
        let mut lost = people[1];
        lost.missed = 2;
        assert!(pose_candidates(&[lost], TapBody::Feet).is_empty(), "predicted people don't tap");
    }

    /// A people pipeline result for picture `frame` with these people.
    fn shared(frame: u64, people: Vec<TrackedPose>) -> SharedPose {
        SharedPose {
            status: WorkerStatus::Ready { ms: 20.0 },
            latest: Some(Arc::new(PoseResult {
                frame,
                timestamp: Instant::now(),
                wall_time: std::time::SystemTime::now(),
                width: 640,
                height: 360,
                inference_ms: 20.0,
                detections: people.iter().map(|t| t.pose).collect(),
                people,
                dropped: 0,
            })),
        }
    }

    #[test]
    fn the_people_pipelines_pose_is_used_and_a_point_held_still_is_captured_once() {
        let mut s = TapSource::new(TapBody::Feet);
        assert_eq!(s.tick(None, 0.0), None, "nothing watched");
        assert!(s.tracked().is_none(), "no pose model watches");
        let p = person(9, Vec2::new(0.4, 0.4), 0.1, false);
        let at = Vec2::new(0.4, 0.6);
        // The pipeline runs pose on this camera: the live check can follow people for free.
        s.share(Some(shared(1, vec![p])));
        assert_eq!(s.tracked().map(<[TrackedPose]>::len), Some(1));
        s.use_pose = true;
        assert_eq!(s.tick(None, 0.0), None);
        assert!(s.pose.is_none() && s.shared.is_some(), "no second pose model on the same camera");
        assert!(s.pose_status().unwrap().contains("people pipeline"));
        assert_eq!(s.capture_now(), Some(at), "Space takes the newest candidate");
        assert_eq!(s.tick(None, 0.5), None, "the same result again is not new");
        s.share(Some(shared(2, vec![p])));
        assert_eq!(s.tick(None, 0.5), None);
        s.share(Some(shared(3, vec![p])));
        let got = s.tick(None, 1.1).expect("held for a second");
        assert!(got.distance(at) < 0.01);
        s.share(Some(shared(4, vec![p])));
        assert_eq!(s.tick(None, 1.2), None, "captured once; it has to move away first");
    }
}
