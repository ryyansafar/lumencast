//! Settings of the Video source and of the sources that follow people (Silhouette, Follow spot,
//! Footsteps, Drawable wall), with their ranges; how such a source maps its camera's picture (or
//! the room) onto its surface ([`FxMapping`]); and the state the stateful effects keep
//! (footprints left behind, strokes drawn). Pure CPU, so it is tested here; the renderer draws.
//!
//! Every effect works with one uncalibrated webcam ("picture mode": the camera's picture, or a
//! crop of it, covers the surface) and lines up with the real room once the camera is calibrated
//! and the surface's place in the room is known ("room mode", see [`crate::people::surface_room`]).

use std::collections::{HashMap, VecDeque};

use glam::{Mat3, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::people::{map_point, surface_room, CameraPeople, SurfaceRoom};
use crate::project::Project;
use crate::source::file_name;
use crate::surface::{check_range, Surface};

/// What happens at the end of a video clip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoLoop {
    /// Start again from the first frame, without a gap.
    #[default]
    Loop,
    /// Stop on the last frame.
    Once,
    /// Play backwards to the start, then forwards again.
    PingPong,
}

impl VideoLoop {
    pub const ALL: [VideoLoop; 3] = [VideoLoop::Loop, VideoLoop::Once, VideoLoop::PingPong];

    pub fn label(self) -> &'static str {
        match self {
            VideoLoop::Loop => "Loop",
            VideoLoop::Once => "Play once",
            VideoLoop::PingPong => "Back and forth",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            VideoLoop::Loop => "loop",
            VideoLoop::Once => "once",
            VideoLoop::PingPong => "pingpong",
        }
    }

    pub fn parse(s: &str) -> Option<VideoLoop> {
        match s.trim().to_ascii_lowercase().replace(['-', '_', ' '], "").as_str() {
            "loop" | "repeat" => Some(VideoLoop::Loop),
            "once" | "playonce" => Some(VideoLoop::Once),
            "pingpong" | "bounce" | "backandforth" => Some(VideoLoop::PingPong),
            _ => None,
        }
    }
}

/// Playback speed of a video source.
pub const VIDEO_SPEED_RANGE: (f32, f32) = (0.1, 4.0);
/// File extensions a video source may have.
pub const VIDEO_EXTENSIONS: [&str; 4] = ["mp4", "mov", "m4v", "qt"];

/// Checks that `path` names a movie file (by its extension).
pub fn check_video_path(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("missing video file (a .mp4 or .mov path)".into());
    }
    if path.chars().any(char::is_control) {
        return Err("the video path must be on one line".into());
    }
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("");
    if VIDEO_EXTENSIONS.iter().any(|ok| ok.eq_ignore_ascii_case(ext)) {
        Ok(())
    } else {
        Err(format!("videos must be MP4 or MOV files (.mp4, .mov, .m4v), got '{}'", file_name(path)))
    }
}

/// How the camera's picture covers the surface in picture mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewFit {
    /// The picture (crop) fills the surface, keeping its shape: the overflow is cut off.
    #[default]
    Fill,
    /// The picture (crop) is stretched to the surface's shape.
    Stretch,
}

/// Where a people effect works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FxSpace {
    /// The room when the camera is calibrated and the surface's place is known, else the picture.
    #[default]
    Auto,
    /// Always the camera's picture mapped onto the surface (no calibration needed).
    Picture,
    /// Always the room (falls back to the picture while calibration is missing).
    Room,
    /// The camera aligned to the surface's projector (`align-camera`): people land exactly
    /// where the projector's light meets them (falls back to the picture while not aligned).
    Aligned,
}

impl FxSpace {
    pub const ALL: [FxSpace; 4] = [FxSpace::Auto, FxSpace::Aligned, FxSpace::Picture, FxSpace::Room];

    pub fn label(self) -> &'static str {
        match self {
            FxSpace::Auto => "Auto",
            FxSpace::Picture => "Camera picture",
            FxSpace::Room => "Room",
            FxSpace::Aligned => "Aligned to projector",
        }
    }

    pub fn parse(s: &str) -> Option<FxSpace> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(FxSpace::Auto),
            "picture" | "image" | "2d" | "camera" => Some(FxSpace::Picture),
            "room" | "3d" => Some(FxSpace::Room),
            "aligned" | "projector" | "align" => Some(FxSpace::Aligned),
            _ => None,
        }
    }
}

fn yes() -> bool {
    true
}

/// Which camera a people effect watches and how its picture covers the surface.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraView {
    /// `None`: the first camera found (the simulation's virtual camera while simulating).
    pub camera: Option<String>,
    /// Flip left to right, like a mirror (on for a camera that faces the people).
    #[serde(default = "yes")]
    pub mirror: bool,
    /// Turn upside down.
    pub flip: bool,
    /// The part of the camera's picture used: x0, y0, x1, y1 (0..1).
    pub crop: [f32; 4],
    pub fit: ViewFit,
    pub space: FxSpace,
}

impl Default for CameraView {
    fn default() -> Self {
        Self {
            camera: None,
            mirror: true,
            flip: false,
            crop: [0.0, 0.0, 1.0, 1.0],
            fit: ViewFit::Fill,
            space: FxSpace::Auto,
        }
    }
}

impl CameraView {
    pub fn check(&self, what: &str) -> Result<(), String> {
        let [x0, y0, x1, y1] = self.crop;
        for v in self.crop {
            check_range(&format!("{what} crop"), v, 0.0, 1.0)?;
        }
        if x1 - x0 < 0.05 || y1 - y0 < 0.05 {
            return Err(format!("{what} crop must be at least 0.05 wide and high (x0 < x1, y0 < y1)"));
        }
        Ok(())
    }

    /// Content point → camera picture point in picture mode, for a surface `surface_aspect` wide
    /// per unit of height and a picture `camera_aspect` wide.
    pub fn to_camera(&self, surface_aspect: f32, camera_aspect: f32) -> Mat3 {
        let [x0, y0, x1, y1] = self.crop;
        let (mut lo, mut size) = (Vec2::new(x0, y0), Vec2::new((x1 - x0).max(1e-3), (y1 - y0).max(1e-3)));
        if self.fit == ViewFit::Fill {
            let crop_aspect = size.x * camera_aspect.max(1e-3) / size.y;
            let s = surface_aspect.max(1e-3);
            if s > crop_aspect {
                let h = size.y * crop_aspect / s;
                lo.y += (size.y - h) * 0.5;
                size.y = h;
            } else {
                let w = size.x * s / crop_aspect;
                lo.x += (size.x - w) * 0.5;
                size.x = w;
            }
        }
        let (sx, ox) = if self.mirror { (-size.x, lo.x + size.x) } else { (size.x, lo.x) };
        let (sy, oy) = if self.flip { (-size.y, lo.y + size.y) } else { (size.y, lo.y) };
        Mat3::from_cols(Vec3::new(sx, 0.0, 0.0), Vec3::new(0.0, sy, 0.0), Vec3::new(ox, oy, 1.0))
    }
}

