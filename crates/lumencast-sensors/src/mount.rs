//! Where a sensor is mounted in the room, so the positions it reports in its own frame become
//! room positions.
//!
//! A device's own frame: x to its right, y up, z straight ahead (out of its front). With every
//! field at zero the device sits at the room origin looking out of the wall into the room, and
//! its frame is the room frame.

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mount {
    /// Where the device is, in room metres.
    pub position: Vec3,
    /// Degrees turned about the vertical: positive turns its front towards +x (right along
    /// the wall).
    pub yaw: f32,
    /// Degrees tilted: positive tilts its front down towards the floor.
    pub pitch: f32,
}

impl Mount {
    pub fn new(position: Vec3, yaw: f32, pitch: f32) -> Self {
        Self { position, yaw, pitch }
    }

    /// Device frame to room frame, without the translation.
    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw.to_radians()) * Quat::from_rotation_x(self.pitch.to_radians())
    }

    /// A point in the device's frame, in room metres.
    pub fn to_room(&self, p: Vec3) -> Vec3 {
        self.position + self.rotation() * p
    }

    /// A direction in the device's frame, in the room frame.
    pub fn direction_to_room(&self, d: Vec3) -> Vec3 {
        self.rotation() * d
    }

    /// Where someone stands whose position the device reports as `(x, z)` in its own
    /// measuring plane (a radar's or ToF sensor's): that point in the room, dropped onto the
    /// floor.
    pub fn floor_point(&self, x: f32, z: f32) -> Vec3 {
        let p = self.to_room(Vec3::new(x, 0.0, z));
        Vec3::new(p.x, 0.0, p.z)
    }

    /// The point `distance` metres straight ahead of the device (a ToF reading).
    pub fn ahead(&self, distance: f32) -> Vec3 {
        self.to_room(Vec3::new(0.0, 0.0, distance))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-5
    }

    #[test]
    fn identity_is_the_room_frame() {
        let m = Mount::default();
        assert!(close(m.to_room(Vec3::new(1.0, 2.0, 3.0)), Vec3::new(1.0, 2.0, 3.0)));
    }

    #[test]
    fn yaw_turns_towards_plus_x_and_pitch_tilts_down() {
        let yaw = Mount::new(Vec3::ZERO, 90.0, 0.0);
        assert!(close(yaw.ahead(1.0), Vec3::X));
        assert!(close(yaw.to_room(Vec3::X), -Vec3::Z), "its right now points back at the wall");
        let pitch = Mount::new(Vec3::ZERO, 0.0, 90.0);
        assert!(close(pitch.ahead(1.0), -Vec3::Y));
        let down = Mount::new(Vec3::new(0.0, 2.0, 0.0), 0.0, 30.0);
        let p = down.ahead(2.0);
        assert!(close(p, Vec3::new(0.0, 2.0 - 1.0, 3f32.sqrt())), "{p}");
    }

    #[test]
    fn radar_on_the_wall_maps_targets_onto_the_floor() {
        // A radar 3 m along the wall, 1.2 m up, turned 20° to the right.
        let m = Mount::new(Vec3::new(3.0, 1.2, 0.0), 20.0, 0.0);
        let p = m.floor_point(0.5, 2.0);
        let (s, c) = 20f32.to_radians().sin_cos();
        assert!(close(p, Vec3::new(3.0 + 0.5 * c + 2.0 * s, 0.0, -0.5 * s + 2.0 * c)), "{p}");
        // Rotations keep distances.
        let a = m.to_room(Vec3::new(0.3, 0.1, 1.0));
        let b = m.to_room(Vec3::new(-0.7, 0.4, 2.5));
        assert!(((a - b).length() - (Vec3::new(1.0, -0.3, -1.5)).length()).abs() < 1e-5);
    }

    #[test]
    fn mounts_round_trip_through_serde_and_fill_defaults() {
        let m = Mount::new(Vec3::new(1.0, 2.0, 0.5), -15.0, 10.0);
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<Mount>(&json).unwrap(), m);
        assert_eq!(serde_json::from_str::<Mount>(r#"{"yaw":5}"#).unwrap(), Mount::new(Vec3::ZERO, 5.0, 0.0));
    }
}
