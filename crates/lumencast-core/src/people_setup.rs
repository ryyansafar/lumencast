//! What the project remembers about watching people: the cameras added in the Cameras panel
//! with their tracking settings, whether the sensor bus listens, and the people simulation with
//! its virtual cameras. The live results are a [`crate::people::PeopleFrame`].

use std::sync::Arc;

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::people::{Keypoint, Mask, Person2D};
use crate::space::{room_target, CameraCalibration, Intrinsics, Pose, DEFAULT_ROOM_WALL};
use crate::surface::check_range;

/// Camera names starting with this are movie files played as cameras.
pub const VIDEO_CAMERA: &str = "video:";
/// Most cameras a project may name. A generous ceiling that still stops a looping control client
/// (`tracking cam-1 on`, `tracking cam-2 on`, …) from growing the project — and the threads and
/// decoders each named camera would open — without bound.
pub const MAX_CAMERAS: usize = 64;
/// Camera names starting with this are the simulation's virtual cameras.
pub const VIRTUAL_CAMERA: &str = "sim:";

/// True for cameras the camera hub opens (plugged-in cameras and network addresses), false for
/// movie files and virtual cameras.
pub fn is_hub_camera(name: Option<&str>) -> bool {
    !name.is_some_and(|n| n.starts_with(VIDEO_CAMERA) || n.starts_with(VIRTUAL_CAMERA))
}

/// How the blob tracker tells people from the room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackMode {
    /// Against a learned picture of the empty room: sees people standing still.
    #[default]
    Background,
    /// Against the last few pictures: only sees people while they move, copes with a changing room.
    Motion,
}

impl TrackMode {
    pub fn label(self) -> &'static str {
        match self {
            TrackMode::Background => "Background",
            TrackMode::Motion => "Motion",
        }
    }
}

fn yes() -> bool {
    true
}

/// One camera's people tracking settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraSetup {
    /// A camera name, an `http://` address, `video:<file>` or `sim:<name>`; `None` is the
    /// first camera found.
    pub camera: Option<String>,
    /// Find and follow people (blobs and silhouettes) in this camera's picture.
    #[serde(default = "yes")]
    pub tracking: bool,
    pub mode: TrackMode,
    /// Body keypoints (heads, hands, feet) from the pose model.
    #[serde(default = "yes")]
    pub pose: bool,
    /// Per-pixel person masks for Silhouette effects (when a Silhouette uses this camera).
    #[serde(default = "yes")]
    pub segmentation: bool,
    /// The camera's own picture is a mirror image (a phone's selfie view, a camera watching
    /// through a mirror): tracking and calibration both use it flipped back (see
    /// [`CameraSetup::tracking_point`]).
    pub mirror: bool,
}

impl Default for CameraSetup {
    fn default() -> Self {
        Self {
            camera: None,
            tracking: true,
            mode: TrackMode::Background,
            pose: true,
            segmentation: true,
            mirror: false,
        }
    }
}

impl CameraSetup {
    /// A point of the picture as the camera delivers it, in the picture tracking and calibration
    /// use: flipped left to right when [`Self::mirror`] is on. People are tracked and the camera
    /// is calibrated in this one space, so they always agree. It is its own inverse.
    pub fn tracking_point(&self, uv: Vec2) -> Vec2 {
        if self.mirror {
            Vec2::new(1.0 - uv.x, uv.y)
        } else {
            uv
        }
    }

    /// A person found in the delivered picture, in the tracking picture (Mirror swaps the sides:
    /// the person's left wrist now looks like a right wrist).
    pub fn tracking_person(&self, mut p: Person2D) -> Person2D {
        if !self.mirror {
            return p;
        }
        let flip = |v: Vec2| Vec2::new(1.0 - v.x, v.y);
        p.centroid = flip(p.centroid);
        p.feet = flip(p.feet);
        p.bbox = [Vec2::new(1.0 - p.bbox[1].x, p.bbox[0].y), Vec2::new(1.0 - p.bbox[0].x, p.bbox[1].y)];
        p.velocity.x = -p.velocity.x;
        if let Some(k) = &mut p.keypoints {
            let mut swapped = *k;
            for (i, kp) in k.iter().enumerate() {
                // COCO pairs: 1/2, 3/4, … are left/right; 0 is the nose.
                let j = match i {
                    0 => 0,
                    i if i % 2 == 1 => i + 1,
                    i => i - 1,
                };
                swapped[j] = Keypoint::new(1.0 - kp.x, kp.y, kp.score);
            }
            *k = swapped;
        }
        p
    }

