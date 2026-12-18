//! People for interactive effects: the people each camera sees (in its picture) and the people
//! in the room (in metres), handed to the renderer once per frame as a [`PeopleFrame`]; plus the
//! geometry between the two:
//! - [`person_in_room`]: one calibrated camera puts a person's feet on the floor, the head on the
//!   vertical above them and the hands on the wall when they reach it;
//! - [`closest_point`] and [`fuse`]: two or more calibrated cameras seeing the same person
//!   triangulate the head and hands (least squares over the rays);
//! - [`SurfaceRoom`] and [`surface_room`]: where a surface sits in the room (on the main wall or
//!   the floor), from its projector's calibration or the measured wall size, so camera pictures
//!   and room points can be mapped onto it.
//!
//! Camera pictures are normalised 0..1 (x right, y down) as the camera sees them, never mirrored.
//! Calibrations made on a mirrored picture ([`CameraCalibration::mirrored`]) are handled here,
//! so callers always pass unmirrored points.

use std::sync::Arc;

use glam::{DMat3, DVec2, DVec3, Mat3, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::homography::{Homography, UNIT_SQUARE};
use crate::project::Project;
use crate::space::{CameraCalibration, Ray};
use crate::surface::Shape;

/// COCO-17 keypoints per person, in model output order. Left and right are the person's own
/// sides, so a person facing the camera has their left wrist on the right of the picture.
pub const KEYPOINTS: usize = 17;
pub const NOSE: usize = 0;
pub const LEFT_EYE: usize = 1;
pub const RIGHT_EYE: usize = 2;
pub const LEFT_EAR: usize = 3;
pub const RIGHT_EAR: usize = 4;
pub const LEFT_SHOULDER: usize = 5;
pub const RIGHT_SHOULDER: usize = 6;
pub const LEFT_ELBOW: usize = 7;
pub const RIGHT_ELBOW: usize = 8;
pub const LEFT_WRIST: usize = 9;
pub const RIGHT_WRIST: usize = 10;
pub const LEFT_HIP: usize = 11;
pub const RIGHT_HIP: usize = 12;
pub const LEFT_KNEE: usize = 13;
pub const RIGHT_KNEE: usize = 14;
pub const LEFT_ANKLE: usize = 15;
pub const RIGHT_ANKLE: usize = 16;

/// The usual COCO-17 limbs, for drawing skeletons.
pub const SKELETON: [(usize, usize); 16] = [
    (LEFT_ANKLE, LEFT_KNEE),
    (LEFT_KNEE, LEFT_HIP),
    (RIGHT_ANKLE, RIGHT_KNEE),
    (RIGHT_KNEE, RIGHT_HIP),
    (LEFT_HIP, RIGHT_HIP),
    (LEFT_SHOULDER, LEFT_HIP),
    (RIGHT_SHOULDER, RIGHT_HIP),
    (LEFT_SHOULDER, RIGHT_SHOULDER),
    (LEFT_SHOULDER, LEFT_ELBOW),
    (RIGHT_SHOULDER, RIGHT_ELBOW),
    (LEFT_ELBOW, LEFT_WRIST),
    (RIGHT_ELBOW, RIGHT_WRIST),
    (LEFT_EYE, RIGHT_EYE),
    (NOSE, LEFT_EYE),
    (NOSE, RIGHT_EYE),
    (LEFT_EAR, LEFT_SHOULDER),
];

/// Height of the ankle keypoints above the floor (metres).
pub const ANKLE_HEIGHT: f32 = 0.08;
/// Head height assumed when a camera cannot measure it (metres).
pub const DEFAULT_HEAD_HEIGHT: f32 = 1.6;
/// Feet closer to the main wall than this (metres) can touch it: their hands go on the wall.
pub const WALL_REACH: f32 = 0.9;
/// A hand further than this from the shoulders (metres) is not that person's hand.
const ARM_REACH: f32 = 1.1;
/// Observations of one person by different cameras are at most this far apart on the floor.
pub const FUSE_GATE: f32 = 0.6;
/// A silhouette whose bottom reaches this far down the picture, without ankles, has its feet
/// cut off by the picture's edge: where it meets the floor is behind the person.
const FEET_CUT_OFF: f32 = 0.98;
/// Two cameras' head rays pass at most this close to the head they both see (metres).
const HEAD_MEET: f32 = 0.15;
/// Rays closer than this to parallel (sine of the angle) cannot be triangulated.
const MIN_RAY_ANGLE_SIN: f64 = 0.035;

/// One keypoint, normalised 0..1 in the picture, with a confidence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Keypoint {
    pub x: f32,
    pub y: f32,
    /// 0..1; 0 = not seen (the position is only a guess and is not used).
    pub score: f32,
}

impl Keypoint {
    pub const fn new(x: f32, y: f32, score: f32) -> Self {
        Self { x, y, score }
    }

    pub fn pos(&self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }

    pub fn seen(&self) -> bool {
        self.score > 0.0
    }
}

/// One person in one camera's picture.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Person2D {
    /// Stable while the camera keeps tracking the person.
    pub id: u32,
    /// Centre of the body.
    pub centroid: Vec2,
    /// Where the person stands: the bottom centre of the silhouette (see [`Self::feet_point`]).
    pub feet: Vec2,
    /// Box around the person: (min, max).
    pub bbox: [Vec2; 2],
    /// Picture units per second.
    pub velocity: Vec2,
    /// COCO-17 keypoints, when a pose model (or the simulation) gave them.
    pub keypoints: Option<[Keypoint; KEYPOINTS]>,
    /// 0..1.
    pub confidence: f32,
}

impl Person2D {
    /// The keypoint `j` if it was seen.
    pub fn seen(&self, j: usize) -> Option<Keypoint> {
        self.keypoints.as_ref().map(|k| k[j]).filter(Keypoint::seen)
    }

    /// The top centre of the box.
    pub fn top(&self) -> Vec2 {
        Vec2::new((self.bbox[0].x + self.bbox[1].x) * 0.5, self.bbox[0].y)
    }

