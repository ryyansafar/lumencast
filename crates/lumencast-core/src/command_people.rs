//! The commands of the Video source and the sources that follow people, plus the people
//! commands themselves:
//! - saved settings: `video`, `silhouette`, `fx`, `react-input`, `follow-viewer`, `tracking`,
//!   `simulate`;
//! - live commands a running editor answers (`people`, `phone-camera`, `learn-background`,
//!   `clear`, `play`, `pause`, `restart`, `seek`): they change what the outputs show or the
//!   editor's own settings, never the project.

use crate::command::{num, ranged, strip_quotes, Command};
use crate::command_source::{camera_name, rest_of_line};
use crate::effects::{
    check_video_path, Backdrop, BrushStyle, FxSpace, Palette, PalettePos, SilhouetteFx, SilhouetteStyle, SpotAt,
    VideoLoop, ViewFit, MAX_SWATCHES, SILHOUETTE_PARAMS, THRESHOLD_RANGE, TRAIL_RANGE, VIDEO_SPEED_RANGE,
};
use crate::error::CoreError;
use crate::people_setup::{SimMotion, MAX_SIM_PEOPLE};
use crate::project::Project;
use crate::source::{check_image_path, ReactInput, SourceKind};
use crate::surface::Surface;

/// The reply of hosts that cannot answer a live command (`lumencast-cli` offline, plain `apply`).
pub const NEEDS_EDITOR: &str = "this needs a running editor (lumencast) watching the cameras";

/// One people or video command (see the module docs).
#[derive(Clone, Debug, PartialEq)]
pub enum PeopleCmd {
    VideoSpeed {
        id: u32,
        speed: f32,
    },
    VideoLoop {
        id: u32,
        mode: VideoLoop,
    },
    Silhouette {
        id: u32,
        setting: SilSetting,
    },
    Fx {
        id: u32,
        setting: FxSetting,
    },
    ReactInput {
        id: u32,
        input: ReactInput,
    },
    FollowViewer {
        id: u32,
        on: bool,
    },
    /// Tracking for a camera (`None`: the first camera found).
    Tracking {
        camera: Option<String>,
        on: bool,
    },
    /// Pose keypoints for a camera.
    Pose {
        camera: Option<String>,
        on: bool,
    },
    Simulate {
        on: bool,
        people: Option<u32>,
        motion: Option<SimMotion>,
    },
    /// A virtual camera exactly at a projector's lens (first in the list, so it is the default
    /// camera while simulating).
    SimAtProjector {
        projector: u32,
    },
    /// How long a person the camera loses is kept (`None`: report it).
    Hold {
        seconds: Option<f32>,
    },
    /// Listen for sensors (people from radars, phones and tools on the sensor bus): on, off,
    /// or `None` to report it. A project setting (the Cameras panel's "Listen for sensors").
    Sensors {
        on: Option<bool>,
    },
    /// Live: list the people seen.
    People,
    /// Live: the editor's phone camera page on or off (`None`: report it). An editor setting,
    /// never part of the project.
    PhoneCamera {
        on: Option<bool>,
    },
    /// Live: learn the empty room now.
    LearnBackground {
        camera: Option<String>,
    },
    /// Live: wipe a Drawable wall.
    Clear {
        id: u32,
    },
    /// Live: video transport.
    Play {
        id: u32,
    },
    Pause {
        id: u32,
    },
    Restart {
        id: u32,
    },
    Seek {
        id: u32,
        seconds: f32,
    },
}

/// A Silhouette setting.
#[derive(Clone, Debug, PartialEq)]
pub enum SilSetting {
    Style(SilhouetteStyle),
    Palette(Palette),
    /// One of [`SILHOUETTE_PARAMS`] (0..1, the threshold 0.05..0.95).
    Param(String, f32),
    /// echo, outline, cutout or distort.
    Flag(String, bool),
    Lines(u32),
    Trail(f32),
    Backdrop(Backdrop),
}

/// A setting of any people source (camera view) or of Follow spot, Footsteps or Drawable wall.
#[derive(Clone, Debug, PartialEq)]
pub enum FxSetting {
    /// size, softness, intensity, spacing, fade, brush, reach or hold.
    Param(String, f32),
    At(SpotAt),
    Camera(Option<String>),
    Mirror(bool),
    Flip(bool),
    Crop([f32; 4]),
    Fit(ViewFit),
    Space(FxSpace),
    /// The drawing camera of the surface's projector: `None` is Auto, `Some(None)` the first
    /// camera found.
    DrawCamera(Option<Option<String>>),
    DrawWhen(crate::draw_setup::DrawWhen),
    Cursor(bool),
    /// Drawable wall: Marker or Spray brush.
    BrushStyle(crate::effects::BrushStyle),
    /// Drawable wall: let heavy spray paint drip downward.
    Drips(bool),
    /// Drawable wall: the on-wall colour palette.
    Palette(PaletteSetting),
}