/// How a people effect maps between its surface's content and its camera (and the room) now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FxMapping {
    /// Content point → camera picture point.
    pub to_camera: Mat3,
    pub from_camera: Mat3,
    /// Room mode: where the surface is in the room.
    pub room: Option<SurfaceRoom>,
    /// The surface's real size in metres (measured in room mode, else its Quick placement size).
    pub size: Vec2,
    /// Mapped through the camera's alignment with the projector.
    pub aligned: bool,
}

impl FxMapping {
    /// Picture mode with `view`.
    pub fn picture(view: &CameraView, surface_aspect: f32, camera_aspect: f32, size: Vec2) -> Self {
        let to_camera = view.to_camera(surface_aspect, camera_aspect);
        Self { to_camera, from_camera: to_camera.inverse(), room: None, size, aligned: false }
    }

    /// The mapping for people source `surface` (watching `camera`, which may be missing) in
    /// `project`: room mode when the view allows it, the camera has a pose and the surface's
    /// place in the room is known; picture mode otherwise.
    pub fn of(project: &Project, surface: &Surface, view: &CameraView, camera: Option<&CameraPeople>) -> Self {
        let aspect = project.owner_of(surface.id).and_then(|p| project.projector(p)).map_or(16.0 / 9.0, |p| p.aspect());
        let surface_aspect = surface.image_aspect(aspect);
        let camera_aspect = camera.map_or(16.0 / 9.0, |c| c.aspect.max(0.1));
        let [w, h] = surface.wall_size(aspect);
        let picture = Self::picture(view, surface_aspect, camera_aspect, Vec2::new(w, h));
        if view.space == FxSpace::Picture {
            return picture;
        }
        if matches!(view.space, FxSpace::Auto | FxSpace::Aligned) {
            let key = camera.map_or(view.camera.as_deref(), |c| c.key.as_deref());
            if let Some(to_camera) = aligned_to_camera(project, surface, key) {
                return Self { to_camera, from_camera: to_camera.inverse(), aligned: true, ..picture };
            }
            if view.space == FxSpace::Aligned {
                return picture;
            }
        }
        let room = camera
            .and_then(|c| c.calibration.as_ref())
            .filter(|c| c.pose.is_some())
            .and_then(|cal| Some((surface_room(project, surface.id)?, cal)));
        match room.and_then(|(r, cal)| Some((r, r.camera_homography(cal)?))) {
            Some((r, to_camera)) => Self {
                to_camera,
                from_camera: to_camera.inverse(),
                room: Some(r),
                size: r.size().max(Vec2::splat(0.1)),
                aligned: false,
            },
            None => picture,
        }
    }

    /// The mapping of a Drawable wall driven by its projector's drawing camera `camera`: that
    /// camera's alignment with the projector, else its picture (never the room, so only this
    /// camera's hands count).
    pub fn drawing(project: &Project, surface: &Surface, view: &CameraView, camera: Option<&str>, aspect: f32) -> Self {
        let projector_aspect =
            project.owner_of(surface.id).and_then(|p| project.projector(p)).map_or(16.0 / 9.0, |p| p.aspect());
        let [w, h] = surface.wall_size(projector_aspect);
        let picture = Self::picture(view, surface.image_aspect(projector_aspect), aspect.max(0.1), Vec2::new(w, h));
        match aligned_to_camera(project, surface, camera) {
            Some(to_camera) => Self { to_camera, from_camera: to_camera.inverse(), aligned: true, ..picture },
            None => picture,
        }
    }

    pub fn is_room(&self) -> bool {
        self.room.is_some()
    }

    /// Camera picture point → content point (may lie outside 0..1).
    pub fn camera_to_content(&self, uv: Vec2) -> Option<Vec2> {
        map_point(&self.from_camera, uv)
    }

    /// The content point of a room point dropped onto the surface's plane (room mode only).
    pub fn room_to_content(&self, p: Vec3) -> Option<Vec2> {
        self.room?.to_content(p)
    }
}

/// Content point → camera picture point through the camera's alignment with the surface's
/// projector: content → projector image (the surface's content corners) → camera picture.
pub fn aligned_to_camera(project: &Project, surface: &Surface, camera: Option<&str>) -> Option<Mat3> {
    use crate::homography::{Homography, UNIT_SQUARE};
    let owner = project.owner_of(surface.id)?;
    let a = crate::people_mask::alignment_for(&project.space, owner, camera)?;
    let camera_from_projector = a.matrix()?.inverse();
    let corners = crate::people::content_corners(&surface.shape).map(|p| p.as_dvec2());
    let projector_from_content = Homography::from_points(&UNIT_SQUARE, &corners)?;
    let h = Homography(camera_from_projector * projector_from_content.0).oriented_at(glam::DVec2::splat(0.5));
    let m = crate::people::homography_mat3(&h);
    m.is_finite().then_some(m)
}

/// The Silhouette styles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SilhouetteStyle {
    /// Flowing, domain-warped colour inside the body; movement makes it flow faster.
    #[default]
    Liquid,
    /// Past silhouettes trail behind the person, each in another colour, fading.
    Echoes,
    /// A glowing edge, optionally doubled or tripled.
    Neon,
    /// Waves across the whole surface, sent out by the silhouette's edges and movement.
    Ripples,
    /// A backdrop shown only inside the silhouette (or everywhere but there: cut-out).
    Reveal,
    /// Glowing particles thrown off moving edges, drifting on a flow field.
    Particles,
}

impl SilhouetteStyle {
    pub const ALL: [SilhouetteStyle; 6] = [
        SilhouetteStyle::Liquid,
        SilhouetteStyle::Echoes,
        SilhouetteStyle::Neon,
        SilhouetteStyle::Ripples,
        SilhouetteStyle::Reveal,
        SilhouetteStyle::Particles,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SilhouetteStyle::Liquid => "Liquid colour",
            SilhouetteStyle::Echoes => "Rainbow echoes",
            SilhouetteStyle::Neon => "Neon outline",
            SilhouetteStyle::Ripples => "Ripples",
            SilhouetteStyle::Reveal => "Reveal / cut-out",
            SilhouetteStyle::Particles => "Particles",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            SilhouetteStyle::Liquid => "liquid",
            SilhouetteStyle::Echoes => "echoes",
            SilhouetteStyle::Neon => "neon",
            SilhouetteStyle::Ripples => "ripples",
            SilhouetteStyle::Reveal => "reveal",
            SilhouetteStyle::Particles => "particles",
        }
    }

    pub fn parse(s: &str) -> Option<SilhouetteStyle> {
        let k = s.trim().to_ascii_lowercase().replace([' ', '-', '_', '/'], "");
        let alias = match k.as_str() {
            "liquidcolour" | "liquidcolor" | "colour" | "color" | "flow" => Some(SilhouetteStyle::Liquid),
            "rainbowechoes" | "echo" | "trail" | "rainbow" => Some(SilhouetteStyle::Echoes),
            "neonoutline" | "outline" | "glow" => Some(SilhouetteStyle::Neon),
            "ripple" | "waves" | "water" => Some(SilhouetteStyle::Ripples),
            "revealcutout" | "cutout" | "mask" => Some(SilhouetteStyle::Reveal),
            "particle" | "sparks" => Some(SilhouetteStyle::Particles),
            _ => None,
        };
        alias.or_else(|| SilhouetteStyle::ALL.into_iter().find(|st| st.key() == k))
    }

    pub fn shader_index(self) -> u32 {
        SilhouetteStyle::ALL.iter().position(|s| *s == self).unwrap_or(0) as u32
    }
}