    /// A person mask of the delivered picture, in the tracking picture.
    pub fn tracking_mask(&self, m: Mask) -> Mask {
        if !self.mirror {
            return m;
        }
        let w = (m.width as usize).max(1);
        let alpha: Vec<u8> = m.alpha.chunks(w).flat_map(|row| row.iter().rev().copied()).collect();
        Mask { alpha: Arc::new(alpha), ..m }
    }
}

/// What simulated people do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SimMotion {
    /// A bit of everything, different for each person.
    #[default]
    Mixed,
    /// Walk along paths across the room.
    Walk,
    /// Stand and sway.
    Stand,
    /// Stand and wave both arms.
    Wave,
    /// Walk up to the main wall and touch it.
    TouchWall,
    Crouch,
    Jump,
    /// Turn on the spot.
    Turn,
}

impl SimMotion {
    pub const ALL: [SimMotion; 8] = [
        SimMotion::Mixed,
        SimMotion::Walk,
        SimMotion::Stand,
        SimMotion::Wave,
        SimMotion::TouchWall,
        SimMotion::Crouch,
        SimMotion::Jump,
        SimMotion::Turn,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SimMotion::Mixed => "Mixed",
            SimMotion::Walk => "Walk",
            SimMotion::Stand => "Stand",
            SimMotion::Wave => "Wave",
            SimMotion::TouchWall => "Touch the wall",
            SimMotion::Crouch => "Crouch",
            SimMotion::Jump => "Jump",
            SimMotion::Turn => "Turn",
        }
    }

    pub fn parse(s: &str) -> Option<SimMotion> {
        let k = s.trim().to_ascii_lowercase().replace([' ', '-', '_'], "");
        match k.as_str() {
            "touch" | "touchwall" | "touchthewall" | "point" => Some(SimMotion::TouchWall),
            _ => SimMotion::ALL.into_iter().find(|m| m.label().to_ascii_lowercase() == k),
        }
    }
}

/// A camera of the simulation, placed and aimed in the room like a projector.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VirtualCamera {
    pub name: String,
    /// Room metres (x along the main wall, y up, z out of the wall).
    pub position: Vec3,
    /// Degrees: 0 looks at the main wall, positive turns right.
    pub yaw_deg: f32,
    /// Degrees: negative looks down.
    pub pitch_deg: f32,
    /// Horizontal field of view in degrees (30..120).
    pub hfov_deg: f32,
    /// Picture size in pixels.
    pub width: u32,
    pub height: u32,
}

impl Default for VirtualCamera {
    /// A webcam high on a stand at the back of the room, 5.6 m from the middle of the default
    /// wall, looking at it.
    fn default() -> Self {
        Self {
            name: "Cam 1".into(),
            position: Vec3::new(DEFAULT_ROOM_WALL * 0.5, 2.2, 5.6),
            yaw_deg: 0.0,
            pitch_deg: -14.0,
            hfov_deg: 75.0,
            width: 640,
            height: 360,
        }
    }
}

pub const HFOV_RANGE: (f32, f32) = (30.0, 120.0);

impl VirtualCamera {
    /// The camera's name in camera lists and sources (`sim:<name>`).
    pub fn key(&self) -> String {
        format!("{VIRTUAL_CAMERA}{}", self.name)
    }

