//! Text commands shared by the CLI, the control socket and (later) OSC.
//!
//! One command per line, words separated by spaces, e.g.
//! `opacity 2 0.5`, `pattern 1 plasma`, `corner 1 0 0.1 0.12`, `move 2 0.05 0`,
//! `blackout on`, `list`. `help` lists them all. Projectors (P1, P2, ...) and surfaces
//! (S1, S2, ...) are numbered separately; ids may be written with or without the letter.
//! Values outside their allowed range are rejected, never clamped.

use glam::Vec2;

use crate::command_cue::{apply_cue, parse_cue};
use crate::command_events::{apply_events, parse_events, EventsCmd};
use crate::command_mask::{apply_align, apply_people_mask, parse_mask};
pub use crate::command_mask::{AlignStep, MaskChange};
use crate::command_outline::{apply_outline, parse_outline, OutlineChange};
use crate::command_people::{apply_people, parse_people, PeopleCmd};
use crate::command_scene::{
    apply_scene, parse_mask_edge, parse_role, parse_scene, parse_viewer, parse_wall_size, scene_note,
};
use crate::command_soft::{apply_soft, parse_soft};
pub use crate::command_soft::{FadeChange, SoftChange, SoftCmd};
use crate::command_source::{apply_source, camera_name, parse_react, parse_source, react_note, rest_of_line};
pub use crate::command_space::CalibStep;
use crate::command_space::{apply_calibrate, apply_clear_camera, parse_calibrate, parse_camera_calibration};
use crate::error::CoreError;
use crate::project::{OutputTarget, Project, MAX_OUTPUT_SIZE, MIN_OUTPUT_SIZE};
use crate::scene::{SceneParam, Viewer};
use crate::source::{ReactTarget, SourceKind};
use crate::surface::{
    check_range, clamp_point, Pattern, Role, Shape, ShapeProblem, COORD_MAX, COORD_MIN, SCALE_MAX, SCALE_MIN,
    SPEED_MAX, SPEED_MIN,
};

/// Most points one surface may have (keeps command lines and files small).
pub const MAX_POINTS: usize = 256;

