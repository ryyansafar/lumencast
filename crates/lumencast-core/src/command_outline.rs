//! `shadow-outline`: draw around the shadows people cast on a projector's wall.

use crate::command::{ranged, Command};
use crate::error::CoreError;
use crate::project::Project;
use crate::shadow_outline::{OutlineColor, OutlineStyle, ShadowOutline, SPEED_RANGE, THICKNESS_RANGE};

/// One change to a projector's shadow outline.
#[derive(Clone, Debug, PartialEq)]
pub enum OutlineChange {
    /// Just report the settings.
    Report,
    On(bool),
    Style(OutlineStyle),
    /// The colour source, with a new fixed colour for `Fixed`.
    Color(OutlineColor, Option<[f32; 3]>),
    Thickness(f32),
    Strength(f32),
    Speed(f32),
    Fill(bool),
}

const SETTINGS: &str = "on, off, style, color, thickness, strength, speed, fill";

fn projector(words: &[&str]) -> Result<u32, CoreError> {
    let w = words.get(1).ok_or_else(|| CoreError::Parse("missing projector id".into()))?;
    let digits = w.strip_prefix(['p', 'P']).unwrap_or(w);
    digits.parse().map_err(|_| CoreError::Parse(format!("'{w}' is not a valid projector id")))
}

fn on_off(word: Option<&str>) -> Option<bool> {
    match word {
        Some("on" | "1" | "true" | "yes") => Some(true),
        Some("off" | "0" | "false" | "no") => Some(false),
        _ => None,
    }
}

fn parse_color(words: &[&str]) -> Result<OutlineChange, CoreError> {
    let rgb = |at: usize| -> Result<[f32; 3], CoreError> {
        let c = |i: usize, what| ranged(words, i, what, 0.0, 1.0);
        Ok([c(at, "red")?, c(at + 1, "green")?, c(at + 2, "blue")?])
    };
    let word = words.get(3).map(|w| w.to_ascii_lowercase());
    match word.as_deref() {
        Some("cycle" | "gradient" | "rainbow") => Ok(OutlineChange::Color(OutlineColor::Cycle, None)),
        Some("content" | "picture" | "from-content") => Ok(OutlineChange::Color(OutlineColor::Content, None)),
        Some("fixed") if words.len() > 4 => Ok(OutlineChange::Color(OutlineColor::Fixed, Some(rgb(4)?))),
        Some("fixed") => Ok(OutlineChange::Color(OutlineColor::Fixed, None)),
        Some(w) if w.parse::<f32>().is_ok() => Ok(OutlineChange::Color(OutlineColor::Fixed, Some(rgb(3)?))),
        _ => Err(CoreError::Parse("expected color cycle, color content or color <r> <g> <b> (0..1 each)".into())),
    }
}

/// Parses `shadow-outline …`; `None` for any other verb.
pub(crate) fn parse_outline(verb: &str, words: &[&str]) -> Option<Result<Command, CoreError>> {
    (verb == "shadow-outline").then(|| parse(words))
}

fn parse(words: &[&str]) -> Result<Command, CoreError> {
    let projector = projector(words)?;
    let lower = |i: usize| words.get(i).map(|w| w.to_ascii_lowercase());
    let second = lower(2);
    let change = match second.as_deref() {
        None => OutlineChange::Report,
        Some(w) if on_off(Some(w)).is_some() => OutlineChange::On(on_off(Some(w)).unwrap_or(false)),
        Some("style") => {
            let name = words.get(3).ok_or_else(|| CoreError::Parse("missing style name".into()))?;
            let style = OutlineStyle::parse(name).ok_or_else(|| {
                CoreError::Parse(format!("unknown outline style '{name}' (glow, neon, contours, sparks, echo)"))
            })?;
            OutlineChange::Style(style)
        }
        Some("color" | "colour") => parse_color(words)?,
        Some("thickness" | "width") => {
            OutlineChange::Thickness(ranged(words, 3, "thickness (px)", THICKNESS_RANGE.0, THICKNESS_RANGE.1)?)
        }
        Some("strength") => OutlineChange::Strength(ranged(words, 3, "strength", 0.0, 1.0)?),
        Some("speed") => OutlineChange::Speed(ranged(words, 3, "speed", SPEED_RANGE.0, SPEED_RANGE.1)?),
        Some("fill") => OutlineChange::Fill(
            on_off(lower(3).as_deref()).ok_or_else(|| CoreError::Parse("expected fill on or fill off".into()))?,
        ),
        // `shadow-outline 1 neon` is short for `style neon`.
        Some(w) if OutlineStyle::parse(w).is_some() => OutlineChange::Style(OutlineStyle::parse(w).unwrap_or_default()),
        Some(other) => return Err(CoreError::Parse(format!("unknown shadow-outline setting '{other}' ({SETTINGS})"))),
    };
    Ok(Command::ShadowOutline { projector, change })
}