    /// The head from the face keypoints: the ears' midpoint (the middle of the skull whichever
    /// way the person faces), else the score-weighted face keypoints.
    pub fn head_keypoint(&self) -> Option<Vec2> {
        if let (Some(l), Some(r)) = (self.seen(LEFT_EAR), self.seen(RIGHT_EAR)) {
            return Some((l.pos() + r.pos()) * 0.5);
        }
        let (sum, w) = [NOSE, LEFT_EYE, RIGHT_EYE, LEFT_EAR, RIGHT_EAR]
            .iter()
            .filter_map(|&j| self.seen(j))
            .fold((Vec2::ZERO, 0.0), |(s, w), k| (s + k.pos() * k.score, w + k.score));
        (w > 0.0).then(|| sum / w)
    }

    /// The head: [`Self::head_keypoint`], or the top centre of the box.
    pub fn head(&self) -> Vec2 {
        self.head_keypoint().unwrap_or_else(|| self.top())
    }

    /// Where the person stands: the ankles' midpoint (or the one ankle seen), else [`Self::feet`].
    pub fn feet_point(&self) -> Vec2 {
        match (self.seen(LEFT_ANKLE), self.seen(RIGHT_ANKLE)) {
            (Some(l), Some(r)) => (l.pos() + r.pos()) * 0.5,
            (Some(k), None) | (None, Some(k)) => k.pos(),
            (None, None) => self.feet,
        }
    }

    /// The wrists, `[left, right]`, where seen.
    pub fn hands(&self) -> [Option<Vec2>; 2] {
        [self.seen(LEFT_WRIST).map(|k| k.pos()), self.seen(RIGHT_WRIST).map(|k| k.pos())]
    }

    /// Box height (0..1 of the picture): bigger is closer, for a camera without calibration.
    pub fn height(&self) -> f32 {
        (self.bbox[1].y - self.bbox[0].y).max(0.0)
    }
}

/// A soft silhouette: alpha 0 (nobody) ..255 (a person) per pixel, top row first, covering the
/// whole camera picture as the camera sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    pub alpha: Arc<Vec<u8>>,
    /// Changes whenever the mask is new, so only new masks are uploaded.
    pub counter: u64,
}

impl Mask {
    /// Alpha 0..1 at a picture point (nearest pixel; 0 outside).
    pub fn at(&self, uv: Vec2) -> f32 {
        if self.alpha.is_empty() || !(0.0..1.0).contains(&uv.x) || !(0.0..1.0).contains(&uv.y) {
            return 0.0;
        }
        let x = ((uv.x * self.width as f32) as usize).min(self.width as usize - 1);
        let y = ((uv.y * self.height as f32) as usize).min(self.height as usize - 1);
        f32::from(self.alpha[y * self.width as usize + x]) / 255.0
    }

    /// Fraction of pixels at or above `threshold` (0..1).
    pub fn coverage(&self, threshold: f32) -> f32 {
        let t = (threshold.clamp(0.0, 1.0) * 255.0).round().max(1.0) as u8;
        self.alpha.iter().filter(|&&a| a >= t).count() as f32 / self.alpha.len().max(1) as f32
    }
}

/// What one camera (or virtual camera) sees this frame.
#[derive(Clone, Debug, Default)]
pub struct CameraPeople {
    /// The camera as projects name it: a camera name, an `http://` address, `video:<file>` or
    /// `sim:<name>`. `None` is the first camera found.
    pub key: Option<String>,
    /// Name for lists and badges.
    pub label: String,
    /// Picture width / height.
    pub aspect: f32,
    pub people: Vec<Person2D>,
    /// The best silhouette available: person segmentation, else the tracker's soft mask.
    pub mask: Option<Mask>,
    /// The mask is the tracker's (coarser) one, not the segmentation model's.
    pub mask_is_fallback: bool,
    /// 0..1: how much of the picture moved since the last picture.
    pub motion: f32,
    /// A virtual camera watching simulated people.
    pub simulated: bool,
    /// The calibration in use: the project's, or a virtual camera's true one.
    pub calibration: Option<CameraCalibration>,
}

/// One person in the room, merged from every camera and sensor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomPerson {
    pub id: u64,
    pub feet: Vec3,
    pub head: Option<Vec3>,
    /// Left and right hand, as seen by the person.
    pub hands: [Option<Vec3>; 2],
    /// Metres per second.
    pub velocity: Vec3,
    pub confidence: f32,
    /// Where the person came from, e.g. `pose:cameras` or `radar:radar-1`.
    pub source: String,
    /// A simulated person (shown with a SIM badge).
    pub simulated: bool,
}

/// Everything effects know about people this frame. Cheap to clone (masks are shared).
#[derive(Clone, Debug, Default)]
pub struct PeopleFrame {
    /// Seconds on the host's clock.
    pub time: f64,
    pub cameras: Vec<CameraPeople>,
    /// The merged people in the room (metres), predicted to when this frame is shown.
    pub room: Vec<RoomPerson>,
    /// The person single-viewer effects (head-coupled Scene) follow.
    pub primary_viewer: Option<u64>,
    /// The camera that "the first camera found" means right now when it is not the real default
    /// camera (the simulation's first virtual camera while simulating).
    pub default_camera: Option<String>,
}

impl PeopleFrame {
    /// The camera called `key` (`None`: the default camera, see [`Self::default_camera`]).
    pub fn camera(&self, key: Option<&str>) -> Option<&CameraPeople> {
        match key.or(self.default_camera.as_deref()) {
            Some(k) => self.cameras.iter().find(|c| c.key.as_deref() == Some(k)),
            None => self.cameras.iter().find(|c| c.key.is_none()).or(self.cameras.first()),
        }
    }

    pub fn primary(&self) -> Option<&RoomPerson> {
        self.primary_viewer.and_then(|id| self.room.iter().find(|p| p.id == id))
    }