/// Colour palettes for the Silhouette styles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Palette {
    #[default]
    Neon,
    Aurora,
    Lava,
    Ocean,
    Rainbow,
    Mono,
    /// The surface's own two colours.
    Surface,
}

impl Palette {
    pub const ALL: [Palette; 7] = [
        Palette::Neon,
        Palette::Aurora,
        Palette::Lava,
        Palette::Ocean,
        Palette::Rainbow,
        Palette::Mono,
        Palette::Surface,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Palette::Neon => "Neon",
            Palette::Aurora => "Aurora",
            Palette::Lava => "Lava",
            Palette::Ocean => "Ocean",
            Palette::Rainbow => "Rainbow",
            Palette::Mono => "Mono",
            Palette::Surface => "Surface colours",
        }
    }

    pub fn parse(s: &str) -> Option<Palette> {
        let k = s.trim().to_ascii_lowercase().replace([' ', '-', '_'], "");
        if ["surface", "surfacecolours", "surfacecolors", "own"].contains(&k.as_str()) {
            return Some(Palette::Surface);
        }
        Palette::ALL.into_iter().find(|p| p.label().to_ascii_lowercase() == k)
    }

    pub fn shader_index(self) -> u32 {
        Palette::ALL.iter().position(|p| *p == self).unwrap_or(0) as u32
    }
}

/// What the Reveal style (and Ripples' distortion) shows through the silhouette.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Backdrop {
    /// The surface's own pattern (its Pattern settings).
    #[default]
    Pattern,
    /// A PNG or JPEG file (relative to the project's folder).
    Image { path: String },
    /// A movie file, looping.
    Video { path: String },
}

impl Backdrop {
    pub fn label(&self) -> String {
        match self {
            Backdrop::Pattern => "Pattern".into(),
            Backdrop::Image { path } => format!("Image {}", file_name(path)),
            Backdrop::Video { path } => format!("Video {}", file_name(path)),
        }
    }

    pub fn path(&self) -> Option<&str> {
        match self {
            Backdrop::Pattern => None,
            Backdrop::Image { path } | Backdrop::Video { path } => Some(path),
        }
    }
}

/// The Silhouette source: the person mask (segmentation, else the tracker's soft mask) shown in
/// one of the styles, with an optional echo trail and outline on top. Every value is 0..1 unless
/// noted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SilhouetteFx {
    pub view: CameraView,
    pub style: SilhouetteStyle,
    pub palette: Palette,
    /// Liquid: how fast the colour flows.
    pub flow_speed: f32,
    /// Liquid: how big the swirls are.
    pub flow_scale: f32,
    /// Liquid: how much faster it flows where the body moves.
    pub motion_boost: f32,
    /// Echoes (and the echo layer): how far the hue turns from one copy to the next.
    pub hue_shift: f32,
    /// Echoes: how quickly older copies fade.
    pub echo_fade: f32,
    /// Neon: line width.
    pub thickness: f32,
    /// Neon: halo around the line.
    pub glow: f32,
    /// Neon: how fast the colours cycle.
    pub cycle: f32,
    /// Neon: how many offset outlines (1..3).
    pub lines: u32,
    /// Ripples: how fast waves travel.
    pub wave_speed: f32,
    /// Ripples: how long waves last (1 = a long time).
    pub damping: f32,
    /// Ripples: how strongly people make waves.
    pub strength: f32,
    /// Ripples: bend the backdrop instead of drawing coloured light.
    pub distort: bool,
    /// Reveal (and distorted Ripples): what shows through.
    pub backdrop: Backdrop,
    /// Reveal: show the backdrop everywhere except inside the silhouette.
    pub cutout: bool,
    /// Reveal: a glow along the silhouette's edge.
    pub edge_glow: f32,
    /// Particles: how many.
    pub amount: f32,
    /// Particles: how big.
    pub size: f32,
    /// Particles: how strongly the flow field carries them.
    pub drift: f32,
    /// Layer: a rainbow echo trail behind any style.
    pub echo: bool,
    /// Layer: a neon outline over any style.
    pub outline: bool,
    /// Mask alpha (0.05..0.95) from which a pixel counts as the person.
    pub threshold: f32,
    /// Softness of the silhouette's edge.
    pub feather: f32,
    /// How long echoes last, seconds (0.3..3).
    pub trail: f32,
}

impl Default for SilhouetteFx {
    fn default() -> Self {
        Self {
            view: CameraView::default(),
            style: SilhouetteStyle::Liquid,
            palette: Palette::Neon,
            flow_speed: 0.4,
            flow_scale: 0.5,
            motion_boost: 0.6,
            hue_shift: 0.35,
            echo_fade: 0.5,
            thickness: 0.35,
            glow: 0.6,
            cycle: 0.3,
            lines: 1,
            wave_speed: 0.5,
            damping: 0.5,
            strength: 0.6,
            distort: false,
            backdrop: Backdrop::Pattern,
            cutout: false,
            edge_glow: 0.4,
            amount: 0.5,
            size: 0.4,
            drift: 0.5,
            echo: false,
            outline: false,
            threshold: 0.5,
            feather: 0.3,
            trail: 1.5,
        }
    }
}

/// Echo copies kept in the ring buffer.
pub const ECHO_COPIES: usize = 12;
pub const TRAIL_RANGE: (f32, f32) = (0.3, 3.0);
pub const THRESHOLD_RANGE: (f32, f32) = (0.05, 0.95);

/// The 0..1 settings of a Silhouette, by command name.
pub const SILHOUETTE_PARAMS: [&str; 17] = [
    "flow-speed",
    "flow-scale",
    "motion",
    "hue",
    "echo-fade",
    "thickness",
    "glow",
    "cycle",
    "wave-speed",
    "damping",
    "strength",
    "edge-glow",
    "amount",
    "size",
    "drift",
    "feather",
    "threshold",
];

