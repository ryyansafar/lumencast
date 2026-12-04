//! Maths for a projector placed in the 3D room: its lens frustum, and conversions between
//! world points and the projector's image coordinates (0..1, y down).

use glam::{Mat4, Vec2, Vec3, Vec4};
use lumencast_core::Placement;

pub const NEAR: f32 = 0.05;
pub const FAR: f32 = 50.0;

pub struct ProjectorModel<'a> {
    pub placement: &'a Placement,
    pub aspect: f32,
}

impl ProjectorModel<'_> {
    pub fn pos(&self) -> Vec3 {
        Vec3::from(self.placement.position)
    }

    pub fn forward(&self) -> Vec3 {
        let (y, p) = (self.placement.yaw_deg.to_radians(), self.placement.pitch_deg.to_radians());
        Vec3::new(y.sin() * p.cos(), p.sin(), -y.cos() * p.cos())
    }

    /// The image's right and up directions in the room (level unless the placement has a roll).
    pub fn right_up(&self) -> (Vec3, Vec3) {
        let f = self.forward();
        let right = f.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(f);
        let (s, c) = self.placement.roll_deg.to_radians().sin_cos();
        (right * c + up * s, up * c - right * s)
    }

    /// Frustum extents in tangent units: (left, right, bottom, top).
    /// Throw ratio = distance / width, so the half-width at distance 1 is 0.5 / TR.
    /// Vertical lens shift moves the image up by `lens_shift_v` image heights, horizontal lens
    /// shift right by `lens_shift_h` image widths.
    pub fn extents(&self) -> (f32, f32, f32, f32) {
        let hw = 0.5 / self.placement.throw_ratio.max(0.05);
        let hh = hw / self.aspect.max(0.01);
        let shift = self.placement.lens_shift_v * 2.0 * hh;
        let shift_h = self.placement.lens_shift_h * 2.0 * hw;
        (-hw + shift_h, hw + shift_h, -hh + shift, hh + shift)
    }

    /// Off-axis projection (right-handed, wgpu 0..1 depth) times the projector's view matrix.
    pub fn view_proj(&self) -> Mat4 {
        let (l, r, b, t) = self.extents();
        let depth = FAR / (NEAR - FAR);
        let proj = Mat4::from_cols(
            Vec4::new(2.0 / (r - l), 0.0, 0.0, 0.0),
            Vec4::new(0.0, 2.0 / (t - b), 0.0, 0.0),
            Vec4::new((r + l) / (r - l), (t + b) / (t - b), depth, -1.0),
            Vec4::new(0.0, 0.0, depth * NEAR, 0.0),
        );
        proj * Mat4::look_to_rh(self.pos(), self.forward(), self.right_up().1)
    }

    /// Image coordinate (0..1, y down) where this projector would draw a world point, if the
    /// point is in front of the lens.
    pub fn world_to_image(&self, world: Vec3) -> Option<Vec2> {
        let clip = self.view_proj() * world.extend(1.0);
        if clip.w <= 1e-6 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some(Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5))
    }

    /// Ray leaving the lens through an image coordinate (0..1, y down).
    pub fn image_ray(&self, uv: Vec2) -> (Vec3, Vec3) {
        let (l, r, b, t) = self.extents();
        let f = self.forward();
        let (right, up) = self.right_up();
        let x = l + uv.x * (r - l);
        let y = t - uv.y * (t - b);
        (self.pos(), (f + right * x + up * y).normalize())
    }

    /// The four image corners at distance `d` along the lens axis (TL, TR, BR, BL).
    pub fn corners_at(&self, d: f32) -> [Vec3; 4] {
        [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y].map(|uv| {
            let (o, dir) = self.image_ray(uv);
            o + dir * (d / dir.dot(self.forward()).max(1e-3))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(p: &Placement) -> ProjectorModel<'_> {
        ProjectorModel { placement: p, aspect: 16.0 / 9.0 }
    }

    fn level() -> Placement {
        Placement { position: [0.0, 1.0, 0.0], yaw_deg: 0.0, pitch_deg: 0.0, ..Default::default() }
    }

    #[test]
    fn lens_shift_moves_frustum_up() {
        let mut p = Placement::default();
        let (_, _, b0, t0) = model(&p).extents();
        assert!((b0 + t0).abs() < 1e-6);
        p.lens_shift_v = 0.5;
        let (_, _, b1, _) = model(&p).extents();
        assert!(b1.abs() < 1e-6, "bottom edge should sit on the lens axis");
    }

    #[test]
    fn centre_of_image_is_on_axis() {
        let p = level();
        let uv = model(&p).world_to_image(Vec3::new(0.0, 1.0, -3.0)).unwrap();
        assert!((uv - Vec2::splat(0.5)).length() < 1e-5);
    }

    #[test]
    fn throw_ratio_sets_image_width() {
        // TR 1.0 at 3 m throws a 3 m wide image, so x = 1.5 m lands on the right edge.
        let p = Placement { throw_ratio: 1.0, ..level() };
        let uv = model(&p).world_to_image(Vec3::new(1.5, 1.0, -3.0)).unwrap();
        assert!((uv.x - 1.0).abs() < 1e-5);
    }

    #[test]
    fn image_ray_and_world_to_image_are_inverse() {
        let p = Placement { yaw_deg: 20.0, pitch_deg: -10.0, lens_shift_v: 0.2, ..Placement::default() };
        let m = model(&p);
        for uv in [Vec2::new(0.1, 0.2), Vec2::new(0.8, 0.9), Vec2::splat(0.5)] {
            let (o, d) = m.image_ray(uv);
            let back = m.world_to_image(o + d * 4.0).unwrap();
            assert!((back - uv).length() < 1e-4, "{uv} -> {back}");
        }
    }

    #[test]
    fn points_behind_the_lens_are_rejected() {
        let p = level();
        assert!(model(&p).world_to_image(Vec3::new(0.0, 1.0, 3.0)).is_none());
    }

    /// The room draws exactly the pinhole projector the calibration maths uses (core's
    /// `placement_pinhole`), roll and horizontal lens shift included.
    #[test]
    fn the_room_projector_is_the_calibration_pinhole() {
        use lumencast_core::space::{placement_pinhole, room_from_world};
        let cases = [
            Placement::default(),
            Placement { yaw_deg: 18.0, pitch_deg: -14.0, roll_deg: 4.0, lens_shift_v: 0.35, ..Placement::default() },
            Placement { lens_shift_h: -0.1, roll_deg: -9.0, throw_ratio: 0.6, ..Placement::default() },
        ];
        for pl in cases {
            let m = model(&pl);
            let (k, pose) = placement_pinhole(&pl, 1920, 1080);
            for uv in [Vec2::new(0.1, 0.2), Vec2::new(0.85, 0.7), Vec2::splat(0.5)] {
                let (o, d) = m.image_ray(uv);
                let world = o + d * 3.5;
                let back = k.project(pose.to_device(room_from_world(world))).unwrap();
                assert!((back - uv).length() < 1e-4, "{pl:?}: {uv} came back as {back}");
                let gpu = m.world_to_image(world).unwrap();
                assert!((gpu - uv).length() < 1e-4, "the view matrix agrees: {gpu}");
            }
        }
    }
}