    /// How many people there are: in the room when anyone is calibrated, else the most any
    /// camera sees.
    pub fn count(&self) -> usize {
        self.room.len().max(self.cameras.iter().map(|c| c.people.len()).max().unwrap_or(0))
    }

    pub fn is_empty(&self) -> bool {
        self.cameras.is_empty() && self.room.is_empty()
    }
}

fn calibrated_uv(cal: &CameraCalibration, uv: Vec2) -> Vec2 {
    if cal.mirrored {
        Vec2::new(1.0 - uv.x, uv.y)
    } else {
        uv
    }
}

/// The room ray through a picture point (as the camera sees it, unmirrored).
pub fn camera_ray(cal: &CameraCalibration, uv: Vec2) -> Option<Ray> {
    cal.ray(calibrated_uv(cal, uv))
}

/// Where a room point appears in the picture (as the camera sees it, unmirrored).
pub fn camera_project(cal: &CameraCalibration, p: Vec3) -> Option<Vec2> {
    cal.project(p).map(|uv| calibrated_uv(cal, uv))
}

/// Where a floor point appears in the picture (as the camera sees it, unmirrored): through the
/// pose, else the floor homography of a camera calibrated on the floor only.
pub fn camera_project_floor(cal: &CameraCalibration, p: Vec3) -> Option<Vec2> {
    cal.project_floor(p).map(|uv| calibrated_uv(cal, uv))
}

/// A person in the room as one camera measures them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomEstimate {
    pub feet: Vec3,
    pub head: Vec3,
    /// Left and right hand: on the main wall when the person is close enough to touch it, else
    /// in the plane through the feet parallel to the wall.
    pub hands: [Option<Vec3>; 2],
    /// The head height was measured (not [`DEFAULT_HEAD_HEIGHT`]).
    pub head_measured: bool,
    /// The feet were in the picture (ankles seen, or the silhouette ends above the picture's
    /// bottom edge). False when they are cut off: `feet` then comes from the lowest part in view
    /// and lies behind the person, seen from the camera.
    pub feet_seen: bool,
}

/// Turns one person seen by a calibrated camera into room points: the feet where the ankles (or
/// the bottom of the silhouette) meet the floor, the head on the vertical through the feet
/// (from the head keypoint, or the top of the silhouette), and the wrists. `None` when the
/// camera is not calibrated or the feet are not on the floor in its view.
pub fn person_in_room(cal: &CameraCalibration, p: &Person2D) -> Option<RoomEstimate> {
    let ankles = p.seen(LEFT_ANKLE).is_some() || p.seen(RIGHT_ANKLE).is_some();
    // Ankle keypoints sit a few centimetres above the floor: meet the ray there. A camera
    // calibrated on the floor only (no pose) maps them through its floor homography.
    let ankle_feet = || {
        let at = camera_ray(cal, p.feet_point())?.intersect_plane(Vec3::Y, ANKLE_HEIGHT)?;
        Some(Vec3::new(at.x, 0.0, at.z))
    };
    let feet = ankles
        .then(ankle_feet)
        .flatten()
        .or_else(|| cal.floor_point(calibrated_uv(cal, p.feet_point())))
        .filter(|f| f.is_finite())?;
    let measured = cal.point_above(feet, calibrated_uv(cal, p.head())).filter(|h| (0.3..=2.7).contains(&h.y));
    let head = measured.unwrap_or(feet + Vec3::Y * DEFAULT_HEAD_HEIGHT);
    let shoulders = Vec3::new(feet.x, (head.y - 0.3).max(0.5), feet.z);
    let hands = p.hands().map(|h| hand_point(&camera_ray(cal, h?)?, feet, shoulders));
    // Without ankles the feet are only seen in a silhouette (no keypoints) that ends above the
    // picture's bottom edge; a pose without ankles has its feet out of view (or hidden).
    let feet_seen = ankles || (p.keypoints.is_none() && p.feet_point().y < FEET_CUT_OFF);
    Some(RoomEstimate { feet, head, hands, head_measured: measured.is_some(), feet_seen })
}

fn hand_point(ray: &Ray, feet: Vec3, shoulders: Vec3) -> Option<Vec3> {
    if feet.z <= WALL_REACH {
        if let Some(on_wall) = ray.hit_wall().filter(|w| w.distance(shoulders) <= ARM_REACH) {
            return Some(on_wall);
        }
    }
    ray.intersect_plane(Vec3::Z, feet.z).filter(|h| h.distance(shoulders) <= ARM_REACH + 0.3)
}

/// The point closest to all `rays` (least squares). `None` for fewer than two rays or rays
/// that are (nearly) parallel.
pub fn closest_point(rays: &[Ray]) -> Option<Vec3> {
    if rays.len() < 2 {
        return None;
    }
    let dirs: Vec<DVec3> = rays.iter().map(|r| r.dir.as_dvec3().normalize_or_zero()).collect();
    let spread = dirs.iter().flat_map(|a| dirs.iter().map(move |b| a.cross(*b).length())).fold(0.0, f64::max);
    if spread < MIN_RAY_ANGLE_SIN {
        return None;
    }
    let (mut a, mut b) = (DMat3::ZERO, DVec3::ZERO);
    for (r, d) in rays.iter().zip(&dirs) {
        let m = DMat3::IDENTITY - DMat3::from_cols(*d * d.x, *d * d.y, *d * d.z);
        a += m;
        b += m * r.origin.as_dvec3();
    }
    (a.determinant().abs() > 1e-12).then(|| (a.inverse() * b).as_vec3()).filter(|p| p.is_finite())
}

/// One camera's view of one person, for [`fuse`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Observation {
    /// Which camera saw it (any number that tells the cameras apart).
    pub camera: usize,
    pub estimate: RoomEstimate,
    /// The rays through the head keypoint and the wrists, when the camera saw them.
    pub head_ray: Option<Ray>,
    /// The ray through the middle of the body: where the person stands lies under it, so an
    /// observation whose feet are cut off still finds its person seen by another camera.
    pub body_ray: Option<Ray>,
    pub hand_rays: [Option<Ray>; 2],
    /// 0..1.
    pub weight: f32,
}