    /// Where it looks.
    pub fn forward(&self) -> Vec3 {
        let (yaw, pitch) = (self.yaw_deg.to_radians(), self.pitch_deg.to_radians());
        Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos())
    }

    /// Its true calibration (it is exactly where it is said to be).
    pub fn calibration(&self) -> CameraCalibration {
        CameraCalibration {
            intrinsics: Intrinsics::from_hfov(self.width, self.height, self.hfov_deg),
            pose: Some(Pose::look_at(self.position, self.position + self.forward())),
            error_px: Some(0.0),
            ..CameraCalibration::new(&self.key(), self.width, self.height)
        }
    }

    /// The `index`th camera added for a `width` wide main wall: on a stand at the back of the
    /// room, the first in the middle and the others 1 m to each side in turn, aimed at the room.
    pub fn for_wall(name: String, width: f32, index: usize) -> Self {
        let step = (index as f32 / 2.0).ceil() * if index % 2 == 1 { -1.0 } else { 1.0 };
        let mut cam = Self { name, ..Self::default() };
        cam.position.x = width * 0.5 + step;
        cam.aim_at(room_target(width));
        cam
    }

    /// A camera exactly at a projector's lens (`k`, `pose`: its calibration, or its placement),
    /// looking where it shines, for testing the people mask with simulated people.
    pub fn at_projector(name: String, k: &Intrinsics, pose: &Pose, aspect: f32) -> Self {
        let mut cam = Self { name, position: pose.position, ..Self::default() };
        // Aim along the lens axis through the image centre (with lens shift, the middle of the
        // picture), so the camera sees what the projector lights.
        let centre = pose.rotation * k.unproject(glam::Vec2::splat(0.5));
        cam.aim_at(pose.position + centre.normalize_or(pose.forward()));
        let hfov = (2.0 * (0.5 / k.fx.max(1e-3)).atan()).to_degrees();
        // A little wider than the projector, so people at its edges are seen too.
        cam.hfov_deg = (hfov + 4.0).clamp(HFOV_RANGE.0, HFOV_RANGE.1);
        cam.width = 640;
        cam.height = ((640.0 / aspect.max(0.1)).round() as u32).clamp(64, 1080);
        cam
    }

    /// Turns it to look at `target`. Pitch is kept just off the poles (±89°, the range `check`
    /// allows) so aiming straight down — a projector pointing at the floor — cannot build a camera
    /// that then fails validation and blocks saving the project.
    pub fn aim_at(&mut self, target: Vec3) {
        let d = (target - self.position).normalize_or(Vec3::NEG_Z);
        self.yaw_deg = d.x.atan2(-d.z).to_degrees();
        self.pitch_deg = d.y.clamp(-1.0, 1.0).asin().to_degrees().clamp(-89.0, 89.0);
    }

    pub fn check(&self) -> Result<(), String> {
        let what = format!("virtual camera '{}'", self.name);
        if self.name.trim().is_empty() || self.name.chars().any(char::is_control) {
            return Err("a virtual camera needs a name on one line".into());
        }
        if !self.position.is_finite() || self.position.abs().max_element() > 50.0 {
            return Err(format!("{what} must be within 50 m of the room's origin"));
        }
        check_range(&format!("{what} yaw"), self.yaw_deg, -360.0, 360.0)?;
        check_range(&format!("{what} pitch"), self.pitch_deg, -89.0, 89.0)?;
        check_range(&format!("{what} field of view"), self.hfov_deg, HFOV_RANGE.0, HFOV_RANGE.1)?;
        if !(64..=1920).contains(&self.width) || !(64..=1080).contains(&self.height) {
            return Err(format!("{what} picture must be 64..1920 x 64..1080 pixels"));
        }
        Ok(())
    }
}

/// The people simulation: mannequins walking the 3D room, seen by virtual cameras exactly as
/// real cameras would see real people.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SimSetup {
    pub enabled: bool,
    /// How many people (1..6).
    pub people: u32,
    pub motion: SimMotion,
    /// The virtual cameras watching them (the first one stands in for "the first camera found"
    /// while simulating).
    pub cameras: Vec<VirtualCamera>,
    /// Hand the virtual cameras' rendered pictures to the real pose and segmentation models
    /// (to see how they cope), instead of the exact keypoints and masks.
    pub through_models: bool,
    /// Keep simulating in the locked Show view (off: the show never sees simulated people).
    pub allow_in_show: bool,
}

impl Default for SimSetup {
    fn default() -> Self {
        Self {
            enabled: false,
            people: 3,
            motion: SimMotion::Mixed,
            cameras: vec![VirtualCamera::default()],
            through_models: false,
            allow_in_show: false,
        }
    }
}

pub const MAX_SIM_PEOPLE: u32 = 6;

impl SimSetup {
    pub fn camera(&self, key: &str) -> Option<&VirtualCamera> {
        self.cameras.iter().find(|c| c.key() == key)
    }

    pub fn check(&self) -> Result<(), String> {
        if !(1..=MAX_SIM_PEOPLE).contains(&self.people) {
            return Err(format!("the simulation runs 1 to {MAX_SIM_PEOPLE} people, got {}", self.people));
        }
        for (i, c) in self.cameras.iter().enumerate() {
            c.check()?;
            if self.cameras[..i].iter().any(|o| o.name == c.name) {
                return Err(format!("two virtual cameras are called '{}'", c.name));
            }
        }
        Ok(())
    }

