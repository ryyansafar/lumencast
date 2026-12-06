//! `soft-edges` (a surface fades to black towards its outline) and `projector-fade` (a
//! projector's whole image fades towards its border).

use crate::command::{ranged, Command};
use crate::error::CoreError;
use crate::project::Project;
use crate::soft_edge::{FadeShape, FadeSides, PROJECTOR_FADE_RANGE, SOFT_WIDTH_RANGE};

/// One change to a surface's soft edges.
#[derive(Clone, Debug, PartialEq)]
pub enum SoftChange {
    /// Just report the settings.
    Report,
    On(bool),
    Width(f32),
    Shape(FadeShape),
    Sides(FadeSides),
}

/// One change to a projector's edge fade.
#[derive(Clone, Debug, PartialEq)]
pub enum FadeChange {
    Report,
    On(bool),
    Width(f32),
}

/// The soft edge commands.
#[derive(Clone, Debug, PartialEq)]
pub enum SoftCmd {
    /// `soft-edges <surface> …`
    Surface { id: u32, change: SoftChange },
    /// `soft-edges P<n> all on|off`: every surface on that projector at once.
    AllOnProjector { projector: u32, on: bool },
    /// `projector-fade <projector> …`
    ProjectorFade { projector: u32, change: FadeChange },
}

impl SoftCmd {
    /// True for the forms that only report.
    pub fn is_report(&self) -> bool {
        matches!(
            self,
            SoftCmd::Surface { change: SoftChange::Report, .. }
                | SoftCmd::ProjectorFade { change: FadeChange::Report, .. }
        )
    }
}

fn word(words: &[&str], i: usize) -> Option<String> {
    words.get(i).map(|w| w.to_ascii_lowercase())
}

fn on_off(w: Option<&str>) -> Option<bool> {
    match w {
        Some("on" | "1" | "true" | "yes") => Some(true),
        Some("off" | "0" | "false" | "no") => Some(false),
        _ => None,
    }
}

/// Reads an id at `words[1]`, with or without its letter (`kind` 'p' or 's').
fn id(words: &[&str], kind: char) -> Result<u32, CoreError> {
    let what = if kind == 'p' { "projector id" } else { "surface id" };
    let w = words.get(1).ok_or_else(|| CoreError::Parse(format!("missing {what}")))?;
    let digits = w.strip_prefix([kind, kind.to_ascii_uppercase()]).unwrap_or(w);
    digits.parse().map_err(|_| CoreError::Parse(format!("'{w}' is not a valid {what}")))
}

/// Parses `soft-edges …` and `projector-fade …`; `None` for any other verb.
pub(crate) fn parse_soft(verb: &str, words: &[&str]) -> Option<Result<Command, CoreError>> {
    match verb {
        "soft-edges" | "soft-edge" | "softedges" => Some(parse_soft_edges(words).map(Command::Soft)),
        "projector-fade" | "edge-fade" => Some(parse_projector_fade(words).map(Command::Soft)),
        _ => None,
    }
}

fn parse_soft_edges(words: &[&str]) -> Result<SoftCmd, CoreError> {
    if words.get(1).is_some_and(|w| w.starts_with(['p', 'P'])) {
        let projector = id(words, 'p')?;
        let usage = || CoreError::Parse(format!("expected soft-edges P{projector} all on|off"));
        if word(words, 2).as_deref() != Some("all") {
            return Err(usage());
        }
        let on = on_off(word(words, 3).as_deref()).ok_or_else(usage)?;
        return Ok(SoftCmd::AllOnProjector { projector, on });
    }
    let id = id(words, 's')?;
    let change =
        match word(words, 2).as_deref() {
            None => SoftChange::Report,
            Some("width") => {
                SoftChange::Width(ranged(words, 3, "soft edge width (px)", SOFT_WIDTH_RANGE.0, SOFT_WIDTH_RANGE.1)?)
            }
            Some("shape" | "curve") => {
                let w = words.get(3).copied().unwrap_or_default();
                SoftChange::Shape(
                    FadeShape::parse(w)
                        .ok_or_else(|| CoreError::Parse(format!("expected shape smooth or long, got '{w}'")))?,
                )
            }
            Some("edges" | "sides") => {
                let w = words.get(3).copied().unwrap_or_default();
                SoftChange::Sides(FadeSides::parse(w).ok_or_else(|| {
                    CoreError::Parse(format!("expected edges all, top-bottom or left-right, got '{w}'"))
                })?)
            }
            Some(w) => match on_off(Some(w)) {
                Some(on) => SoftChange::On(on),
                None => {
                    return Err(CoreError::Parse(format!(
                        "unknown soft-edges setting '{w}' (on, off, width, shape, edges)"
                    )))
                }
            },
        };
    Ok(SoftCmd::Surface { id, change })
}