impl Observation {
    /// The observation of `p` by camera `camera` with calibration `cal`.
    pub fn of(camera: usize, cal: &CameraCalibration, p: &Person2D) -> Option<Observation> {
        let estimate = person_in_room(cal, p)?;
        let head_ray = p.head_keypoint().and_then(|h| camera_ray(cal, h));
        let hand_rays = p.hands().map(|h| camera_ray(cal, h?));
        let body_ray = camera_ray(cal, p.centroid);
        Some(Observation { camera, estimate, head_ray, body_ray, hand_rays, weight: p.confidence.clamp(0.05, 1.0) })
    }
}

/// One person after [`fuse`].
#[derive(Clone, Debug, PartialEq)]
pub struct Fused {
    pub feet: Vec3,
    pub head: Vec3,
    pub hands: [Option<Vec3>; 2],
    /// 0..1.
    pub weight: f32,
    /// The cameras that saw the person.
    pub cameras: Vec<usize>,
    /// The head came from two or more cameras' rays.
    pub triangulated: bool,
}

/// Groups the observations of the same person by different cameras and merges each group: the
/// feet are averaged, the head and the hands are triangulated from the rays when two or more
/// cameras saw them (and the result is plausible), else averaged. Observations whose feet were
/// seen group by their feet (within [`FUSE_GATE`] on the floor). One whose feet are cut off
/// (`feet_seen` false: its floor point lies behind the person) joins the group its body ray
/// passes over (within the gate, on the floor, not beyond its guess), or crosses another cut-off
/// view's ray, so a person half in one camera's view is still one person; only when it passes
/// over no group is it a person of its own.
pub fn fuse(obs: &[Observation]) -> Vec<Fused> {
    let mut order: Vec<usize> = (0..obs.len()).collect();
    order.sort_by(|&a, &b| {
        let seen = |i: usize| obs[i].estimate.feet_seen;
        seen(b).cmp(&seen(a)).then(obs[b].weight.total_cmp(&obs[a].weight)).then(a.cmp(&b))
    });
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in order {
        let o = &obs[i];
        let best = groups
            .iter()
            .enumerate()
            .filter(|(_, g)| !g.iter().any(|&j| obs[j].camera == o.camera))
            .filter_map(|(gi, g)| Some((gi, group_distance(obs, g, o)?)))
            .filter(|(_, d)| *d < FUSE_GATE)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((gi, _)) => groups[gi].push(i),
            None => groups.push(vec![i]),
        }
    }
    groups.iter().map(|g| fuse_group(obs, g)).collect()
}