    /// A name for a new virtual camera ("Cam 2", "Cam 3", ...).
    pub fn next_name(&self) -> String {
        (1..).map(|i| format!("Cam {i}")).find(|n| !self.cameras.iter().any(|c| &c.name == n)).unwrap_or_default()
    }
}

fn is_default_hold(v: &f32) -> bool {
    *v == crate::people_hold::DEFAULT_HOLD_S
}

/// Everything the project remembers about watching people.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PeopleSetup {
    /// Cameras added in the Cameras panel, and the settings of cameras the effects use.
    pub cameras: Vec<CameraSetup>,
    /// Listen for ESP32 sensors, phones and tools on the sensor bus (UDP 9100, WebSocket 9101,
    /// OSC 9000), and merge the people they report.
    pub sensors: bool,
    pub sim: SimSetup,
    /// "Don't light people" per projector.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub masks: Vec<crate::people_mask::PeopleMask>,
    /// "Shadow outline" per projector.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outlines: Vec<crate::shadow_outline::ShadowOutline>,
    /// The drawing camera per projector (none: Auto).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub drawing: Vec<crate::draw_setup::DrawSetup>,
    /// "Hold people for": how long a person the camera loses is kept where they were heading,
    /// with their silhouette, seconds (see [`crate::people_hold`]).
    #[serde(skip_serializing_if = "is_default_hold")]
    pub hold_s: f32,
}

impl Default for PeopleSetup {
    fn default() -> Self {
        Self {
            cameras: Vec::new(),
            sensors: false,
            sim: SimSetup::default(),
            masks: Vec::new(),
            outlines: Vec::new(),
            drawing: Vec::new(),
            hold_s: crate::people_hold::DEFAULT_HOLD_S,
        }
    }
}