/// A change to a Drawable wall's on-wall palette.
#[derive(Clone, Debug, PartialEq)]
pub enum PaletteSetting {
    On(bool),
    Position(crate::effects::PalettePos),
    Colors(Vec<[f32; 3]>),
}

impl FxSetting {
    /// Kept per projector (the drawing camera), not on the surface.
    pub fn is_drawing_camera(&self) -> bool {
        matches!(self, FxSetting::DrawCamera(_) | FxSetting::DrawWhen(_) | FxSetting::Cursor(_))
    }
}

impl PeopleCmd {
    /// Answered by a running editor; never changes the project.
    pub fn is_live(&self) -> bool {
        matches!(
            self,
            PeopleCmd::People
                | PeopleCmd::PhoneCamera { .. }
                | PeopleCmd::LearnBackground { .. }
                | PeopleCmd::Clear { .. }
                | PeopleCmd::Play { .. }
                | PeopleCmd::Pause { .. }
                | PeopleCmd::Restart { .. }
                | PeopleCmd::Seek { .. }
        )
    }

    /// The surface the command is about, if any.
    pub fn surface(&self) -> Option<u32> {
        match self {
            PeopleCmd::VideoSpeed { id, .. }
            | PeopleCmd::VideoLoop { id, .. }
            | PeopleCmd::Silhouette { id, .. }
            | PeopleCmd::Fx { id, .. }
            | PeopleCmd::ReactInput { id, .. }
            | PeopleCmd::FollowViewer { id, .. }
            | PeopleCmd::Clear { id }
            | PeopleCmd::Play { id }
            | PeopleCmd::Pause { id }
            | PeopleCmd::Restart { id }
            | PeopleCmd::Seek { id, .. } => Some(*id),
            _ => None,
        }
    }
}

fn on_off(word: Option<&&str>) -> Result<bool, CoreError> {
    match word.map(|w| w.to_ascii_lowercase()) {
        Some(w) if ["on", "1", "true", "yes"].contains(&w.as_str()) => Ok(true),
        Some(w) if ["off", "0", "false", "no"].contains(&w.as_str()) => Ok(false),
        _ => Err(CoreError::Parse("expected on or off".into())),
    }
}

fn sid(words: &[&str], i: usize) -> Result<u32, CoreError> {
    let w = words.get(i).ok_or_else(|| CoreError::Parse("missing surface id".into()))?;
    w.strip_prefix(['s', 'S'])
        .unwrap_or(w)
        .parse()
        .map_err(|_| CoreError::Parse(format!("'{w}' is not a valid surface id")))
}

/// `source <surface> video|silhouette|follow-spot|footsteps|drawing ...`, or `None` when the
/// kind is not one of these.
pub(crate) fn parse_source_kind(line: &str, kind: &str, words: &[&str]) -> Option<Result<SourceKind, CoreError>> {
    Some(match kind {
        "video" | "movie" => {
            let path = strip_quotes(rest_of_line(line, 3)).to_string();
            check_video_path(&path).map(|()| SourceKind::video(path)).map_err(CoreError::Invalid)
        }
        "silhouette" | "silhouettes" => match words.get(3) {
            None => Ok(SourceKind::Silhouette(Box::default())),
            Some(w) => SilhouetteStyle::parse(w)
                .map(|s| SourceKind::Silhouette(Box::new(SilhouetteFx::with_style(s))))
                .ok_or_else(|| CoreError::Parse(format!("unknown silhouette style '{w}' ({})", style_names()))),
        },
        "follow-spot" | "followspot" | "spot" | "spotlight" => Ok(SourceKind::FollowSpot(Default::default())),
        "footsteps" | "footprints" | "steps" => Ok(SourceKind::Footsteps(Default::default())),
        "drawing" | "drawable" | "draw" | "drawable-wall" => Ok(SourceKind::Drawing(Default::default())),
        _ => return None,
    })
}

fn style_names() -> String {
    SilhouetteStyle::ALL.iter().map(|s| s.key()).collect::<Vec<_>>().join(", ")
}