fn floor(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// How far observation `o` is from group `g` on the floor (`None`: it cannot be that person).
fn group_distance(obs: &[Observation], g: &[usize], o: &Observation) -> Option<f32> {
    let seen: Vec<Vec2> =
        g.iter().filter(|&&j| obs[j].estimate.feet_seen).map(|&j| floor(obs[j].estimate.feet)).collect();
    if seen.is_empty() {
        // Nobody in the group saw the feet: two cut-off views are one person where their body
        // rays cross (short of both guesses).
        return g.iter().find_map(|&j| floor_meeting(&obs[j], o)).map(|_| 0.0);
    }
    let centre = seen.iter().sum::<Vec2>() / seen.len() as f32;
    match (o.estimate.feet_seen, o.body_ray) {
        (false, Some(ray)) => short_of_guess(&ray, o, centre).then(|| floor_ray_distance(&ray, centre)).flatten(),
        _ => Some(centre.distance(floor(o.estimate.feet))),
    }
}

/// A cut-off view's floor point comes from the lowest part still in the picture (a knee, the
/// hips), whose ray meets the floor behind the person: they stand nearer the camera, so `p`
/// must not be (much) further along the ray than the guess.
fn short_of_guess(ray: &Ray, o: &Observation, p: Vec2) -> bool {
    let origin = floor(ray.origin);
    let dir = floor(ray.dir).normalize_or_zero();
    (p - origin).dot(dir) <= (floor(o.estimate.feet) - origin).dot(dir) + FUSE_GATE
}

/// Where two cut-off views of one person stand on the floor, if they can be the same person:
/// their head rays meet (two cameras one above the other see along the same line on the floor),
/// or else their body rays cross on the floor; short of both guesses either way.
fn floor_meeting(a: &Observation, b: &Observation) -> Option<Vec2> {
    let short = |p: Vec2| {
        a.body_ray.is_none_or(|r| short_of_guess(&r, a, p)) && b.body_ray.is_none_or(|r| short_of_guess(&r, b, p))
    };
    let heads = [a.head_ray, b.head_ray];
    if let [Some(ha), Some(hb)] = heads {
        let head = closest_point(&[ha, hb]).filter(|h| {
            (0.3..=2.5).contains(&h.y) && ray_distance(&ha, *h) < HEAD_MEET && ray_distance(&hb, *h) < HEAD_MEET
        });
        if let Some(at) = head.map(floor).filter(|p| short(*p)) {
            return Some(at);
        }
    }
    let (ra, rb) = (a.body_ray?, b.body_ray?);
    let (pa, da) = (floor(ra.origin), floor(ra.dir).normalize_or_zero());
    let (pb, db) = (floor(rb.origin), floor(rb.dir).normalize_or_zero());
    let cross = da.perp_dot(db);
    if cross.abs() < MIN_RAY_ANGLE_SIN as f32 {
        return None;
    }
    let t = (pb - pa).perp_dot(db) / cross;
    let at = pa + da * t;
    // The crossing must be in front of BOTH cameras. Checking only ray a's parameter let a crossing
    // that sits behind camera b pass (b cannot see a person behind it), so two unrelated cut-off
    // people whose rays happen to cross behind one camera were fused into one.
    let tb = (at - pb).dot(db);
    (t > 0.0 && tb > 0.0 && short_of_guess(&ra, a, at) && short_of_guess(&rb, b, at)).then_some(at)
}

/// How far point `p` is from `ray`'s line.
fn ray_distance(ray: &Ray, p: Vec3) -> f32 {
    let d = ray.dir.normalize_or_zero();
    let v = p - ray.origin;
    (v - d * v.dot(d)).length()
}

/// How far floor point `p` (x, z) is from where `ray` passes over the floor, in front of the
/// camera; `None` when `p` is behind it.
fn floor_ray_distance(ray: &Ray, p: Vec2) -> Option<f32> {
    let origin = floor(ray.origin);
    let dir = floor(ray.dir);
    if dir.length_squared() < 1e-8 {
        return Some(origin.distance(p));
    }
    let dir = dir.normalize();
    let along = (p - origin).dot(dir);
    (along > 0.0).then(|| (p - origin - dir * along).length())
}

fn fuse_group(obs: &[Observation], g: &[usize]) -> Fused {
    let members: Vec<&Observation> = g.iter().map(|&i| &obs[i]).collect();
    let total: f32 = members.iter().map(|o| o.weight).sum::<f32>().max(1e-6);
    let mean = |f: &dyn Fn(&Observation) -> Vec3| members.iter().map(|o| f(o) * o.weight).sum::<Vec3>() / total;
    // Feet cut off by a picture's edge are only a guess: the others' feet decide when there are.
    let seen: Vec<&Observation> = members.iter().copied().filter(|o| o.estimate.feet_seen).collect();
    let crossing = || {
        let cut: Vec<&Observation> = members.iter().copied().filter(|o| o.body_ray.is_some()).collect();
        let at = floor_meeting(cut.first()?, cut.get(1)?)?;
        Some(Vec3::new(at.x, 0.0, at.y))
    };
    let feet = if seen.is_empty() {
        crossing().unwrap_or_else(|| mean(&|o| o.estimate.feet))
    } else {
        let w: f32 = seen.iter().map(|o| o.weight).sum::<f32>().max(1e-6);
        seen.iter().map(|o| o.estimate.feet * o.weight).sum::<Vec3>() / w
    };
    let single_head = mean(&|o| o.estimate.head);
    let head_rays: Vec<Ray> = members.iter().filter_map(|o| o.head_ray).collect();
    let triangulated = closest_point(&head_rays).filter(|h| h.distance(single_head) < 0.8 && h.y > 0.2);
    let hands = [0, 1].map(|side| {
        let rays: Vec<Ray> = members.iter().filter_map(|o| o.hand_rays[side]).collect();
        let singles: Vec<(Vec3, f32)> =
            members.iter().filter_map(|o| Some((o.estimate.hands[side]?, o.weight))).collect();
        let single = (!singles.is_empty()).then(|| {
            let w: f32 = singles.iter().map(|s| s.1).sum::<f32>().max(1e-6);
            singles.iter().map(|(p, sw)| *p * *sw).sum::<Vec3>() / w
        });
        let near_body = |p: &Vec3| Vec2::new(p.x - feet.x, p.z - feet.z).length() < 1.6 && p.y > -0.1;
        closest_point(&rays).filter(near_body).or(single)
    });
    let weight = 1.0 - members.iter().map(|o| 1.0 - o.weight.min(1.0)).product::<f32>();
    Fused {
        feet,
        head: triangulated.unwrap_or(single_head),
        hands,
        weight,
        cameras: members.iter().map(|o| o.camera).collect(),
        triangulated: triangulated.is_some(),
    }
}

/// Which room plane a surface lies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Plane {
    /// The main wall (z = 0).
    Wall,
    /// The floor (y = 0).
    Floor,
}

/// Where a surface's content lies in the room: the room points of its content corners, on the
/// main wall or the floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceRoom {
    pub plane: Plane,
    /// The room points of the content's top-left, top-right, bottom-right and bottom-left.
    pub corners: [Vec3; 4],
    to_plane: Homography,
    from_plane: Homography,
}

fn plane_xy(plane: Plane, p: Vec3) -> DVec2 {
    match plane {
        Plane::Wall => DVec2::new(p.x as f64, p.y as f64),
        Plane::Floor => DVec2::new(p.x as f64, p.z as f64),
    }
}

fn plane_point(plane: Plane, q: DVec2) -> Vec3 {
    match plane {
        Plane::Wall => Vec3::new(q.x as f32, q.y as f32, 0.0),
        Plane::Floor => Vec3::new(q.x as f32, 0.0, q.y as f32),
    }
}

/// An f32 matrix from a homography (column-major, `M * (x, y, 1)`).
pub fn homography_mat3(h: &Homography) -> Mat3 {
    Mat3::from_cols_array(&h.0.to_cols_array().map(|v| v as f32))
}

/// Maps a point through a 3x3 homography, including the perspective divide.
pub fn map_point(m: &Mat3, p: Vec2) -> Option<Vec2> {
    let q = *m * p.extend(1.0);
    (q.z.abs() > 1e-9).then(|| q.truncate() / q.z).filter(|v| v.is_finite())
}

impl SurfaceRoom {
    /// A surface whose content corners lie at `corners` (TL, TR, BR, BL) on `plane`. `None` if
    /// the corners do not span an area.
    pub fn new(plane: Plane, corners: [Vec3; 4]) -> Option<Self> {
        let flat = corners.map(|c| plane_xy(plane, c));
        let to_plane = Homography::from_points(&UNIT_SQUARE, &flat)?;
        let from_plane = to_plane.inverse()?;
        Some(Self { plane, corners, to_plane, from_plane })
    }

    /// The room point of a content point.
    pub fn to_room(&self, uv: Vec2) -> Option<Vec3> {
        self.to_plane.apply(uv.as_dvec2()).map(|q| plane_point(self.plane, q))
    }

    /// The content point of a room point, dropped straight onto the surface's plane.
    pub fn to_content(&self, p: Vec3) -> Option<Vec2> {
        self.from_plane.apply(plane_xy(self.plane, p)).map(|q| q.as_vec2()).filter(|v| v.is_finite())
    }