pub const HELP: &str = "\
commands (projectors P1, P2, ... and surfaces S1, S2, ... are numbered separately;
          write ids as 2 or P2 / S2; values outside a range are rejected):
  list                         show all projectors and surfaces
  status                       one-line summary
  add-projector                add another projector
  remove-projector <projector> delete a projector and its surfaces
  add-quad <projector> [name]  add a rectangle surface to a projector
  add-surface <projector> quad|polygon [x y ...] [name]
                               add a surface with these points (quad: 4, polygon: 3+)
                               points are x y pairs, -0.5..1.5 (0..1 is the image)
  remove <surface>             delete a surface
  show <surface> | hide <surface>  enable or disable a surface
  lock <surface> on|off        a locked surface ignores mouse drags in the editor
  opacity <surface> <0..1>     set surface opacity
  pattern <surface> <name>     testcard, solid, plasma, rings, stripes, pulse, grid
  color <surface> <r> <g> <b>  primary colour, 0..1 each
  color2 <surface> <r> <g> <b> secondary colour, 0..1 each
  speed <surface> <0..10>      animation speed (0 = frozen, 1 = normal)
  scale <surface> <0.05..10>   pattern size (1 = normal)
  source <surface> pattern|image <file>|video <file>|camera [name]|scene <scene>
                               what a surface shows: its pattern, a PNG or JPEG file
                               (relative to the project's folder), an MP4 or MOV
                               movie, a live camera (no name = the first camera
                               found) or a trompe-l'oeil scene: window, tunnel,
                               cubes, room or bricks
  source <surface> silhouette [style]|follow-spot|footsteps|drawing
                               effects that follow people; silhouette styles:
                               liquid, echoes, neon, ripples, reveal, particles
  video <surface> speed <0.1..4> | loop loop|once|pingpong
  play|pause|restart <surface>, seek <surface> <seconds>
                               video transport (live, not saved)
  silhouette <surface> style|palette <name> | <setting> <0..1> | echo|outline|
                     cutout|distort on|off | lines 1..3 | trail <0.3..3 s> |
                     backdrop pattern|image <file>|video <file>
                               settings: flow-speed flow-scale motion hue echo-fade
                               thickness glow cycle wave-speed damping strength
                               edge-glow amount size drift feather threshold
  fx <surface> camera <name>|default | mirror|flip on|off | crop x0 y0 x1 y1 |
               fit fill|stretch | space auto|aligned|picture|room | size|softness|
               intensity|spacing|fade|brush|spread|reach|hold <value> |
               at body|feet|head
                               camera view and Follow spot / Footsteps / Drawable
                               wall settings (aligned: through the camera's
                               alignment with the projector, see align-camera;
                               auto uses it when there is one)
  fx <surface> brush-style marker|spray | drips on|off |
               palette on|off | palette position bottom|top |
               palette colors <#rrggbb> <#rrggbb> ...
                               Drawable wall look: Spray is a soft airbrush that
                               builds up as you hold it (spread sets the cone,
                               drips let heavy paint run); the palette is a strip
                               of colour swatches on the wall a hand picks from
  fx <surface> draw-camera <name>|default|auto | draw-when auto|touching|held |
               cursor on|off
                               the drawing camera of a Drawable wall's projector:
                               only its hands draw, through its alignment (auto:
                               each wall uses its own camera); touching = only
                               hands on the wall, held = hold still to start a
                               stroke; cursor = a ring where each hand points
  clear <surface>              wipe a Drawable wall (live)
  people                       list the people the cameras see (live)
  sensors [on|off]             listen for sensors: people from radars, phones and
                               tools on UDP 9100, OSC 9000 and WebSocket 9101
  phone-camera [on|off]        the phone camera page: phones send their camera to
                               Lumencast over Wi-Fi (live; alone: its address,
                               PIN and the phones sending)
  learn-background [camera]    learn the empty room now (live)
  tracking [camera] on|off     follow people in that camera's picture
  pose [camera] on|off         body keypoints (heads, hands, feet) for that camera
  events on|off                send people events to music software (OSC and MIDI)
  events osc <host> <port>     where OSC events go (default 127.0.0.1 9000)
  events midi <port>|virtual|off
                               where MIDI notes go; virtual is the 'Lumencast' port
  events channel <1..16>       the MIDI channel music events use
  events test                  send one of every message (live)
  zone add <name> floor x0 z0 x1 z1
                               an event zone on the floor, in room metres
  zone add <name> projector <P> x0 y0 x1 y1
                               an event zone in a projector image (0..1)
  zone remove <name>           delete an event zone
  simulate on|off [1..6] [motion]
                               simulated people in the 3D room, seen by virtual
                               cameras (mixed, walk, stand, wave, touch, crouch,
                               jump, turn)
  simulate at-projector <projector>
                               a virtual camera at the projector's lens; while
                               simulating it is the default camera (tests the
                               people mask end to end)
  react-input <surface> movement|people|nearest
                               what drives React: movement, people count or how
                               close the nearest person is
  follow-viewer <surface> on|off
                               a scene follows the primary viewer's head
  scene <surface> depth|contrast|light <value>
                               depth 0..1 (how deep the illusion goes), contrast 0..1
                               (for projectors whose black looks grey; also called
                               punch), light 0..360 (degrees the light comes from:
                               0 right, 90 above)
  viewer <surface> <distance> <height> [offset]
                               where the viewer's eyes are, in metres: distance from
                               the wall (0.3..30), height above the surface's bottom
                               edge (-10..10), right of its centre (-30..30, default 0)
  size <surface> <width> <height>|auto
                               the surface's real size in metres (0.1..50 each);
                               auto = 3 m wide, as tall as its shape suggests
  role <surface> mask|normal   a mask is pure black over every surface of its
                               projector (keeps light off objects in front); normal
                               (or content) shows its look again
  mask <surface> feather <0..100> | grow <-50..50>
                               a mask's soft edge, and how far its edge moves out
                               (or in, below 0), in projector pixels
  soft-edges <surface> on|off | width <0..400> | shape smooth|long |
             edges all|top-bottom|left-right
                               the surface fades to black towards its outline, so
                               no border shows (width in projector pixels at 1080
                               lines; long = a gentler fade)
  soft-edges <projector> all on|off
                               soft edges on (or off) for every surface of that
                               projector, e.g. soft-edges P1 all on
  projector-fade <projector> on|off | width <0..400>
                               the projector's whole image fades to black towards
                               its border (hides the faint grey frame of the image)
  people-mask <projector> on|off
                               don't light people: black (or dim) where the camera
                               sees people in front of this projector (on/off also
                               works in Show)
  people-mask <projector> camera <name>|default | grow <0..200> |
              feather <0..100> | mode black|dim <0..1>
                               the camera that sees them, how far past the body the
                               mask reaches and its soft edge (projector pixels at
                               1080 lines), black or dimmed to a level
  people-mask <projector> ignore-projection on|off
                               the camera also finds people the projection lands
                               on (needs align-camera ... light first)
  people-hold <0..3>           how long, in seconds, a person the camera loses is
                               kept where they were heading (default 1)
  shadow-outline <projector> on|off
                               draw around the shadows people cast on this
                               projector's wall, outside their bodies (on/off also
                               works in Show; uses the people mask's camera and
                               Grow, with or without the mask on)
  shadow-outline <projector> style glow|neon|contours|sparks|echo |
              color cycle|content|<r> <g> <b> | thickness <1..80> |
              strength <0..1> | speed <0..4> | fill on|off
                               how it looks, its colour (cycling, from the picture
                               or fixed), line width in projector pixels at 1080
                               lines, and whether the shadow is filled with colour
  align-camera <projector> <camera> start|solve|clear
                               map a camera's picture onto a projector's image: start
                               projects dots one at a time and finds them (running
                               editor), solve uses the points found, clear forgets it
  align-camera <projector> <camera> light
                               learn how the projection looks to the camera (black,
                               white, red, green, blue, grey; about 3 s; running
                               editor, after the alignment)
  align-camera <projector> <camera> touch [4|9]
                               touch the dots: the projector shows 4 or 9 numbered
                               targets and you touch each with a hand, holding
                               still for a second (running editor)
  align-camera <projector> <camera> point <cx> <cy> <px> <py>
                               add a camera picture point and the projector image
                               point it shows (0..1 each), then solve
  mirror <surface> on|off      flip a camera picture left to right
  react <surface> off|on [brightness|speed|size]
                               movement seen by the camera changes the brightness,
                               speed or size (scenes: contrast, speed and depth too)
  sensitivity <surface> <0..1> how little movement gives the full effect
  rest <surface> <0..1>        the level when nothing moves (0 = dark/still, 1 = full)
  react-camera <surface> <name>|default
                               the camera that watches a pattern surface for movement
  corner <surface> <0-3> <x> <y>  move one corner of a quad (0=TL 1=TR 2=BR 3=BL)
  point <surface> <index> <x> <y> move one point of any surface
  points <surface> <x> <y> ... replace all points (quad: exactly 4 in TL TR BR BL order;
                               an outline with almost no area is refused, one that
                               crosses itself is kept with a warning)
  move <surface> <dx> <dy>     move a whole surface (all points must stay in -0.5..1.5)
  output <projector> virtual|room|display <name>
                               where a projector's image goes (quotes around the
                               name are optional; a display that is not connected
                               is accepted and shows in a virtual window for now)
  resolution <projector> <w> <h>  projector image size in pixels (64..8192)
  blackout on|off [projector]  black out every projector (or just one)
  calibrate projector <projector> start [dots]
                               lay out 6..12 numbered dots on the projector (default 8,
                               clear of its masks) to measure where it really is
  calibrate projector <projector> dot <n> <x> <y> <z>
                               where dot n landed in the room, in metres (x along the
                               main wall from its left end, y up, z out of the wall)
  calibrate projector <projector> solve
                               solve the lens and pose from the dots (6 or more) and
                               move the projector there in the 3D room
  calibrate projector <projector> clear
                               forget the projector's calibration
  camera-calibration <name> clear  forget a camera's calibration
  go                           the next cue (the first one before any has gone)
  back                         the cue before the current one
  cue <number>                 jump to that cue, e.g. cue 2.5
  release                      stop the follow timers until the next go
  cues                         list the cues (> marks the current one in a running show)
  cue-record [number] [name]   record a cue from every surface's current look
                               (no number: after the last cue)
  cue-update <number>          record every surface's current look into that cue
  cue-fade <number> <seconds>  how long that cue's fade takes (0..30, 0 = a cut)
  help                         this text";

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    List,
    Status,
    Help,
    AddProjector,
    RemoveProjector {
        id: u32,
    },
    AddQuad {
        projector: u32,
        name: String,
    },
    AddSurface {
        projector: u32,
        name: String,
        shape: Shape,
    },
    Remove {
        id: u32,
    },
    SetEnabled {
        id: u32,
        enabled: bool,
    },
    SetLocked {
        id: u32,
        on: bool,
    },
    SetOpacity {
        id: u32,
        value: f32,
    },
    SetPattern {
        id: u32,
        pattern: Pattern,
    },
    SetColor {
        id: u32,
        rgb: [f32; 3],
    },
    SetColorB {
        id: u32,
        rgb: [f32; 3],
    },
    SetSpeed {
        id: u32,
        value: f32,
    },
    SetScale {
        id: u32,
        value: f32,
    },
    SetSource {
        id: u32,
        kind: SourceKind,
    },
    SetScene {
        id: u32,
        param: SceneParam,
        value: f32,
    },
    SetViewer {
        id: u32,
        viewer: Viewer,
    },
    /// The surface's real size in metres; `None` = the default.
    SetWallSize {
        id: u32,
        size: Option<[f32; 2]>,
    },
    SetRole {
        id: u32,
        role: Role,
    },
    /// `mask <surface> feather|grow <px>`: a mask's soft edge, or how far its edge moves.
    SetMaskEdge {
        id: u32,
        feather: Option<f32>,
        grow: Option<f32>,
    },
    SetMirror {
        id: u32,
        on: bool,
    },
    SetReact {
        id: u32,
        on: bool,
        target: Option<ReactTarget>,
    },
    SetSensitivity {
        id: u32,
        value: f32,
    },
    SetRest {
        id: u32,
        value: f32,
    },
    SetReactCamera {
        id: u32,
        device: Option<String>,
    },
    SetPoint {
        id: u32,
        index: usize,
        pos: Vec2,
    },
    SetPoints {
        id: u32,
        points: Vec<Vec2>,
    },
    Move {
        id: u32,
        delta: Vec2,
    },
    Blackout {
        on: bool,
        projector: Option<u32>,
    },
    SetOutput {
        projector: u32,
        target: OutputTarget,
    },
    SetResolution {
        projector: u32,
        width: u32,
        height: u32,
    },
    /// One step of a projector calibration (`calibrate projector …`).
    CalibrateProjector {
        projector: u32,
        step: CalibStep,
    },
    /// Forget a camera's calibration.
    ClearCameraCalibration {
        camera: String,
    },
    /// GO: the next cue (needs a running editor or player).
    CueGo,
    /// The cue before the current one.
    CueBack,
    /// Jump to the cue with this number.
    CueJump {
        number: f32,
    },
    /// Stop the follow timers until the next GO.
    CueRelease,
    /// List the cues.
    CueList,
    /// Record a cue from every surface's current look (`None`: after the last cue).
    CueRecord {
        number: Option<f32>,
        name: String,
    },
    /// Record every surface's current look into an existing cue.
    CueUpdate {
        number: f32,
    },
    CueFade {
        number: f32,
        seconds: f32,
    },
    /// Video, people effects, tracking and the simulation (see `command_people`).
    People(PeopleCmd),
    /// People events sent to music software (see `command_events`).
    Events(EventsCmd),
    /// "Don't light people" on a projector (see `command_mask`).
    PeopleMask {
        projector: u32,
        change: MaskChange,
    },
    /// "Shadow outline" on a projector (see `command_outline`).
    ShadowOutline {
        projector: u32,
        change: OutlineChange,
    },
    /// Aligning a camera's picture to a projector's image.
    AlignCamera {
        projector: u32,
        camera: Option<String>,
        step: AlignStep,
    },
    /// Soft edges of a surface or of every surface on a projector, and a projector's edge fade
    /// (see `command_soft`).
    Soft(SoftCmd),
}