/// Parses a people command, or returns `None` when `verb` is not one.
pub(crate) fn parse_people(verb: &str, line: &str, words: &[&str]) -> Option<Result<Command, CoreError>> {
    let cmd = match verb {
        "video" => parse_video(words),
        "silhouette" => parse_silhouette(line, words),
        "fx" => parse_fx(line, words),
        "react-input" => sid(words, 1).and_then(|id| {
            let w = words.get(2).ok_or_else(|| CoreError::Parse("expected movement, people or nearest".into()))?;
            let input = ReactInput::parse(w).ok_or_else(|| {
                CoreError::Parse(format!("unknown react input '{w}' (use movement, people or nearest)"))
            })?;
            Ok(PeopleCmd::ReactInput { id, input })
        }),
        "follow-viewer" => sid(words, 1).and_then(|id| Ok(PeopleCmd::FollowViewer { id, on: on_off(words.get(2))? })),
        "tracking" | "pose" => parse_camera_switch(verb, words),
        "simulate" | "sim" => parse_simulate(words),
        "people" => Ok(PeopleCmd::People),
        "people-hold" | "hold-people" => match words.get(1) {
            None => Ok(PeopleCmd::Hold { seconds: None }),
            Some(_) => {
                let (lo, hi) = crate::people_hold::HOLD_RANGE;
                ranged(words, 1, "hold people for (s)", lo, hi).map(|s| PeopleCmd::Hold { seconds: Some(s) })
            }
        },
        "sensors" | "sensor-bus" => match words.get(1) {
            None => Ok(PeopleCmd::Sensors { on: None }),
            w => on_off(w).map(|on| PeopleCmd::Sensors { on: Some(on) }),
        },
        "phone-camera" | "phone-cam" => match words.get(1) {
            None => Ok(PeopleCmd::PhoneCamera { on: None }),
            w => on_off(w).map(|on| PeopleCmd::PhoneCamera { on: Some(on) }),
        },
        "learn-background" | "learn" => Ok(PeopleCmd::LearnBackground { camera: camera_name(rest_of_line(line, 1)) }),
        "clear" => sid(words, 1).map(|id| PeopleCmd::Clear { id }),
        "play" => sid(words, 1).map(|id| PeopleCmd::Play { id }),
        "pause" => sid(words, 1).map(|id| PeopleCmd::Pause { id }),
        "restart" => sid(words, 1).map(|id| PeopleCmd::Restart { id }),
        "seek" => sid(words, 1)
            .and_then(|id| Ok(PeopleCmd::Seek { id, seconds: ranged(words, 2, "seconds", 0.0, 86_400.0)? })),
        _ => return None,
    };
    Some(cmd.map(Command::People))
}

fn parse_video(words: &[&str]) -> Result<PeopleCmd, CoreError> {
    let id = sid(words, 1)?;
    match words.get(2).map(|w| w.to_ascii_lowercase()).as_deref() {
        Some("speed") => {
            let (lo, hi) = VIDEO_SPEED_RANGE;
            Ok(PeopleCmd::VideoSpeed { id, speed: ranged(words, 3, "video speed", lo, hi)? })
        }
        Some("loop") => {
            let w = words.get(3).ok_or_else(|| CoreError::Parse("expected loop, once or pingpong".into()))?;
            let mode = VideoLoop::parse(w)
                .ok_or_else(|| CoreError::Parse(format!("unknown loop mode '{w}' (use loop, once or pingpong)")))?;
            Ok(PeopleCmd::VideoLoop { id, mode })
        }
        Some("play") => Ok(PeopleCmd::Play { id }),
        Some("pause") => Ok(PeopleCmd::Pause { id }),
        Some("restart") => Ok(PeopleCmd::Restart { id }),
        Some("seek") => Ok(PeopleCmd::Seek { id, seconds: ranged(words, 3, "seconds", 0.0, 86_400.0)? }),
        _ => Err(CoreError::Parse(format!(
            "use 'video {id} speed <0.1..4>', 'video {id} loop loop|once|pingpong', play, pause, restart or seek <s>"
        ))),
    }
}

