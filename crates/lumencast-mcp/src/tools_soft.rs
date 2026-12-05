//! Soft edges (a surface fades to black towards its outline) and the projector edge fade, as
//! command lines.

use lumencast_core::soft_edge::{PROJECTOR_FADE_RANGE, SOFT_WIDTH_RANGE};
use lumencast_core::surface::check_range;
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;

use crate::tools::batch;

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum FadeShapeArg {
    /// An even S-curve (the default).
    Smooth,
    /// A gentler curve that stays dim for longer, so the fade looks wider.
    Long,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum FadeSidesArg {
    All,
    TopBottom,
    LeftRight,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetSoftEdges {
    /// Surface id. Give this or `projector`.
    #[serde(default)]
    pub surface: Option<u32>,
    /// Projector id: switch soft edges on or off for every surface of it at once (`on` only).
    #[serde(default)]
    pub projector: Option<u32>,
    #[serde(default)]
    pub on: Option<bool>,
    /// How far in from the outline the fade reaches, 0..400 projector pixels at 1080 lines
    /// (default 80).
    #[serde(default)]
    pub width: Option<f32>,
    /// "smooth" (default) or "long".
    #[serde(default)]
    pub shape: Option<FadeShapeArg>,
    /// Which edges fade: "all" (default), "top-bottom" or "left-right".
    #[serde(default)]
    pub edges: Option<FadeSidesArg>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetProjectorFade {
    /// Projector id.
    pub projector: u32,
    #[serde(default)]
    pub on: Option<bool>,
    /// How far in from the image border the fade reaches, 0..400 projector pixels at 1080 lines
    /// (default 60).
    #[serde(default)]
    pub width: Option<f32>,
}

fn word(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

pub fn set_soft_edges(p: &SetSoftEdges) -> Result<String, String> {
    match (p.surface, p.projector) {
        (Some(_), Some(_)) => Err("give `surface` or `projector`, not both".into()),
        (None, None) => Err("give a `surface` (or a `projector` with `on` for all its surfaces)".into()),
        (None, Some(id)) => {
            if p.width.is_some() || p.shape.is_some() || p.edges.is_some() {
                return Err("for a projector only `on` applies; set width, shape and edges per surface".into());
            }
            let on = p.on.ok_or("pass `on` to switch soft edges for every surface of the projector")?;
            Ok(format!("soft-edges P{id} all {}", word(on)))
        }
        (Some(id), None) => {
            let mut lines = Vec::new();
            if let Some(v) = p.width {
                let v = check_range("width", v, SOFT_WIDTH_RANGE.0, SOFT_WIDTH_RANGE.1)?;
                lines.push(format!("soft-edges {id} width {v}"));
            }
            if let Some(shape) = p.shape {
                let key = if shape == FadeShapeArg::Long { "long" } else { "smooth" };
                lines.push(format!("soft-edges {id} shape {key}"));
            }
            if let Some(edges) = p.edges {
                let key = match edges {
                    FadeSidesArg::All => "all",
                    FadeSidesArg::TopBottom => "top-bottom",
                    FadeSidesArg::LeftRight => "left-right",
                };
                lines.push(format!("soft-edges {id} edges {key}"));
            }
            if let Some(on) = p.on {
                lines.push(format!("soft-edges {id} {}", word(on)));
            }
            Ok(if lines.is_empty() { format!("soft-edges {id}") } else { batch(lines) })
        }
    }
}

pub fn set_projector_fade(p: &SetProjectorFade) -> Result<String, String> {
    let id = p.projector;
    let mut lines = Vec::new();
    if let Some(v) = p.width {
        let v = check_range("width", v, PROJECTOR_FADE_RANGE.0, PROJECTOR_FADE_RANGE.1)?;
        lines.push(format!("projector-fade {id} width {v}"));
    }
    if let Some(on) = p.on {
        lines.push(format!("projector-fade {id} {}", word(on)));
    }
    Ok(if lines.is_empty() { format!("projector-fade {id}") } else { batch(lines) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumencast_core::{Command, FadeShape, FadeSides, Project};

    fn apply(project: &mut Project, line: &str) {
        for l in line.trim_start_matches("batch ").split(" ; ") {
            Command::parse(l).unwrap().apply(project).unwrap();
        }
    }

    #[test]
    fn soft_edge_tools_map_to_commands() {
        let all = SetSoftEdges {
            surface: Some(1),
            projector: None,
            on: Some(true),
            width: Some(120.0),
            shape: Some(FadeShapeArg::Long),
            edges: Some(FadeSidesArg::TopBottom),
        };
        let line = set_soft_edges(&all).unwrap();
        assert_eq!(
            line,
            "batch soft-edges 1 width 120 ; soft-edges 1 shape long ; soft-edges 1 edges top-bottom ; soft-edges 1 on"
        );
        let mut project = Project::default();
        apply(&mut project, &line);
        let e = project.surface(1).unwrap().soft_edges;
        assert!(e.on && e.width == 120.0 && e.shape == FadeShape::Long && e.sides == FadeSides::TopBottom);
        let whole =
            SetSoftEdges { surface: None, projector: Some(1), on: Some(false), width: None, shape: None, edges: None };
        assert_eq!(set_soft_edges(&whole).unwrap(), "soft-edges P1 all off");
        assert!(set_soft_edges(&SetSoftEdges { width: Some(50.0), ..whole }).is_err());
        let bad =
            SetSoftEdges { surface: Some(1), projector: None, on: None, width: Some(999.0), shape: None, edges: None };
        assert!(set_soft_edges(&bad).is_err());
        let fade = SetProjectorFade { projector: 1, on: Some(true), width: Some(90.0) };
        let line = set_projector_fade(&fade).unwrap();
        assert_eq!(line, "batch projector-fade 1 width 90 ; projector-fade 1 on");
        apply(&mut project, &line);
        assert!(project.projectors[0].edge_fade.on);
        assert_eq!(
            set_projector_fade(&SetProjectorFade { projector: 2, on: None, width: None }).unwrap(),
            "projector-fade 2"
        );
    }
}