pub(crate) fn num<T: std::str::FromStr>(words: &[&str], i: usize, what: &str) -> Result<T, CoreError> {
    let w = words.get(i).ok_or_else(|| CoreError::Parse(format!("missing {what}")))?;
    w.parse().map_err(|_| CoreError::Parse(format!("'{w}' is not a valid {what}")))
}

/// Reads a projector (`kind` 'p') or surface (`kind` 's') id: `2`, `P2` or `S2`.
fn id(words: &[&str], i: usize, kind: char) -> Result<u32, CoreError> {
    let what = if kind == 'p' { "projector id" } else { "surface id" };
    let w = words.get(i).ok_or_else(|| CoreError::Parse(format!("missing {what}")))?;
    let digits = w.strip_prefix([kind, kind.to_ascii_uppercase()]).unwrap_or(w);
    digits.parse().map_err(|_| CoreError::Parse(format!("'{w}' is not a valid {what}")))
}

/// Reads a number and checks it lies within `lo..=hi`.
pub(crate) fn ranged(words: &[&str], i: usize, what: &str, lo: f32, hi: f32) -> Result<f32, CoreError> {
    check_range(what, num(words, i, what)?, lo, hi).map_err(CoreError::Invalid)
}

/// Removes one pair of matching quotes around a display name: `"Panasonic PT-RZ"` and
/// `'Panasonic PT-RZ'` both become `Panasonic PT-RZ`.
pub fn strip_quotes(s: &str) -> &str {
    let s = s.trim();
    for q in ['"', '\'', '\u{201c}'] {
        let close = if q == '\u{201c}' { '\u{201d}' } else { q };
        if let Some(inner) = s.strip_prefix(q).and_then(|r| r.strip_suffix(close)) {
            return inner.trim();
        }
    }
    s
}

