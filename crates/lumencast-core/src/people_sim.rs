//! Simulated people for trying effects without anyone in front of a camera: 1 to 6 procedural
//! mannequins with COCO-17 skeletons in room metres that walk, stand, wave, touch the wall,
//! crouch, jump and turn ([`Crowd::at`], a pure function of time), and what a virtual camera sees
//! of them ([`virtual_view`]): their keypoints projected through its true calibration, a
//! capsule-filled silhouette mask and a grey-on-dark picture for the real models. The results go
//! through exactly the same room conversion, triangulation and merging as real cameras.

use std::sync::Arc;

use glam::{Vec2, Vec3};

use crate::people::{camera_project, CameraPeople, Keypoint, Mask, Person2D, KEYPOINTS, SKELETON};
use crate::people_setup::{SimMotion, SimSetup, VirtualCamera};
use crate::space::CameraCalibration;

/// One simulated person at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct SimPerson {
    pub id: u64,
    /// COCO-17 joints in room metres (left and right as the person sees them).
    pub joints: [Vec3; KEYPOINTS],
    pub height: f32,
}

impl SimPerson {
    pub fn feet(&self) -> Vec3 {
        let (l, r) = (self.joints[15], self.joints[16]);
        Vec3::new((l.x + r.x) * 0.5, 0.0, (l.z + r.z) * 0.5)
    }

    pub fn head(&self) -> Vec3 {
        (self.joints[3] + self.joints[4]) * 0.5
    }
}

/// The simulated crowd in a room `width` metres wide.
#[derive(Clone, Debug, PartialEq)]
pub struct Crowd {
    pub people: u32,
    pub motion: SimMotion,
    pub width: f32,
}

