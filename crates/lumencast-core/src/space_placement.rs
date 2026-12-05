//! Projector placements as pinholes in the room, and where calibration dots go on a
//! projector's image.

use glam::{Mat3, Quat, Vec2, Vec3};

use super::{room_from_world, world_from_room, Intrinsics, Pose};
use crate::project::Placement;

/// The projector a placement describes, as a pinhole in room coordinates, for an image of
/// `width` × `height` pixels. This is exactly the projector the 3D practice room draws
/// (`lumencast_render::projector_model`): throw ratio is the normalised focal length, the lens
/// shifts move the principal point, and the image is level unless the placement has a roll.
pub fn placement_pinhole(pl: &Placement, width: u32, height: u32) -> (Intrinsics, Pose) {
    let aspect = width.max(1) as f32 / height.max(1) as f32;
    let (yaw, pitch) = (pl.yaw_deg.to_radians(), pl.pitch_deg.to_radians());
    let f = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos());
    let right0 = f.cross(Vec3::Y).normalize_or(Vec3::X);
    let up0 = right0.cross(f);
    let (s, c) = pl.roll_deg.to_radians().sin_cos();
    let (right, up) = (right0 * c + up0 * s, up0 * c - right0 * s);
    let throw = pl.throw_ratio.max(0.05);
    let k = Intrinsics {
        width,
        height,
        fx: throw,
        fy: throw * aspect,
        cx: 0.5 - pl.lens_shift_h,
        cy: 0.5 + pl.lens_shift_v,
    };
    let rotation = Quat::from_mat3(&Mat3::from_cols(right, -up, f)).normalize();
    (k, Pose { rotation, position: room_from_world(Vec3::from(pl.position)) })
}

/// Sets a placement's position, angles, throw ratio and lens shifts from a pinhole in room
/// coordinates (the inverse of [`placement_pinhole`]); the brightness is kept.
pub fn set_placement_from_pinhole(pl: &mut Placement, k: &Intrinsics, pose: &Pose) {
    let m = Mat3::from_quat(pose.rotation);
    let (right, f) = (m.x_axis, m.z_axis);
    pl.position = world_from_room(pose.position).to_array();
    pl.yaw_deg = f.x.atan2(-f.z).to_degrees();
    pl.pitch_deg = f.y.clamp(-1.0, 1.0).asin().to_degrees();
    let right0 = f.cross(Vec3::Y).normalize_or(Vec3::X);
    let up0 = right0.cross(f);
    pl.roll_deg = right.dot(up0).atan2(right.dot(right0)).to_degrees();
    let aspect = k.width.max(1) as f32 / k.height.max(1) as f32;
    pl.throw_ratio = 0.5 * (k.fx + k.fy / aspect);
    pl.lens_shift_h = 0.5 - k.cx;
    pl.lens_shift_v = k.cy - 0.5;
}

/// Where `count` calibration dots go on a projector image (0..1): spread to the corners and
/// across the image, clear of the masks (which keep light off things in front of the wall),
/// numbered in reading order. Between 6 and 12 dots; fewer if the masks leave less room.
pub fn dot_layout(count: usize, masks: &[crate::Shape], aspect: f32) -> Vec<Vec2> {
    let count = count.clamp(6, 12);
    let (cols, rows) = (9, 6);
    let aspect = aspect.max(0.1);
    let scaled = |p: Vec2| Vec2::new(p.x * aspect, p.y);
    let clear = |p: Vec2| {
        masks.iter().all(|m| {
            let pts = m.points();
            let near = (0..pts.len()).any(|i| {
                let (a, b) = (scaled(pts[i]), scaled(pts[(i + 1) % pts.len()]));
                let t = ((scaled(p) - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0);
                (a + (b - a) * t).distance(scaled(p)) < 0.05
            });
            !m.contains(p) && !near
        })
    };
    let mut candidates: Vec<Vec2> = (0..rows)
        .flat_map(|r| (0..cols).map(move |c| (c, r)))
        .map(|(c, r)| Vec2::new(0.08 + 0.84 * c as f32 / (cols - 1) as f32, 0.1 + 0.8 * r as f32 / (rows - 1) as f32))
        .filter(|p| clear(*p))
        .collect();
    let mut chosen: Vec<Vec2> = Vec::new();
    for corner in [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y] {
        if chosen.len() >= count {
            break;
        }
        let best = (0..candidates.len()).min_by(|a, b| {
            let d = |i: usize| scaled(candidates[i]).distance(scaled(corner));
            d(*a).total_cmp(&d(*b))
        });
        if let Some(i) = best {
            chosen.push(candidates.swap_remove(i));
        }
    }
    while chosen.len() < count && !candidates.is_empty() {
        let far = |p: Vec2| chosen.iter().map(|q| scaled(*q).distance(scaled(p))).fold(f32::MAX, f32::min);
        let i = (0..candidates.len()).max_by(|a, b| far(candidates[*a]).total_cmp(&far(candidates[*b]))).unwrap_or(0);
        chosen.push(candidates.swap_remove(i));
    }
    chosen.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap_or(std::cmp::Ordering::Equal));
    chosen
}