/// Reads `x y` pairs from `words` until a word is not a number. Returns the points and the
/// index of the first word after them.
fn points(words: &[&str], start: usize) -> Result<(Vec<Vec2>, usize), CoreError> {
    let is_num = |w: &&str| w.parse::<f32>().is_ok_and(f32::is_finite);
    let end = words[start.min(words.len())..].iter().position(|w| !is_num(w)).map_or(words.len(), |i| start + i);
    let nums = words.get(start..end).unwrap_or_default();
    if nums.len() % 2 != 0 {
        return Err(CoreError::Parse("points must come in x y pairs".into()));
    }
    if nums.len() / 2 > MAX_POINTS {
        return Err(CoreError::Parse(format!("at most {MAX_POINTS} points are allowed")));
    }
    let mut out = Vec::with_capacity(nums.len() / 2);
    for i in (0..nums.len()).step_by(2) {
        let n = i / 2;
        let x = ranged(nums, i, &format!("point {n} x"), COORD_MIN, COORD_MAX)?;
        let y = ranged(nums, i + 1, &format!("point {n} y"), COORD_MIN, COORD_MAX)?;
        out.push(Vec2::new(x, y));
    }
    Ok((out, end))
}

/// Builds the shape for `kind` from `pts`, checking the point count.
fn shape_from(kind: &str, pts: Vec<Vec2>) -> Result<Shape, CoreError> {
    match kind {
        "quad" if pts.is_empty() => Ok(Shape::Quad { corners: Shape::default_quad_corners() }),
        "quad" => {
            let corners: [Vec2; 4] = pts.try_into().map_err(|p: Vec<Vec2>| {
                CoreError::Invalid(format!("a quad needs exactly 4 points, got {}", p.len()))
            })?;
            Ok(Shape::Quad { corners })
        }
        "polygon" | "shape" if pts.len() >= 3 => Ok(Shape::Polygon { points: pts }),
        "polygon" | "shape" => Err(CoreError::Invalid(format!("a polygon needs at least 3 points, got {}", pts.len()))),
        other => Err(CoreError::Parse(format!("unknown surface kind '{other}' (use quad or polygon)"))),
    }
}

fn rgb(words: &[&str]) -> Result<[f32; 3], CoreError> {
    let c = |i, what| ranged(words, i, what, 0.0, 1.0);
    Ok([c(2, "red")?, c(3, "green")?, c(4, "blue")?])
}

fn on_off(word: Option<&&str>) -> Result<bool, CoreError> {
    match word.map(|w| w.to_ascii_lowercase()) {
        Some(w) if ["on", "1", "true", "yes"].contains(&w.as_str()) => Ok(true),
        Some(w) if ["off", "0", "false", "no"].contains(&w.as_str()) => Ok(false),
        _ => Err(CoreError::Parse("expected on or off".into())),
    }
}