fn parse_silhouette(line: &str, words: &[&str]) -> Result<PeopleCmd, CoreError> {
    let id = sid(words, 1)?;
    let key = words.get(2).map(|w| w.to_ascii_lowercase()).unwrap_or_default();
    let setting = match key.as_str() {
        "style" => {
            let w = words.get(3).ok_or_else(|| CoreError::Parse(format!("missing style ({})", style_names())))?;
            SilSetting::Style(
                SilhouetteStyle::parse(w)
                    .ok_or_else(|| CoreError::Parse(format!("unknown silhouette style '{w}' ({})", style_names())))?,
            )
        }
        "palette" => {
            let w = words.get(3).ok_or_else(|| CoreError::Parse("missing palette".into()))?;
            let names: Vec<&str> = Palette::ALL.iter().map(|p| p.label()).collect();
            SilSetting::Palette(
                Palette::parse(w)
                    .ok_or_else(|| CoreError::Parse(format!("unknown palette '{w}' ({})", names.join(", "))))?,
            )
        }
        "echo" | "outline" | "cutout" | "distort" => SilSetting::Flag(key.clone(), on_off(words.get(3))?),
        "lines" => {
            let n: u32 = num(words, 3, "number of lines")?;
            if !(1..=3).contains(&n) {
                return Err(CoreError::Invalid(format!("lines must be 1, 2 or 3, got {n}")));
            }
            SilSetting::Lines(n)
        }
        "trail" => SilSetting::Trail(ranged(words, 3, "trail (s)", TRAIL_RANGE.0, TRAIL_RANGE.1)?),
        "backdrop" => SilSetting::Backdrop(match words.get(3).map(|w| w.to_ascii_lowercase()).as_deref() {
            Some("pattern") | None => Backdrop::Pattern,
            Some("image") => {
                let path = strip_quotes(rest_of_line(line, 4)).to_string();
                check_image_path(&path).map_err(CoreError::Invalid)?;
                Backdrop::Image { path }
            }
            Some("video") => {
                let path = strip_quotes(rest_of_line(line, 4)).to_string();
                check_video_path(&path).map_err(CoreError::Invalid)?;
                Backdrop::Video { path }
            }
            Some(w) => return Err(CoreError::Parse(format!("unknown backdrop '{w}' (use pattern, image <file> or video <file>)"))),
        }),
        name if SilhouetteFx::default().param_mut(name).is_some() => {
            let (lo, hi) = if name == "threshold" { THRESHOLD_RANGE } else { (0.0, 1.0) };
            SilSetting::Param(name.to_string(), ranged(words, 3, name, lo, hi)?)
        }
        "" => return Err(CoreError::Parse("expected style, palette, echo, outline, ... and a value".into())),
        other => {
            return Err(CoreError::Parse(format!(
                "unknown silhouette setting '{other}' (use style, palette, echo, outline, cutout, distort, lines, trail, backdrop or {})",
                SILHOUETTE_PARAMS.join(", ")
            )))
        }
    };
    Ok(PeopleCmd::Silhouette { id, setting })
}

/// The 0..1-or-metres settings of Follow spot, Footsteps and Drawable wall, with their ranges.
fn fx_range(name: &str) -> Option<(f32, f32)> {
    use crate::effects::*;
    Some(match name {
        "size" => (0.1, 2.0),
        "softness" | "intensity" => (0.0, 1.0),
        "spacing" => STEP_SPACING_RANGE,
        "fade" => (0.0, 120.0),
        "brush" => BRUSH_RANGE,
        "reach" => REACH_RANGE,
        "hold" => HOLD_RANGE,
        "spread" => SPREAD_RANGE,
        _ => return None,
    })
}

/// A `#rrggbb` or `rrggbb` colour (also `#rgb`) to linear-ish 0..1 values, like the `color`
/// command takes.
fn parse_hex(s: &str) -> Option<[f32; 3]> {
    let h = s.trim().trim_start_matches('#');
    // Only ASCII hex digits: guarantees `h.len()` is a char count so the byte slices below land on
    // char boundaries (a multi-byte char like '€' used to panic here), and rejects the leading `+`
    // that `u8::from_str_radix` would otherwise accept.
    if h.is_empty() || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let bytes = match h.len() {
        3 => h.chars().map(|c| u8::from_str_radix(&format!("{c}{c}"), 16)).collect::<Result<Vec<_>, _>>().ok()?,
        6 => (0..3).map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16)).collect::<Result<Vec<_>, _>>().ok()?,
        _ => return None,
    };
    Some([f32::from(bytes[0]) / 255.0, f32::from(bytes[1]) / 255.0, f32::from(bytes[2]) / 255.0])
}