    /// How far `p` is from the plane (metres; positive in front of the wall or above the floor).
    pub fn distance(&self, p: Vec3) -> f32 {
        match self.plane {
            Plane::Wall => p.z,
            Plane::Floor => p.y,
        }
    }

    /// Width and height in metres (each the mean of two opposite edges).
    pub fn size(&self) -> Vec2 {
        let [tl, tr, br, bl] = self.corners;
        Vec2::new((tr.distance(tl) + br.distance(bl)) * 0.5, (bl.distance(tl) + br.distance(tr)) * 0.5)
    }

    /// Content point → camera picture point, through the room: the camera's view of the
    /// surface's plane. `None` when a corner is behind the camera.
    pub fn camera_homography(&self, cal: &CameraCalibration) -> Option<Mat3> {
        let seen: Option<Vec<Vec2>> = self.corners.iter().map(|c| camera_project(cal, *c)).collect();
        let seen = seen?;
        let dst = [seen[0], seen[1], seen[2], seen[3]].map(|p| p.as_dvec2());
        let h = Homography::from_points(&UNIT_SQUARE, &dst)?.oriented_at(DVec2::splat(0.5));
        Some(homography_mat3(&h))
    }
}

/// A shape's content corners on its projector image (TL, TR, BR, BL): a quad's corners, or a
/// drawn shape's bounding box (the content fills it).
pub fn content_corners(shape: &Shape) -> [Vec2; 4] {
    match shape {
        Shape::Quad { corners } => *corners,
        Shape::Polygon { points } => {
            let lo = points.iter().copied().fold(Vec2::splat(f32::MAX), Vec2::min);
            let hi = points.iter().copied().fold(Vec2::splat(f32::MIN), Vec2::max);
            [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)]
        }
    }
}

/// Where surface `id` lies in the room:
/// - with its projector calibrated: where the projector's light through the surface's corners
///   lands on the main wall or the floor (whichever the light through its centre meets first);
/// - otherwise, with the main wall's real size measured: on the main wall, taking the
///   projector's image to cover exactly that wall area.
///
/// `None` when neither is known (effects then work in the camera picture only).
pub fn surface_room(project: &Project, id: u32) -> Option<SurfaceRoom> {
    let surface = project.surface(id)?;
    let owner = project.owner_of(id)?;
    let corners = content_corners(&surface.shape);
    if let Some(pc) = project.space.projector(owner).filter(|p| p.pose.is_some()) {
        let centre = pc.ray(corners.iter().copied().sum::<Vec2>() * 0.25)?;
        let wall = centre.hit_wall().filter(|p| p.y >= -0.05);
        let floor = centre.hit_floor().filter(|p| p.z >= -0.05);
        let plane = match (wall, floor) {
            (Some(w), Some(f)) if f.distance(centre.origin) < w.distance(centre.origin) => Plane::Floor,
            (Some(_), _) => Plane::Wall,
            (None, Some(_)) => Plane::Floor,
            (None, None) => return None,
        };
        let hit = |uv: Vec2| {
            let r = pc.ray(uv)?;
            match plane {
                Plane::Wall => r.hit_wall(),
                Plane::Floor => r.hit_floor(),
            }
        };
        let room = [hit(corners[0])?, hit(corners[1])?, hit(corners[2])?, hit(corners[3])?];
        return SurfaceRoom::new(plane, room);
    }
    let size = project.space.wall_size?;
    let on_wall = |uv: Vec2| Vec3::new(uv.x * size.x, (1.0 - uv.y) * size.y, 0.0);
    SurfaceRoom::new(Plane::Wall, corners.map(on_wall))
}