/// Applies `shadow-outline`.
pub(crate) fn apply_outline(
    project: &mut Project,
    projector: u32,
    change: &OutlineChange,
) -> Result<String, CoreError> {
    project.projector(projector).ok_or(CoreError::NoProjector(projector))?;
    if *change == OutlineChange::Report {
        let o = project.people.outline(projector).cloned();
        return Ok(o.unwrap_or_else(|| ShadowOutline::new(projector)).describe());
    }
    let o = project.people.outline_mut(projector);
    match change {
        OutlineChange::Report => {}
        OutlineChange::On(on) => o.enabled = *on,
        OutlineChange::Style(s) => o.style = *s,
        OutlineChange::Color(c, rgb) => {
            o.color = *c;
            if let Some(rgb) = rgb {
                o.rgb = *rgb;
            }
        }
        OutlineChange::Thickness(v) => o.thickness = *v,
        OutlineChange::Strength(v) => o.strength = *v,
        OutlineChange::Speed(v) => o.speed = *v,
        OutlineChange::Fill(on) => o.fill = *on,
    }
    let o = o.clone();
    o.check().map_err(CoreError::Invalid)?;
    let mut reply = format!("ok {}", o.describe());
    let camera = project.people.mask(projector).and_then(|m| m.camera.clone());
    if o.enabled && crate::command_mask::mapping_note(project, projector, camera.as_deref()).is_none() {
        let cam = camera.as_deref().unwrap_or("default");
        reply.push_str(&format!(
            " (note: the camera is not aligned to P{projector} yet: align-camera {projector} {cam} start)"
        ));
    }
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(p: &mut Project, line: &str) -> Result<String, CoreError> {
        Command::parse(line)?.apply(p)
    }

    #[test]
    fn shadow_outline_commands_change_the_settings() {
        let mut p = Project::default();
        assert!(run(&mut p, "shadow-outline 1").unwrap().contains("P1 shadow outline off"));
        assert!(!Command::parse("shadow-outline 1").unwrap().mutates(), "a report changes nothing");
        let reply = run(&mut p, "shadow-outline P1 on").unwrap();
        assert!(reply.contains("not aligned to P1 yet"), "{reply}");
        assert!(p.people.outline(1).unwrap().enabled);
        assert!(p.people.mask(1).is_none(), "the outline does not switch the mask on");
        run(&mut p, "shadow-outline 1 style neon").unwrap();
        assert_eq!(p.people.outline(1).unwrap().style, OutlineStyle::Neon);
        run(&mut p, "shadow-outline 1 contours").unwrap();
        assert_eq!(p.people.outline(1).unwrap().style, OutlineStyle::Contours);
        run(&mut p, "shadow-outline 1 color 1 0.2 0").unwrap();
        let o = p.people.outline(1).unwrap();
        assert_eq!((o.color, o.rgb), (OutlineColor::Fixed, [1.0, 0.2, 0.0]));
        run(&mut p, "shadow-outline 1 colour content").unwrap();
        assert_eq!(p.people.outline(1).unwrap().color, OutlineColor::Content);
        run(&mut p, "shadow-outline 1 color fixed").unwrap();
        assert_eq!(p.people.outline(1).unwrap().rgb, [1.0, 0.2, 0.0], "fixed alone keeps the colour");
        run(&mut p, "shadow-outline 1 thickness 12").unwrap();
        run(&mut p, "shadow-outline 1 strength 0.5").unwrap();
        run(&mut p, "shadow-outline 1 speed 2").unwrap();
        run(&mut p, "shadow-outline 1 fill on").unwrap();
        let o = p.people.outline(1).unwrap();
        assert_eq!((o.thickness, o.strength, o.speed, o.fill), (12.0, 0.5, 2.0, true));
        for bad in [
            "shadow-outline 1 thickness 0",
            "shadow-outline 1 thickness 900",
            "shadow-outline 1 style plaid",
            "shadow-outline 1 color 2 0 0",
            "shadow-outline 1 color mauve",
            "shadow-outline 1 fill maybe",
            "shadow-outline 1 sparkle",
            "shadow-outline 9 on",
        ] {
            assert!(run(&mut p, bad).is_err(), "{bad}");
        }
        assert!(run(&mut p, "list").unwrap().contains("P1 shadow outline on: contours"));
        assert!(run(&mut p, "status").unwrap().contains("shadow outline on P1"));
        assert_eq!(p.people.outlines.len(), 1, "one outline per projector");
    }

    #[test]
    fn only_on_and_off_are_allowed_in_show() {
        for (line, ok) in [
            ("shadow-outline 1 on", true),
            ("shadow-outline 1 off", true),
            ("shadow-outline 1", true),
            ("shadow-outline 1 style glow", false),
            ("shadow-outline 1 thickness 4", false),
        ] {
            assert_eq!(Command::parse(line).unwrap().allowed_in_show(), ok, "{line}");
        }
    }

    #[test]
    fn the_show_lock_keeps_outline_switches() {
        let mut locked = Project::default();
        let mut now = locked.clone();
        now.people.outline_mut(1).enabled = true;
        now.people.outline_mut(1).thickness = 30.0;
        locked.keep_people_mask_switches_from(&now);
        let o = locked.people.outline(1).unwrap();
        assert!(o.enabled && o.thickness == 8.0, "{o:?}");
        assert_eq!(locked.cameras_in_use(), vec![None], "the outline opens its camera");
    }
}