fn parse_fx(line: &str, words: &[&str]) -> Result<PeopleCmd, CoreError> {
    let id = sid(words, 1)?;
    let key = words.get(2).map(|w| w.to_ascii_lowercase()).unwrap_or_default();
    let setting = match key.as_str() {
        "at" => {
            let w = words.get(3).ok_or_else(|| CoreError::Parse("expected body, feet or head".into()))?;
            FxSetting::At(SpotAt::parse(w).ok_or_else(|| CoreError::Parse(format!("unknown spot place '{w}' (body, feet or head)")))?)
        }
        "camera" => FxSetting::Camera(camera_name(rest_of_line(line, 3))),
        "mirror" => FxSetting::Mirror(on_off(words.get(3))?),
        "flip" => FxSetting::Flip(on_off(words.get(3))?),
        "crop" => {
            let c = |i: usize, what: &str| ranged(words, i, what, 0.0, 1.0);
            FxSetting::Crop([c(3, "crop x0")?, c(4, "crop y0")?, c(5, "crop x1")?, c(6, "crop y1")?])
        }
        "fit" => FxSetting::Fit(match words.get(3).map(|w| w.to_ascii_lowercase()).as_deref() {
            Some("fill") => ViewFit::Fill,
            Some("stretch") => ViewFit::Stretch,
            _ => return Err(CoreError::Parse("expected fill or stretch".into())),
        }),
        "space" | "mode" => {
            let w = words.get(3).ok_or_else(|| CoreError::Parse("expected auto, picture or room".into()))?;
            FxSetting::Space(FxSpace::parse(w).ok_or_else(|| CoreError::Parse(format!("unknown space '{w}' (auto, aligned, picture or room)")))?)
        }
        "draw-camera" | "drawing-camera" => {
            let text = rest_of_line(line, 3).trim();
            if text.is_empty() {
                return Err(CoreError::Parse("expected a camera name, default or auto".into()));
            }
            FxSetting::DrawCamera((!text.eq_ignore_ascii_case("auto")).then(|| camera_name(text)))
        }
        "draw-when" => {
            let w = words.get(3).ok_or_else(|| CoreError::Parse("expected auto, touching or held".into()))?;
            FxSetting::DrawWhen(
                crate::draw_setup::DrawWhen::parse(w)
                    .ok_or_else(|| CoreError::Parse(format!("unknown draw-when '{w}' (auto, touching or held)")))?,
            )
        }
        "cursor" => FxSetting::Cursor(on_off(words.get(3))?),
        "brush-style" | "brushstyle" | "style" => {
            let w = words.get(3).ok_or_else(|| CoreError::Parse("expected marker or spray".into()))?;
            FxSetting::BrushStyle(
                BrushStyle::parse(w).ok_or_else(|| CoreError::Parse(format!("unknown brush style '{w}' (marker or spray)")))?,
            )
        }
        "drips" => FxSetting::Drips(on_off(words.get(3))?),
        "palette" => FxSetting::Palette(parse_palette(words)?),
        name => match fx_range(name) {
            Some((lo, hi)) => FxSetting::Param(name.to_string(), ranged(words, 3, name, lo, hi)?),
            None => {
                return Err(CoreError::Parse(format!(
                    "unknown setting '{name}' (use camera, mirror, flip, crop, fit, space, size, softness, intensity, at, spacing, fade, brush, spread, reach, hold, brush-style, drips, palette, draw-camera, draw-when or cursor)"
                )))
            }
        },
    };
    Ok(PeopleCmd::Fx { id, setting })
}

fn parse_palette(words: &[&str]) -> Result<PaletteSetting, CoreError> {
    let what = words.get(3).map(|w| w.to_ascii_lowercase()).unwrap_or_default();
    match what.as_str() {
        "on" => Ok(PaletteSetting::On(true)),
        "off" => Ok(PaletteSetting::On(false)),
        "position" | "pos" => {
            let w = words.get(4).ok_or_else(|| CoreError::Parse("expected bottom or top".into()))?;
            Ok(PaletteSetting::Position(
                PalettePos::parse(w)
                    .ok_or_else(|| CoreError::Parse(format!("unknown position '{w}' (bottom or top)")))?,
            ))
        }
        "colors" | "colours" => {
            let colors: Vec<[f32; 3]> = words[4.min(words.len())..]
                .iter()
                .map(|w| parse_hex(w).ok_or_else(|| CoreError::Parse(format!("'{w}' is not a #rrggbb colour"))))
                .collect::<Result<_, _>>()?;
            if colors.is_empty() {
                return Err(CoreError::Parse("expected one or more #rrggbb colours".into()));
            }
            if colors.len() > MAX_SWATCHES {
                return Err(CoreError::Invalid(format!("at most {MAX_SWATCHES} palette colours")));
            }
            Ok(PaletteSetting::Colors(colors))
        }
        "" => Err(CoreError::Parse("expected on, off, position or colors".into())),
        other => Err(CoreError::Parse(format!("unknown palette setting '{other}' (on, off, position or colors)"))),
    }
}

fn parse_camera_switch(verb: &str, words: &[&str]) -> Result<PeopleCmd, CoreError> {
    let usage = || CoreError::Parse(format!("use '{verb} [camera] on|off'"));
    let (last, rest) = words[1..].split_last().ok_or_else(usage)?;
    let on = on_off(Some(last))?;
    let camera = camera_name(&rest.join(" "));
    Ok(if verb == "pose" { PeopleCmd::Pose { camera, on } } else { PeopleCmd::Tracking { camera, on } })
}