impl Command {
    pub fn parse(line: &str) -> Result<Command, CoreError> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(verb) = words.first() else {
            return Err(CoreError::Parse("empty command".into()));
        };
        let sid = || id(&words, 1, 's');
        let pid = || id(&words, 1, 'p');
        let verb = verb.to_ascii_lowercase();
        if let Some(cue) = parse_cue(&verb, &words) {
            return cue;
        }
        if let Some(people) = parse_people(&verb, line, &words) {
            return people;
        }
        if let Some(events) = parse_events(&verb, line, &words) {
            return events;
        }
        if let Some(mask) = parse_mask(&verb, line, &words) {
            return mask;
        }
        if let Some(soft) = parse_soft(&verb, &words) {
            return soft;
        }
        if let Some(outline) = parse_outline(&verb, &words) {
            return outline;
        }
        let cmd = match verb.as_str() {
            "list" | "ls" => Command::List,
            "status" => Command::Status,
            "help" | "?" => Command::Help,
            "add-projector" => Command::AddProjector,
            "remove-projector" => Command::RemoveProjector { id: pid()? },
            "add-quad" | "add" => Command::AddQuad { projector: pid()?, name: words[2..].join(" ") },
            "add-surface" => {
                let projector = pid()?;
                let kind =
                    words.get(2).ok_or_else(|| CoreError::Parse("missing surface kind (quad or polygon)".into()))?;
                let (pts, end) = points(&words, 3)?;
                let shape = shape_from(&kind.to_ascii_lowercase(), pts)?;
                Command::AddSurface { projector, name: words[end..].join(" "), shape }
            }
            "remove" | "rm" | "delete" => Command::Remove { id: sid()? },
            "show" | "enable" => Command::SetEnabled { id: sid()?, enabled: true },
            "hide" | "disable" => Command::SetEnabled { id: sid()?, enabled: false },
            "lock" => Command::SetLocked { id: sid()?, on: on_off(words.get(2))? },
            "opacity" => Command::SetOpacity { id: sid()?, value: ranged(&words, 2, "opacity", 0.0, 1.0)? },
            "pattern" => {
                let name = words.get(2).ok_or_else(|| CoreError::Parse("missing pattern name".into()))?;
                let pattern =
                    Pattern::parse(name).ok_or_else(|| CoreError::Parse(format!("unknown pattern '{name}'")))?;
                Command::SetPattern { id: sid()?, pattern }
            }
            "color" | "colour" => Command::SetColor { id: sid()?, rgb: rgb(&words)? },
            "color2" | "colour2" | "color-b" => Command::SetColorB { id: sid()?, rgb: rgb(&words)? },
            "scale" => Command::SetScale { id: sid()?, value: ranged(&words, 2, "scale", SCALE_MIN, SCALE_MAX)? },
            "source" => parse_source(line, &words, sid()?)?,
            "scene" => parse_scene(&words, sid()?)?,
            "viewer" => parse_viewer(&words, sid()?)?,
            "role" => parse_role(&words, sid()?)?,
            "mask" => parse_mask_edge(&words, sid()?)?,
            // `size P1 1920 1080` is an old spelling of `resolution`; without the P it is the
            // real size of a surface.
            "size" if !words.get(1).is_some_and(|w| w.starts_with(['p', 'P'])) => parse_wall_size(&words, sid()?)?,
            "mirror" => Command::SetMirror { id: sid()?, on: on_off(words.get(2))? },
            "react" => parse_react(&words, sid()?)?,
            "sensitivity" => Command::SetSensitivity { id: sid()?, value: ranged(&words, 2, "sensitivity", 0.0, 1.0)? },
            "rest" => Command::SetRest { id: sid()?, value: ranged(&words, 2, "rest level", 0.0, 1.0)? },
            "react-camera" => Command::SetReactCamera { id: sid()?, device: camera_name(rest_of_line(line, 2)) },
            "points" => {
                let (pts, end) = points(&words, 2)?;
                if end < words.len() {
                    return Err(CoreError::Parse(format!("'{}' is not a valid number", words[end])));
                }
                if pts.len() < 3 {
                    return Err(CoreError::Invalid(format!("a surface needs at least 3 points, got {}", pts.len())));
                }
                Command::SetPoints { id: sid()?, points: pts }
            }
            "output" => {
                let projector = pid()?;
                let target = match words.get(2).map(|w| w.to_ascii_lowercase()).as_deref() {
                    Some("virtual" | "window") => OutputTarget::Virtual,
                    Some("room" | "room-only") => OutputTarget::RoomOnly,
                    Some("display") => {
                        let name = strip_quotes(&words[3..].join(" ")).to_string();
                        if name.is_empty() {
                            return Err(CoreError::Parse("missing display name (see the displays list)".into()));
                        }
                        OutputTarget::Display { name }
                    }
                    _ => return Err(CoreError::Parse("expected virtual, room or display <name>".into())),
                };
                Command::SetOutput { projector, target }
            }
            "resolution" | "size" => {
                let (width, height): (u32, u32) = (num(&words, 2, "width")?, num(&words, 3, "height")?);
                let ok = |v: u32| (MIN_OUTPUT_SIZE..=MAX_OUTPUT_SIZE).contains(&v);
                if !ok(width) || !ok(height) {
                    return Err(CoreError::Invalid(format!(
                        "width and height must be between {MIN_OUTPUT_SIZE} and {MAX_OUTPUT_SIZE} pixels, got {width}x{height}"
                    )));
                }
                Command::SetResolution { projector: pid()?, width, height }
            }
            "speed" => Command::SetSpeed { id: sid()?, value: ranged(&words, 2, "speed", SPEED_MIN, SPEED_MAX)? },
            "corner" | "point" => {
                let index: usize = num(&words, 2, "point index")?;
                let pos = Vec2::new(
                    ranged(&words, 3, "x", COORD_MIN, COORD_MAX)?,
                    ranged(&words, 4, "y", COORD_MIN, COORD_MAX)?,
                );
                Command::SetPoint { id: sid()?, index, pos }
            }
            "move" => {
                let d = |i, what| -> Result<f32, CoreError> {
                    let v: f32 = num(&words, i, what)?;
                    if v.is_finite() {
                        Ok(v)
                    } else {
                        Err(CoreError::Parse(format!("{what} must be a number")))
                    }
                };
                Command::Move { id: sid()?, delta: Vec2::new(d(2, "dx")?, d(3, "dy")?) }
            }
            "blackout" => Command::Blackout {
                on: on_off(words.get(1))?,
                projector: if words.len() > 2 { Some(id(&words, 2, 'p')?) } else { None },
            },
            "calibrate" => parse_calibrate(&words)?,
            "camera-calibration" => parse_camera_calibration(line, &words)?,
            other => return Err(CoreError::Parse(format!("unknown command '{other}' (try 'help')"))),
        };
        Ok(cmd)
    }

    /// False for commands that only read the project (`list`, `status`, `help`, `cues`) and
    /// for cue playback, which changes what the outputs show but never the project.
    pub fn mutates(&self) -> bool {
        !matches!(
            self,
            Command::List
                | Command::Status
                | Command::Help
                | Command::CueList
                | Command::PeopleMask { change: MaskChange::Report, .. }
                | Command::ShadowOutline { change: OutlineChange::Report, .. }
                | Command::People(PeopleCmd::Hold { seconds: None })
                | Command::People(PeopleCmd::Sensors { on: None })
        ) && !matches!(self, Command::Soft(c) if c.is_report())
            && !self.is_cue_playback()
            && !self.is_live()
    }

    /// People and video commands a running editor answers (`people`, `learn-background`,
    /// `clear`, `play`, `pause`, `align-camera … start`, ...): they change what the outputs
    /// show, never the project.
    pub fn is_live(&self) -> bool {
        matches!(self, Command::People(p) if p.is_live())
            || matches!(self, Command::Events(e) if e.is_live())
            || matches!(
                self,
                Command::AlignCamera { step: AlignStep::Start | AlignStep::Touch { .. } | AlignStep::Light, .. }
            )
    }

    /// Changes allowed while the show is locked besides blackout and cue playback: turning a
    /// projector's people mask (a safety switch for the show) or shadow outline on or off.
    pub fn allowed_in_show(&self) -> bool {
        matches!(self, Command::PeopleMask { change: MaskChange::On(_) | MaskChange::Report, .. })
            || matches!(self, Command::ShadowOutline { change: OutlineChange::On(_) | OutlineChange::Report, .. })
    }

    /// `clear`: wipes a Drawable wall's live artwork. Though it never changes the project (so it
    /// is "live"), it is destructive to the audience's work, so a locked show refuses it — a stray
    /// command from a script or a bumped control must not erase the wall mid-show.
    pub fn wipes_drawing(&self) -> bool {
        matches!(self, Command::People(PeopleCmd::Clear { .. }))
    }

    /// Live commands a locked show refuses because they disrupt a running performance the way the
    /// editor already disables them in its UI while locked: wiping the wall (`clear`), relearning
    /// the camera background over the audience (`learn-background`, which has no undo), starting or
    /// stopping a phone camera feed (`phone-camera on|off`, which also persists a preference), and
    /// firing a round of test events at the music rig (`events test`). The report-only
    /// `phone-camera` form (no on/off) is still allowed.
    pub fn disrupts_locked_show(&self) -> bool {
        self.wipes_drawing()
            || matches!(self, Command::People(PeopleCmd::LearnBackground { .. }))
            || matches!(self, Command::People(PeopleCmd::PhoneCamera { on: Some(_) }))
            || matches!(self, Command::Events(EventsCmd::Test))
    }

    /// GO, Back, jump and Release: answered by a running show's cue player, and allowed while
    /// the show is locked (that is what the Show view is for).
    pub fn is_cue_playback(&self) -> bool {
        matches!(self, Command::CueGo | Command::CueBack | Command::CueJump { .. } | Command::CueRelease)
    }

    /// Applies the command and returns a human-readable reply.
    pub fn apply(&self, project: &mut Project) -> Result<String, CoreError> {
        match self {
            Command::List => Ok(list(project)),
            Command::Status => {
                let masks: Vec<String> =
                    project.people.masks.iter().filter(|m| m.enabled).map(|m| format!("P{}", m.projector)).collect();
                let masks =
                    if masks.is_empty() { String::new() } else { format!(", people mask on {}", masks.join(" ")) };
                let outlines: Vec<String> =
                    project.people.outlines.iter().filter(|o| o.enabled).map(|o| format!("P{}", o.projector)).collect();
                let outlines = if outlines.is_empty() {
                    String::new()
                } else {
                    format!(", shadow outline on {}", outlines.join(" "))
                };
                Ok(format!(
                    "{} projector(s), {} surface(s), {} blacked out{masks}{outlines}; {}",
                    project.projectors.len(),
                    project.surface_count(),
                    project.projectors.iter().filter(|p| p.blackout).count(),
                    project.events.summary()
                ))
            }
            Command::Help => Ok(HELP.into()),
            Command::AddProjector => {
                if project.projectors.len() >= crate::project::MAX_PROJECTORS {
                    return Err(CoreError::Invalid("too many projectors".into()));
                }
                Ok(format!("added projector {}", project.add_projector()))
            }
            Command::RemoveProjector { id } => project.remove_projector(*id).map(|_| format!("removed projector {id}")),
            Command::AddQuad { projector, name } => {
                let id = project.add_quad(*projector, name, Shape::default_quad_corners())?;
                Ok(format!("added surface {id}"))
            }
            Command::AddSurface { projector, name, shape } => {
                let warning = refuse_collapsed(shape, "the new surface")?;
                let id = match shape {
                    Shape::Quad { corners } => project.add_quad(*projector, name, *corners)?,
                    Shape::Polygon { points } => project.add_polygon(*projector, name, points.clone())?,
                };
                Ok(match warning {
                    Some(w) => format!("added surface {id} ({w})"),
                    None => format!("added surface {id}"),
                })
            }
            Command::SetOutput { projector, target } => {
                project.projector_mut(*projector).ok_or(CoreError::NoProjector(*projector))?.target = target.clone();
                Ok(format!("ok projector {projector}"))
            }
            Command::SetResolution { projector, width, height } => {
                let p = project.projector_mut(*projector).ok_or(CoreError::NoProjector(*projector))?;
                (p.width, p.height) = (*width, *height);
                Ok(format!("ok projector {projector}"))
            }
            Command::CalibrateProjector { projector, step } => apply_calibrate(project, *projector, step),
            Command::ClearCameraCalibration { camera } => apply_clear_camera(project, camera),
            Command::Remove { id } => {
                if project.remove_surface(*id) {
                    Ok(format!("removed surface {id}"))
                } else {
                    Err(CoreError::NoSurface(*id))
                }
            }
            Command::Blackout { on, projector } => {
                let state = if *on { "on" } else { "off" };
                match projector {
                    Some(id) => {
                        let p = project.projector_mut(*id).ok_or(CoreError::NoProjector(*id))?;
                        p.blackout = *on;
                        Ok(format!("blackout {state}: {}", p.label()))
                    }
                    None => {
                        project.projectors.iter_mut().for_each(|p| p.blackout = *on);
                        Ok(format!("blackout {state}: all projectors"))
                    }
                }
            }
            Command::CueGo
            | Command::CueBack
            | Command::CueJump { .. }
            | Command::CueRelease
            | Command::CueList
            | Command::CueRecord { .. }
            | Command::CueUpdate { .. }
            | Command::CueFade { .. } => apply_cue(self, project),
            Command::People(cmd) => apply_people(cmd, project),
            Command::Events(cmd) => apply_events(cmd, project),
            Command::PeopleMask { projector, change } => apply_people_mask(project, *projector, change),
            Command::ShadowOutline { projector, change } => apply_outline(project, *projector, change),
            Command::AlignCamera { projector, camera, step } => apply_align(project, *projector, camera, step),
            Command::Soft(cmd) => apply_soft(cmd, project),
            _ => self.apply_to_surface(project),
        }
    }

    fn apply_to_surface(&self, project: &mut Project) -> Result<String, CoreError> {
        let id = match self {
            Command::SetEnabled { id, .. }
            | Command::SetLocked { id, .. }
            | Command::SetOpacity { id, .. }
            | Command::SetPattern { id, .. }
            | Command::SetColor { id, .. }
            | Command::SetColorB { id, .. }
            | Command::SetSpeed { id, .. }
            | Command::SetScale { id, .. }
            | Command::SetSource { id, .. }
            | Command::SetScene { id, .. }
            | Command::SetViewer { id, .. }
            | Command::SetWallSize { id, .. }
            | Command::SetRole { id, .. }
            | Command::SetMaskEdge { id, .. }
            | Command::SetMirror { id, .. }
            | Command::SetReact { id, .. }
            | Command::SetSensitivity { id, .. }
            | Command::SetRest { id, .. }
            | Command::SetReactCamera { id, .. }
            | Command::SetPoint { id, .. }
            | Command::SetPoints { id, .. }
            | Command::Move { id, .. } => *id,
            _ => unreachable!("handled in apply"),
        };
        let s = project.surface_mut(id).ok_or(CoreError::NoSurface(id))?;
        match self {
            Command::SetEnabled { enabled, .. } => s.enabled = *enabled,
            Command::SetLocked { on, .. } => s.locked = *on,
            Command::SetOpacity { value, .. } => s.opacity = *value,
            Command::SetPattern { pattern, .. } => {
                s.source.pattern = *pattern;
                s.source.kind = SourceKind::Pattern;
            }
            Command::SetColor { rgb, .. } => s.source.color_a = *rgb,
            Command::SetColorB { rgb, .. } => s.source.color_b = *rgb,
            Command::SetSpeed { value, .. } => s.source.speed = *value,
            Command::SetScale { value, .. } => s.source.scale = *value,
            Command::SetSource { .. }
            | Command::SetMirror { .. }
            | Command::SetReact { .. }
            | Command::SetSensitivity { .. }
            | Command::SetRest { .. }
            | Command::SetReactCamera { .. } => apply_source(self, s, id)?,
            Command::SetScene { .. }
            | Command::SetViewer { .. }
            | Command::SetWallSize { .. }
            | Command::SetRole { .. }
            | Command::SetMaskEdge { .. } => apply_scene(self, s, id)?,
            Command::SetPoints { points, .. } => {
                let kind = if matches!(s.shape, Shape::Quad { .. }) { "quad" } else { "polygon" };
                let shape = shape_from(kind, points.clone())?;
                refuse_collapsed(&shape, &format!("surface {id}"))?;
                s.shape = shape;
            }
            Command::SetPoint { index, pos, .. } => {
                let pts = s.shape.points_mut();
                let len = pts.len();
                let p = pts
                    .get_mut(*index)
                    .ok_or_else(|| CoreError::Invalid(format!("surface {id} has {len} points (0..{})", len - 1)))?;
                *p = clamp_point(*pos);
            }
            Command::Move { delta, .. } => {
                let range = COORD_MIN..=COORD_MAX;
                if let Some((i, p)) = s
                    .shape
                    .points()
                    .iter()
                    .map(|p| *p + *delta)
                    .enumerate()
                    .find(|(_, p)| !range.contains(&p.x) || !range.contains(&p.y))
                {
                    return Err(CoreError::Invalid(format!(
                        "moving surface {id} would put point {i} at ({}, {}); points must stay between {COORD_MIN} and {COORD_MAX}",
                        p.x, p.y
                    )));
                }
                s.shape = s.shape.translated(*delta);
            }
            _ => unreachable!(),
        }
        let note = match self {
            Command::SetSource { .. } | Command::SetReact { on: true, .. } => {
                scene_note(self, s, id).or_else(|| react_note(s).map(str::to_string))
            }
            // A changed outline that folds or collapses is kept, with a warning.
            Command::SetPoints { .. } | Command::SetPoint { .. } => {
                s.shape.problem().map(|p| format!("warning: {}", p.describe()))
            }
            _ => scene_note(self, s, id),
        };
        Ok(match note {
            Some(note) => format!("ok surface {id} ({note})"),
            None => format!("ok surface {id}"),
        })
    }
}