fn hash(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// How a body is posed this moment (angles in radians).
#[derive(Clone, Copy, Default)]
struct Pose {
    /// Where the feet are on the floor (x, z) and which way the body faces (radians, 0 = the
    /// wall, positive turns right).
    at: Vec2,
    facing: f32,
    /// Legs: forward swing of the left thigh (the right one swings the other way) and knee bend.
    stride: f32,
    knee: f32,
    /// Lowers the hips (crouch), lifts everything (jump), in metres.
    crouch: f32,
    lift: f32,
    /// Arms: forward swing, sideways raise (0 = down, pi = straight up), forearm bend.
    swing: f32,
    raise: [f32; 2],
    bend: [f32; 2],
    /// The right hand reaches for this room point (touching the wall).
    reach: Option<Vec3>,
}

impl Crowd {
    pub fn new(setup: &SimSetup, width: f32) -> Self {
        Self { people: setup.people.clamp(1, 6), motion: setup.motion, width: width.clamp(1.5, 20.0) }
    }

    /// Every person at time `t` (seconds).
    pub fn at(&self, t: f32) -> Vec<SimPerson> {
        (0..self.people).map(|i| self.person(i, t)).collect()
    }

    fn motion_of(&self, i: u32) -> SimMotion {
        const MIX: [SimMotion; 6] =
            [SimMotion::Walk, SimMotion::Wave, SimMotion::TouchWall, SimMotion::Walk, SimMotion::Jump, SimMotion::Turn];
        match self.motion {
            SimMotion::Mixed => MIX[i as usize % MIX.len()],
            m => m,
        }
    }

    fn person(&self, i: u32, t: f32) -> SimPerson {
        let height = 1.55 + 0.35 * hash(i, 1);
        let phase = hash(i, 2) * 10.0;
        let home = Vec2::new(self.width * (0.2 + 0.6 * hash(i, 3)), 1.1 + 1.9 * hash(i, 4));
        let mut pose = Pose { at: home, ..Default::default() };
        let tt = t + phase;
        let walk = |pose: &mut Pose, speed: f32| {
            // Back and forth across the room along a gentle diagonal, turning at the ends.
            let span = (self.width - 0.8).max(0.5);
            let period = 2.0 * span / speed;
            let s = (tt % period) / period;
            let (x, dir) = if s < 0.5 { (s * 2.0, 1.0) } else { (2.0 - s * 2.0, -1.0) };
            pose.at = Vec2::new(0.4 + x * span, home.y + 0.4 * (tt * 0.3).sin());
            pose.facing = dir * std::f32::consts::FRAC_PI_2;
            let step = tt * speed * 3.2;
            pose.stride = 0.45 * step.sin();
            pose.knee = 0.5 * (step.sin().abs());
            pose.swing = -0.4 * step.sin();
        };
        match self.motion_of(i) {
            SimMotion::Walk | SimMotion::Mixed => walk(&mut pose, 0.9 + 0.3 * hash(i, 5)),
            SimMotion::Stand => {
                pose.facing = std::f32::consts::PI + 0.3 * (tt * 0.4).sin();
                pose.at += Vec2::new(0.05 * (tt * 0.7).sin(), 0.0);
            }
            SimMotion::Wave => {
                pose.facing = std::f32::consts::PI;
                let w = (tt * 5.0).sin();
                pose.raise = [2.4 + 0.25 * w, 2.4 - 0.25 * w];
                pose.bend = [0.4 + 0.4 * w, 0.4 - 0.4 * w];
            }
            SimMotion::TouchWall => {
                // Walk up to the wall, draw circles on it for a few seconds, walk back.
                let cycle = tt % 12.0;
                let near = 0.45;
                let z = match cycle {
                    c if c < 3.0 => home.y - (home.y - near) * (c / 3.0),
                    c if c < 8.0 => near,
                    c if c < 11.0 => near + (home.y - near) * ((c - 8.0) / 3.0),
                    _ => home.y,
                };
                pose.at = Vec2::new(home.x, z);
                pose.facing = if cycle < 8.0 { 0.0 } else { std::f32::consts::PI };
                if (3.0..11.0).contains(&cycle) && cycle >= 3.0 {
                    let step = tt * 3.0;
                    pose.stride = if cycle < 3.0 || cycle >= 8.0 { 0.4 * step.sin() } else { 0.0 };
                }
                if (3.3..7.8).contains(&cycle) {
                    let a = (cycle - 3.3) * 2.2;
                    pose.reach = Some(Vec3::new(home.x + 0.2 + 0.25 * a.cos(), 1.35 + 0.25 * a.sin(), 0.02));
                }
            }
            SimMotion::Crouch => {
                pose.facing = std::f32::consts::PI;
                let c = (tt * 0.8).sin().max(0.0);
                pose.crouch = 0.45 * c;
                pose.knee = 1.6 * c;
                pose.raise = [0.5 * c; 2];
            }
            SimMotion::Jump => {
                pose.facing = std::f32::consts::PI;
                let j = (tt * 2.2).sin();
                pose.lift = 0.3 * j.max(0.0);
                pose.crouch = 0.15 * (-j).max(0.0);
                pose.knee = 0.6 * (-j).max(0.0);
                pose.raise = [0.6 + 1.5 * j.max(0.0); 2];
            }
            SimMotion::Turn => {
                pose.facing = tt * 0.9;
                pose.raise = [1.4; 2];
            }
        }
        SimPerson { id: u64::from(i) + 1, joints: skeleton(&pose, height), height }
    }
}

/// The COCO-17 joints of a body `height` metres tall posed as `p`.
fn skeleton(p: &Pose, height: f32) -> [Vec3; KEYPOINTS] {
    let h = height;
    let f = Vec3::new(p.facing.sin(), 0.0, -p.facing.cos());
    let r = f.cross(Vec3::Y).normalize();
    let base = Vec3::new(p.at.x, p.lift, p.at.y);
    let pelvis = base + Vec3::Y * (0.53 * h - p.crouch);
    let (thigh, shin) = (0.245 * h, 0.245 * h);
    let leg = |side: f32, swing: f32| {
        let hip = pelvis + r * side * 0.09 * h;
        let down = |a: f32| (-Vec3::Y * a.cos() + f * a.sin()).normalize();
        let knee = hip + down(swing + p.knee * 0.5) * thigh;
        let mut ankle = knee + down(swing - p.knee * 0.5) * shin;
        ankle.y = ankle.y.max(p.lift + crate::people::ANKLE_HEIGHT);
        (hip, knee, ankle)
    };
    let (lh, lk, la) = leg(-1.0, p.stride);
    let (rh, rk, ra) = leg(1.0, -p.stride);
    let chest = pelvis + Vec3::Y * 0.29 * h;
    let (upper, fore) = (0.17 * h, 0.16 * h);
    let arm = |side: f32, i: usize, swing: f32| {
        let shoulder = chest + r * side * 0.12 * h;
        let raise = p.raise[i];
        let dir = (-Vec3::Y * raise.cos() + r * side * raise.sin()) * swing.cos() + f * swing.sin();
        let elbow = shoulder + dir.normalize() * upper;
        let fdir = (dir.normalize() * (1.0 - p.bend[i]) + Vec3::Y * p.bend[i] + f * 0.15).normalize();
        (shoulder, elbow, elbow + fdir * fore)
    };
    let (ls, le, lw) = arm(-1.0, 0, p.swing);
    let (rs, mut re, mut rw) = arm(1.0, 1, -p.swing);
    if let Some(target) = p.reach {
        let to = target - rs;
        let reach = to.length().min(upper + fore - 0.01);
        rw = rs + to.normalize_or_zero() * reach;
        re = (rs + rw) * 0.5 - Vec3::Y * 0.08 + r * 0.06;
    }
    let neck = chest + Vec3::Y * 0.05 * h;
    let head = neck + Vec3::Y * 0.07 * h;
    let nose = head + f * 0.1 + Vec3::Y * 0.01;
    let eye = |side: f32| head + f * 0.08 + r * side * 0.035 + Vec3::Y * 0.03;
    let ear = |side: f32| head + r * side * 0.075 - f * 0.01;
    [nose, eye(-1.0), eye(1.0), ear(-1.0), ear(1.0), ls, rs, le, re, lw, rw, lh, rh, lk, rk, la, ra]
}

/// Limb radii in metres for the silhouette, by skeleton bone (see [`SKELETON`]).
fn bone_radius(a: usize, b: usize) -> f32 {
    match (a, b) {
        (5, 11) | (6, 12) | (11, 12) | (5, 6) => 0.13,
        (13, 11) | (14, 12) | (11, 13) | (12, 14) => 0.08,
        (15, 13) | (16, 14) | (13, 15) | (14, 16) => 0.06,
        (5, 7) | (6, 8) => 0.05,
        (7, 9) | (8, 10) => 0.04,
        _ => 0.0,
    }
}

/// The bones drawn for the silhouette: the skeleton's limbs plus the torso's diagonals.
const BODY: [(usize, usize); 14] = [
    (5, 6),
    (11, 12),
    (5, 11),
    (6, 12),
    (5, 12),
    (6, 11),
    (11, 13),
    (13, 15),
    (12, 14),
    (14, 16),
    (5, 7),
    (7, 9),
    (6, 8),
    (8, 10),
];

/// A capsule in picture space: two ends (0..1) and a radius in picture-height units.
struct Capsule {
    a: Vec2,
    b: Vec2,
    r: f32,
}

fn capsules(cal: &CameraCalibration, people: &[SimPerson]) -> Vec<(u64, Capsule)> {
    let Some(pose) = cal.pose else { return Vec::new() };
    let depth = |p: Vec3| pose.to_device(p).z;
    let fy = cal.intrinsics.fy;
    let mut out = Vec::new();
    for person in people {
        let j = &person.joints;
        let mut add = |a: Vec3, b: Vec3, r: f32| {
            let (Some(pa), Some(pb)) = (camera_project(cal, a), camera_project(cal, b)) else { return };
            let z = (depth(a) + depth(b)) * 0.5;
            if z > 0.05 {
                out.push((person.id, Capsule { a: pa, b: pb, r: r * fy / z }));
            }
        };
        for (a, b) in BODY {
            add(j[a], j[b], bone_radius(a, b).max(0.05));
        }
        let head = person.head();
        add(head, head + Vec3::Y * 0.04, 0.11);
        add(j[5].lerp(j[6], 0.5), head, 0.06);
    }
    out
}

fn capsule_distance(p: Vec2, c: &Capsule, aspect: f32) -> f32 {
    let scale = Vec2::new(aspect, 1.0);
    let (a, b, q) = (c.a * scale, c.b * scale, p * scale);
    let ab = b - a;
    let t = ((q - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    q.distance(a + ab * t) - c.r
}

/// The silhouette mask of `people` seen by `cal`: `width` x `height`, soft edges.
pub fn rasterize_mask(cal: &CameraCalibration, people: &[SimPerson], width: u32, height: u32) -> Vec<u8> {
    let caps = capsules(cal, people);
    let aspect = width as f32 / height as f32;
    let px = 1.0 / height as f32;
    let mut alpha = vec![0u8; (width * height) as usize];
    for (y, row) in alpha.chunks_mut(width as usize).enumerate() {
        for (x, a) in row.iter_mut().enumerate() {
            let p = Vec2::new((x as f32 + 0.5) / width as f32, (y as f32 + 0.5) / height as f32);
            let d = caps.iter().map(|(_, c)| capsule_distance(p, c, aspect)).fold(f32::MAX, f32::min);
            *a = ((0.5 - d / (1.5 * px)).clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    alpha
}

/// A grey-on-dark picture of the mannequins as `cal` sees them (RGBA8), for the real models.
pub fn render_picture(cal: &CameraCalibration, people: &[SimPerson], width: u32, height: u32) -> Vec<u8> {
    let caps = capsules(cal, people);
    let aspect = width as f32 / height as f32;
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    for (i, px) in rgba.chunks_mut(4).enumerate() {
        let (x, y) = (i as u32 % width, i as u32 / width);
        let p = Vec2::new((x as f32 + 0.5) / width as f32, (y as f32 + 0.5) / height as f32);
        let floor = if p.y > 0.55 { 38.0 + 30.0 * (p.y - 0.55) } else { 26.0 };
        let mut shade = floor;
        for (id, c) in &caps {
            let d = capsule_distance(p, c, aspect);
            if d < 0.0 {
                let depth = (-d / c.r.max(1e-4)).clamp(0.0, 1.0);
                shade = shade.max(110.0 + 90.0 * depth.sqrt() + 12.0 * (*id % 3) as f32);
            }
        }
        let v = shade.min(255.0) as u8;
        px.copy_from_slice(&[v, v, v.saturating_add(6), 255]);
    }
    rgba
}

/// Mask size of virtual cameras (picture-height rows), enough for smooth silhouettes.
pub const SIM_MASK_HEIGHT: u32 = 144;

/// What virtual camera `cam` sees of `people`: exact keypoints (people out of its view are left
/// out), boxes, feet and a silhouette mask, numbered `counter`.
pub fn virtual_view(cam: &VirtualCamera, people: &[SimPerson], counter: u64) -> CameraPeople {
    let cal = cam.calibration();
    let aspect = cam.width as f32 / cam.height.max(1) as f32;
    let mut seen = Vec::new();
    for p in people {
        let mut k = [Keypoint::default(); KEYPOINTS];
        let mut pts = Vec::new();
        for (j, joint) in p.joints.iter().enumerate() {
            if let Some(uv) =
                camera_project(&cal, *joint).filter(|uv| (-0.02..1.02).contains(&uv.x) && (-0.02..1.02).contains(&uv.y))
            {
                k[j] = Keypoint::new(uv.x, uv.y, 0.95);
                pts.push(uv);
            }
        }
        if pts.len() < 5 {
            continue;
        }
        let top = camera_project(&cal, p.head() + Vec3::Y * 0.13).unwrap_or(pts[0]);
        let lo = pts.iter().copied().fold(top, Vec2::min).max(Vec2::ZERO);
        let hi = pts.iter().copied().fold(top, Vec2::max).min(Vec2::ONE);
        seen.push(Person2D {
            id: p.id as u32,
            centroid: (lo + hi) * 0.5,
            feet: Vec2::new((lo.x + hi.x) * 0.5, hi.y),
            bbox: [lo, hi],
            velocity: Vec2::ZERO,
            keypoints: Some(k),
            confidence: 0.95,
        });
    }
    let (mw, mh) = (((SIM_MASK_HEIGHT as f32) * aspect).round() as u32, SIM_MASK_HEIGHT);
    let mask = Mask { width: mw, height: mh, alpha: Arc::new(rasterize_mask(&cal, people, mw, mh)), counter };
    CameraPeople {
        key: Some(cam.key()),
        label: format!("{} (SIM)", cam.name),
        aspect,
        people: seen,
        mask: Some(mask),
        mask_is_fallback: false,
        motion: 0.0,
        simulated: true,
        calibration: Some(cal),
    }
}

/// The skeleton's bones, for drawing stick figures.
pub fn bones() -> &'static [(usize, usize)] {
    &SKELETON
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::{fuse, person_in_room, Observation};

    fn crowd(motion: SimMotion, n: u32) -> Crowd {
        Crowd { people: n, motion, width: 4.0 }
    }

    #[test]
    fn mannequins_stand_on_the_floor_with_heads_on_top() {
        for motion in SimMotion::ALL {
            for t in [0.0, 1.3, 4.7, 9.1] {
                for p in crowd(motion, 6).at(t) {
                    let feet = p.feet();
                    assert!(p.joints.iter().all(|j| j.is_finite()), "{motion:?}");
                    let ankle_y = p.joints[15].y.min(p.joints[16].y);
                    assert!((0.0..0.45).contains(&ankle_y), "{motion:?} ankles at {ankle_y}");
                    assert!(p.head().y > p.joints[11].y && p.head().y < 2.3, "{motion:?} head {:?}", p.head());
                    assert!((0.0..4.5).contains(&feet.x) && (0.2..4.0).contains(&feet.z), "{motion:?} {feet:?}");
                }
            }
        }
        assert_eq!(crowd(SimMotion::Walk, 3).at(2.0), crowd(SimMotion::Walk, 3).at(2.0), "a pure function of time");
    }

    #[test]
    fn walkers_move_and_wall_touchers_reach_the_wall() {
        let c = crowd(SimMotion::Walk, 1);
        assert!(c.at(0.0)[0].feet().distance(c.at(1.0)[0].feet()) > 0.5, "about a metre a second");
        let c = crowd(SimMotion::TouchWall, 1);
        let closest = (0..240).map(|i| c.at(i as f32 * 0.05)[0].joints[10].z).fold(f32::MAX, f32::min);
        assert!(closest < 0.1, "the right wrist reaches the wall: {closest}");
    }

    #[test]
    fn a_virtual_camera_sees_keypoints_a_mask_and_the_room_back() {
        let cam = VirtualCamera::default();
        let people = crowd(SimMotion::Stand, 2).at(0.5);
        let view = virtual_view(&cam, &people, 7);
        assert_eq!(view.people.len(), 2, "both in view");
        let mask = view.mask.as_ref().unwrap();
        let cover = mask.coverage(0.5);
        assert!((0.01..0.5).contains(&cover), "silhouettes cover part of the picture: {cover}");
        assert!(mask.at(view.people[0].centroid) > 0.5, "the mask covers the body's centre");
        let cal = view.calibration.as_ref().unwrap();
        for (seen, truth) in view.people.iter().zip(&people) {
            let r = person_in_room(cal, seen).unwrap();
            assert!(r.feet.distance(truth.feet()) < 0.12, "feet {:?} vs {:?}", r.feet, truth.feet());
        }
        let picture = render_picture(cal, &people, 160, 90);
        assert_eq!(picture.len(), 160 * 90 * 4);
        assert!(picture.chunks(4).any(|p| p[0] > 150), "mannequins are bright on the dark room");
    }

    #[test]
    fn four_floor_taps_seen_by_a_virtual_camera_recover_the_floor() {
        // The virtual camera's true pose is known, so taps it "sees" must calibrate the floor
        // exactly (the 4-point floor calibration of the camera wizard).
        use crate::space::{floor_homography, CameraCalibration};
        let cal = VirtualCamera::default().calibration();
        let taps = [Vec2::new(0.5, 1.0), Vec2::new(3.5, 1.0), Vec2::new(3.5, 3.5), Vec2::new(0.5, 3.5)];
        let seen = taps.map(|t| camera_project(&cal, Vec3::new(t.x, 0.0, t.y)).unwrap());
        let floor_only =
            CameraCalibration { pose: None, floor_homography: floor_homography(&seen, &taps), ..cal.clone() };
        for p in [Vec2::new(1.7, 2.2), Vec2::new(3.0, 1.4)] {
            let uv = camera_project(&cal, Vec3::new(p.x, 0.0, p.y)).unwrap();
            let back = floor_only.floor_point(uv).unwrap();
            assert!(Vec2::new(back.x, back.z).distance(p) < 1e-3, "{back} vs {p}");
            let ray = cal.floor_point(uv).unwrap();
            assert!(Vec2::new(ray.x, ray.z).distance(p) < 1e-3, "the calibration agrees: {ray}");
        }
    }

    #[test]
    fn two_virtual_cameras_triangulate_heads_to_a_couple_of_centimetres() {
        let a = VirtualCamera::default();
        let mut b = VirtualCamera { name: "Cam 2".into(), position: Vec3::new(-0.5, 2.4, 3.0), ..Default::default() };
        b.aim_at(Vec3::new(2.0, 1.0, 1.5));
        let people = crowd(SimMotion::Wave, 1).at(1.0);
        let obs: Vec<Observation> = [&a, &b]
            .iter()
            .enumerate()
            .filter_map(|(i, cam)| {
                let view = virtual_view(cam, &people, 1);
                Observation::of(i, view.calibration.as_ref()?, view.people.first()?)
            })
            .collect();
        assert_eq!(obs.len(), 2);
        let fused = fuse(&obs);
        assert_eq!(fused.len(), 1);
        assert!(fused[0].triangulated);
        assert!(fused[0].head.distance(people[0].head()) < 0.02, "{:?} vs {:?}", fused[0].head, people[0].head());
    }

    #[test]
    fn two_cameras_watching_the_same_people_count_each_person_once() {
        // The default camera at the back of the room and one at P1's lens (low, so it cuts off
        // the feet of people near it): every person once, standing about where they are.
        let project = crate::Project::default();
        let p = &project.projectors[0];
        let (k, pose) = crate::space::placement_pinhole(&p.placement, p.width, p.height);
        let at = VirtualCamera::at_projector("At P1".into(), &k, &pose, p.aspect());
        let cams = [VirtualCamera::default(), at];
        let mut cut_off = 0;
        for motion in SimMotion::ALL {
            for n in 1..=6u32 {
                for t in [0.0f32, 1.0, 2.5, 5.0, 8.0, 11.5] {
                    let people = Crowd { people: n, motion, width: project.space.wall_width() }.at(t);
                    let mut obs = Vec::new();
                    for (i, c) in cams.iter().enumerate() {
                        let view = virtual_view(c, &people, 1);
                        let cal = view.calibration.clone().unwrap();
                        obs.extend(view.people.iter().filter_map(|pp| Observation::of(i, &cal, pp)));
                    }
                    cut_off += obs.iter().filter(|o| !o.estimate.feet_seen).count();
                    let fused = fuse(&obs);
                    assert_eq!(fused.len() as u32, n, "{motion:?}, {n} people at {t} s: {fused:?}");
                    // Mid-jump the ankles are off the floor, so the feet land further away: only
                    // the count is checked then.
                    for f in fused.iter().filter(|_| motion != SimMotion::Jump) {
                        let near = people.iter().map(|pp| f.feet.distance(pp.feet())).fold(f32::MAX, f32::min);
                        // Within the fusion gate (a stride spreads the ankles).
                        assert!(near < crate::people::FUSE_GATE, "{motion:?} {n} at {t}: {:?} is {near} m off", f.feet);
                    }
                }
            }
        }
        assert!(cut_off > 20, "the camera at the lens does cut feet off: {cut_off}");
    }
}