/// Head-coupled Scene: the viewer (in surface `id`'s Quick placement frame) and the surface's
/// measured size for an eye at room point `head`. `None` when the surface's place in the room is
/// unknown (no calibration and no measured wall) or it lies on the floor. The values are clamped
/// to the viewer's ranges.
pub fn viewer_from_head(project: &Project, id: u32, head: Vec3) -> Option<(crate::scene::Viewer, [f32; 2])> {
    use crate::scene::{DISTANCE_RANGE, HEIGHT_RANGE, OFFSET_RANGE};
    let room = surface_room(project, id)?;
    if room.plane != Plane::Wall {
        return None;
    }
    let [tl, tr, br, bl] = room.corners;
    let x = ((tr - tl) + (br - bl)).normalize_or_zero();
    let up = ((tl - bl) + (tr - br)).normalize_or_zero();
    let z = x.cross(up).normalize_or_zero();
    let z = if z.z < 0.0 { -z } else { z };
    let centre = (tl + tr + br + bl) * 0.25;
    let bottom = (bl + br) * 0.5;
    let size = room.size();
    let viewer = crate::scene::Viewer {
        distance: (head - centre).dot(z).clamp(DISTANCE_RANGE.0, DISTANCE_RANGE.1),
        height: (head - bottom).dot(up).clamp(HEIGHT_RANGE.0, HEIGHT_RANGE.1),
        offset: (head - centre).dot(x).clamp(OFFSET_RANGE.0, OFFSET_RANGE.1),
    };
    Some((viewer, [size.x, size.y]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::{Intrinsics, Pose};

    #[test]
    fn a_tracked_head_becomes_the_scene_viewer() {
        let mut p = Project::default();
        let id = p.projectors[0].surfaces[0].id;
        let head = Vec3::new(2.5, 1.7, 3.0);
        assert!(viewer_from_head(&p, id, head).is_none(), "no idea where the wall is");
        p.space.wall_size = Some(Vec2::new(4.0, 2.5));
        let (v, size) = viewer_from_head(&p, id, head).unwrap();
        // The default quad covers 0.4..3.6 m across and 0.25..2.25 m up the wall.
        assert!((v.distance - 3.0).abs() < 1e-4 && (v.offset - 0.5).abs() < 1e-4, "{v:?}");
        assert!((v.height - (1.7 - 0.25)).abs() < 1e-4, "{v:?}");
        assert!((size[0] - 3.2).abs() < 1e-4 && (size[1] - 2.0).abs() < 1e-4);
        let (far, _) = viewer_from_head(&p, id, Vec3::new(2.0, 1.6, 99.0)).unwrap();
        assert_eq!(far.distance, crate::scene::DISTANCE_RANGE.1, "clamped");
    }

    /// The camera of `space.rs`'s tests.
    fn camera() -> CameraCalibration {
        let pose = Pose::look_at(Vec3::new(1.5, 2.0, 5.0), Vec3::new(1.5, 1.0, 0.0));
        CameraCalibration {
            intrinsics: Intrinsics::from_hfov(1280, 720, 70.0),
            pose: Some(pose),
            ..CameraCalibration::new("test", 1280, 720)
        }
    }

    /// A second camera, from the left and higher up.
    fn camera_left() -> CameraCalibration {
        let pose = Pose::look_at(Vec3::new(-0.8, 2.4, 3.5), Vec3::new(1.6, 1.0, 1.0));
        CameraCalibration { camera: "left".into(), pose: Some(pose), ..camera() }
    }

    /// A person seen by `cal` with keypoints at these room points (others unseen).
    fn seen_by(cal: &CameraCalibration, points: &[(usize, Vec3)]) -> Person2D {
        let mut k = [Keypoint::default(); KEYPOINTS];
        for (j, p) in points {
            let uv = camera_project(cal, *p).expect("in view");
            k[*j] = Keypoint::new(uv.x, uv.y, 0.9);
        }
        let all: Vec<Vec2> = points.iter().map(|(j, _)| k[*j].pos()).collect();
        let lo = all.iter().copied().fold(Vec2::splat(1.0), Vec2::min);
        let hi = all.iter().copied().fold(Vec2::ZERO, Vec2::max);
        Person2D {
            id: 1,
            centroid: (lo + hi) * 0.5,
            feet: Vec2::new((lo.x + hi.x) * 0.5, hi.y),
            bbox: [lo, hi],
            keypoints: Some(k),
            confidence: 0.9,
            ..Default::default()
        }
    }

    fn standing(feet: Vec3, head: f32) -> Vec<(usize, Vec3)> {
        vec![
            (LEFT_ANKLE, feet + Vec3::new(-0.1, ANKLE_HEIGHT, 0.0)),
            (RIGHT_ANKLE, feet + Vec3::new(0.1, ANKLE_HEIGHT, 0.0)),
            (LEFT_EAR, feet + Vec3::new(-0.08, head, 0.0)),
            (RIGHT_EAR, feet + Vec3::new(0.08, head, 0.0)),
        ]
    }

    #[test]
    fn keypoints_become_feet_on_the_floor_and_a_head_above_them() {
        let cal = camera();
        let feet = Vec3::new(2.0, 0.0, 2.0);
        let p = seen_by(&cal, &standing(feet, 1.65));
        let r = person_in_room(&cal, &p).unwrap();
        assert!(r.feet.distance(feet) < 1e-3, "{:?}", r.feet);
        assert!(r.head.distance(feet + Vec3::Y * 1.65) < 1e-3, "{:?}", r.head);
        assert!(r.head_measured);
    }

    #[test]
    fn without_keypoints_the_silhouette_box_is_used() {
        let cal = camera();
        let (feet, top) = (Vec3::new(1.0, 0.0, 1.5), Vec3::new(1.0, 1.75, 1.5));
        let (f, t) = (camera_project(&cal, feet).unwrap(), camera_project(&cal, top).unwrap());
        let p = Person2D {
            feet: f,
            bbox: [Vec2::new(f.x - 0.05, t.y), Vec2::new(f.x + 0.05, f.y)],
            confidence: 1.0,
            ..Default::default()
        };
        let r = person_in_room(&cal, &p).unwrap();
        assert!(r.feet.distance(feet) < 1e-3 && r.head.distance(top) < 1e-3, "{r:?}");
    }

    #[test]
    fn a_hand_near_the_wall_lands_on_it_and_far_hands_stay_by_the_body() {
        let cal = camera();
        let feet = Vec3::new(1.2, 0.0, 0.5);
        let touch = Vec3::new(1.5, 1.4, 0.0);
        let mut pts = standing(feet, 1.6);
        pts.push((RIGHT_WRIST, touch));
        let r = person_in_room(&cal, &seen_by(&cal, &pts)).unwrap();
        assert!(r.hands[1].unwrap().distance(touch) < 1e-3, "{:?}", r.hands);
        assert!(r.hands[0].is_none(), "the left wrist was not seen");

        let far = Vec3::new(2.0, 0.0, 2.5);
        let hand = far + Vec3::new(0.4, 1.2, 0.0);
        let mut pts = standing(far, 1.6);
        pts.push((LEFT_WRIST, hand));
        let r = person_in_room(&cal, &seen_by(&cal, &pts)).unwrap();
        assert!(r.hands[0].unwrap().distance(hand) < 1e-3, "in the body's plane: {:?}", r.hands);
    }

    #[test]
    fn mirrored_calibrations_take_unmirrored_points() {
        let mut cal = camera();
        let feet = Vec3::new(2.2, 0.0, 1.8);
        let p = seen_by(&cal, &standing(feet, 1.6));
        cal.mirrored = true;
        let r = person_in_room(&cal, &p).unwrap();
        assert!(r.feet.distance(feet) < 1e-3, "{:?}", r.feet);
    }

    #[test]
    fn two_cameras_triangulate_the_head_and_hands_to_a_centimetre() {
        let (a, b) = (camera(), camera_left());
        let feet = Vec3::new(1.7, 0.0, 1.6);
        // On tiptoe with a raised hand: one camera alone would put the head too high.
        let head = Vec3::new(1.72, 1.84, 1.58);
        let hand = Vec3::new(2.05, 2.1, 1.4);
        let pts = |cal: &CameraCalibration| {
            let mut v = vec![
                (LEFT_ANKLE, feet + Vec3::new(-0.1, ANKLE_HEIGHT, 0.0)),
                (RIGHT_ANKLE, feet + Vec3::new(0.1, ANKLE_HEIGHT, 0.0)),
                (LEFT_EAR, head - Vec3::X * 0.08),
                (RIGHT_EAR, head + Vec3::X * 0.08),
                (RIGHT_WRIST, hand),
            ];
            v.retain(|(_, p)| camera_project(cal, *p).is_some());
            v
        };
        let obs: Vec<Observation> = [&a, &b]
            .iter()
            .enumerate()
            .map(|(i, cal)| Observation::of(i, cal, &seen_by(cal, &pts(cal))).unwrap())
            .collect();
        let fused = fuse(&obs);
        assert_eq!(fused.len(), 1, "one person seen twice: {fused:?}");
        let f = &fused[0];
        assert!(f.triangulated && f.cameras.len() == 2);
        assert!(f.head.distance(head) < 0.01, "head {:?} vs {head:?}", f.head);
        assert!(f.hands[1].unwrap().distance(hand) < 0.01, "hand {:?} vs {hand:?}", f.hands[1]);
    }

    #[test]
    fn people_far_apart_stay_apart_and_one_camera_never_merges_with_itself() {
        let cal = camera();
        let one = Observation::of(0, &cal, &seen_by(&cal, &standing(Vec3::new(1.0, 0.0, 2.0), 1.6))).unwrap();
        let two = Observation::of(0, &cal, &seen_by(&cal, &standing(Vec3::new(1.3, 0.0, 2.0), 1.6))).unwrap();
        let far = Observation {
            camera: 1,
            ..Observation::of(0, &cal, &seen_by(&cal, &standing(Vec3::new(3.0, 0.0, 3.0), 1.7))).unwrap()
        };
        let fused = fuse(&[one, two, far]);
        assert_eq!(fused.len(), 3, "{fused:?}");
        assert!(closest_point(&[one.head_ray.unwrap()]).is_none(), "one ray is not enough");
    }

    #[test]
    fn two_cut_off_views_crossing_behind_a_camera_are_not_one_person() {
        // A looks +z from the origin; B looks +x from (4,2) — away from where their floor lines
        // cross, (0,2), which is behind B. A camera cannot see a person behind it, so this is not a
        // meeting; the old code checked only A's ray parameter and fused the two cut-off people.
        let ray = |o: Vec3, d: Vec3| Ray { origin: o, dir: d.normalize() };
        let est = |feet: Vec3| RoomEstimate {
            feet,
            head: feet + Vec3::Y * 1.6,
            hands: [None, None],
            head_measured: false,
            feet_seen: false,
        };
        let obs = |camera: usize, feet: Vec3, body: Ray| Observation {
            camera,
            estimate: est(feet),
            head_ray: None,
            body_ray: Some(body),
            hand_rays: [None, None],
            weight: 1.0,
        };
        let a = obs(0, Vec3::new(0.0, 0.0, 2.0), ray(Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.0, -0.2, 1.0)));
        let b = obs(1, Vec3::new(3.0, 0.0, 2.0), ray(Vec3::new(4.0, 1.5, 2.0), Vec3::new(1.0, -0.2, 0.0)));
        assert_eq!(floor_meeting(&a, &b), None, "a crossing behind camera B is not a meeting");
        // fuse keeps them two: each is a lone cut-off view of a different person.
        assert_eq!(fuse(&[a, b]).len(), 2, "two different people stay apart");
    }

    #[test]
    fn surfaces_on_a_measured_wall_map_content_to_room_and_back() {
        let mut p = Project::default();
        p.space.wall_size = Some(Vec2::new(4.0, 2.5));
        let id = p.projectors[0].surfaces[0].id;
        let room = surface_room(&p, id).unwrap();
        assert_eq!(room.plane, Plane::Wall);
        // The default quad spans 0.1..0.9 of the image.
        assert!(room.corners[0].distance(Vec3::new(0.4, 2.25, 0.0)) < 1e-4, "{:?}", room.corners);
        let mid = room.to_room(Vec2::splat(0.5)).unwrap();
        assert!(mid.distance(Vec3::new(2.0, 1.25, 0.0)) < 1e-4);
        assert!(room.to_content(mid + Vec3::Z * 0.7).unwrap().distance(Vec2::splat(0.5)) < 1e-4);
        assert!((room.size() - Vec2::new(3.2, 2.0)).length() < 1e-4);
        p.space.wall_size = None;
        assert!(surface_room(&p, id).is_none(), "nothing known about the room");
    }

    #[test]
    fn the_camera_homography_follows_the_room() {
        let mut p = Project::default();
        p.space.wall_size = Some(Vec2::new(3.0, 2.0));
        let room = surface_room(&p, p.projectors[0].surfaces[0].id).unwrap();
        let cal = camera();
        let h = room.camera_homography(&cal).unwrap();
        for uv in [Vec2::new(0.2, 0.3), Vec2::new(0.9, 0.8)] {
            let expected = camera_project(&cal, room.to_room(uv).unwrap()).unwrap();
            assert!(map_point(&h, uv).unwrap().distance(expected) < 1e-4);
        }
    }

    #[test]
    fn frames_find_their_cameras() {
        let cam = |key: Option<&str>| CameraPeople { key: key.map(str::to_string), ..Default::default() };
        let mut f = PeopleFrame { cameras: vec![cam(Some("sim:A")), cam(None)], ..Default::default() };
        assert_eq!(f.camera(None).unwrap().key, None, "the real default camera");
        assert!(f.camera(Some("sim:A")).is_some() && f.camera(Some("nope")).is_none());
        f.default_camera = Some("sim:A".into());
        assert_eq!(f.camera(None).unwrap().key.as_deref(), Some("sim:A"), "simulating");
        let mask = Mask { width: 2, height: 1, alpha: Arc::new(vec![0, 255]), counter: 1 };
        assert_eq!((mask.at(Vec2::new(0.2, 0.5)), mask.at(Vec2::new(0.7, 0.5)), mask.coverage(0.5)), (0.0, 1.0, 0.5));
    }
}