fn parse_simulate(words: &[&str]) -> Result<PeopleCmd, CoreError> {
    if words.get(1).is_some_and(|w| w.eq_ignore_ascii_case("at-projector")) {
        let w = words.get(2).copied().unwrap_or("1");
        let digits = w.strip_prefix(['p', 'P']).unwrap_or(w);
        let projector = digits.parse().map_err(|_| CoreError::Parse(format!("'{w}' is not a valid projector id")))?;
        return Ok(PeopleCmd::SimAtProjector { projector });
    }
    let on = on_off(words.get(1))?;
    let mut people = None;
    let mut motion = None;
    for w in words.iter().skip(2) {
        if let Ok(n) = w.parse::<u32>() {
            if !(1..=MAX_SIM_PEOPLE).contains(&n) {
                return Err(CoreError::Invalid(format!("the simulation runs 1 to {MAX_SIM_PEOPLE} people, got {n}")));
            }
            people = Some(n);
        } else {
            motion = Some(SimMotion::parse(w).ok_or_else(|| {
                CoreError::Parse(format!("unknown motion '{w}' (mixed, walk, stand, wave, touch, crouch, jump, turn)"))
            })?);
        }
    }
    Ok(PeopleCmd::Simulate { on, people, motion })
}

fn not_people(id: u32) -> CoreError {
    CoreError::Invalid(format!(
        "surface {id} does not follow people; use 'source {id} silhouette' (or follow-spot, footsteps, drawing) first"
    ))
}

fn apply_silhouette(fx: &mut SilhouetteFx, setting: &SilSetting) {
    match setting {
        SilSetting::Style(s) => fx.style = *s,
        SilSetting::Palette(p) => fx.palette = *p,
        SilSetting::Param(name, v) => {
            if let Some(slot) = fx.param_mut(name) {
                *slot = *v;
            }
        }
        SilSetting::Flag(name, on) => match name.as_str() {
            "echo" => fx.echo = *on,
            "outline" => fx.outline = *on,
            "cutout" => fx.cutout = *on,
            _ => fx.distort = *on,
        },
        SilSetting::Lines(n) => fx.lines = *n,
        SilSetting::Trail(t) => fx.trail = *t,
        SilSetting::Backdrop(b) => fx.backdrop = b.clone(),
    }
}

fn apply_fx(kind: &mut SourceKind, id: u32, setting: &FxSetting) -> Result<(), CoreError> {
    let view = kind.camera_view_mut().ok_or_else(|| not_people(id))?;
    match setting {
        FxSetting::Camera(c) => view.camera = c.clone(),
        FxSetting::Mirror(on) => view.mirror = *on,
        FxSetting::Flip(on) => view.flip = *on,
        FxSetting::Crop(c) => view.crop = *c,
        FxSetting::Fit(f) => view.fit = *f,
        FxSetting::Space(s) => view.space = *s,
        FxSetting::DrawCamera(_) | FxSetting::DrawWhen(_) | FxSetting::Cursor(_) => {
            return Err(CoreError::Invalid("the drawing camera is kept per projector".into()))
        }
        FxSetting::BrushStyle(style) => match kind {
            SourceKind::Drawing(fx) => fx.style = *style,
            _ => {
                return Err(CoreError::Invalid(format!(
                    "brush-style is a Drawable wall setting; surface {id} is not one"
                )))
            }
        },
        FxSetting::Drips(on) => match kind {
            SourceKind::Drawing(fx) => fx.drips = *on,
            _ => return Err(CoreError::Invalid(format!("drips is a Drawable wall setting; surface {id} is not one"))),
        },
        FxSetting::Palette(setting) => match kind {
            SourceKind::Drawing(fx) => match setting {
                PaletteSetting::On(on) => fx.palette.on = *on,
                PaletteSetting::Position(p) => fx.palette.position = *p,
                PaletteSetting::Colors(c) => fx.palette.colors = c.clone(),
            },
            _ => {
                return Err(CoreError::Invalid(format!("palette is a Drawable wall setting; surface {id} is not one")))
            }
        },
        FxSetting::At(at) => match kind {
            SourceKind::FollowSpot(fx) => fx.at = *at,
            _ => return Err(CoreError::Invalid(format!("'at' is a Follow spot setting; surface {id} is not one"))),
        },
        FxSetting::Param(name, v) => {
            let slot = match (kind, name.as_str()) {
                (SourceKind::FollowSpot(fx), "size") => &mut fx.size,
                (SourceKind::FollowSpot(fx), "softness") => &mut fx.softness,
                (SourceKind::FollowSpot(fx), "intensity") => &mut fx.intensity,
                (SourceKind::Footsteps(fx), "spacing") => &mut fx.spacing,
                (SourceKind::Footsteps(fx), "fade") => &mut fx.fade,
                (SourceKind::Footsteps(fx), "size") => &mut fx.size,
                (SourceKind::Drawing(fx), "brush") => &mut fx.brush,
                (SourceKind::Drawing(fx), "fade") => &mut fx.fade,
                (SourceKind::Drawing(fx), "reach") => &mut fx.reach,
                (SourceKind::Drawing(fx), "hold") => &mut fx.hold,
                (SourceKind::Drawing(fx), "spread") => &mut fx.spread,
                (k, n) => return Err(CoreError::Invalid(format!("{} has no '{n}' setting", k.label()))),
            };
            *slot = *v;
        }
    }
    Ok(())
}