impl PeopleSetup {
    /// True if camera `name`'s own picture is a mirror image (its Mirror is on).
    pub fn stream_mirrored(&self, name: &str) -> bool {
        self.cameras.iter().any(|c| c.camera.as_deref() == Some(name) && c.mirror)
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The settings of `camera` (the defaults when it was never added).
    pub fn camera(&self, camera: Option<&str>) -> CameraSetup {
        self.cameras
            .iter()
            .find(|c| c.camera.as_deref() == camera)
            .cloned()
            .unwrap_or_else(|| CameraSetup { camera: camera.map(str::to_string), ..CameraSetup::default() })
    }

    /// The settings of `camera`, added if it was not there yet.
    pub fn camera_mut(&mut self, camera: Option<&str>) -> &mut CameraSetup {
        let i = match self.cameras.iter().position(|c| c.camera.as_deref() == camera) {
            Some(i) => i,
            None => {
                self.cameras.push(CameraSetup { camera: camera.map(str::to_string), ..CameraSetup::default() });
                self.cameras.len() - 1
            }
        };
        &mut self.cameras[i]
    }

    pub fn check(&self) -> Result<(), String> {
        let (lo, hi) = crate::people_hold::HOLD_RANGE;
        check_range("hold people for (s)", self.hold_s, lo, hi)?;
        if self.cameras.len() > MAX_CAMERAS {
            return Err(format!("a project may name at most {MAX_CAMERAS} cameras"));
        }
        for c in &self.cameras {
            if c.camera.as_deref().is_some_and(|n| n.trim().is_empty() || n.chars().any(char::is_control)) {
                return Err("a camera name must not be empty and must be on one line".into());
            }
        }
        for (i, m) in self.masks.iter().enumerate() {
            m.check()?;
            if self.masks[..i].iter().any(|o| o.projector == m.projector) {
                return Err(format!("P{} has two people masks", m.projector));
            }
        }
        for (i, o) in self.outlines.iter().enumerate() {
            o.check()?;
            if self.outlines[..i].iter().any(|x| x.projector == o.projector) {
                return Err(format!("P{} has two shadow outlines", o.projector));
            }
        }
        for (i, d) in self.drawing.iter().enumerate() {
            d.check()?;
            if self.drawing[..i].iter().any(|o| o.projector == d.projector) {
                return Err(format!("P{} has two drawing cameras", d.projector));
            }
        }
        self.sim.check()
    }

    /// Projector `id`'s drawing camera, if one is chosen (else Auto).
    pub fn draw(&self, id: u32) -> Option<&crate::draw_setup::DrawSetup> {
        self.drawing.iter().find(|d| d.projector == id)
    }

    /// Projector `id`'s drawing camera, added (watching `camera`) if missing.
    pub fn draw_mut(&mut self, id: u32, camera: Option<String>) -> &mut crate::draw_setup::DrawSetup {
        let i = match self.drawing.iter().position(|d| d.projector == id) {
            Some(i) => i,
            None => {
                self.drawing.push(crate::draw_setup::DrawSetup::new(id, camera));
                self.drawing.len() - 1
            }
        };
        &mut self.drawing[i]
    }

    /// Projector `id`'s people mask settings, if it has any.
    pub fn mask(&self, id: u32) -> Option<&crate::people_mask::PeopleMask> {
        self.masks.iter().find(|m| m.projector == id)
    }

    /// Projector `id`'s people mask settings, added (off) if missing.
    pub fn mask_mut(&mut self, id: u32) -> &mut crate::people_mask::PeopleMask {
        let i = match self.masks.iter().position(|m| m.projector == id) {
            Some(i) => i,
            None => {
                self.masks.push(crate::people_mask::PeopleMask::new(id));
                self.masks.len() - 1
            }
        };
        &mut self.masks[i]
    }

    /// Projector `id`'s shadow outline settings, if it has any.
    pub fn outline(&self, id: u32) -> Option<&crate::shadow_outline::ShadowOutline> {
        self.outlines.iter().find(|o| o.projector == id)
    }

    /// Projector `id`'s shadow outline settings, added (off) if missing.
    pub fn outline_mut(&mut self, id: u32) -> &mut crate::shadow_outline::ShadowOutline {
        let i = match self.outlines.iter().position(|o| o.projector == id) {
            Some(i) => i,
            None => {
                self.outlines.push(crate::shadow_outline::ShadowOutline::new(id));
                self.outlines.len() - 1
            }
        };
        &mut self.outlines[i]
    }

    /// True if projector `id` needs its people mask worked out: the mask or the outline is on.
    pub fn watches_shadows(&self, id: u32) -> bool {
        self.mask(id).is_some_and(|m| m.enabled) || self.outline(id).is_some_and(|o| o.enabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_cameras_see_what_they_aim_at() {
        let mut cam = VirtualCamera::default();
        let target = glam::Vec3::new(2.0, 1.0, 0.5);
        cam.aim_at(target);
        let cal = cam.calibration();
        let uv = cal.project(target).unwrap();
        assert!((uv - glam::Vec2::splat(0.5)).length() < 1e-4, "{uv}");
        let high = cal.project(target + glam::Vec3::Y * 0.5).unwrap();
        assert!(high.y < uv.y, "up in the room is up in the picture");
        assert_eq!(cam.key(), "sim:Cam 1");
        assert!(!is_hub_camera(Some(&cam.key())) && !is_hub_camera(Some("video:a.mp4")));
        assert!(is_hub_camera(None) && is_hub_camera(Some("http://10.0.0.2/stream")));
    }

    #[test]
    fn setups_default_check_and_round_trip() {
        let mut s = PeopleSetup::default();
        assert!(s.is_default() && s.check().is_ok());
        s.camera_mut(Some("FaceTime HD Camera")).mode = TrackMode::Motion;
        assert_eq!(s.camera(Some("FaceTime HD Camera")).mode, TrackMode::Motion);
        assert!(s.camera(None).tracking, "unknown cameras get the defaults");
        s.sim.people = 9;
        assert!(s.check().unwrap_err().contains("1 to 6"));
        s.sim.people = 2;
        s.sim.cameras.push(VirtualCamera { name: "Cam 1".into(), ..VirtualCamera::default() });
        assert!(s.check().unwrap_err().contains("two virtual cameras"));
        s.sim.cameras.pop();
        assert_eq!(s.sim.next_name(), "Cam 2");
        let text = ron::to_string(&s).unwrap();
        assert_eq!(ron::from_str::<PeopleSetup>(&text).unwrap(), s);
        assert_eq!(ron::from_str::<PeopleSetup>("()").unwrap(), PeopleSetup::default());
        assert_eq!(SimMotion::parse("touch the wall"), Some(SimMotion::TouchWall));
    }
}