impl SilhouetteFx {
    pub fn with_style(style: SilhouetteStyle) -> Self {
        Self { style, ..Self::default() }
    }

    /// The 0..1 setting called `name` (see [`SILHOUETTE_PARAMS`]).
    pub fn param_mut(&mut self, name: &str) -> Option<&mut f32> {
        Some(match name {
            "flow-speed" | "speed" => &mut self.flow_speed,
            "flow-scale" | "scale" => &mut self.flow_scale,
            "motion" | "motion-boost" => &mut self.motion_boost,
            "hue" | "hue-shift" => &mut self.hue_shift,
            "echo-fade" | "fade" => &mut self.echo_fade,
            "thickness" => &mut self.thickness,
            "glow" => &mut self.glow,
            "cycle" => &mut self.cycle,
            "wave-speed" => &mut self.wave_speed,
            "damping" => &mut self.damping,
            "strength" => &mut self.strength,
            "edge-glow" => &mut self.edge_glow,
            "amount" => &mut self.amount,
            "size" => &mut self.size,
            "drift" => &mut self.drift,
            "feather" => &mut self.feather,
            "threshold" => &mut self.threshold,
            _ => return None,
        })
    }

    pub fn check(&self, what: &str) -> Result<(), String> {
        self.view.check(what)?;
        let unit = [
            ("flow speed", self.flow_speed),
            ("flow scale", self.flow_scale),
            ("motion boost", self.motion_boost),
            ("hue shift", self.hue_shift),
            ("echo fade", self.echo_fade),
            ("thickness", self.thickness),
            ("glow", self.glow),
            ("cycle", self.cycle),
            ("wave speed", self.wave_speed),
            ("damping", self.damping),
            ("strength", self.strength),
            ("edge glow", self.edge_glow),
            ("amount", self.amount),
            ("size", self.size),
            ("drift", self.drift),
            ("feather", self.feather),
        ];
        for (name, v) in unit {
            check_range(&format!("{what} {name}"), v, 0.0, 1.0)?;
        }
        check_range(&format!("{what} threshold"), self.threshold, THRESHOLD_RANGE.0, THRESHOLD_RANGE.1)?;
        check_range(&format!("{what} trail (s)"), self.trail, TRAIL_RANGE.0, TRAIL_RANGE.1)?;
        if !(1..=3).contains(&self.lines) {
            return Err(format!("{what} lines must be 1, 2 or 3, got {}", self.lines));
        }
        match &self.backdrop {
            Backdrop::Image { path } => {
                crate::source::check_image_path(path).map_err(|e| format!("{what} backdrop: {e}"))
            }
            Backdrop::Video { path } => check_video_path(path).map_err(|e| format!("{what} backdrop: {e}")),
            Backdrop::Pattern => Ok(()),
        }
    }

    /// The labels of the current style's own sliders, with the setting each one changes.
    pub fn style_sliders(&self) -> &'static [(&'static str, &'static str)] {
        match self.style {
            SilhouetteStyle::Liquid => &[("Speed", "flow-speed"), ("Scale", "flow-scale"), ("Motion boost", "motion")],
            SilhouetteStyle::Echoes => &[("Hue shift", "hue"), ("Fade", "echo-fade")],
            SilhouetteStyle::Neon => &[("Thickness", "thickness"), ("Glow", "glow"), ("Colour cycle", "cycle")],
            SilhouetteStyle::Ripples => {
                &[("Wave speed", "wave-speed"), ("Damping", "damping"), ("Strength", "strength")]
            }
            SilhouetteStyle::Reveal => &[("Edge glow", "edge-glow")],
            SilhouetteStyle::Particles => &[("Amount", "amount"), ("Size", "size"), ("Drift", "drift")],
        }
    }
}

/// Where a follow spot sits on a person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpotAt {
    /// The middle of the body (on a wall: at chest height in room mode).
    #[default]
    Body,
    /// Where the person stands (floor surfaces in room mode; the bottom of the silhouette).
    Feet,
    /// The head.
    Head,
}

impl SpotAt {
    pub const ALL: [SpotAt; 3] = [SpotAt::Body, SpotAt::Feet, SpotAt::Head];

    pub fn label(self) -> &'static str {
        match self {
            SpotAt::Body => "Body",
            SpotAt::Feet => "Feet",
            SpotAt::Head => "Head",
        }
    }

    pub fn parse(s: &str) -> Option<SpotAt> {
        SpotAt::ALL.into_iter().find(|a| a.label().eq_ignore_ascii_case(s.trim()))
    }
}

/// The Follow spot source: a soft circle of the surface's colour on every person.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FollowSpotFx {
    pub view: CameraView,
    /// Radius in metres (0.1..2).
    pub size: f32,
    /// 0 = a hard edge, 1 = all glow.
    pub softness: f32,
    /// 0..1.
    pub intensity: f32,
    pub at: SpotAt,
}

impl Default for FollowSpotFx {
    fn default() -> Self {
        Self { view: CameraView::default(), size: 0.45, softness: 0.5, intensity: 1.0, at: SpotAt::Body }
    }
}

pub const SPOT_SIZE_RANGE: (f32, f32) = (0.1, 2.0);

impl FollowSpotFx {
    pub fn check(&self, what: &str) -> Result<(), String> {
        self.view.check(what)?;
        check_range(&format!("{what} size (m)"), self.size, SPOT_SIZE_RANGE.0, SPOT_SIZE_RANGE.1)?;
        check_range(&format!("{what} softness"), self.softness, 0.0, 1.0)?;
        check_range(&format!("{what} intensity"), self.intensity, 0.0, 1.0).map(|_| ())
    }
}

/// The Footsteps source: prints where people walk, left foot in colour A, right in colour B.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FootstepsFx {
    pub view: CameraView,
    /// Metres walked between prints (0.2..1.5).
    pub spacing: f32,
    /// Seconds a print takes to fade away (0.5..60).
    pub fade: f32,
    /// Print length in metres (0.12..0.6).
    pub size: f32,
}

impl Default for FootstepsFx {
    fn default() -> Self {
        Self { view: CameraView::default(), spacing: 0.55, fade: 8.0, size: 0.28 }
    }
}

pub const STEP_SPACING_RANGE: (f32, f32) = (0.2, 1.5);
pub const STEP_FADE_RANGE: (f32, f32) = (0.5, 60.0);
pub const STEP_SIZE_RANGE: (f32, f32) = (0.12, 0.6);

impl FootstepsFx {
    pub fn check(&self, what: &str) -> Result<(), String> {
        self.view.check(what)?;
        check_range(&format!("{what} spacing (m)"), self.spacing, STEP_SPACING_RANGE.0, STEP_SPACING_RANGE.1)?;
        check_range(&format!("{what} fade (s)"), self.fade, STEP_FADE_RANGE.0, STEP_FADE_RANGE.1)?;
        check_range(&format!("{what} size (m)"), self.size, STEP_SIZE_RANGE.0, STEP_SIZE_RANGE.1).map(|_| ())
    }
}

