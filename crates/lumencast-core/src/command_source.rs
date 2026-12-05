//! Parsing helpers for the source and React commands (`source`, `react`, `react-camera`, ...).
//! The scene commands are in `command_scene`.

use crate::command::{strip_quotes, Command};
use crate::error::CoreError;
use crate::source::{check_image_path, React, ReactTarget, SourceKind};
use crate::surface::Surface;

/// The text after the first `skip` words of `line`, keeping its own spacing (file names may
/// contain several spaces in a row).
pub(crate) fn rest_of_line(line: &str, skip: usize) -> &str {
    let mut rest = line.trim();
    for _ in 0..skip {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        rest = rest[end..].trim_start();
    }
    rest
}

/// A camera name from a command; nothing or `default` means the first camera found.
pub(crate) fn camera_name(text: &str) -> Option<String> {
    let name = strip_quotes(text);
    (!name.is_empty() && !name.eq_ignore_ascii_case("default")).then(|| name.to_string())
}

pub(crate) fn parse_source(line: &str, words: &[&str], id: u32) -> Result<Command, CoreError> {
    let kind = match words.get(2).map(|w| w.to_ascii_lowercase()).as_deref() {
        Some("pattern") if words.len() == 3 => SourceKind::Pattern,
        Some("pattern") => return Err(CoreError::Parse(format!("choose the pattern with 'pattern {id} <name>'"))),
        Some("image" | "file") => {
            let path = strip_quotes(rest_of_line(line, 3)).to_string();
            check_image_path(&path).map_err(CoreError::Invalid)?;
            SourceKind::Image { path }
        }
        Some("camera" | "webcam") => SourceKind::Camera { device: camera_name(rest_of_line(line, 3)), mirror: true },
        Some("scene") if words.len() <= 4 => SourceKind::scene(crate::command_scene::preset(words.get(3))?),
        Some("scene") => {
            return Err(CoreError::Parse(format!("set depth, contrast and light with 'scene {id} depth 0.5'")))
        }
        Some(other) if crate::command_people::parse_source_kind(line, other, words).is_some() => {
            crate::command_people::parse_source_kind(line, other, words).expect("checked")?
        }
        _ => {
            return Err(CoreError::Parse(
                "expected pattern, image <file>, video <file>, camera [name], scene <scene>, silhouette [style], \
                 follow-spot, footsteps or drawing"
                    .into(),
            ))
        }
    };
    Ok(Command::SetSource { id, kind })
}

pub(crate) fn parse_react(words: &[&str], id: u32) -> Result<Command, CoreError> {
    let target = |w: &str| {
        ReactTarget::parse(w)
            .ok_or_else(|| CoreError::Parse(format!("unknown react target '{w}' (use brightness, speed or size)")))
    };
    let word = |i: usize| words.get(i).map(|w| w.to_ascii_lowercase());
    Ok(match word(2).as_deref() {
        Some("off" | "no" | "false" | "0") => Command::SetReact { id, on: false, target: None },
        Some("on" | "yes" | "true" | "1") => {
            Command::SetReact { id, on: true, target: word(3).map(|w| target(&w)).transpose()? }
        }
        Some(w) => Command::SetReact { id, on: true, target: Some(target(w)?) },
        None => return Err(CoreError::Parse("expected off, on, brightness, speed or size".into())),
    })
}

pub(crate) fn react_mut(s: &mut Surface, id: u32) -> Result<&mut React, CoreError> {
    s.react.as_mut().ok_or_else(|| {
        CoreError::Invalid(format!("surface {id} does not react to movement; turn it on first with 'react {id} on'"))
    })
}

/// A hint added to the reply when a React setting has no visible effect with the current source.
pub(crate) fn react_note(s: &Surface) -> Option<&'static str> {
    match (&s.source.kind, s.react.as_ref().map(|r| r.target)) {
        (SourceKind::Image { .. }, Some(_)) => Some("React has no effect while the surface shows an image"),
        (SourceKind::Camera { .. }, Some(ReactTarget::Speed | ReactTarget::Size)) => {
            Some("speed and size only change patterns; use brightness for a camera")
        }
        _ => None,
    }
}

/// Applies one of the source or React commands to surface `s` (whose id is `id`).
pub(crate) fn apply_source(cmd: &Command, s: &mut Surface, id: u32) -> Result<(), CoreError> {
    match cmd {
        Command::SetSource { kind, .. } => {
            s.source.kind = match (kind, &s.source.kind) {
                (SourceKind::Camera { device, .. }, SourceKind::Camera { mirror, .. }) => {
                    SourceKind::Camera { device: device.clone(), mirror: *mirror }
                }
                // Another scene keeps the depth, punch and light already set.
                (SourceKind::Scene { preset, .. }, SourceKind::Scene { depth, punch, light, .. }) => {
                    SourceKind::Scene { preset: *preset, depth: *depth, punch: *punch, light: *light }
                }
                (kind, _) => kind.clone(),
            };
        }
        Command::SetMirror { on, .. } => match &mut s.source.kind {
            SourceKind::Camera { mirror, .. } => *mirror = *on,
            _ => {
                return Err(CoreError::Invalid(format!(
                    "surface {id} does not show a camera; use 'source {id} camera' first"
                )))
            }
        },
        Command::SetReact { on: false, .. } => s.react = None,
        Command::SetReact { target, .. } => {
            let react = s.react.get_or_insert_with(React::default);
            if let Some(t) = target {
                react.target = *t;
            }
        }
        Command::SetSensitivity { value, .. } => react_mut(s, id)?.sensitivity = *value,
        Command::SetRest { value, .. } => react_mut(s, id)?.rest = *value,
        Command::SetReactCamera { device, .. } => react_mut(s, id)?.device = device.clone(),
        _ => unreachable!("not a source command"),
    }
    Ok(())
}
