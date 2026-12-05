//! Trompe-l'œil scenes (the Scene source) and Quick placement: how big a surface really is and
//! where the viewer's eyes are, so a scene can be drawn correctly for that one eye position
//! (design/TROMPE_LOEIL.md).
//!
//! Surface-local world frame, in metres: x to the right, y up, the wall is the plane z = 0 with
//! the surface's centre at the origin, the viewer stands at z = +distance and everything behind
//! the wall has z < 0. A content pixel (u, v) (0..1, v down) is the wall point
//! ((u - 0.5) * W, (0.5 - v) * H, 0) for a surface W x H metres big.

use serde::{Deserialize, Serialize};

/// Allowed scene depth and punch.
pub const DEPTH_RANGE: (f32, f32) = (0.0, 1.0);
pub const PUNCH_RANGE: (f32, f32) = (0.0, 1.0);
/// Allowed light direction, degrees (0 = light from the right, 90 = from above).
pub const LIGHT_RANGE: (f32, f32) = (0.0, 360.0);
/// Allowed real surface width and height, metres.
pub const WALL_RANGE: (f32, f32) = (0.1, 50.0);
/// Allowed viewer distance from the wall, metres.
pub const DISTANCE_RANGE: (f32, f32) = (0.3, 30.0);
/// Allowed eye height above the surface's bottom edge, metres (negative: below it).
pub const HEIGHT_RANGE: (f32, f32) = (-10.0, 10.0);
/// Allowed viewer offset from the surface's centre, metres (negative: to the left).
pub const OFFSET_RANGE: (f32, f32) = (-30.0, 30.0);
/// Width a surface is assumed to have until its real size is entered, metres.
pub const DEFAULT_WALL_WIDTH: f32 = 3.0;

pub const DEFAULT_DEPTH: f32 = 0.5;
pub const DEFAULT_PUNCH: f32 = 0.4;
pub const DEFAULT_LIGHT: f32 = 135.0;

/// The built-in scenes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ScenePreset {
    /// The wall becomes a window into space: stars at several depths, a ringed planet, a moon
    /// and a nebula far behind the wall, inside a thin bright frame.
    #[default]
    Window,
    /// A round hole opening into a deep ribbed tunnel, with rings of light travelling inwards.
    Tunnel,
    /// Cubes floating in front of the wall, slowly turning and casting soft shadows on it.
    Cubes,
    /// A glowing grid room continuing behind the wall, fading into fog.
    Room,
    /// Bricks pull out of the wall and fall, showing space behind it; then the wall comes back.
    Bricks,
}

impl ScenePreset {
    pub const ALL: [ScenePreset; 5] =
        [ScenePreset::Window, ScenePreset::Tunnel, ScenePreset::Cubes, ScenePreset::Room, ScenePreset::Bricks];

    pub fn label(self) -> &'static str {
        match self {
            ScenePreset::Window => "Window to space",
            ScenePreset::Tunnel => "Hole / tunnel",
            ScenePreset::Cubes => "Pop-out cubes",
            ScenePreset::Room => "Room extension",
            ScenePreset::Bricks => "Breaking wall",
        }
    }

    /// The word used for the preset in commands.
    pub fn key(self) -> &'static str {
        match self {
            ScenePreset::Window => "window",
            ScenePreset::Tunnel => "tunnel",
            ScenePreset::Cubes => "cubes",
            ScenePreset::Room => "room",
            ScenePreset::Bricks => "bricks",
        }
    }

    /// Accepts the command word, the label and a few obvious other names.
    pub fn parse(s: &str) -> Option<ScenePreset> {
        let key = s.trim().to_ascii_lowercase().replace([' ', '_', '-', '/'], "");
        let alias = match key.as_str() {
            "space" | "windowtospace" => Some(ScenePreset::Window),
            "hole" | "holetunnel" | "well" => Some(ScenePreset::Tunnel),
            "cube" | "popout" | "popoutcubes" => Some(ScenePreset::Cubes),
            "grid" | "roomextension" => Some(ScenePreset::Room),
            "brick" | "wall" | "breakingwall" => Some(ScenePreset::Bricks),
            _ => None,
        };
        alias.or_else(|| ScenePreset::ALL.into_iter().find(|p| p.key() == key))
    }

    /// Index passed to the scene shader.
    pub fn shader_index(self) -> u32 {
        ScenePreset::ALL.iter().position(|p| *p == self).unwrap_or(0) as u32
    }

    /// True if the light direction changes how this scene looks.
    pub fn uses_light(self) -> bool {
        matches!(self, ScenePreset::Window | ScenePreset::Cubes | ScenePreset::Bricks)
    }

    /// True if the scene comes out of the wall towards the viewer (rather than going into it).
    pub fn pops_out(self) -> bool {
        matches!(self, ScenePreset::Cubes | ScenePreset::Bricks)
    }
}