/// How a Drawable wall's brush lays paint down: a solid soft line (Marker, the default) or a
/// soft, grainy airbrush that builds up where you linger (Spray).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrushStyle {
    /// A solid soft-edged line, the original Drawable wall brush.
    #[default]
    Marker,
    /// An airbrush: a soft speckled cone of paint that darkens as you hold the can on one spot.
    Spray,
}

impl BrushStyle {
    pub const ALL: [BrushStyle; 2] = [BrushStyle::Marker, BrushStyle::Spray];

    pub fn label(self) -> &'static str {
        match self {
            BrushStyle::Marker => "Marker",
            BrushStyle::Spray => "Spray",
        }
    }

    pub fn parse(s: &str) -> Option<BrushStyle> {
        match s.trim().to_ascii_lowercase().as_str() {
            "marker" | "pen" | "solid" => Some(BrushStyle::Marker),
            "spray" | "airbrush" | "can" => Some(BrushStyle::Spray),
            _ => None,
        }
    }

    /// True for the default (so it is left out of saved files).
    pub fn is_marker(&self) -> bool {
        *self == BrushStyle::Marker
    }

    /// Spray lays paint down continuously, even on a spot a hand holds still.
    pub fn continuous(self) -> bool {
        self == BrushStyle::Spray
    }
}

/// Where the on-wall colour palette sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PalettePos {
    /// Along the bottom edge of the wall.
    #[default]
    Bottom,
    /// Along the top edge of the wall.
    Top,
}

impl PalettePos {
    pub fn label(self) -> &'static str {
        match self {
            PalettePos::Bottom => "Bottom",
            PalettePos::Top => "Top",
        }
    }

    pub fn parse(s: &str) -> Option<PalettePos> {
        match s.trim().to_ascii_lowercase().as_str() {
            "bottom" | "down" | "foot" => Some(PalettePos::Bottom),
            "top" | "up" | "head" => Some(PalettePos::Top),
            _ => None,
        }
    }
}

/// How tall the palette strip is, as a fraction of the wall's height.
pub const PALETTE_BAND: f32 = 0.11;
/// Most swatches a palette may hold.
pub const MAX_SWATCHES: usize = 16;

/// A strip of colour swatches shown on the wall: a hand that hovers over one picks that colour
/// for its next strokes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrawPalette {
    /// Whether the strip is shown and can be picked from.
    pub on: bool,
    /// Which edge it sits on.
    pub position: PalettePos,
    /// The swatch colours, left to right (1..=16).
    pub colors: Vec<[f32; 3]>,
}

/// A pleasant default graffiti palette, including black and white.
pub fn default_palette() -> Vec<[f32; 3]> {
    vec![
        [1.0, 1.0, 1.0],    // white
        [0.03, 0.03, 0.03], // black
        [0.92, 0.12, 0.12], // red
        [1.0, 0.45, 0.0],   // orange
        [1.0, 0.85, 0.0],   // yellow
        [0.2, 0.82, 0.25],  // green
        [0.0, 0.8, 0.95],   // cyan
        [0.2, 0.35, 1.0],   // blue
        [0.65, 0.2, 1.0],   // purple
        [1.0, 0.25, 0.75],  // pink
    ]
}

impl Default for DrawPalette {
    fn default() -> Self {
        Self { on: false, position: PalettePos::Bottom, colors: default_palette() }
    }
}

impl DrawPalette {
    /// True for the untouched default (so it is left out of saved files).
    pub fn is_default(&self) -> bool {
        *self == DrawPalette::default()
    }

    /// The swatches actually shown (clamped to [`MAX_SWATCHES`], never empty when on).
    pub fn shown(&self) -> &[[f32; 3]] {
        let n = self.colors.len().min(MAX_SWATCHES);
        &self.colors[..n]
    }

    /// Which swatch a content point `p` (0..1 on the wall) is over, if any. Matches the strip the
    /// shader draws, so picking works from any camera angle (the point is already content space).
    pub fn hit(&self, p: Vec2) -> Option<usize> {
        if !self.on {
            return None;
        }
        let n = self.shown().len();
        if n == 0 {
            return None;
        }
        let in_band = match self.position {
            PalettePos::Bottom => p.y >= 1.0 - PALETTE_BAND && p.y <= 1.0,
            PalettePos::Top => p.y >= 0.0 && p.y <= PALETTE_BAND,
        };
        if !in_band || !(0.0..=1.0).contains(&p.x) {
            return None;
        }
        let col = (p.x * n as f32) as usize;
        Some(col.min(n - 1))
    }
}

/// The Drawable wall source: hands paint strokes in the surface's colours (left hand colour A,
/// right hand colour B), or in a colour picked from the on-wall palette.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrawingFx {
    pub view: CameraView,
    /// Brush width in metres (0.01..0.3).
    pub brush: f32,
    /// Seconds a stroke takes to fade away; 0 = strokes stay until cleared (0..120).
    pub fade: f32,
    /// Room mode: how close (metres) a hand must come to the wall to paint (0.02..0.5).
    pub reach: f32,
    /// Picture mode: how long (seconds) a hand must hold still over the surface to start a
    /// stroke (0.1..2).
    pub hold: f32,
    /// Marker (solid line) or Spray (airbrush). Default Marker, so old walls look the same.
    #[serde(skip_serializing_if = "BrushStyle::is_marker")]
    pub style: BrushStyle,
    /// Spray only: how wide and soft the spray cone is (0..1).
    #[serde(skip_serializing_if = "is_default_spread")]
    pub spread: f32,
    /// The on-wall colour palette (off by default: the plain Drawable wall).
    #[serde(skip_serializing_if = "DrawPalette::is_default")]
    pub palette: DrawPalette,
    /// Spray only: let heavy paint trickle downward in thin runs. Off by default.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub drips: bool,
}

impl Default for DrawingFx {
    fn default() -> Self {
        Self {
            view: CameraView::default(),
            brush: 0.05,
            fade: 0.0,
            reach: 0.12,
            hold: 0.3,
            style: BrushStyle::Marker,
            spread: DEFAULT_SPREAD,
            palette: DrawPalette::default(),
            drips: false,
        }
    }
}

pub const BRUSH_RANGE: (f32, f32) = (0.01, 0.3);
pub const DRAW_FADE_RANGE: (f32, f32) = (0.0, 120.0);
pub const REACH_RANGE: (f32, f32) = (0.02, 0.5);
pub const HOLD_RANGE: (f32, f32) = (0.1, 2.0);
pub const SPREAD_RANGE: (f32, f32) = (0.0, 1.0);
const DEFAULT_SPREAD: f32 = 0.6;

