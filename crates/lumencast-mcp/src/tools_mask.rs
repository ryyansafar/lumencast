//! The people mask ("Don't light people"), shadow outline and camera alignment tools, as
//! command lines.

use lumencast_core::people_mask::{FEATHER_RANGE, GROW_RANGE};
use lumencast_core::shadow_outline::{SPEED_RANGE, THICKNESS_RANGE};
use lumencast_core::surface::check_range;
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;

use crate::tools::batch;

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MaskModeArg {
    /// No light at all on people.
    Black,
    /// Light dimmed to `level`.
    Dim,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetPeopleMask {
    /// Projector id.
    pub projector: u32,
    /// Turn "Don't light people" on or off (the only change allowed while the show is locked).
    #[serde(default)]
    pub on: Option<bool>,
    /// The camera that sees the people: its name, or "default" for the first camera found (the
    /// simulation's virtual camera while simulating).
    #[serde(default)]
    pub camera: Option<String>,
    /// How far past the body the mask reaches, 0..200 projector pixels at 1080 lines (default 40).
    #[serde(default)]
    pub grow: Option<f32>,
    /// Soft edge outside grow, 0..100 projector pixels at 1080 lines (default 20).
    #[serde(default)]
    pub feather: Option<f32>,
    /// "black" (default) or "dim".
    #[serde(default)]
    pub mode: Option<MaskModeArg>,
    /// Dim mode: share of light that still lands on people, 0..1.
    #[serde(default)]
    pub level: Option<f32>,
    /// "Ignore the projection": also find people the projection lands on (camouflaged by its
    /// colours). Needs align_camera with action "light" first. Changes the camera's person mask
    /// for every effect.
    #[serde(default)]
    pub ignore_projection: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetSensors {
    /// Listen for sensors (people from radars, phones and tools on UDP 9100, OSC 9000 and
    /// WebSocket 9101): true or false. None: report it.
    #[serde(default)]
    pub on: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetPeopleHold {
    /// How long a person the camera loses is kept where they were heading, with their
    /// silhouette, 0..3 seconds (default 1; 0 drops them at once). None: report it.
    #[serde(default)]
    pub seconds: Option<f32>,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum OutlineStyleArg {
    /// A soft coloured halo just outside the shadow's edge.
    Glow,
    /// A crisp bright line on the edge.
    Neon,
    /// Rings rippling outward from the edge.
    Contours,
    /// Sparks thrown off the edge, more when people move.
    Sparks,
    /// Fading copies of the outlines of the last moments.
    Echo,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum OutlineColorArg {
    /// Deep neon colours cycling over time.
    Cycle,
    /// The projected picture just outside the edge.
    Content,
    /// The fixed `rgb` colour.
    Fixed,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetShadowOutline {
    /// Projector id.
    pub projector: u32,
    /// Turn the shadow outline on or off (the only change allowed while the show is locked).
    #[serde(default)]
    pub on: Option<bool>,
    #[serde(default)]
    pub style: Option<OutlineStyleArg>,
    /// Where the colour comes from (default cycle).
    #[serde(default)]
    pub color: Option<OutlineColorArg>,
    /// The fixed colour, 0..1 each (sets color to fixed).
    #[serde(default)]
    pub rgb: Option<[f32; 3]>,
    /// Line width, halo or spark size, 1..80 projector pixels at 1080 lines (default 8).
    #[serde(default)]
    pub thickness: Option<f32>,
    /// 0..1 (default 0.9).
    #[serde(default)]
    pub strength: Option<f32>,
    /// 0..4: ripples, colour cycling, sparks (default 1; 0 holds it still).
    #[serde(default)]
    pub speed: Option<f32>,
    /// Wash the shadow with the outline's colour (that light lands on people).
    #[serde(default)]
    pub fill: Option<bool>,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum AlignAction {
    /// Project dots one at a time and find them in the camera picture (running editor only).
    Start,
    /// Touch the dots: the projector shows numbered targets and a person touches each with a
    /// hand, holding still for a second (running editor only). Works from any camera angle.
    Touch,
    /// Learn how the projection looks to the camera (black, white, red, green, blue and grey
    /// for about 3 s; running editor; after the alignment), for ignore_projection.
    Light,
    /// Solve from the points measured so far.
    Solve,
    /// Forget the alignment.
    Clear,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AlignCamera {
    /// Projector id.
    pub projector: u32,
    /// Camera name, or "default" for the first camera found.
    pub camera: String,
    pub action: AlignAction,
    /// Touch only: 4 or 9 targets (default 9; 9 also measures the error).
    #[serde(default)]
    pub targets: Option<u8>,
}

fn camera_text(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().any(char::is_control) || name.len() > 200 {
        return Err("camera must be a name on one line (or \"default\")".into());
    }
    Ok(name.to_string())
}

pub fn set_people_mask(p: &SetPeopleMask) -> Result<String, String> {
    let id = p.projector;
    let mut lines = Vec::new();
    if let Some(c) = &p.camera {
        lines.push(format!("people-mask {id} camera {}", camera_text(c)?));
    }
    if let Some(v) = p.grow {
        lines.push(format!("people-mask {id} grow {}", check_range("grow", v, GROW_RANGE.0, GROW_RANGE.1)?));
    }
    if let Some(v) = p.feather {
        lines
            .push(format!("people-mask {id} feather {}", check_range("feather", v, FEATHER_RANGE.0, FEATHER_RANGE.1)?));
    }
    let level = p.level.map(|l| check_range("level", l, 0.0, 1.0)).transpose()?;
    match (p.mode, level) {
        (Some(MaskModeArg::Black), _) => lines.push(format!("people-mask {id} mode black")),
        (Some(MaskModeArg::Dim), Some(l)) | (None, Some(l)) => lines.push(format!("people-mask {id} mode dim {l}")),
        (Some(MaskModeArg::Dim), None) => lines.push(format!("people-mask {id} mode dim")),
        (None, None) => {}
    }
    if let Some(on) = p.ignore_projection {
        lines.push(format!("people-mask {id} ignore-projection {}", if on { "on" } else { "off" }));
    }
    if let Some(on) = p.on {
        lines.push(format!("people-mask {id} {}", if on { "on" } else { "off" }));
    }
    if lines.is_empty() {
        return Ok(format!("people-mask {id}"));
    }
    Ok(batch(lines))
}

pub fn set_sensors(p: &SetSensors) -> String {
    match p.on {
        Some(true) => "sensors on".into(),
        Some(false) => "sensors off".into(),
        None => "sensors".into(),
    }
}

pub fn set_people_hold(p: &SetPeopleHold) -> Result<String, String> {
    let (lo, hi) = lumencast_core::people_hold::HOLD_RANGE;
    match p.seconds {
        Some(s) => Ok(format!("people-hold {}", check_range("seconds", s, lo, hi)?)),
        None => Ok("people-hold".into()),
    }
}

fn style_word(s: OutlineStyleArg) -> &'static str {
    match s {
        OutlineStyleArg::Glow => "glow",
        OutlineStyleArg::Neon => "neon",
        OutlineStyleArg::Contours => "contours",
        OutlineStyleArg::Sparks => "sparks",
        OutlineStyleArg::Echo => "echo",
    }
}

fn outline_color(id: u32, p: &SetShadowOutline) -> Result<Option<String>, String> {
    let rgb = p.rgb.map(|c| c.map(|v| check_range("rgb", v, 0.0, 1.0))).map(|[r, g, b]| Ok::<_, String>([r?, g?, b?]));
    let rgb = rgb.transpose()?;
    Ok(match (p.color, rgb) {
        (Some(OutlineColorArg::Cycle), _) => Some(format!("shadow-outline {id} color cycle")),
        (Some(OutlineColorArg::Content), _) => Some(format!("shadow-outline {id} color content")),
        (_, Some([r, g, b])) => Some(format!("shadow-outline {id} color {r} {g} {b}")),
        (Some(OutlineColorArg::Fixed), None) => Some(format!("shadow-outline {id} color fixed")),
        (None, None) => None,
    })
}

pub fn set_shadow_outline(p: &SetShadowOutline) -> Result<String, String> {
    let id = p.projector;
    let mut lines = Vec::new();
    if let Some(s) = p.style {
        lines.push(format!("shadow-outline {id} style {}", style_word(s)));
    }
    lines.extend(outline_color(id, p)?);
    if let Some(v) = p.thickness {
        let v = check_range("thickness", v, THICKNESS_RANGE.0, THICKNESS_RANGE.1)?;
        lines.push(format!("shadow-outline {id} thickness {v}"));
    }
    if let Some(v) = p.strength {
        lines.push(format!("shadow-outline {id} strength {}", check_range("strength", v, 0.0, 1.0)?));
    }
    if let Some(v) = p.speed {
        lines.push(format!("shadow-outline {id} speed {}", check_range("speed", v, SPEED_RANGE.0, SPEED_RANGE.1)?));
    }
    if let Some(f) = p.fill {
        lines.push(format!("shadow-outline {id} fill {}", if f { "on" } else { "off" }));
    }
    if let Some(on) = p.on {
        lines.push(format!("shadow-outline {id} {}", if on { "on" } else { "off" }));
    }
    if lines.is_empty() {
        return Ok(format!("shadow-outline {id}"));
    }
    Ok(batch(lines))
}

pub fn align_camera(p: &AlignCamera) -> Result<String, String> {
    let action = match p.action {
        AlignAction::Start => "start".to_string(),
        AlignAction::Touch => match p.targets.unwrap_or(9) {
            n @ (4 | 9) => format!("touch {n}"),
            n => return Err(format!("touch takes 4 or 9 targets, got {n}")),
        },
        AlignAction::Light => "light".to_string(),
        AlignAction::Solve => "solve".to_string(),
        AlignAction::Clear => "clear".to_string(),
    };
    Ok(format!("align-camera {} {} {action}", p.projector, camera_text(&p.camera)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumencast_core::{Command, Project};

    #[test]
    fn people_mask_tool_maps_to_commands() {
        let all = SetPeopleMask {
            projector: 1,
            on: Some(true),
            camera: Some("FaceTime HD Camera".into()),
            grow: Some(60.0),
            feather: Some(10.0),
            mode: Some(MaskModeArg::Dim),
            level: Some(0.2),
            ignore_projection: None,
        };
        let line = set_people_mask(&all).unwrap();
        assert_eq!(
            line,
            "batch people-mask 1 camera FaceTime HD Camera ; people-mask 1 grow 60 ; people-mask 1 feather 10 ; \
             people-mask 1 mode dim 0.2 ; people-mask 1 on"
        );
        let mut project = Project::default();
        for l in line.trim_start_matches("batch ").split(" ; ") {
            Command::parse(l).unwrap().apply(&mut project).unwrap();
        }
        let m = project.people.mask(1).unwrap();
        assert!(m.enabled && m.grow == 60.0 && m.level == 0.2);
        let only_on = SetPeopleMask {
            projector: 2,
            on: Some(false),
            camera: None,
            grow: None,
            feather: None,
            mode: None,
            level: None,
            ignore_projection: None,
        };
        assert_eq!(set_people_mask(&only_on).unwrap(), "people-mask 2 off");
        let ignore = SetPeopleMask { ignore_projection: Some(true), on: None, ..only_on };
        assert_eq!(set_people_mask(&ignore).unwrap(), "people-mask 2 ignore-projection on");
        let only_on = SetPeopleMask { ignore_projection: None, on: Some(false), ..ignore };
        let bad = SetPeopleMask { grow: Some(999.0), ..only_on };
        assert!(set_people_mask(&bad).is_err());
    }

    #[test]
    fn shadow_outline_tool_maps_to_commands() {
        let all = SetShadowOutline {
            projector: 1,
            on: Some(true),
            style: Some(OutlineStyleArg::Sparks),
            color: None,
            rgb: Some([1.0, 0.5, 0.0]),
            thickness: Some(12.0),
            strength: Some(0.7),
            speed: Some(2.0),
            fill: Some(false),
        };
        let line = set_shadow_outline(&all).unwrap();
        assert_eq!(
            line,
            "batch shadow-outline 1 style sparks ; shadow-outline 1 color 1 0.5 0 ; shadow-outline 1 thickness 12 ; \
             shadow-outline 1 strength 0.7 ; shadow-outline 1 speed 2 ; shadow-outline 1 fill off ; shadow-outline 1 on"
        );
        let mut project = Project::default();
        for l in line.trim_start_matches("batch ").split(" ; ") {
            Command::parse(l).unwrap().apply(&mut project).unwrap();
        }
        let o = project.people.outline(1).unwrap();
        assert!(o.enabled && o.thickness == 12.0 && o.rgb == [1.0, 0.5, 0.0]);
        let only_on = SetShadowOutline {
            projector: 2,
            on: Some(false),
            style: None,
            color: None,
            rgb: None,
            thickness: None,
            strength: None,
            speed: None,
            fill: None,
        };
        assert_eq!(set_shadow_outline(&only_on).unwrap(), "shadow-outline 2 off");
        let content = SetShadowOutline { color: Some(OutlineColorArg::Content), on: None, ..only_on };
        assert_eq!(set_shadow_outline(&content).unwrap(), "shadow-outline 2 color content");
        let bad = SetShadowOutline { thickness: Some(0.0), color: None, ..content };
        assert!(set_shadow_outline(&bad).is_err());
    }

    #[test]
    fn align_tool_maps_to_commands() {
        let a = AlignCamera { projector: 1, camera: "default".into(), action: AlignAction::Start, targets: None };
        assert_eq!(align_camera(&a).unwrap(), "align-camera 1 default start");
        let touch =
            AlignCamera { projector: 2, camera: "Wall cam".into(), action: AlignAction::Touch, targets: Some(4) };
        let line = align_camera(&touch).unwrap();
        assert_eq!(line, "align-camera 2 Wall cam touch 4");
        assert!(lumencast_core::Command::parse(&line).unwrap().is_live());
        assert!(align_camera(&AlignCamera { targets: Some(5), ..touch }).is_err());
        assert!(align_camera(&AlignCamera { camera: " ".into(), ..a }).is_err());
        let light = AlignCamera { projector: 1, camera: "default".into(), action: AlignAction::Light, targets: None };
        let line = align_camera(&light).unwrap();
        assert_eq!(line, "align-camera 1 default light");
        assert!(lumencast_core::Command::parse(&line).unwrap().is_live());
    }

    #[test]
    fn hold_tool_maps_to_commands() {
        assert_eq!(set_people_hold(&SetPeopleHold { seconds: Some(0.5) }).unwrap(), "people-hold 0.5");
        assert_eq!(set_sensors(&SetSensors { on: Some(true) }), "sensors on");
        assert_eq!(set_sensors(&SetSensors { on: Some(false) }), "sensors off");
        assert_eq!(set_sensors(&SetSensors { on: None }), "sensors");
        assert_eq!(set_people_hold(&SetPeopleHold { seconds: None }).unwrap(), "people-hold");
        assert!(set_people_hold(&SetPeopleHold { seconds: Some(5.0) }).is_err());
        let mut project = Project::default();
        Command::parse("people-hold 0.5").unwrap().apply(&mut project).unwrap();
        assert_eq!(project.people.hold_s, 0.5);
    }
}