fn apply_to_surface(cmd: &PeopleCmd, s: &mut Surface, id: u32) -> Result<(), CoreError> {
    match cmd {
        PeopleCmd::VideoSpeed { speed: v, .. } => match &mut s.source.kind {
            SourceKind::Video { speed, .. } => *speed = *v,
            _ => {
                return Err(CoreError::Invalid(format!(
                    "surface {id} does not show a video; use 'source {id} video <file>' first"
                )))
            }
        },
        PeopleCmd::VideoLoop { mode, .. } => match &mut s.source.kind {
            SourceKind::Video { loop_mode, .. } => *loop_mode = *mode,
            _ => {
                return Err(CoreError::Invalid(format!(
                    "surface {id} does not show a video; use 'source {id} video <file>' first"
                )))
            }
        },
        PeopleCmd::Silhouette { setting, .. } => match &mut s.source.kind {
            SourceKind::Silhouette(fx) => apply_silhouette(fx, setting),
            _ => {
                return Err(CoreError::Invalid(format!(
                    "surface {id} is not a Silhouette; use 'source {id} silhouette' first"
                )))
            }
        },
        PeopleCmd::Fx { setting, .. } => apply_fx(&mut s.source.kind, id, setting)?,
        PeopleCmd::ReactInput { input, .. } => crate::command_source::react_mut(s, id)?.input = *input,
        PeopleCmd::FollowViewer { on, .. } => s.world.follow_viewer = *on,
        _ => unreachable!("not a surface command"),
    }
    let check = s.source.kind.check(&format!("surface {id}"));
    check.map_err(CoreError::Invalid)
}

/// Applies a people command to the project (live commands need a running editor).
pub(crate) fn apply_people(cmd: &PeopleCmd, project: &mut Project) -> Result<String, CoreError> {
    if cmd.is_live() {
        return Err(CoreError::Invalid(NEEDS_EDITOR.into()));
    }
    match cmd {
        PeopleCmd::Sensors { on } => {
            if let Some(on) = on {
                project.people.sensors = *on;
            }
            let state = if project.people.sensors {
                "on: people from radars, phones and tools on UDP 9100, OSC 9000 and WebSocket 9101 (running editor)"
            } else {
                "off"
            };
            Ok(format!("{}sensors {state}", if on.is_some() { "ok " } else { "" }))
        }
        PeopleCmd::Hold { seconds } => {
            if let Some(s) = seconds {
                project.people.hold_s = *s;
            }
            let s = project.people.hold_s;
            let what = if s > 0.0 { format!("{s:.1} s") } else { "not at all (dropped at once)".into() };
            Ok(format!("{}people the camera loses are held {what}", if seconds.is_some() { "ok " } else { "" }))
        }
        PeopleCmd::Tracking { camera, on } => {
            project.people.camera_mut(camera.as_deref()).tracking = *on;
            Ok(format!(
                "tracking {} on {}",
                if *on { "on" } else { "off" },
                camera.as_deref().unwrap_or("the first camera")
            ))
        }
        PeopleCmd::Pose { camera, on } => {
            project.people.camera_mut(camera.as_deref()).pose = *on;
            Ok(format!(
                "pose {} on {}",
                if *on { "on" } else { "off" },
                camera.as_deref().unwrap_or("the first camera")
            ))
        }
        PeopleCmd::SimAtProjector { projector } => {
            let p = project.projector(*projector).ok_or(CoreError::NoProjector(*projector))?;
            let (k, pose) = match project.space.projector(*projector) {
                Some(crate::space::ProjectorCalibration { intrinsics, pose: Some(pose), .. }) => (*intrinsics, *pose),
                _ => crate::space::placement_pinhole(&p.placement, p.width, p.height),
            };
            let name = format!("At P{projector}");
            let cam = crate::people_setup::VirtualCamera::at_projector(name.clone(), &k, &pose, p.aspect());
            // Reject a camera that could not be saved (e.g. a projector calibrated far from the
            // room origin), so the command fails cleanly instead of leaving a project that errors
            // on the next save.
            cam.check().map_err(CoreError::Invalid)?;
            let sim = &mut project.people.sim;
            sim.cameras.retain(|c| c.name != name);
            sim.cameras.insert(0, cam);
            Ok(format!(
                "virtual camera '{name}' at P{projector}'s lens (sim:{name}); while simulating it is the default camera"
            ))
        }
        PeopleCmd::Simulate { on, people, motion } => {
            let sim = &mut project.people.sim;
            sim.enabled = *on;
            if let Some(n) = people {
                sim.people = *n;
            }
            if let Some(m) = motion {
                sim.motion = *m;
            }
            if sim.cameras.is_empty() {
                sim.cameras.push(Default::default());
            }
            Ok(if *on {
                format!("simulating {} people ({})", sim.people, sim.motion.label().to_ascii_lowercase())
            } else {
                "simulation off".into()
            })
        }
        PeopleCmd::Fx { id, setting } if setting.is_drawing_camera() => apply_drawing_camera(project, *id, setting),
        _ => {
            let id = cmd.surface().expect("surface command");
            let before = project.surface(id).ok_or(CoreError::NoSurface(id))?.clone();
            let s = project.surface_mut(id).ok_or(CoreError::NoSurface(id))?;
            if let Err(e) = apply_to_surface(cmd, s, id) {
                *s = before;
                return Err(e);
            }
            let note = match cmd {
                PeopleCmd::FollowViewer { on: true, .. }
                    if !project.space.cameras.iter().any(|c| c.is_calibrated()) =>
                {
                    " (calibrate a camera to follow viewers; the fixed viewer is used until then)"
                }
                _ => "",
            };
            Ok(format!("ok surface {id}{note}"))
        }
    }
}