fn is_default_spread(v: &f32) -> bool {
    *v == DEFAULT_SPREAD
}

impl DrawingFx {
    pub fn check(&self, what: &str) -> Result<(), String> {
        self.view.check(what)?;
        check_range(&format!("{what} brush (m)"), self.brush, BRUSH_RANGE.0, BRUSH_RANGE.1)?;
        check_range(&format!("{what} fade (s)"), self.fade, DRAW_FADE_RANGE.0, DRAW_FADE_RANGE.1)?;
        check_range(&format!("{what} reach (m)"), self.reach, REACH_RANGE.0, REACH_RANGE.1)?;
        check_range(&format!("{what} hold (s)"), self.hold, HOLD_RANGE.0, HOLD_RANGE.1)?;
        check_range(&format!("{what} spread"), self.spread, SPREAD_RANGE.0, SPREAD_RANGE.1)?;
        check_palette(what, &self.palette)
    }
}

/// Checks a palette has 1..=[`MAX_SWATCHES`] colours in range.
pub fn check_palette(what: &str, palette: &DrawPalette) -> Result<(), String> {
    if palette.colors.is_empty() {
        return Err(format!("{what} palette: needs at least one colour"));
    }
    if palette.colors.len() > MAX_SWATCHES {
        return Err(format!("{what} palette: at most {MAX_SWATCHES} colours, got {}", palette.colors.len()));
    }
    for c in &palette.colors {
        for v in c {
            if !v.is_finite() || !(0.0..=1.0).contains(v) {
                return Err(format!("{what} palette: colours are three values 0..1"));
            }
        }
    }
    Ok(())
}

/// A footprint left on a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footprint {
    /// Where, in metres in the surface's plane (see [`Footsteps::update`]).
    pub at: Vec2,
    /// Walking direction in that plane (unit length).
    pub dir: Vec2,
    pub left: bool,
    /// When it was made (seconds).
    pub born: f64,
    pub person: u64,
}

struct Walker {
    /// Where the last print was measured from (the walking line, not the foot).
    last: Vec2,
    left: bool,
    seen: f64,
}

/// Half the distance between the left and right foot's prints, metres.
pub const STRIDE_HALF_WIDTH: f32 = 0.09;
/// Most prints kept.
pub const MAX_PRINTS: usize = 512;
/// A person who jumps further than this in one update was mistaken for someone else.
const MAX_STEP_JUMP: f32 = 2.5;

/// The prints people leave: one every `spacing` metres walked, along the walking direction,
/// left and right in turn, each fading over `fade` seconds.
#[derive(Default)]
pub struct Footsteps {
    prints: VecDeque<Footprint>,
    walkers: HashMap<u64, Walker>,
}

impl Footsteps {
    /// Feeds where each person stands now (`(id, position)`, metres in the surface's plane) and
    /// returns how many prints were made. Prints older than `fade` are forgotten.
    pub fn update(&mut self, people: &[(u64, Vec2)], now: f64, spacing: f32, fade: f32) -> usize {
        let spacing = spacing.max(0.05);
        let mut made = 0;
        for &(id, pos) in people.iter().filter(|(_, p)| p.is_finite()) {
            let w = self.walkers.entry(id).or_insert(Walker { last: pos, left: true, seen: now });
            w.seen = now;
            if w.last.distance(pos) > MAX_STEP_JUMP {
                w.last = pos;
                continue;
            }
            while w.last.distance(pos) >= spacing {
                let dir = (pos - w.last).normalize();
                let centre = w.last + dir * spacing;
                let side = if w.left { 1.0 } else { -1.0 };
                let at = centre + Vec2::new(dir.y, -dir.x) * side * STRIDE_HALF_WIDTH;
                self.prints.push_back(Footprint { at, dir, left: w.left, born: now, person: id });
                w.last = centre;
                w.left = !w.left;
                made += 1;
            }
        }
        self.walkers.retain(|_, w| now - w.seen < 1.0);
        while self.prints.front().is_some_and(|p| now - p.born > f64::from(fade)) || self.prints.len() > MAX_PRINTS {
            self.prints.pop_front();
        }
        made
    }

    pub fn prints(&self) -> impl Iterator<Item = &Footprint> {
        self.prints.iter()
    }

    pub fn len(&self) -> usize {
        self.prints.len()
    }

    pub fn is_empty(&self) -> bool {
        self.prints.is_empty()
    }

    pub fn clear(&mut self) {
        self.prints.clear();
        self.walkers.clear();
    }

    /// How visible a print is: 1 when new, falling to 0 at `fade` seconds.
    pub fn alpha(p: &Footprint, now: f64, fade: f32) -> f32 {
        (1.0 - ((now - p.born) as f32 / fade.max(1e-3))).clamp(0.0, 1.0)
    }
}

