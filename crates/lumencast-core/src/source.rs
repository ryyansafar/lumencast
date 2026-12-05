//! What a surface shows (a pattern, an image file, a camera or a trompe-l'œil scene) and how it
//! reacts to movement, plus helpers for image paths stored in project files.

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::effects::{DrawingFx, FollowSpotFx, FootstepsFx, SilhouetteFx, VideoLoop};
use crate::scene::{ScenePreset, DEFAULT_DEPTH, DEFAULT_LIGHT, DEFAULT_PUNCH};
use crate::surface::Pattern;

/// What a surface shows. The pattern settings are kept while an image, camera or scene is
/// shown, so switching back to Pattern brings them back. Scenes use the colours and speed too.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// Older files have no `kind`: they show their pattern.
    #[serde(default)]
    pub kind: SourceKind,
    pub pattern: Pattern,
    pub color_a: [f32; 3],
    pub color_b: [f32; 3],
    pub speed: f32,
    pub scale: f32,
}

impl Default for Source {
    fn default() -> Self {
        Self {
            kind: SourceKind::Pattern,
            pattern: Pattern::TestCard,
            color_a: [0.1, 0.8, 1.0],
            color_b: [1.0, 0.2, 0.6],
            speed: 1.0,
            scale: 1.0,
        }
    }
}

impl Source {
    /// Short description for lists, e.g. `Plasma`, `Image poster.png`, `Camera`.
    pub fn describe(&self) -> String {
        match &self.kind {
            SourceKind::Pattern => self.pattern.label().into(),
            SourceKind::Image { path } => format!("Image {}", file_name(path)),
            SourceKind::Camera { device: None, .. } => "Camera".into(),
            SourceKind::Camera { device: Some(d), .. } => format!("Camera '{d}'"),
            SourceKind::Scene { preset, .. } => format!("Scene: {}", preset.label()),
            SourceKind::Video { path, .. } => format!("Video {}", file_name(path)),
            SourceKind::Silhouette(fx) => format!("Silhouette: {}", fx.style.label()),
            SourceKind::FollowSpot(_) | SourceKind::Footsteps(_) | SourceKind::Drawing(_) => self.kind.label().into(),
        }
    }

