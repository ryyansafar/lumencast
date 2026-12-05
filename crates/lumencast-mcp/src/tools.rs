//! Tool parameters (with JSON schemas for the agent) and their translation into lines of the
//! lumencast command language. Everything here is pure, so it is unit tested directly; both
//! backends (live and offline) run the resulting lines the same way.

use lumencast_core::command::strip_quotes;
use lumencast_core::command::MAX_POINTS;
use lumencast_core::project::{MAX_OUTPUT_SIZE, MIN_OUTPUT_SIZE};
use lumencast_core::scene::{
    DEPTH_RANGE, DISTANCE_RANGE, HEIGHT_RANGE, LIGHT_RANGE, OFFSET_RANGE, PUNCH_RANGE, WALL_RANGE,
};
use lumencast_core::source::check_image_path;
use lumencast_core::surface::{check_range, COORD_MAX, COORD_MIN, SCALE_MAX, SCALE_MIN, SPEED_MAX, SPEED_MIN};
use lumencast_core::{Pattern, ScenePreset};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;

/// Longest surface name accepted from an agent.
pub const MAX_NAME: usize = 64;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProjectorId {
    /// Projector id, as shown by `list` or `get_project` (projectors[].id). Projectors are
    /// numbered 1, 2, ... (P1, P2 in the editor), separately from surfaces.
    pub id: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SurfaceId {
    /// Surface id, as shown by `list` or `get_project` (projectors[].surfaces[].id). Surfaces
    /// are numbered 1, 2, ... (S1, S2 in the editor), separately from projectors.
    pub id: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum OutputKind {
    /// A normal window on this computer showing exactly what the projector would show.
    Virtual,
    /// No window: the projector only shines into the 3D practice room.
    Room,
    /// Fullscreen on a connected display (the real projector); needs `display_name`.
    Display,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetOutput {
    /// Projector id.
    pub projector: u32,
    /// Where the projector's image goes: "virtual", "room" or "display".
    pub target: OutputKind,
    /// Exact display name from `list_displays`; required when target is "display". A display
    /// that is not connected is accepted (the reply warns; the projector shows in a virtual
    /// window until it is plugged in).
    #[serde(default)]
    pub display_name: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetResolution {
    /// Projector id.
    pub projector: u32,
    /// Image width in pixels, 64..8192 (use the projector's native resolution, e.g. 1920).
    pub width: u32,
    /// Image height in pixels, 64..8192 (e.g. 1080).
    pub height: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Blackout {
    /// true = show black (projector stays on), false = show the surfaces again.
    pub on: bool,
    /// Only this projector; omit to black out every projector.
    #[serde(default)]
    pub projector: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum SurfaceKind {
    /// Four corners (top-left, top-right, bottom-right, bottom-left); the content is warped
    /// in perspective to fit, ideal for flat rectangles seen at an angle (windows, doors, panels).
    #[default]
    Quad,
    /// Any outline with 3 or more points; the content fills the shape's bounding box.
    Polygon,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AddSurface {
    /// Projector id the surface belongs to.
    pub projector: u32,
    /// Optional label, e.g. "Left window" (max 64 characters, must not start with a number).
    #[serde(default)]
    pub name: Option<String>,
    /// "quad" (default) or "polygon".
    #[serde(default)]
    pub kind: SurfaceKind,
    /// Outline as [[x, y], ...] in projector image coordinates: 0..1 across the image, (0,0) is
    /// the top-left and (1,1) the bottom-right corner (-0.5..1.5 allowed to bleed off the edge).
    /// Quad: exactly 4 points in TL, TR, BR, BL order, or omit for a centred rectangle
    /// (0.1..0.9). Polygon: 3 to 256 points in drawing order.
    #[serde(default)]
    pub points: Option<Vec<[f32; 2]>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetPoints {
    /// Surface id.
    pub surface: u32,
    /// New outline as [[x, y], ...], 0..1 of the projector image, (0,0) top-left. A quad needs
    /// exactly 4 points (TL, TR, BR, BL); a polygon 3 to 256. An outline with almost no area is
    /// refused; one that crosses itself is kept with a warning.
    pub points: Vec<[f32; 2]>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetMask {
    /// Surface id.
    pub surface: u32,
    /// true: the surface becomes a mask (pure black over every surface of its projector);
    /// false: a normal surface again. Omit to leave it as it is.
    #[serde(default)]
    pub mask: Option<bool>,
    /// Soft edge width in projector pixels, 0..100 (0: a hard edge).
    #[serde(default)]
    pub feather: Option<f32>,
    /// Moves the mask's edge out (positive, more black) or in (negative), -50..50 projector pixels.
    #[serde(default)]
    pub grow: Option<f32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MoveSurface {
    /// Surface id.
    pub surface: u32,
    /// Horizontal shift as a fraction of the image width (-2..2); positive moves right.
    pub dx: f32,
    /// Vertical shift as a fraction of the image height (-2..2); positive moves down.
    pub dy: f32,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct SetLook {
    /// Surface id.
    pub surface: u32,
    /// Content pattern: testcard, solid, plasma, rings, stripes, pulse or grid.
    #[serde(default)]
    pub pattern: Option<String>,
    /// Primary colour [r, g, b], each 0..1 (e.g. blue = [0, 0.3, 1]).
    #[serde(default)]
    pub color: Option<[f32; 3]>,
    /// Secondary colour [r, g, b], each 0..1 (used by plasma, rings, stripes, grid).
    #[serde(default)]
    pub color_b: Option<[f32; 3]>,
    /// Animation speed, 0..10 (0 = frozen, 1 = normal).
    #[serde(default)]
    pub speed: Option<f32>,
    /// Pattern size, 0.05..10 (1 = normal, bigger = larger features).
    #[serde(default)]
    pub scale: Option<f32>,
    /// Opacity, 0..1 (0 = invisible, 1 = fully opaque).
    #[serde(default)]
    pub opacity: Option<f32>,
    /// Show (true) or hide (false) the surface.
    #[serde(default)]
    pub enabled: Option<bool>,
    /// Lock (true) so mouse drags in the editor cannot move it, or unlock (false).
    #[serde(default)]
    pub locked: Option<bool>,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum SelectMode {
    /// Every surface of the projector being edited.
    All,
    /// Nothing.
    None,
    /// Every surface of that projector that is not selected now.
    Invert,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SelectSurfaces {
    /// Surface ids to select (on one projector; the last one becomes the primary shown in the
    /// Look section). Ignored when `mode` is given.
    #[serde(default)]
    pub surfaces: Vec<u32>,
    /// "all", "none" or "invert" instead of a list of ids.
    #[serde(default)]
    pub mode: Option<SelectMode>,
}

pub fn select_surfaces(p: &SelectSurfaces) -> Result<String, String> {
    match p.mode {
        Some(SelectMode::All) => Ok("select all".into()),
        Some(SelectMode::None) => Ok("select none".into()),
        Some(SelectMode::Invert) => Ok("select invert".into()),
        None if p.surfaces.is_empty() => Err("give `surfaces` (ids) or `mode` (all, none or invert)".into()),
        None => Ok(format!("select {}", p.surfaces.iter().map(u32::to_string).collect::<Vec<_>>().join(" "))),
    }
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum SourceChoice {
    /// The surface's built-in pattern (choose which with set_look).
    Pattern,
    /// A PNG or JPEG file; needs `path`.
    Image,
    /// A live camera picture.
    Camera,
    /// A trompe-l'oeil scene drawn for the viewer set with set_viewer; choose it with `preset`.
    Scene,
    /// An MP4 or MOV movie, looping; needs `path`.
    Video,
    /// The silhouettes of the people a camera sees, in colour (`preset` picks the style).
    Silhouette,
    /// A soft light on every person.
    #[serde(rename = "follow-spot")]
    FollowSpot,
    /// Prints where people walk.
    Footsteps,
    /// Hands near the wall paint strokes.
    Drawing,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetSource {
    /// Surface id.
    pub surface: u32,
    /// "pattern", "image" (needs `path`), "camera" or "scene" (`preset` chooses the scene; without
    /// it the scene already shown keeps going and only depth, contrast and light change).
    pub kind: SourceChoice,
    /// For "image": a PNG or JPEG file, absolute or relative to the project file's folder.
    #[serde(default)]
    pub path: Option<String>,
    /// For "camera": the camera's name; omit for the first camera found.
    #[serde(default)]
    pub camera: Option<String>,
    /// For "camera": flip the picture left to right like a mirror (on for a new camera source).
    #[serde(default)]
    pub mirror: Option<bool>,
    /// For "scene": "window" (a window into space), "tunnel" (a hole into a deep tunnel),
    /// "cubes" (cubes floating in front of the wall), "room" (a grid room behind the wall) or
    /// "bricks" (bricks breaking out of the wall).
    #[serde(default)]
    pub preset: Option<String>,
    /// For "scene": 0..1, how deep (or how far out of the wall) the illusion goes.
    #[serde(default)]
    pub depth: Option<f32>,
    /// For "scene": 0..1, extra brightness and contrast for cheap projectors (`punch` is its old
    /// name and still works).
    #[serde(default, alias = "punch")]
    pub contrast: Option<f32>,
    /// For "scene": 0..360, the direction the light comes from in degrees (0 right, 90 above).
    #[serde(default)]
    pub light: Option<f32>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct SetViewer {
    /// Surface id.
    pub surface: u32,
    /// Metres from the wall to the viewer's eyes, 0.3..30.
    pub distance: f32,
    /// Metres from the surface's bottom edge up to the eyes, -10..10 (about 1.3 for a surface
    /// whose bottom edge is 30 cm above the floor).
    pub height: f32,
    /// Metres right of the surface's centre (negative: left), -30..30. Default 0.
    #[serde(default)]
    pub offset: Option<f32>,
    /// The surface's real width in metres, 0.1..50 (give width and wall_height together).
    #[serde(default)]
    pub width: Option<f32>,
    /// The surface's real height in metres, 0.1..50.
    #[serde(default)]
    pub wall_height: Option<f32>,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ReactChoice {
    /// Any source: brighter with more movement.
    Brightness,
    /// Patterns only: faster with more movement.
    Speed,
    /// Patterns only: the pattern's size value grows with more movement.
    Size,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetReact {
    /// Surface id.
    pub surface: u32,
    /// true = movement seen by the camera drives the surface, false = off.
    pub on: bool,
    /// What movement changes: "brightness" (default), "speed" or "size" (patterns only).
    #[serde(default)]
    pub target: Option<ReactChoice>,
    /// 0..1: how little movement gives the full effect (0.5, the default, suits a waving hand).
    #[serde(default)]
    pub sensitivity: Option<f32>,
    /// 0..1: the level when nothing moves, as a fraction of the full value (default 0.2).
    #[serde(default)]
    pub rest: Option<f32>,
    /// The camera that watches a pattern surface (a camera surface uses its own camera); omit
    /// for the first camera found.
    #[serde(default)]
    pub camera: Option<String>,
}

/// A projector id or the word "room".
#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(untagged)]
pub enum Target {
    Id(u32),
    Name(String),
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RenderSnapshot {
    /// A projector id (e.g. 1) to see exactly what that projector outputs, or "room" to see the
    /// 3D practice room with every projector shining into it.
    pub target: Target,
    /// true to keep the editor's projector guides (outline, points, crosshair) in the picture;
    /// live editor only. Default false: the picture shows just the content.
    #[serde(default)]
    pub guides: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetGuides {
    /// true = while editing, the projectors show the selected surface's outline, its points and
    /// a crosshair through the point being moved; false = only the content.
    pub on: bool,
}

pub fn set_guides(p: &SetGuides) -> String {
    format!("guides {}", if p.on { "on" } else { "off" })
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CueJump {
    /// The cue number, as `list_cues` shows it, e.g. 2 or 2.5.
    pub number: f32,
}

/// The `cue <number>` line for `cue_jump`, with the number checked.
pub fn cue_jump(p: &CueJump) -> Result<String, String> {
    let n = lumencast_core::cue::parse_number(&p.number.to_string())?;
    Ok(format!("cue {}", lumencast_core::cue::format_number(n)))
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RunCommand {
    /// One line of the lumencast command language, e.g. "pattern 2 plasma" (see `help`).
    pub line: String,
}

/// Where a snapshot comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shot {
    Projector(u32),
    Room,
}

pub fn shot(t: &Target) -> Result<Shot, String> {
    match t {
        Target::Id(id) => Ok(Shot::Projector(*id)),
        Target::Name(s) if s.trim().eq_ignore_ascii_case("room") => Ok(Shot::Room),
        Target::Name(s) => s
            .trim()
            .parse()
            .map(Shot::Projector)
            .map_err(|_| format!("target must be a projector id (e.g. 1) or \"room\", got \"{s}\"")),
    }
}

fn check_text(what: &str, s: &str, max: usize) -> Result<(), String> {
    if s.chars().any(|c| c.is_control() || c == ';') {
        return Err(format!("{what} must be plain text on one line without ';'"));
    }
    if s.chars().count() > max {
        return Err(format!("{what} is too long (max {max} characters)"));
    }
    Ok(())
}

fn check_name(name: &str) -> Result<String, String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    check_text("name", &name, MAX_NAME)?;
    if name.split(' ').next().is_some_and(|w| w.parse::<f32>().is_ok_and(f32::is_finite)) {
        return Err(format!("name must not start with a number (got \"{name}\"); try e.g. \"Window {name}\""));
    }
    Ok(name)
}

fn check_points(kind: SurfaceKind, pts: &[[f32; 2]]) -> Result<String, String> {
    match kind {
        SurfaceKind::Quad if pts.len() != 4 => {
            return Err(format!("a quad needs exactly 4 points (TL, TR, BR, BL), got {}", pts.len()))
        }
        SurfaceKind::Polygon if pts.len() < 3 => {
            return Err(format!("a polygon needs at least 3 points, got {}", pts.len()))
        }
        _ if pts.len() > MAX_POINTS => return Err(format!("at most {MAX_POINTS} points are allowed")),
        _ => {}
    }
    let mut out = Vec::with_capacity(pts.len());
    for (i, [x, y]) in pts.iter().enumerate() {
        check_range(&format!("point {i} x"), *x, COORD_MIN, COORD_MAX)?;
        check_range(&format!("point {i} y"), *y, COORD_MIN, COORD_MAX)?;
        out.push(format!("{x} {y}"));
    }
    // A collapsed outline would show nothing: refused here with the reason. A folded one goes
    // through and the reply carries the host's warning.
    let shape = lumencast_core::Shape::Polygon { points: pts.iter().map(|[x, y]| glam::Vec2::new(*x, *y)).collect() };
    if shape.problem() == Some(lumencast_core::ShapeProblem::Collapsed) {
        return Err(format!("{}; spread the points out", lumencast_core::ShapeProblem::Collapsed.describe()));
    }
    Ok(out.join(" "))
}

fn check_rgb(what: &str, c: [f32; 3]) -> Result<String, String> {
    for v in c {
        check_range(what, v, 0.0, 1.0)?;
    }
    Ok(format!("{} {} {}", c[0], c[1], c[2]))
}

/// Joins several command lines into one protocol line (`batch` when there is more than one).
pub fn batch(lines: Vec<String>) -> String {
    if lines.len() == 1 {
        lines.into_iter().next().unwrap_or_default()
    } else {
        format!("batch {}", lines.join(" ; "))
    }
}

pub fn set_output(p: &SetOutput) -> Result<String, String> {
    Ok(match p.target {
        OutputKind::Virtual => format!("output {} virtual", p.projector),
        OutputKind::Room => format!("output {} room", p.projector),
        OutputKind::Display => {
            let name = p.display_name.as_deref().map(strip_quotes).unwrap_or_default();
            if name.is_empty() {
                return Err("display_name is required when target is \"display\" (see list_displays)".into());
            }
            check_text("display_name", name, 256)?;
            format!("output {} display {name}", p.projector)
        }
    })
}

pub fn set_resolution(p: &SetResolution) -> Result<String, String> {
    let ok = |v: u32| (MIN_OUTPUT_SIZE..=MAX_OUTPUT_SIZE).contains(&v);
    if !ok(p.width) || !ok(p.height) {
        return Err(format!(
            "width and height must be between {MIN_OUTPUT_SIZE} and {MAX_OUTPUT_SIZE} pixels, got {}x{}",
            p.width, p.height
        ));
    }
    Ok(format!("resolution {} {} {}", p.projector, p.width, p.height))
}

pub fn blackout(p: &Blackout) -> String {
    let on = if p.on { "on" } else { "off" };
    match p.projector {
        Some(id) => format!("blackout {on} {id}"),
        None => format!("blackout {on}"),
    }
}

pub fn add_surface(p: &AddSurface) -> Result<String, String> {
    let kind = match p.kind {
        SurfaceKind::Quad => "quad",
        SurfaceKind::Polygon => "polygon",
    };
    let mut line = format!("add-surface {} {kind}", p.projector);
    match &p.points {
        Some(pts) => line = format!("{line} {}", check_points(p.kind, pts)?),
        None if p.kind == SurfaceKind::Polygon => {
            return Err("a polygon needs `points` (3 or more [x, y] pairs)".into());
        }
        None => {}
    }
    if let Some(name) = p.name.as_deref().map(check_name).transpose()?.filter(|n| !n.is_empty()) {
        line = format!("{line} {name}");
    }
    Ok(line)
}

/// Quads must keep exactly 4 points; the host reports an error if the count does not fit.
pub fn set_points(p: &SetPoints) -> Result<String, String> {
    let kind = if p.points.len() == 4 { SurfaceKind::Quad } else { SurfaceKind::Polygon };
    Ok(format!("points {} {}", p.surface, check_points(kind, &p.points)?))
}

pub fn set_mask(p: &SetMask) -> Result<String, String> {
    use lumencast_core::surface::{FEATHER_RANGE, GROW_RANGE};
    let id = p.surface;
    let mut lines = Vec::new();
    if let Some(on) = p.mask {
        lines.push(format!("role {id} {}", if on { "mask" } else { "normal" }));
    }
    if let Some(v) = p.feather {
        lines.push(format!("mask {id} feather {}", check_range("feather", v, FEATHER_RANGE.0, FEATHER_RANGE.1)?));
    }
    if let Some(v) = p.grow {
        lines.push(format!("mask {id} grow {}", check_range("grow", v, GROW_RANGE.0, GROW_RANGE.1)?));
    }
    if lines.is_empty() {
        return Err("pass at least one of `mask`, `feather` or `grow`".into());
    }
    Ok(batch(lines))
}

pub fn move_surface(p: &MoveSurface) -> Result<String, String> {
    check_range("dx", p.dx, -2.0, 2.0)?;
    check_range("dy", p.dy, -2.0, 2.0)?;
    Ok(format!("move {} {} {}", p.surface, p.dx, p.dy))
}

pub fn set_look(p: &SetLook) -> Result<String, String> {
    let id = p.surface;
    let mut lines = Vec::new();
    if let Some(name) = &p.pattern {
        let pattern = Pattern::parse(name).ok_or_else(|| {
            format!("unknown pattern \"{name}\"; choose one of: testcard, solid, plasma, rings, stripes, pulse, grid")
        })?;
        lines.push(format!("pattern {id} {}", format!("{pattern:?}").to_ascii_lowercase()));
    }
    if let Some(c) = p.color {
        lines.push(format!("color {id} {}", check_rgb("color", c)?));
    }
    if let Some(c) = p.color_b {
        lines.push(format!("color2 {id} {}", check_rgb("color_b", c)?));
    }
    if let Some(v) = p.speed {
        lines.push(format!("speed {id} {}", check_range("speed", v, SPEED_MIN, SPEED_MAX)?));
    }
    if let Some(v) = p.scale {
        lines.push(format!("scale {id} {}", check_range("scale", v, SCALE_MIN, SCALE_MAX)?));
    }
    if let Some(v) = p.opacity {
        lines.push(format!("opacity {id} {}", check_range("opacity", v, 0.0, 1.0)?));
    }
    if let Some(on) = p.enabled {
        lines.push(format!("{} {id}", if on { "show" } else { "hide" }));
    }
    if let Some(on) = p.locked {
        lines.push(format!("lock {id} {}", if on { "on" } else { "off" }));
    }
    if lines.is_empty() {
        return Err(
            "set_look needs at least one of: pattern, color, color_b, speed, scale, opacity, enabled, locked".into()
        );
    }
    Ok(batch(lines))
}

/// A camera name from an agent: plain text, quotes removed.
fn camera_name(name: &str) -> Result<&str, String> {
    let name = strip_quotes(name);
    check_text("camera", name, 256)?;
    Ok(name)
}

pub fn set_source(p: &SetSource) -> Result<String, String> {
    let id = p.surface;
    if !matches!(p.kind, SourceChoice::Image | SourceChoice::Video) && p.path.is_some() {
        return Err("`path` is only used with kind \"image\" or \"video\"".into());
    }
    if p.kind != SourceChoice::Camera && (p.camera.is_some() || p.mirror.is_some()) {
        return Err("`camera` and `mirror` are only used with kind \"camera\"".into());
    }
    let tuning = p.preset.is_some() || p.depth.is_some() || p.contrast.is_some() || p.light.is_some();
    let silhouette_style =
        p.kind == SourceChoice::Silhouette && p.depth.is_none() && p.contrast.is_none() && p.light.is_none();
    if p.kind != SourceChoice::Scene && tuning && !silhouette_style {
        return Err("`preset`, `depth`, `contrast` and `light` are only used with kind \"scene\" (and `preset` with \"silhouette\")".into());
    }
    let mut lines = Vec::new();
    match p.kind {
        SourceChoice::Pattern => lines.push(format!("source {id} pattern")),
        SourceChoice::Image => {
            let path = p.path.as_deref().map(strip_quotes).unwrap_or_default();
            check_text("path", path, 1024)?;
            check_image_path(path)?;
            lines.push(format!("source {id} image {path}"));
        }
        SourceChoice::Camera => {
            let name = p.camera.as_deref().map(camera_name).transpose()?.unwrap_or_default();
            lines.push(format!("source {id} camera {name}").trim_end().to_string());
            if let Some(on) = p.mirror {
                lines.push(format!("mirror {id} {}", if on { "on" } else { "off" }));
            }
        }
        SourceChoice::Video => {
            let path = p.path.as_deref().map(strip_quotes).unwrap_or_default();
            check_text("path", path, 1024)?;
            lumencast_core::effects::check_video_path(path)?;
            lines.push(format!("source {id} video {path}"));
        }
        SourceChoice::Silhouette => {
            let style = p.preset.as_deref().unwrap_or("liquid");
            let style = lumencast_core::effects::SilhouetteStyle::parse(style).ok_or_else(|| {
                format!(
                    "unknown silhouette style \"{style}\"; choose liquid, echoes, neon, ripples, reveal or particles"
                )
            })?;
            lines.push(format!("source {id} silhouette {}", style.key()));
        }
        SourceChoice::FollowSpot => lines.push(format!("source {id} follow-spot")),
        SourceChoice::Footsteps => lines.push(format!("source {id} footsteps")),
        SourceChoice::Drawing => lines.push(format!("source {id} drawing")),
        SourceChoice::Scene => {
            if !tuning {
                return Err(format!("kind \"scene\" needs `preset`: {}", preset_list()));
            }
            if let Some(name) = &p.preset {
                let preset = ScenePreset::parse(name)
                    .ok_or_else(|| format!("unknown preset \"{name}\"; choose one of: {}", preset_list()))?;
                lines.push(format!("source {id} scene {}", preset.key()));
            }
            for (what, value, (lo, hi)) in [
                ("depth", p.depth, DEPTH_RANGE),
                ("contrast", p.contrast, PUNCH_RANGE),
                ("light", p.light, LIGHT_RANGE),
            ] {
                if let Some(v) = value {
                    lines.push(format!("scene {id} {what} {}", check_range(what, v, lo, hi)?));
                }
            }
        }
    }
    Ok(batch(lines))
}

fn preset_list() -> String {
    ScenePreset::ALL.iter().map(|p| p.key()).collect::<Vec<_>>().join(", ")
}

/// Where the viewer stands (and optionally the surface's real size), for Scene sources.
pub fn set_viewer(p: &SetViewer) -> Result<String, String> {
    let id = p.surface;
    let distance = check_range("distance", p.distance, DISTANCE_RANGE.0, DISTANCE_RANGE.1)?;
    let height = check_range("height", p.height, HEIGHT_RANGE.0, HEIGHT_RANGE.1)?;
    let offset = check_range("offset", p.offset.unwrap_or(0.0), OFFSET_RANGE.0, OFFSET_RANGE.1)?;
    let mut lines = vec![format!("viewer {id} {distance} {height} {offset}")];
    match (p.width, p.wall_height) {
        (Some(w), Some(h)) => {
            let w = check_range("width", w, WALL_RANGE.0, WALL_RANGE.1)?;
            let h = check_range("wall_height", h, WALL_RANGE.0, WALL_RANGE.1)?;
            lines.push(format!("size {id} {w} {h}"));
        }
        (None, None) => {}
        _ => return Err("give `width` and `wall_height` together (the surface's real size in metres)".into()),
    }
    Ok(batch(lines))
}

pub fn set_react(p: &SetReact) -> Result<String, String> {
    let id = p.surface;
    if !p.on {
        return Ok(format!("react {id} off"));
    }
    let target = match p.target {
        Some(ReactChoice::Brightness) => " brightness",
        Some(ReactChoice::Speed) => " speed",
        Some(ReactChoice::Size) => " size",
        None => "",
    };
    let mut lines = vec![format!("react {id} on{target}")];
    if let Some(v) = p.sensitivity {
        lines.push(format!("sensitivity {id} {}", check_range("sensitivity", v, 0.0, 1.0)?));
    }
    if let Some(v) = p.rest {
        lines.push(format!("rest {id} {}", check_range("rest", v, 0.0, 1.0)?));
    }
    if let Some(name) = p.camera.as_deref().map(camera_name).transpose()? {
        lines.push(format!("react-camera {id} {}", if name.is_empty() { "default" } else { name }));
    }
    Ok(batch(lines))
}

/// Checks a raw command line from `run_command`.
pub fn run_command(p: &RunCommand) -> Result<String, String> {
    let line = p.line.trim();
    if line.is_empty() {
        return Err("line is empty; try \"help\"".into());
    }
    if line.contains(['\n', '\r']) || line.len() > lumencast_control::server::MAX_LINE {
        return Err("line must be a single line of at most 4096 bytes".into());
    }
    let verb = line.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    if ["quit", "exit"].contains(&verb.as_str()) {
        return Err("stopping the player is not allowed from an agent; ask the user to close it".into());
    }
    Ok(line.to_string())
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
pub struct SetEvents {
    /// true: send people events to music software; false: stop.
    #[serde(default)]
    pub enabled: Option<bool>,
    /// OSC host (together with `osc_port`; default target is 127.0.0.1:9000).
    #[serde(default)]
    pub osc_host: Option<String>,
    /// OSC UDP port, 1..65535 (together with `osc_host`).
    #[serde(default)]
    pub osc_port: Option<u16>,
    /// MIDI output: "off", "virtual" (the Lumencast virtual port on macOS) or an output port's exact name.
    #[serde(default)]
    pub midi: Option<String>,
    /// MIDI channel, 1..16.
    #[serde(default)]
    pub midi_channel: Option<u8>,
}

pub fn set_events(p: &SetEvents) -> Result<String, String> {
    let mut lines = Vec::new();
    if let Some(on) = p.enabled {
        lines.push(format!("events {}", if on { "on" } else { "off" }));
    }
    match (&p.osc_host, p.osc_port) {
        (Some(host), Some(port)) if port > 0 => {
            let host = strip_quotes(host);
            check_text("OSC host", host, 256)?;
            lines.push(format!("events osc {host} {port}"));
        }
        (None, None) => {}
        _ => return Err("give `osc_host` and `osc_port` together (port 1..65535)".into()),
    }
    if let Some(midi) = &p.midi {
        let midi = strip_quotes(midi);
        check_text("MIDI port", midi, 256)?;
        lines.push(format!("events midi {midi}"));
    }
    if let Some(channel) = p.midi_channel {
        if !(1..=16).contains(&channel) {
            return Err("midi_channel must be 1..16".into());
        }
        lines.push(format!("events channel {channel}"));
    }
    if lines.is_empty() {
        return Err("set_events needs at least one of: enabled, osc_host+osc_port, midi".into());
    }
    Ok(batch(lines))
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ZoneKind {
    /// Room metres on the floor: x along the main wall, z out of it.
    Floor,
    /// A rectangle in a projector image, 0..1; needs `projector`.
    Projector,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AddZone {
    /// Zone name (letters, spaces and digits are fine).
    pub name: String,
    /// "floor" or "projector".
    pub kind: ZoneKind,
    /// Projector id for kind "projector".
    #[serde(default)]
    pub projector: Option<u32>,
    /// [x0, z0, x1, z1] floor metres, or [x0, y0, x1, y1] in the projector image.
    pub rect: [f32; 4],
}

pub fn add_zone(p: &AddZone) -> Result<String, String> {
    let name = strip_quotes(&p.name);
    check_text("zone name", name, MAX_NAME)?;
    if name.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return Err("a zone name must not start with a number".into());
    }
    let [a, b, c, d] = p.rect;
    if ![a, b, c, d].iter().all(|v| v.is_finite()) {
        return Err("zone corners must be numbers".into());
    }
    match p.kind {
        ZoneKind::Floor => {
            if !(-50.0..=50.0).contains(&a)
                || !(-50.0..=50.0).contains(&b)
                || !(-50.0..=50.0).contains(&c)
                || !(-50.0..=50.0).contains(&d)
            {
                return Err("floor zone corners must be between -50 and 50 metres".into());
            }
            Ok(format!("zone add {name} floor {a} {b} {c} {d}"))
        }
        ZoneKind::Projector => {
            let projector = p.projector.ok_or("kind \"projector\" needs `projector`")?;
            for v in [a, b, c, d] {
                if !(0.0..=1.0).contains(&v) {
                    return Err("projector zone corners must be 0..1".into());
                }
            }
            Ok(format!("zone add {name} projector {projector} {a} {b} {c} {d}"))
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RemoveZone {
    /// The zone's exact name.
    pub name: String,
}

pub fn remove_zone(p: &RemoveZone) -> Result<String, String> {
    let name = strip_quotes(&p.name);
    check_text("zone name", name, MAX_NAME)?;
    Ok(format!("zone remove {name}"))
}

/// Reads the id from replies such as "added surface 7".
pub fn reply_id(reply: &str) -> Option<u32> {
    reply.lines().last()?.rsplit(' ').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumencast_core::{Command, Project, Shape};

    /// Every generated line must be understood by the real parser and apply cleanly.
    fn applies(line: &str, p: &mut Project) -> String {
        let cmd = lumencast_control::HostCommand::parse(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        let lumencast_control::HostCommand::Core(cmds) = cmd else { panic!("{line} is not a core command") };
        lumencast_control::host::apply(p, &cmds).unwrap_or_else(|e| panic!("{line}: {e}"))
    }

    #[test]
    fn cue_jump_checks_the_number() {
        assert_eq!(cue_jump(&CueJump { number: 2.5 }).unwrap(), "cue 2.5");
        assert_eq!(cue_jump(&CueJump { number: 3.0 }).unwrap(), "cue 3");
        assert!(cue_jump(&CueJump { number: -1.0 }).unwrap_err().contains("cue numbers"));
        assert!(cue_jump(&CueJump { number: f32::NAN }).is_err());
    }

    #[test]
    fn add_surface_maps_to_add_surface_command() {
        let mut p = Project::default();
        let pid = p.projectors[0].id;
        let quad =
            AddSurface { projector: pid, name: Some("  Left   window ".into()), kind: SurfaceKind::Quad, points: None };
        assert_eq!(add_surface(&quad).unwrap(), format!("add-surface {pid} quad Left window"));
        let id = reply_id(&applies(&add_surface(&quad).unwrap(), &mut p)).unwrap();
        assert_eq!(p.surface(id).unwrap().name, "Left window");

        let poly = AddSurface {
            projector: pid,
            name: None,
            kind: SurfaceKind::Polygon,
            points: Some(vec![[0.1, 0.1], [0.4, 0.1], [0.25, 0.5]]),
        };
        assert_eq!(add_surface(&poly).unwrap(), format!("add-surface {pid} polygon 0.1 0.1 0.4 0.1 0.25 0.5"));
        let id = reply_id(&applies(&add_surface(&poly).unwrap(), &mut p)).unwrap();
        assert!(matches!(p.surface(id).unwrap().shape, Shape::Polygon { ref points } if points.len() == 3));
    }

    #[test]
    fn set_mask_makes_a_mask_with_a_soft_grown_edge() {
        let p = SetMask { surface: 2, mask: Some(true), feather: Some(12.0), grow: Some(-4.0) };
        assert_eq!(set_mask(&p).unwrap(), "batch role 2 mask ; mask 2 feather 12 ; mask 2 grow -4");
        let mut project = Project::default();
        let one = SetMask { surface: 1, mask: Some(true), feather: Some(30.0), grow: None };
        applies(&set_mask(&one).unwrap(), &mut project);
        let s = project.surface(1).unwrap();
        assert!(s.is_mask() && s.mask_edge.feather == 30.0);
        assert!(set_mask(&SetMask { surface: 1, mask: None, feather: Some(200.0), grow: None }).is_err());
        assert!(set_mask(&SetMask { surface: 1, mask: None, feather: None, grow: None }).is_err());
    }

    #[test]
    fn collapsed_outlines_are_refused_and_folded_ones_warn() {
        let zero = AddSurface { projector: 1, name: None, kind: SurfaceKind::Quad, points: Some(vec![[0.2, 0.2]; 4]) };
        assert!(add_surface(&zero).unwrap_err().contains("almost no area"));
        let line = SetPoints { surface: 1, points: vec![[0.1, 0.5], [0.5, 0.5], [0.9, 0.5]] };
        assert!(set_points(&line).unwrap_err().contains("almost no area"));
        let bow = SetPoints { surface: 1, points: vec![[0.1, 0.1], [0.4, 0.4], [0.4, 0.1], [0.1, 0.4]] };
        let mut p = Project::default();
        let reply = applies(&set_points(&bow).unwrap(), &mut p);
        assert!(reply.contains("warning: the outline crosses itself"), "{reply}");
    }

    #[test]
    fn add_surface_rejects_bad_input() {
        let base = || AddSurface { projector: 1, name: None, kind: SurfaceKind::Quad, points: None };
        let err = |p: AddSurface| add_surface(&p).unwrap_err();
        assert!(err(AddSurface { points: Some(vec![[0.0, 0.0]; 3]), ..base() }).contains("exactly 4"));
        assert!(err(AddSurface { kind: SurfaceKind::Polygon, ..base() }).contains("needs `points`"));
        assert!(err(AddSurface { kind: SurfaceKind::Polygon, points: Some(vec![[0.0, 0.0]; 2]), ..base() })
            .contains("at least 3"));
        assert!(err(AddSurface { points: Some(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [9.0, 1.0]]), ..base() })
            .contains("point 3 x"));
        assert!(err(AddSurface { points: Some(vec![[f32::NAN, 0.0]; 4]), ..base() }).contains("between"));
        assert!(err(AddSurface { name: Some("3 windows".into()), ..base() }).contains("must not start with a number"));
        assert!(err(AddSurface { name: Some("a;b".into()), ..base() }).contains("without ';'"));
        assert!(err(AddSurface { name: Some("x".repeat(65)), ..base() }).contains("too long"));
        assert!(err(AddSurface {
            kind: SurfaceKind::Polygon,
            points: Some(vec![[0.0, 0.0]; MAX_POINTS + 1]),
            ..base()
        })
        .contains("at most"));
    }

    #[test]
    fn set_look_becomes_one_batch() {
        let mut p = Project::default();
        let id = p.projectors[0].surfaces[0].id;
        let look = SetLook {
            surface: id,
            pattern: Some("Pulse".into()),
            color: Some([0.0, 0.3, 1.0]),
            color_b: Some([1.0, 1.0, 1.0]),
            speed: Some(2.0),
            scale: Some(0.5),
            opacity: Some(0.8),
            enabled: Some(true),
            locked: Some(true),
        };
        let line = set_look(&look).unwrap();
        assert!(line.starts_with(&format!("batch pattern {id} pulse ; color {id} 0 0.3 1 ;")), "{line}");
        applies(&line, &mut p);
        let s = p.surface(id).unwrap();
        assert_eq!(s.source.pattern, Pattern::Pulse);
        assert_eq!(s.source.color_a, [0.0, 0.3, 1.0]);
        assert_eq!(s.source.color_b, [1.0, 1.0, 1.0]);
        assert_eq!((s.source.speed, s.source.scale, s.opacity, s.enabled, s.locked), (2.0, 0.5, 0.8, true, true));

        let single = SetLook { surface: id, enabled: Some(false), ..Default::default() };
        assert_eq!(set_look(&single).unwrap(), format!("hide {id}"));
        assert!(set_look(&SetLook { surface: id, ..Default::default() }).unwrap_err().contains("at least one"));
        assert!(set_look(&SetLook { surface: id, pattern: Some("lava".into()), ..Default::default() })
            .unwrap_err()
            .contains("plasma"));
        assert!(set_look(&SetLook { surface: id, color: Some([0.0, 2.0, 0.0]), ..Default::default() })
            .unwrap_err()
            .contains("color"));
        assert!(set_look(&SetLook { surface: id, opacity: Some(-1.0), ..Default::default() }).is_err());
        assert!(set_look(&SetLook { surface: id, speed: Some(11.0), ..Default::default() }).is_err());
        assert!(set_look(&SetLook { surface: id, scale: Some(0.0), ..Default::default() })
            .unwrap_err()
            .contains("between 0.05 and 10"));
        assert!(set_look(&SetLook { surface: id, scale: Some(0.05), ..Default::default() }).is_ok());
    }

    #[test]
    fn projector_tools_map_to_commands() {
        let mut p = Project::default();
        let pid = p.projectors[0].id;
        let out = SetOutput { projector: pid, target: OutputKind::Display, display_name: Some("Epson".into()) };
        assert_eq!(set_output(&out).unwrap(), format!("output {pid} display Epson"));
        applies(&set_output(&out).unwrap(), &mut p);
        let quoted = SetOutput { display_name: Some(" \"Panasonic PT-RZ\" ".into()), ..out };
        assert_eq!(set_output(&quoted).unwrap(), format!("output {pid} display Panasonic PT-RZ"));
        let out = SetOutput { projector: pid, target: OutputKind::Display, display_name: Some("Epson".into()) };
        assert!(set_output(&SetOutput { display_name: None, ..out }).unwrap_err().contains("display_name"));
        let room = SetOutput { projector: pid, target: OutputKind::Room, display_name: None };
        applies(&set_output(&room).unwrap(), &mut p);
        assert_eq!(p.projectors[0].target, lumencast_core::OutputTarget::RoomOnly);

        let res = SetResolution { projector: pid, width: 1280, height: 800 };
        applies(&set_resolution(&res).unwrap(), &mut p);
        assert_eq!((p.projectors[0].width, p.projectors[0].height), (1280, 800));
        assert!(set_resolution(&SetResolution { projector: pid, width: 20, height: 800 }).is_err());

        assert_eq!(blackout(&Blackout { on: true, projector: None }), "blackout on");
        assert_eq!(blackout(&Blackout { on: false, projector: Some(4) }), "blackout off 4");
        applies(&blackout(&Blackout { on: true, projector: Some(pid) }), &mut p);
        assert!(p.projectors[0].blackout);
    }

    #[test]
    fn geometry_tools_map_to_commands() {
        let mut p = Project::default();
        let id = p.projectors[0].surfaces[0].id;
        let pts = SetPoints { surface: id, points: vec![[0.0, 0.0], [0.5, 0.0], [0.5, 0.5], [0.0, 0.5]] };
        applies(&set_points(&pts).unwrap(), &mut p);
        assert_eq!(p.surface(id).unwrap().shape.points()[2].to_array(), [0.5, 0.5]);
        assert!(set_points(&SetPoints { surface: id, points: vec![[0.0, 0.0]; 2] }).is_err());
        let mv = MoveSurface { surface: id, dx: 0.1, dy: -0.1 };
        assert_eq!(move_surface(&mv).unwrap(), format!("move {id} 0.1 -0.1"));
        applies(&move_surface(&mv).unwrap(), &mut p);
        assert!(move_surface(&MoveSurface { surface: id, dx: 5.0, dy: 0.0 }).is_err());
    }

    #[test]
    fn snapshot_targets_and_raw_commands() {
        assert_eq!(shot(&Target::Id(3)), Ok(Shot::Projector(3)));
        assert_eq!(shot(&Target::Name(" Room ".into())), Ok(Shot::Room));
        assert_eq!(shot(&Target::Name("2".into())), Ok(Shot::Projector(2)));
        assert!(shot(&Target::Name("kitchen".into())).is_err());
        assert_eq!(run_command(&RunCommand { line: " list ".into() }), Ok("list".into()));
        assert!(run_command(&RunCommand { line: "quit".into() }).is_err());
        assert!(run_command(&RunCommand { line: "a\nb".into() }).is_err());
        assert!(run_command(&RunCommand { line: "  ".into() }).is_err());
        assert_eq!(reply_id("added surface 12"), Some(12));
        assert_eq!(batch(vec!["list".into()]), "list");
        assert!(Command::parse("list").is_ok());
    }

    #[test]
    fn set_source_maps_to_source_commands() {
        let mut p = Project::default();
        let id = p.projectors[0].surfaces[0].id;
        let src = |kind, path: Option<&str>, camera: Option<&str>, mirror| SetSource {
            surface: id,
            kind,
            path: path.map(str::to_string),
            camera: camera.map(str::to_string),
            mirror,
            preset: None,
            depth: None,
            contrast: None,
            light: None,
        };
        let image = src(SourceChoice::Image, Some(" \"show media/poster.png\" "), None, None);
        assert_eq!(set_source(&image).unwrap(), format!("source {id} image show media/poster.png"));
        applies(&set_source(&image).unwrap(), &mut p);
        assert_eq!(
            p.surface(id).unwrap().source.kind,
            lumencast_core::SourceKind::Image { path: "show media/poster.png".into() }
        );
        let cam = src(SourceChoice::Camera, Some("x.png"), None, None);
        assert!(set_source(&cam).unwrap_err().contains("only used with kind \"image\""));
        let cam = src(SourceChoice::Camera, None, Some("FaceTime HD Camera"), Some(false));
        assert_eq!(set_source(&cam).unwrap(), format!("batch source {id} camera FaceTime HD Camera ; mirror {id} off"));
        applies(&set_source(&cam).unwrap(), &mut p);
        let kind = p.surface(id).unwrap().source.kind.clone();
        assert_eq!(
            kind,
            lumencast_core::SourceKind::Camera { device: Some("FaceTime HD Camera".into()), mirror: false }
        );
        assert_eq!(set_source(&src(SourceChoice::Camera, None, None, None)).unwrap(), format!("source {id} camera"));
        applies(&set_source(&src(SourceChoice::Pattern, None, None, None)).unwrap(), &mut p);
        assert_eq!(p.surface(id).unwrap().source.kind, lumencast_core::SourceKind::Pattern);

        let err = |s: SetSource| set_source(&s).unwrap_err();
        assert!(err(src(SourceChoice::Image, None, None, None)).contains("missing image file"));
        assert!(err(src(SourceChoice::Image, Some("clip.mov"), None, None)).contains("PNG or JPEG"));
        assert!(err(src(SourceChoice::Image, Some("a;b.png"), None, None)).contains("without ';'"));
        assert!(err(src(SourceChoice::Pattern, None, None, Some(true))).contains("only used with kind \"camera\""));
        assert!(err(src(SourceChoice::Camera, None, Some("cam\nera"), None)).contains("one line"));
    }

    #[test]
    fn set_source_chooses_and_tunes_scenes() {
        let mut p = Project::default();
        let id = p.projectors[0].surfaces[0].id;
        let scene = |preset: Option<&str>, depth, contrast, light| SetSource {
            surface: id,
            kind: SourceChoice::Scene,
            path: None,
            camera: None,
            mirror: None,
            preset: preset.map(str::to_string),
            depth,
            contrast,
            light,
        };
        let line = set_source(&scene(Some("Hole"), Some(0.8), None, Some(270.0))).unwrap();
        assert_eq!(line, format!("batch source {id} scene tunnel ; scene {id} depth 0.8 ; scene {id} light 270"));
        applies(&line, &mut p);
        let kind = p.surface(id).unwrap().source.kind.clone();
        assert_eq!(
            kind,
            lumencast_core::SourceKind::Scene {
                preset: ScenePreset::Tunnel,
                depth: 0.8,
                punch: lumencast_core::scene::DEFAULT_PUNCH,
                light: 270.0
            }
        );
        assert_eq!(set_source(&scene(None, None, Some(1.0), None)).unwrap(), format!("scene {id} contrast 1"));
        applies(&set_source(&scene(None, None, Some(1.0), None)).unwrap(), &mut p);
        let err = |s: SetSource| set_source(&s).unwrap_err();
        assert!(err(scene(None, None, None, None)).contains("needs `preset`: window, tunnel, cubes, room, bricks"));
        assert!(err(scene(Some("volcano"), None, None, None)).contains("unknown preset \"volcano\""));
        assert!(err(scene(Some("room"), Some(2.0), None, None)).contains("depth must be between 0 and 1"));
        assert!(err(scene(Some("room"), None, None, Some(400.0))).contains("light must be between 0 and 360"));
        let pattern = SetSource { kind: SourceChoice::Pattern, ..scene(Some("room"), None, None, None) };
        assert!(err(pattern).contains("only used with kind \"scene\""));
    }

    #[test]
    fn set_viewer_maps_to_viewer_and_size() {
        let mut p = Project::default();
        let id = p.projectors[0].surfaces[0].id;
        let v = |distance, height, offset, width, wall_height| SetViewer {
            surface: id,
            distance,
            height,
            offset,
            width,
            wall_height,
        };
        let line = set_viewer(&v(5.0, 1.6, Some(-0.5), Some(3.0), Some(2.0))).unwrap();
        assert_eq!(line, format!("batch viewer {id} 5 1.6 -0.5 ; size {id} 3 2"));
        applies(&line, &mut p);
        let s = p.surface(id).unwrap();
        assert_eq!(s.world.viewer, lumencast_core::Viewer { distance: 5.0, height: 1.6, offset: -0.5 });
        assert_eq!(s.world.size, Some([3.0, 2.0]));
        assert_eq!(set_viewer(&v(4.0, 1.3, None, None, None)).unwrap(), format!("viewer {id} 4 1.3 0"));
        assert!(set_viewer(&v(0.1, 1.3, None, None, None))
            .unwrap_err()
            .contains("distance must be between 0.3 and 30"));
        assert!(set_viewer(&v(4.0, 11.0, None, None, None)).unwrap_err().contains("height must be between -10 and 10"));
        assert!(set_viewer(&v(4.0, 1.0, Some(40.0), None, None)).unwrap_err().contains("offset"));
        assert!(set_viewer(&v(4.0, 1.0, None, Some(3.0), None)).unwrap_err().contains("together"));
        assert!(set_viewer(&v(4.0, 1.0, None, Some(3.0), Some(99.0))).unwrap_err().contains("wall_height"));
    }

    #[test]
    fn set_react_maps_to_react_commands() {
        let mut p = Project::default();
        let id = p.projectors[0].surfaces[0].id;
        let react = |on, target, sensitivity, rest, camera: Option<&str>| SetReact {
            surface: id,
            on,
            target,
            sensitivity,
            rest,
            camera: camera.map(str::to_string),
        };
        let line = set_react(&react(true, Some(ReactChoice::Speed), Some(0.8), Some(0.1), Some("USB Camera"))).unwrap();
        assert_eq!(
            line,
            format!("batch react {id} on speed ; sensitivity {id} 0.8 ; rest {id} 0.1 ; react-camera {id} USB Camera")
        );
        applies(&line, &mut p);
        let r = p.surface(id).unwrap().react.clone().unwrap();
        assert_eq!((r.target, r.sensitivity, r.rest), (lumencast_core::ReactTarget::Speed, 0.8, 0.1));
        assert_eq!(r.device.as_deref(), Some("USB Camera"));
        assert_eq!(set_react(&react(true, None, None, None, None)).unwrap(), format!("react {id} on"));
        assert_eq!(
            set_react(&react(true, None, None, None, Some(""))).unwrap(),
            format!("batch react {id} on ; react-camera {id} default")
        );
        applies(&set_react(&react(false, None, None, None, None)).unwrap(), &mut p);
        assert_eq!(p.surface(id).unwrap().react, None);
        assert!(set_react(&react(true, None, Some(1.5), None, None)).unwrap_err().contains("between 0 and 1"));
        assert!(set_react(&react(true, None, None, Some(f32::NAN), None)).unwrap_err().contains("rest"));
    }

    #[test]
    fn select_surfaces_maps_to_the_editor_select_command() {
        let pick = |surfaces: Vec<u32>, mode| select_surfaces(&SelectSurfaces { surfaces, mode });
        assert_eq!(pick(vec![1, 2, 3], None).unwrap(), "select 1 2 3");
        assert_eq!(pick(vec![1], Some(SelectMode::Invert)).unwrap(), "select invert");
        assert_eq!(pick(vec![], Some(SelectMode::All)).unwrap(), "select all");
        assert_eq!(pick(vec![], Some(SelectMode::None)).unwrap(), "select none");
        assert!(pick(vec![], None).is_err());
        for line in ["select 1 2 3", "select invert"] {
            assert!(matches!(
                lumencast_control::HostCommand::parse(line),
                Ok(lumencast_control::HostCommand::Select(_))
            ));
        }
    }

    #[test]
    fn events_and_zones_map_to_saved_commands() {
        let mut p = Project::default();
        let events = SetEvents {
            enabled: Some(true),
            osc_host: Some("127.0.0.1".into()),
            osc_port: Some(9010),
            midi: Some("virtual".into()),
            midi_channel: Some(2),
        };
        let line = set_events(&events).unwrap();
        assert_eq!(line, "batch events on ; events osc 127.0.0.1 9010 ; events midi virtual ; events channel 2");
        applies(&line, &mut p);
        assert!(p.events.enabled && p.events.midi_virtual && p.events.midi_channel == 2);
        assert_eq!(p.events.osc_targets[0].port, 9010);

        let floor =
            AddZone { name: "Door way".into(), kind: ZoneKind::Floor, projector: None, rect: [0.0, 0.5, 2.0, 2.0] };
        assert_eq!(add_zone(&floor).unwrap(), "zone add Door way floor 0 0.5 2 2");
        applies(&add_zone(&floor).unwrap(), &mut p);
        let image =
            AddZone { name: "Left".into(), kind: ZoneKind::Projector, projector: Some(1), rect: [0.0, 0.0, 0.5, 1.0] };
        applies(&add_zone(&image).unwrap(), &mut p);
        assert_eq!(p.events.zones.len(), 2);
        assert_eq!(remove_zone(&RemoveZone { name: "Door way".into() }).unwrap(), "zone remove Door way");
        applies(&remove_zone(&RemoveZone { name: "Door way".into() }).unwrap(), &mut p);
        assert_eq!(p.events.zones.len(), 1);
        assert!(add_zone(&AddZone { projector: None, ..image }).unwrap_err().contains("needs `projector`"));
        assert!(set_events(&SetEvents::default()).unwrap_err().contains("at least one"));
        assert!(set_events(&SetEvents { midi_channel: Some(17), ..SetEvents::default() }).is_err());
    }

    #[test]
    fn schemas_describe_coordinates_for_the_agent() {
        let schema = serde_json::to_string(&schemars::schema_for!(AddSurface)).unwrap();
        assert!(schema.contains("top-left") && schema.contains("\"points\""), "{schema}");
    }
}