pub use crate::drawing::{
    Drawing, HandSample, PaintOpts, Segment, Stroke, HOLD_RADIUS, LOST_HAND, MAX_STROKES, MIN_STEP,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_and_aligned_placement_use_the_camera_alignment() {
        use crate::people_mask::{AlignPoint, CameraAlignment};
        let mut p = Project::default();
        let id = p.projectors[0].surfaces[0].id;
        p.surface_mut(id).unwrap().shape = crate::Shape::Quad {
            corners: [Vec2::new(0.2, 0.1), Vec2::new(0.8, 0.1), Vec2::new(0.8, 0.9), Vec2::new(0.2, 0.9)],
        };
        let surface = p.surface(id).unwrap().clone();
        let view = CameraView::default();
        assert!(!FxMapping::of(&p, &surface, &view, None).aligned, "no alignment: the picture");
        // Camera picture → projector image: x' = 0.5 + (x - 0.5) * 1.25, y' = y.
        let mut a = CameraAlignment::new(1, None);
        a.points = [(0.1, 0.1), (0.9, 0.1), (0.9, 0.9), (0.1, 0.9)]
            .iter()
            .map(|&(x, y)| AlignPoint { camera: Vec2::new(x, y), projector: Vec2::new(0.5 + (x - 0.5) * 1.25, y) })
            .collect();
        a.solve((1920, 1080)).unwrap();
        p.space.alignments.push(a);
        let m = FxMapping::of(&p, &surface, &view, None);
        assert!(m.aligned && !m.is_room(), "Auto uses the alignment");
        // The content's centre is the projector's (0.5, 0.5), seen at the camera's (0.5, 0.5); its
        // top-left corner (projector 0.2, 0.1) at camera x = 0.5 + (0.2 - 0.5) / 1.25 = 0.26.
        let c = map_point(&m.to_camera, Vec2::splat(0.5)).unwrap();
        assert!(c.distance(Vec2::splat(0.5)) < 1e-4, "{c}");
        let tl = map_point(&m.to_camera, Vec2::ZERO).unwrap();
        assert!(tl.distance(Vec2::new(0.26, 0.1)) < 1e-4, "{tl}");
        assert!(m.camera_to_content(Vec2::new(0.26, 0.1)).unwrap().length() < 1e-4);
        let picture = CameraView { space: FxSpace::Picture, ..CameraView::default() };
        assert!(!FxMapping::of(&p, &surface, &picture, None).aligned, "Camera picture ignores it");
        let aligned = CameraView { space: FxSpace::Aligned, ..CameraView::default() };
        assert!(FxMapping::of(&p, &surface, &aligned, None).aligned);
        assert_eq!(FxSpace::parse("aligned"), Some(FxSpace::Aligned));
        assert_eq!(FxSpace::Aligned.label(), "Aligned to projector");
    }

    #[test]
    fn footsteps_are_spaced_oriented_and_alternate() {
        let mut f = Footsteps::default();
        // Walking right along x at 1 m/s, sampled at 30 fps for 3 s.
        for i in 0..=90 {
            let t = i as f64 / 30.0;
            f.update(&[(7, Vec2::new(t as f32, 2.0))], t, 0.5, 10.0);
        }
        let prints: Vec<&Footprint> = f.prints().collect();
        assert_eq!(prints.len(), 6, "3 m at 0.5 m spacing");
        for (i, p) in prints.iter().enumerate() {
            assert!((p.dir - Vec2::X).length() < 1e-4, "facing the way they walk");
            assert_eq!(p.left, i % 2 == 0, "left, right, left…");
            let expected_x = 0.5 * (i + 1) as f32;
            assert!((p.at.x - expected_x).abs() < 1e-4, "print {i} at {:?}", p.at);
            let side = if p.left { -STRIDE_HALF_WIDTH } else { STRIDE_HALF_WIDTH };
            assert!((p.at.y - (2.0 + side)).abs() < 1e-4, "feet side by side: {:?}", p.at);
        }
        assert!(Footsteps::alpha(prints[0], prints[0].born + 5.0, 10.0) > 0.49);
        f.update(&[], 20.0, 0.5, 10.0);
        assert!(f.is_empty(), "faded away");
    }

    #[test]
    fn standing_still_or_jumping_ids_leave_no_prints() {
        let mut f = Footsteps::default();
        for i in 0..60 {
            f.update(&[(1, Vec2::new(1.0 + 0.001 * (i % 3) as f32, 1.0))], i as f64 / 30.0, 0.5, 10.0);
        }
        assert!(f.is_empty(), "swaying on the spot");
        f.update(&[(1, Vec2::new(5.0, 1.0))], 3.0, 0.5, 10.0);
        assert!(f.is_empty(), "a 4 m jump is another person, not a stride");
        let made = f.update(&[(1, Vec2::new(5.0, 2.2))], 3.1, 0.5, 10.0);
        assert_eq!(made, 2, "1.2 m walked: two prints in one update");
    }

    fn hand(at: Vec2, touching: Option<bool>) -> HandSample {
        HandSample { person: 1, hand: 1, at, touching }
    }

    fn popts(hold: f32) -> PaintOpts<'static> {
        PaintOpts { hold, continuous: false, palette: None, fallback: [[0.1, 0.8, 1.0], [1.0, 0.2, 0.6]] }
    }

    #[test]
    fn holding_still_for_the_hold_time_starts_a_stroke() {
        let mut d = Drawing::default();
        let at = Vec2::new(0.4, 0.5);
        for i in 0..=8 {
            d.update(&[hand(at, None)], i as f64 * 0.033, &popts(0.3));
        }
        assert!(d.strokes().is_empty(), "0.26 s is not long enough");
        d.update(&[hand(at, None)], 0.31, &popts(0.3));
        assert_eq!(d.strokes().len(), 1, "held for 0.3 s");
        for i in 1..=10 {
            d.update(&[hand(at + Vec2::new(0.02 * i as f32, 0.0), None)], 0.31 + i as f64 * 0.033, &popts(0.3));
        }
        assert_eq!(d.strokes()[0].points.len(), 11);
        assert_eq!(d.strokes()[0].rgb, [1.0, 0.2, 0.6], "right hand: colour B");
        let segs = d.take_segments();
        assert_eq!(segs.len(), 11, "a dot, then ten pieces");
        assert!(d.take_segments().is_empty());
        d.update(&[hand(Vec2::new(1.3, 0.5), None)], 1.0, &popts(0.3));
        assert_eq!(d.painting(), 0, "leaving the surface ends the stroke");
    }

    #[test]
    fn moving_hands_never_start_a_stroke_and_touching_starts_at_once() {
        let mut d = Drawing::default();
        for i in 0..30 {
            d.update(&[hand(Vec2::new(0.1 + 0.05 * i as f32 % 0.8, 0.5), None)], i as f64 * 0.033, &popts(0.3));
        }
        assert!(d.strokes().is_empty(), "waving across the surface");
        d.update(&[hand(Vec2::new(0.5, 0.5), Some(false))], 2.0, &popts(0.3));
        assert!(d.strokes().is_empty(), "not near the wall");
        d.update(&[hand(Vec2::new(0.5, 0.5), Some(true))], 2.1, &popts(0.3));
        d.update(&[hand(Vec2::new(0.55, 0.5), Some(true))], 2.15, &popts(0.3));
        assert_eq!(d.strokes().len(), 1);
        d.update(&[], 2.6, &popts(0.3));
        d.update(&[hand(Vec2::new(0.6, 0.5), Some(true))], 2.7, &popts(0.3));
        assert_eq!(d.strokes().len(), 2, "lost for 0.45 s: a new stroke");
        let g = d.generation;
        d.clear();
        assert!(d.strokes().is_empty() && d.generation == g + 1);
    }

    #[test]
    fn faded_strokes_are_forgotten_and_persisting_ones_kept() {
        let mut d = Drawing::default();
        d.update(&[hand(Vec2::splat(0.5), Some(true))], 0.0, &popts(0.3));
        d.update(&[], 1.0, &popts(0.3));
        d.forget_faded(5.0, 0.0);
        assert_eq!(d.strokes().len(), 1, "fade 0 keeps strokes");
        d.forget_faded(5.0, 3.0);
        assert!(d.strokes().is_empty());
    }

    #[test]
    fn the_camera_view_fills_mirrors_and_crops() {
        let view = CameraView::default();
        let m = view.to_camera(16.0 / 9.0, 16.0 / 9.0);
        assert!(map_point(&m, Vec2::ZERO).unwrap().distance(Vec2::new(1.0, 0.0)) < 1e-6, "mirrored");
        let square = CameraView { mirror: false, ..CameraView::default() }.to_camera(1.0, 16.0 / 9.0);
        let left = map_point(&square, Vec2::ZERO).unwrap();
        assert!((left.x - (1.0 - 9.0 / 16.0) / 2.0).abs() < 1e-5 && left.y.abs() < 1e-6, "centre band: {left}");
        let crop =
            CameraView { crop: [0.5, 0.0, 1.0, 1.0], fit: ViewFit::Stretch, flip: true, ..CameraView::default() };
        let m = crop.to_camera(2.0, 16.0 / 9.0);
        assert!(map_point(&m, Vec2::new(0.0, 0.0)).unwrap().distance(Vec2::new(1.0, 1.0)) < 1e-6);
        assert!(CameraView { crop: [0.5, 0.0, 0.52, 1.0], ..CameraView::default() }.check("S1").is_err());
        let mapping = FxMapping::picture(&view, 16.0 / 9.0, 16.0 / 9.0, Vec2::new(3.0, 1.7));
        let back = mapping.camera_to_content(Vec2::new(0.25, 0.5)).unwrap();
        assert!(back.distance(Vec2::new(0.75, 0.5)) < 1e-6);
    }

    #[test]
    fn effect_settings_are_checked_by_name() {
        assert!(SilhouetteFx::default().check("S1").is_ok());
        let e = SilhouetteFx { glow: 1.5, ..Default::default() }.check("S1").unwrap_err();
        assert!(e.contains("glow"), "{e}");
        assert!(SilhouetteFx { lines: 4, ..Default::default() }.check("S1").unwrap_err().contains("lines"));
        let bad = SilhouetteFx { backdrop: Backdrop::Video { path: "a.png".into() }, ..Default::default() };
        assert!(bad.check("S1").unwrap_err().contains("MP4"));
        assert!(FollowSpotFx { size: 0.0, ..Default::default() }.check("S2").unwrap_err().contains("size"));
        assert!(FootstepsFx { spacing: 3.0, ..Default::default() }.check("S3").unwrap_err().contains("spacing"));
        assert!(DrawingFx { hold: 5.0, ..Default::default() }.check("S4").unwrap_err().contains("hold"));
        assert!(check_video_path("clip.MOV").is_ok() && check_video_path("x.gif").is_err());
        for s in SilhouetteStyle::ALL {
            assert_eq!(SilhouetteStyle::parse(s.key()), Some(s));
            assert!(!SilhouetteFx::with_style(s).style_sliders().is_empty());
        }
        let mut fx = SilhouetteFx::default();
        for name in SILHOUETTE_PARAMS {
            assert!(fx.param_mut(name).is_some(), "{name}");
        }
        assert_eq!(Palette::parse("lava"), Some(Palette::Lava));
        assert_eq!(VideoLoop::parse("ping-pong"), Some(VideoLoop::PingPong));
        assert!(DrawingFx { spread: 2.0, ..Default::default() }.check("S4").unwrap_err().contains("spread"));
        let empty = DrawPalette { on: true, colors: vec![], ..Default::default() };
        assert!(check_palette("S4", &empty).unwrap_err().contains("at least one"));
    }

    #[test]
    fn a_drawable_wall_with_the_feature_off_saves_as_it_always_did() {
        // A default wall leaves out every new key, so projects that predate the feature stay
        // byte-identical and reload unchanged.
        let def = DrawingFx::default();
        let ron = ron::ser::to_string(&def).unwrap();
        for key in ["style", "spread", "palette", "drips"] {
            assert!(!ron.contains(key), "default wall still mentions '{key}': {ron}");
        }
        assert_eq!(ron::from_str::<DrawingFx>(&ron).unwrap(), def, "an old file reloads unchanged");
        assert_eq!(BrushStyle::parse("spray"), Some(BrushStyle::Spray));
        assert_eq!(PalettePos::parse("top"), Some(PalettePos::Top));
    }

    #[test]
    fn draw_palette_hit_test_boundaries() {
        let p = DrawPalette { on: true, position: PalettePos::Bottom, colors: vec![[0.0; 3]; 4] };
        let y = 1.0 - PALETTE_BAND / 2.0; // inside the bottom band
        assert_eq!(p.hit(Vec2::new(0.0, y)), Some(0), "left edge picks the first swatch");
        assert_eq!(p.hit(Vec2::new(0.5, y)), Some(2), "the middle picks a middle swatch");
        assert_eq!(p.hit(Vec2::new(0.999, y)), Some(3), "near the right edge: the last swatch");
        assert_eq!(p.hit(Vec2::new(1.0, y)), Some(3), "exactly x=1 never overflows past the last swatch");
        // Outside the band or off the wall: nothing.
        assert_eq!(p.hit(Vec2::new(0.5, 1.0 - PALETTE_BAND - 0.01)), None, "above the bottom band");
        assert_eq!(p.hit(Vec2::new(0.5, 0.2)), None, "the middle of the wall is not the strip");
        assert_eq!(p.hit(Vec2::new(-0.01, y)), None, "left of the wall");
        assert_eq!(p.hit(Vec2::new(1.01, y)), None, "right of the wall");
        assert_eq!(p.hit(Vec2::new(f32::NAN, y)), None, "a non-finite x picks nothing");
        assert_eq!(p.hit(Vec2::new(0.5, f32::INFINITY)), None, "a non-finite y picks nothing");
        // Off, or with no swatches: nothing.
        assert_eq!(
            DrawPalette { on: false, ..p.clone() }.hit(Vec2::new(0.5, y)),
            None,
            "a hidden palette picks nothing"
        );
        assert_eq!(DrawPalette { colors: vec![], ..p.clone() }.hit(Vec2::new(0.5, y)), None, "no swatches: nothing");
        // Top position: the band is at the top.
        let top = DrawPalette { position: PalettePos::Top, ..p.clone() };
        assert_eq!(top.hit(Vec2::new(0.5, PALETTE_BAND / 2.0)), Some(2), "the top band picks");
        assert_eq!(top.hit(Vec2::new(0.5, PALETTE_BAND + 0.01)), None, "below the top band");
        assert_eq!(top.hit(Vec2::new(0.5, y)), None, "the top palette ignores the bottom band");
        // More colours than are shown: a hit never indexes past the shown swatches.
        let many = DrawPalette { on: true, position: PalettePos::Bottom, colors: vec![[0.0; 3]; MAX_SWATCHES + 8] };
        assert_eq!(many.hit(Vec2::new(0.999, y)), Some(MAX_SWATCHES - 1), "only the shown swatches are hittable");
    }

    #[test]
    fn spray_and_palette_round_trip_when_on() {
        let fx = DrawingFx {
            style: BrushStyle::Spray,
            spread: 0.8,
            drips: true,
            palette: DrawPalette {
                on: true,
                position: PalettePos::Top,
                colors: vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            },
            ..Default::default()
        };
        let ron = ron::ser::to_string(&fx).unwrap();
        assert!(ron.contains("style") && ron.contains("palette") && ron.contains("drips"));
        assert_eq!(ron::from_str::<DrawingFx>(&ron).unwrap(), fx);
    }
}