    /// Every media file the source uses (image, video, Silhouette backdrop).
    pub fn media_paths(&self) -> Vec<&str> {
        match &self.kind {
            SourceKind::Image { path } | SourceKind::Video { path, .. } => vec![path.as_str()],
            SourceKind::Silhouette(fx) => fx.backdrop.path().into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// Every media file the source uses, to rewrite them (Save as… elsewhere).
    pub fn media_paths_mut(&mut self) -> Vec<&mut String> {
        use crate::effects::Backdrop;
        match &mut self.kind {
            SourceKind::Image { path } | SourceKind::Video { path, .. } => vec![path],
            SourceKind::Silhouette(fx) => match &mut fx.backdrop {
                Backdrop::Image { path } | Backdrop::Video { path } => vec![path],
                Backdrop::Pattern => Vec::new(),
            },
            _ => Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum SourceKind {
    /// One of the built-in generators (`Source::pattern`).
    #[default]
    Pattern,
    /// A PNG or JPEG file. A relative path is relative to the project file's folder.
    Image { path: String },
    /// A live camera picture. `device: None` uses the first camera found.
    Camera {
        #[serde(default)]
        device: Option<String>,
        /// Flip left to right, so the picture works like a mirror.
        #[serde(default = "default_mirror")]
        mirror: bool,
    },
    /// A trompe-l'œil scene, drawn for the eye of the viewer set in the surface's Quick
    /// placement (`Surface::world`). It uses the source's two colours and speed.
    Scene {
        #[serde(default)]
        preset: ScenePreset,
        /// 0..1: how deep into the wall (or how far out of it) the illusion goes.
        #[serde(default = "default_depth")]
        depth: f32,
        /// 0..1: extra brightness, contrast and colour, for cheap projectors.
        #[serde(default = "default_punch")]
        punch: f32,
        /// Where the light comes from, in degrees: 0 = the right, 90 = above, 180 = the left.
        #[serde(default = "default_light")]
        light: f32,
    },
    /// A movie file (MP4 or MOV), decoded in hardware. A relative path is relative to the
    /// project file's folder. Pause and the play position are live state, not saved.
    Video {
        path: String,
        #[serde(default)]
        loop_mode: VideoLoop,
        /// 0.1..4 (1 = normal speed).
        #[serde(default = "default_speed")]
        speed: f32,
    },
    /// The silhouettes of the people a camera sees, in colour, light or as a window onto a
    /// backdrop (see [`SilhouetteFx`]).
    Silhouette(Box<SilhouetteFx>),
    /// A soft light on every person.
    FollowSpot(FollowSpotFx),
    /// Prints where people walk.
    Footsteps(FootstepsFx),
    /// Hands near the wall (or held still over the surface) paint strokes.
    Drawing(DrawingFx),
}

fn default_mirror() -> bool {
    true
}

fn default_speed() -> f32 {
    1.0
}

fn default_depth() -> f32 {
    DEFAULT_DEPTH
}

fn default_punch() -> f32 {
    DEFAULT_PUNCH
}

fn default_light() -> f32 {
    DEFAULT_LIGHT
}

impl SourceKind {
    pub fn label(&self) -> &'static str {
        match self {
            SourceKind::Pattern => "Pattern",
            SourceKind::Image { .. } => "Image",
            SourceKind::Camera { .. } => "Camera",
            SourceKind::Scene { .. } => "Scene",
            SourceKind::Video { .. } => "Video",
            SourceKind::Silhouette(_) => "Silhouette",
            SourceKind::FollowSpot(_) => "Follow spot",
            SourceKind::Footsteps(_) => "Footsteps",
            SourceKind::Drawing(_) => "Drawable wall",
        }
    }

    pub fn camera() -> SourceKind {
        SourceKind::Camera { device: None, mirror: default_mirror() }
    }

    /// A video at normal speed, looping.
    pub fn video(path: impl Into<String>) -> SourceKind {
        SourceKind::Video { path: path.into(), loop_mode: VideoLoop::Loop, speed: 1.0 }
    }

    /// True for the sources that follow people (Silhouette, Follow spot, Footsteps, Drawable wall).
    pub fn follows_people(&self) -> bool {
        self.camera_view().is_some()
    }

    /// The camera view of a source that follows people.
    pub fn camera_view(&self) -> Option<&crate::effects::CameraView> {
        match self {
            SourceKind::Silhouette(fx) => Some(&fx.view),
            SourceKind::FollowSpot(fx) => Some(&fx.view),
            SourceKind::Footsteps(fx) => Some(&fx.view),
            SourceKind::Drawing(fx) => Some(&fx.view),
            _ => None,
        }
    }

    pub fn camera_view_mut(&mut self) -> Option<&mut crate::effects::CameraView> {
        match self {
            SourceKind::Silhouette(fx) => Some(&mut fx.view),
            SourceKind::FollowSpot(fx) => Some(&mut fx.view),
            SourceKind::Footsteps(fx) => Some(&mut fx.view),
            SourceKind::Drawing(fx) => Some(&mut fx.view),
            _ => None,
        }
    }

    /// Checks the settings of a video or people source (`what` starts each message).
    pub fn check(&self, what: &str) -> Result<(), String> {
        match self {
            SourceKind::Video { path, speed, .. } => {
                crate::effects::check_video_path(path).map_err(|e| format!("{what}: {e}"))?;
                let (lo, hi) = crate::effects::VIDEO_SPEED_RANGE;
                crate::surface::check_range(&format!("{what} video speed"), *speed, lo, hi).map(|_| ())
            }
            SourceKind::Silhouette(fx) => fx.check(what),
            SourceKind::FollowSpot(fx) => fx.check(what),
            SourceKind::Footsteps(fx) => fx.check(what),
            SourceKind::Drawing(fx) => fx.check(what),
            _ => Ok(()),
        }
    }

    /// A scene with the default depth, punch and light.
    pub fn scene(preset: ScenePreset) -> SourceKind {
        SourceKind::Scene { preset, depth: DEFAULT_DEPTH, punch: DEFAULT_PUNCH, light: DEFAULT_LIGHT }
    }

    /// True for sources whose animation speed and size React to movement can change.
    pub fn animated(&self) -> bool {
        matches!(self, SourceKind::Pattern | SourceKind::Scene { .. } | SourceKind::Silhouette(_))
    }
}

/// The look parameter that movement changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReactTarget {
    /// Brightness of any source (for scenes the punch follows too).
    #[default]
    Brightness,
    /// Animation speed (patterns and scenes).
    Speed,
    /// Pattern size, or how deep a scene goes (patterns and scenes).
    Size,
}

impl ReactTarget {
    pub const ALL: [ReactTarget; 3] = [ReactTarget::Brightness, ReactTarget::Speed, ReactTarget::Size];

    pub fn label(self) -> &'static str {
        match self {
            ReactTarget::Brightness => "Brightness",
            ReactTarget::Speed => "Speed",
            ReactTarget::Size => "Size",
        }
    }

    pub fn parse(s: &str) -> Option<ReactTarget> {
        let key = s.trim().to_ascii_lowercase();
        ReactTarget::ALL
            .into_iter()
            .find(|t| t.label().eq_ignore_ascii_case(&key) || (key == "scale" && *t == Self::Size))
    }
}

/// What drives React.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReactInput {
    /// How much the camera sees moving.
    #[default]
    Movement,
    /// How many people are there (three or more give the full effect).
    People,
    /// How close the nearest person is (to the wall in room mode; how big they look otherwise).
    Nearest,
}

impl ReactInput {
    pub const ALL: [ReactInput; 3] = [ReactInput::Movement, ReactInput::People, ReactInput::Nearest];