/// `fx <S> draw-camera|draw-when|cursor`: the drawing camera of a Drawable wall's projector.
fn apply_drawing_camera(project: &mut Project, id: u32, setting: &FxSetting) -> Result<String, CoreError> {
    let s = project.surface(id).ok_or(CoreError::NoSurface(id))?;
    let SourceKind::Drawing(fx) = &s.source.kind else {
        return Err(CoreError::Invalid(format!(
            "surface {id} is not a Drawable wall; use 'source {id} drawing' first"
        )));
    };
    let own_camera = fx.view.camera.clone();
    let p = project.owner_of(id).ok_or(CoreError::NoSurface(id))?;
    match setting {
        FxSetting::DrawCamera(None) => {
            project.people.drawing.retain(|d| d.projector != p);
            return Ok(format!("ok P{p} drawing camera: auto (each Drawable wall uses its own camera)"));
        }
        FxSetting::DrawCamera(Some(camera)) => project.people.draw_mut(p, camera.clone()).camera = camera.clone(),
        FxSetting::DrawWhen(w) => project.people.draw_mut(p, own_camera).when = *w,
        FxSetting::Cursor(on) => project.people.draw_mut(p, own_camera).cursor = *on,
        _ => {}
    }
    let d = project.people.draw(p).cloned().unwrap_or_default();
    d.check().map_err(CoreError::Invalid)?;
    let mut reply = format!("ok {} (every Drawable wall on P{p})", d.describe());
    if project.space.alignment(p, d.camera.as_deref()).is_none() {
        let cam = d.camera.as_deref().unwrap_or("default");
        reply.push_str(&format!(" (note: align it first: align-camera {p} {cam} touch)"));
    }
    Ok(reply)
}

#[cfg(test)]
mod hex_tests {
    use super::parse_hex;

    #[test]
    fn multibyte_input_is_rejected_not_a_panic() {
        // `fx <S> palette colors €€` used to slice a byte string on a non-char boundary and panic
        // on the UI thread, taking down the whole show. It must now just be refused.
        assert_eq!(parse_hex("€€"), None);
        assert_eq!(parse_hex("aéaaa"), None);
        assert_eq!(parse_hex("#€€€€€€"), None);
        assert_eq!(parse_hex("naïve!"), None);
    }

    #[test]
    fn leading_sign_and_non_hex_are_rejected() {
        assert_eq!(parse_hex("+f+f+f"), None);
        assert_eq!(parse_hex("gggggg"), None);
        assert_eq!(parse_hex(""), None);
        assert_eq!(parse_hex("#"), None);
    }

    #[test]
    fn valid_hex_still_parses() {
        assert_eq!(parse_hex("#ffffff"), Some([1.0, 1.0, 1.0]));
        assert_eq!(parse_hex("000000"), Some([0.0, 0.0, 0.0]));
        assert_eq!(parse_hex("#f00"), Some([1.0, 0.0, 0.0]));
        assert_eq!(parse_hex("  #00ff00  "), Some([0.0, 1.0, 0.0]));
    }
}