/// Refuses an outline that has collapsed (it would show nothing); a folded one is allowed and
/// returns its warning for the reply.
fn refuse_collapsed(shape: &Shape, what: &str) -> Result<Option<String>, CoreError> {
    match shape.problem() {
        Some(ShapeProblem::Collapsed) => Err(CoreError::Invalid(format!(
            "{what} would not show: {}; spread the points out",
            ShapeProblem::Collapsed.describe()
        ))),
        Some(ShapeProblem::Folded) => {
            Ok(Some(format!("warning: {}; check the point order", ShapeProblem::Folded.describe())))
        }
        None => Ok(None),
    }
}

fn list(project: &Project) -> String {
    let mut out = Vec::new();
    for p in &project.projectors {
        let target = match &p.target {
            crate::project::OutputTarget::Virtual => "virtual window".to_string(),
            crate::project::OutputTarget::Display { name } => format!("display '{name}'"),
            crate::project::OutputTarget::RoomOnly => "3D room only".to_string(),
        };
        out.push(format!(
            "projector {} '{}' {}x{} -> {}{}",
            p.id,
            p.name,
            p.width,
            p.height,
            target,
            if p.blackout { " (blackout)" } else { "" }
        ));
        if p.surfaces.is_empty() {
            out.push("     no surfaces".into());
        }
        for s in &p.surfaces {
            let kind = match &s.shape {
                Shape::Quad { .. } => "quad".to_string(),
                Shape::Polygon { points } => format!("shape({} pts)", points.len()),
            };
            let react = s.active_react().map_or(String::new(), |r| {
                format!("  reacts: {} (sensitivity {:.2})", r.target.label().to_ascii_lowercase(), r.sensitivity)
            });
            let shows = if s.is_mask() { "Mask (black)".to_string() } else { s.source.describe() };
            let scene = match &s.source.kind {
                SourceKind::Scene { depth, punch, .. } if !s.is_mask() => {
                    let ([w, h], v) = (s.wall_size(p.aspect()), &s.world.viewer);
                    format!(
                        "  depth {depth:.2} contrast {punch:.2}; wall {w:.2} x {h:.2} m; viewer {:.2} m away, eyes {:.2} m, offset {:.2} m",
                        v.distance, v.height, v.offset
                    )
                }
                _ => String::new(),
            };
            out.push(format!(
                "  {:>3}  {:<16} {:<12} {:<12} opacity {:.2}{}{}{}{}",
                s.id,
                s.name,
                kind,
                shows,
                s.opacity,
                react,
                scene,
                if s.enabled { "" } else { "  (hidden)" },
                if s.locked { "  (locked)" } else { "" }
            ));
        }
    }
    out.extend(project.space.summary().into_iter().map(|line| format!("space: {line}")));
    out.extend(project.people.masks.iter().map(|m| m.describe()));
    out.extend(project.people.outlines.iter().map(|o| o.describe()));
    out.extend(project.people.drawing.iter().map(|d| d.describe()));
    out.push(project.events.summary());
    out.join("\n")
}