/// A scene setting changed by the `scene` command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneParam {
    Depth,
    Punch,
    Light,
}

impl SceneParam {
    pub fn parse(s: &str) -> Option<SceneParam> {
        match s.trim().to_ascii_lowercase().as_str() {
            "depth" => Some(SceneParam::Depth),
            // Contrast was called punch before; both work.
            "contrast" | "punch" => Some(SceneParam::Punch),
            "light" | "light-angle" | "angle" => Some(SceneParam::Light),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            SceneParam::Depth => "depth",
            SceneParam::Punch => "contrast",
            SceneParam::Light => "light",
        }
    }

    pub fn range(self) -> (f32, f32) {
        match self {
            SceneParam::Depth => DEPTH_RANGE,
            SceneParam::Punch => PUNCH_RANGE,
            SceneParam::Light => LIGHT_RANGE,
        }
    }
}

/// Where the viewer's eyes are, relative to the surface (Quick placement).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Viewer {
    /// Metres from the wall to the eyes.
    pub distance: f32,
    /// Metres from the surface's bottom edge up to the eyes (negative: the eyes are lower).
    pub height: f32,
    /// Metres right of the surface's centre (negative: to the left).
    pub offset: f32,
}

impl Default for Viewer {
    /// 4 m away, eyes 1.6 m above a floor assumed 0.3 m below the surface, centred.
    fn default() -> Self {
        Self { distance: 4.0, height: 1.3, offset: 0.0 }
    }
}

impl Viewer {
    /// The eye in the surface-local frame of a surface `size` (width, height) metres big.
    pub fn eye(&self, size: [f32; 2]) -> [f32; 3] {
        [self.offset, self.height - size[1] * 0.5, self.distance]
    }
}

/// Quick placement: the surface's real size and the viewer, for Scene sources.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickPlacement {
    /// The surface's real width and height in metres. `None`: [`DEFAULT_WALL_WIDTH`] wide, with
    /// the height that matches the surface's shape on the projector image.
    pub size: Option<[f32; 2]>,
    pub viewer: Viewer,
    /// Head-coupled: the viewer follows the primary viewer's tracked head (needs a calibrated
    /// camera and the room's wall size); `viewer` is used while nobody is tracked.
    pub follow_viewer: bool,
}

/// Checks a viewer and a wall size, naming what is wrong (`what` starts each message).
pub fn check_placement(what: &str, w: &QuickPlacement) -> Result<(), String> {
    use crate::surface::check_range;
    let v = &w.viewer;
    check_range(&format!("{what} viewer distance (m)"), v.distance, DISTANCE_RANGE.0, DISTANCE_RANGE.1)?;
    check_range(&format!("{what} eye height (m)"), v.height, HEIGHT_RANGE.0, HEIGHT_RANGE.1)?;
    check_range(&format!("{what} viewer offset (m)"), v.offset, OFFSET_RANGE.0, OFFSET_RANGE.1)?;
    if let Some([width, height]) = w.size {
        check_range(&format!("{what} width (m)"), width, WALL_RANGE.0, WALL_RANGE.1)?;
        check_range(&format!("{what} height (m)"), height, WALL_RANGE.0, WALL_RANGE.1)?;
    }
    Ok(())
}
