//! Parsing and applying the trompe-l'œil commands: `scene`, `viewer`, `size` (a surface's real
//! size) and `role` (content or mask).

use crate::command::{num, ranged, Command};
use crate::error::CoreError;
use crate::scene::{SceneParam, ScenePreset, Viewer, DISTANCE_RANGE, HEIGHT_RANGE, OFFSET_RANGE, WALL_RANGE};
use crate::source::SourceKind;
use crate::surface::{Role, Surface, FEATHER_RANGE, GROW_RANGE};

/// The preset names, for error messages.
pub(crate) fn preset_names() -> String {
    let keys: Vec<&str> = ScenePreset::ALL.iter().map(|p| p.key()).collect();
    format!("{} or {}", keys[..keys.len() - 1].join(", "), keys[keys.len() - 1])
}

/// Reads a scene preset name.
pub(crate) fn preset(word: Option<&&str>) -> Result<ScenePreset, CoreError> {
    let word = word.ok_or_else(|| CoreError::Parse(format!("missing scene: {}", preset_names())))?;
    ScenePreset::parse(word).ok_or_else(|| CoreError::Parse(format!("unknown scene '{word}' (use {})", preset_names())))
}

/// `scene <surface> depth|contrast|light <value>` (`punch` is contrast's old name), or `scene <surface> <preset>` as a shorter
/// `source <surface> scene <preset>`.
pub(crate) fn parse_scene(words: &[&str], id: u32) -> Result<Command, CoreError> {
    let word = words.get(2).ok_or_else(|| CoreError::Parse("expected depth, contrast or light and a value".into()))?;
    let Some(param) = SceneParam::parse(word) else {
        if let Some(preset) = ScenePreset::parse(word) {
            return Ok(Command::SetSource { id, kind: SourceKind::scene(preset) });
        }
        return Err(CoreError::Parse(format!(
            "unknown scene setting '{word}' (use depth, contrast or light, or a scene: {})",
            preset_names()
        )));
    };
    let (lo, hi) = param.range();
    let what = if param == SceneParam::Light { "light (degrees)" } else { param.name() };
    let value = ranged(words, 3, what, lo, hi)?;
    Ok(Command::SetScene { id, param, value })
}

/// `viewer <surface> <distance> <height> [offset]`, in metres. Without an offset the viewer
/// stands in front of the surface's centre.
pub(crate) fn parse_viewer(words: &[&str], id: u32) -> Result<Command, CoreError> {
    if words.len() > 5 {
        return Err(CoreError::Parse("viewer takes a distance, an eye height and an optional offset (metres)".into()));
    }
    let distance = ranged(words, 2, "viewer distance (m)", DISTANCE_RANGE.0, DISTANCE_RANGE.1)?;
    let height = ranged(words, 3, "eye height (m)", HEIGHT_RANGE.0, HEIGHT_RANGE.1)?;
    let offset =
        if words.len() > 4 { ranged(words, 4, "viewer offset (m)", OFFSET_RANGE.0, OFFSET_RANGE.1)? } else { 0.0 };
    Ok(Command::SetViewer { id, viewer: Viewer { distance, height, offset } })
}

/// `size <surface> <width> <height>` in metres, or `size <surface> auto`.
pub(crate) fn parse_wall_size(words: &[&str], id: u32) -> Result<Command, CoreError> {
    if words.get(2).is_some_and(|w| ["auto", "default"].contains(&w.to_ascii_lowercase().as_str())) {
        return Ok(Command::SetWallSize { id, size: None });
    }
    let (w, h): (f32, f32) = (num(words, 2, "width (m)")?, num(words, 3, "height (m)")?);
    let pixels = [w, h].iter().all(|v| *v >= 64.0 && v.fract() == 0.0);
    let check = |what: &str, v: f32| {
        crate::surface::check_range(what, v, WALL_RANGE.0, WALL_RANGE.1).map_err(|e| {
            let hint = if pixels {
                format!(" (for a projector's resolution use 'resolution <projector> {w} {h}')")
            } else {
                String::new()
            };
            CoreError::Invalid(format!("{e}{hint}"))
        })
    };
    Ok(Command::SetWallSize { id, size: Some([check("width (m)", w)?, check("height (m)", h)?]) })
}

/// `role <surface> mask|content`.
pub(crate) fn parse_role(words: &[&str], id: u32) -> Result<Command, CoreError> {
    let role = words
        .get(2)
        .and_then(|w| Role::parse(w))
        .ok_or_else(|| CoreError::Parse("expected mask or normal (content also works)".into()))?;
    Ok(Command::SetRole { id, role })
}

/// `mask <surface> feather <px>` or `mask <surface> grow <px>`.
pub(crate) fn parse_mask_edge(words: &[&str], id: u32) -> Result<Command, CoreError> {
    let what = words.get(2).map(|w| w.to_ascii_lowercase());
    match what.as_deref() {
        Some("feather" | "soft" | "softness") => {
            let v = ranged(words, 3, "feather (px)", FEATHER_RANGE.0, FEATHER_RANGE.1)?;
            Ok(Command::SetMaskEdge { id, feather: Some(v), grow: None })
        }
        Some("grow" | "expand") => {
            let v = ranged(words, 3, "grow (px)", GROW_RANGE.0, GROW_RANGE.1)?;
            Ok(Command::SetMaskEdge { id, feather: None, grow: Some(v) })
        }
        _ => Err(CoreError::Parse(format!(
            "expected 'mask {id} feather <0..100>' or 'mask {id} grow <-50..50>' (projector pixels)"
        ))),
    }
}

/// Applies `scene`, `viewer`, `size`, `role` or `mask` to surface `s` (whose id is `id`).
pub(crate) fn apply_scene(cmd: &Command, s: &mut Surface, id: u32) -> Result<(), CoreError> {
    match cmd {
        Command::SetScene { param, value, .. } => {
            let SourceKind::Scene { depth, punch, light, .. } = &mut s.source.kind else {
                return Err(CoreError::Invalid(format!(
                    "surface {id} does not show a scene; use 'source {id} scene window' first"
                )));
            };
            *match param {
                SceneParam::Depth => depth,
                SceneParam::Punch => punch,
                SceneParam::Light => light,
            } = *value;
        }
        Command::SetViewer { viewer, .. } => s.world.viewer = *viewer,
        Command::SetWallSize { size, .. } => s.world.size = *size,
        Command::SetRole { role, .. } => s.role = *role,
        Command::SetMaskEdge { feather, grow, .. } => {
            s.mask_edge.feather = feather.unwrap_or(s.mask_edge.feather);
            s.mask_edge.grow = grow.unwrap_or(s.mask_edge.grow);
        }
        _ => unreachable!("not a scene command"),
    }
    Ok(())
}

/// A hint added to the reply when a scene or role command has an effect worth explaining.
pub(crate) fn scene_note(cmd: &Command, s: &Surface, id: u32) -> Option<String> {
    let scene = matches!(s.source.kind, SourceKind::Scene { .. });
    match cmd {
        Command::SetRole { role: Role::Mask, .. } => {
            Some("a mask: pure black over every content surface of its projector".into())
        }
        Command::SetMaskEdge { .. } if !s.is_mask() => {
            Some(format!("used once surface {id} is a mask: 'role {id} mask'"))
        }
        Command::SetSource { .. } if s.is_mask() => {
            Some(format!("surface {id} is a mask and stays black; 'role {id} normal' shows it"))
        }
        Command::SetViewer { .. } | Command::SetWallSize { .. } if !scene => {
            Some("the viewer and the real size are used by Scene sources".into())
        }
        _ => None,
    }
}
