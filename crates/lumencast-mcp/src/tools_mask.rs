//! The people mask ("Don't light people") and camera alignment tools, as command lines.

use lumencast_core::people_mask::{FEATHER_RANGE, GROW_RANGE};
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
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum AlignAction {
    /// Project dots one at a time and find them in the camera picture (running editor only).
    Start,
    /// Touch the dots: the projector shows numbered targets and a person touches each with a
    /// hand, holding still for a second (running editor only). Works from any camera angle.
    Touch,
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
    if let Some(on) = p.on {
        lines.push(format!("people-mask {id} {}", if on { "on" } else { "off" }));
    }
    if lines.is_empty() {
        return Ok(format!("people-mask {id}"));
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
        };
        assert_eq!(set_people_mask(&only_on).unwrap(), "people-mask 2 off");
        let bad = SetPeopleMask { grow: Some(999.0), ..only_on };
        assert!(set_people_mask(&bad).is_err());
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
    }
}