fn parse_projector_fade(words: &[&str]) -> Result<SoftCmd, CoreError> {
    let projector = id(words, 'p')?;
    let change = match word(words, 2).as_deref() {
        None => FadeChange::Report,
        Some("width") => {
            FadeChange::Width(ranged(words, 3, "edge fade width (px)", PROJECTOR_FADE_RANGE.0, PROJECTOR_FADE_RANGE.1)?)
        }
        Some(w) => FadeChange::On(
            on_off(Some(w))
                .ok_or_else(|| CoreError::Parse(format!("unknown projector-fade setting '{w}' (on, off, width)")))?,
        ),
    };
    Ok(SoftCmd::ProjectorFade { projector, change })
}

/// Applies a soft edge command.
pub(crate) fn apply_soft(cmd: &SoftCmd, project: &mut Project) -> Result<String, CoreError> {
    match cmd {
        SoftCmd::Surface { id, change } => {
            let s = project.surface_mut(*id).ok_or(CoreError::NoSurface(*id))?;
            let e = &mut s.soft_edges;
            match change {
                SoftChange::Report => {}
                SoftChange::On(on) => e.on = *on,
                SoftChange::Width(v) => e.width = *v,
                SoftChange::Shape(shape) => e.shape = *shape,
                SoftChange::Sides(sides) => e.sides = *sides,
            }
            let note =
                if s.is_mask() { " (a mask is pure black, so this shows once it is a normal surface)" } else { "" };
            let prefix = if *change == SoftChange::Report { "" } else { "ok " };
            Ok(format!("{prefix}surface {id}: {}{note}", s.soft_edges.describe()))
        }
        SoftCmd::AllOnProjector { projector, on } => {
            let p = project.projector_mut(*projector).ok_or(CoreError::NoProjector(*projector))?;
            let mut count = 0;
            for s in p.surfaces.iter_mut().filter(|s| !s.is_mask()) {
                s.soft_edges.on = *on;
                count += 1;
            }
            let state = if *on { "on" } else { "off" };
            Ok(format!("ok soft edges {state} for {count} surface(s) on P{projector}"))
        }
        SoftCmd::ProjectorFade { projector, change } => {
            let p = project.projector_mut(*projector).ok_or(CoreError::NoProjector(*projector))?;
            match change {
                FadeChange::Report => {}
                FadeChange::On(on) => p.edge_fade.on = *on,
                FadeChange::Width(v) => p.edge_fade.width = *v,
            }
            let prefix = if *change == FadeChange::Report { "" } else { "ok " };
            Ok(format!("{prefix}P{projector}: {}", p.edge_fade.describe()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::soft_edge::SoftEdges;

    fn run(project: &mut Project, line: &str) -> Result<String, CoreError> {
        Command::parse(line)?.apply(project)
    }

    #[test]
    fn soft_edges_commands_parse_and_apply() {
        let mut project = Project::default();
        let id = project.projectors[0].surfaces[0].id;
        assert!(run(&mut project, &format!("soft-edges S{id}")).unwrap().contains("soft edges off, 80 px"));
        run(&mut project, &format!("soft-edges {id} on")).unwrap();
        run(&mut project, &format!("soft-edges {id} width 120")).unwrap();
        run(&mut project, &format!("soft-edges {id} shape long")).unwrap();
        let reply = run(&mut project, &format!("soft-edges {id} edges top-bottom")).unwrap();
        assert!(reply.starts_with("ok"), "{reply}");
        let e = project.surface(id).unwrap().soft_edges;
        assert_eq!(e, SoftEdges { on: true, width: 120.0, shape: FadeShape::Long, sides: FadeSides::TopBottom });
        assert!(run(&mut project, &format!("soft-edges {id} width 500")).is_err(), "out of range is refused");
        assert!(run(&mut project, &format!("soft-edges {id} shape square")).is_err());
        assert!(run(&mut project, &format!("soft-edges {id} sparkle")).is_err());
        assert!(!Command::parse(&format!("soft-edges {id}")).unwrap().mutates());
        assert!(Command::parse(&format!("soft-edges {id} off")).unwrap().mutates());
    }

    #[test]
    fn soft_edges_all_switches_every_normal_surface_of_one_projector() {
        let mut project = Project::default();
        let p1 = project.projectors[0].id;
        let p2 = project.add_projector();
        let a = project.add_quad(p1, "A", crate::surface::Shape::default_quad_corners()).unwrap();
        let mask = project.add_quad(p1, "Mask", crate::surface::Shape::default_quad_corners()).unwrap();
        project.surface_mut(mask).unwrap().role = crate::surface::Role::Mask;
        let other = project.add_quad(p2, "B", crate::surface::Shape::default_quad_corners()).unwrap();
        let reply = run(&mut project, &format!("soft-edges P{p1} all on")).unwrap();
        assert_eq!(reply, format!("ok soft edges on for 2 surface(s) on P{p1}"));
        assert!(project.projectors[0].surfaces.iter().filter(|s| !s.is_mask()).all(|s| s.soft_edges.on));
        assert!(project.surface(a).unwrap().soft_edges.on);
        assert!(!project.surface(mask).unwrap().soft_edges.on, "masks are left alone");
        assert!(!project.surface(other).unwrap().soft_edges.on, "other projectors are left alone");
        run(&mut project, &format!("soft-edges p{p1} all off")).unwrap();
        assert!(!project.surface(a).unwrap().soft_edges.on);
        assert!(run(&mut project, &format!("soft-edges P{p1} on")).is_err(), "the projector form needs 'all'");
        assert!(run(&mut project, "soft-edges P9 all on").is_err());
    }

    #[test]
    fn projector_fade_commands() {
        let mut project = Project::default();
        let p = project.projectors[0].id;
        assert!(run(&mut project, &format!("projector-fade {p}")).unwrap().contains("off, 60 px"));
        run(&mut project, &format!("projector-fade P{p} on")).unwrap();
        run(&mut project, &format!("projector-fade P{p} width 90")).unwrap();
        let f = project.projectors[0].edge_fade;
        assert!(f.on && f.width == 90.0);
        assert!(run(&mut project, &format!("projector-fade P{p} width -1")).is_err());
        assert!(run(&mut project, &format!("projector-fade P{p} blur")).is_err());
    }

    #[test]
    fn old_files_load_with_soft_edges_off_and_defaults_are_not_written() {
        let mut project = Project::default();
        let text = project.to_ron().unwrap();
        assert!(!text.contains("soft_edges") && !text.contains("edge_fade"), "nothing written while off");
        let back = Project::from_ron(&text).unwrap();
        assert_eq!(back.projectors[0].surfaces[0].soft_edges, SoftEdges::default());
        assert!(!back.projectors[0].edge_fade.on);
        run(&mut project, "soft-edges 1 on").unwrap();
        run(&mut project, "soft-edges 1 width 140").unwrap();
        run(&mut project, "projector-fade 1 on").unwrap();
        let text = project.to_ron().unwrap();
        assert!(text.contains("soft_edges") && text.contains("edge_fade"));
        assert_eq!(Project::from_ron(&text).unwrap(), project, "saved and read back");
        let mut bad = project.clone();
        bad.projectors[0].surfaces[0].soft_edges.width = 900.0;
        assert!(Project::from_ron(&bad.to_ron().unwrap()).is_err(), "an out-of-range width is refused");
        let mut bad = project;
        bad.projectors[0].edge_fade.width = f32::NAN;
        assert!(Project::from_ron(&bad.to_ron().unwrap()).is_err());
    }

    #[test]
    fn soft_edges_are_locked_in_show_like_other_look_settings() {
        for line in ["soft-edges 1 on", "soft-edges P1 all on", "projector-fade 1 on"] {
            assert!(!Command::parse(line).unwrap().allowed_in_show(), "{line}");
        }
    }
}
