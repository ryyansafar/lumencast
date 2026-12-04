//! What a surface shows (a pattern, an image file, a camera or a trompe-l'œil scene) and how it
//! reacts to movement, plus helpers for image paths stored in project files.

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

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
}

fn default_mirror() -> bool {
    true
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
        }
    }

    pub fn camera() -> SourceKind {
        SourceKind::Camera { device: None, mirror: default_mirror() }
    }

    /// A scene with the default depth, punch and light.
    pub fn scene(preset: ScenePreset) -> SourceKind {
        SourceKind::Scene { preset, depth: DEFAULT_DEPTH, punch: DEFAULT_PUNCH, light: DEFAULT_LIGHT }
    }

    /// True for sources whose animation speed and size React to movement can change.
    pub fn animated(&self) -> bool {
        matches!(self, SourceKind::Pattern | SourceKind::Scene { .. })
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

/// "React to movement": the more the camera sees moving, the stronger the chosen parameter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct React {
    pub target: ReactTarget,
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
        Self { target: ReactTarget::Brightness, sensitivity: 0.5, rest: 0.2, device: None }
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