    pub fn label(self) -> &'static str {
        match self {
            ReactInput::Movement => "Movement",
            ReactInput::People => "People count",
            ReactInput::Nearest => "Nearest person",
        }
    }

    pub fn parse(s: &str) -> Option<ReactInput> {
        match s.trim().to_ascii_lowercase().replace([' ', '-', '_'], "").as_str() {
            "movement" | "motion" => Some(ReactInput::Movement),
            "people" | "peoplecount" | "count" => Some(ReactInput::People),
            "nearest" | "nearestperson" | "distance" | "near" => Some(ReactInput::Nearest),
            _ => None,
        }
    }
}

/// "React to movement": the more the camera sees moving, the stronger the chosen parameter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct React {
    pub target: ReactTarget,
    /// What drives it (older files: movement).
    #[serde(default)]
    pub input: ReactInput,
    /// 0..1: how little movement it takes to reach the full effect.
    pub sensitivity: f32,
    /// 0..1: the level when nothing moves (1 = always the full value).
    pub rest: f32,
    /// The camera that watches when the surface does not show a camera itself; `None` = the
    /// first camera found.
    #[serde(default)]
    pub device: Option<String>,
}

impl Default for React {
    fn default() -> Self {
        Self { target: ReactTarget::Brightness, input: ReactInput::Movement, sensitivity: 0.5, rest: 0.2, device: None }
    }
}

impl React {
    /// Multiplier for the target parameter: `rest` with no movement, 1 at full movement (0..1).
    pub fn level(&self, movement: f32) -> f32 {
        let m = if movement.is_finite() { movement.clamp(0.0, 1.0) } else { 0.0 };
        let rest = if self.rest.is_finite() { self.rest.clamp(0.0, 1.0) } else { 0.0 };
        rest + (1.0 - rest) * m
    }
}

/// File extensions an image source may have.
pub const IMAGE_EXTENSIONS: [&str; 3] = ["png", "jpg", "jpeg"];

/// Checks that `path` names a PNG or JPEG file (by its extension).
pub fn check_image_path(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("missing image file (a .png or .jpg path)".into());
    }
    if path.chars().any(char::is_control) {
        return Err("the image path must be on one line".into());
    }
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("");
    if IMAGE_EXTENSIONS.iter().any(|ok| ok.eq_ignore_ascii_case(ext)) {
        Ok(())
    } else {
        Err(format!("images must be PNG or JPEG files (.png, .jpg, .jpeg), got '{}'", file_name(path)))
    }
}

/// The last component of a stored path (either separator), for labels.
pub fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).find(|s| !s.is_empty()).unwrap_or(path)
}

/// Where a stored image path points: relative paths are relative to `base`, the folder of the
/// project file (or the current folder for a project that was never saved).
pub fn resolve_media(base: Option<&Path>, path: &str) -> PathBuf {
    let p = Path::new(path);
    match base {
        Some(base) if p.is_relative() => base.join(p),
        _ => p.to_path_buf(),
    }
}

/// How to store `file` in a project that lives in `base`: relative (with `/`) when the file is
/// in that folder or below it, so a show folder can be moved or copied whole; otherwise as given.
pub fn store_media(base: Option<&Path>, file: &Path) -> String {
    let relative = base.filter(|_| file.is_absolute()).and_then(|b| file.strip_prefix(b).ok());
    match relative {
        Some(rel) if rel.components().all(|c| matches!(c, Component::Normal(_))) => {
            rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
        }
        _ => file.to_string_lossy().into_owned(),
    }
}
