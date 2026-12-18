//! `people-mask` ("Don't light people") and `align-camera` (camera picture → projector image).

use glam::Vec2;

use crate::command::{ranged, Command};
use crate::command_people::NEEDS_EDITOR;
use crate::command_source::{camera_name, rest_of_line};
use crate::error::CoreError;
use crate::people_mask::{AlignPoint, CameraAlignment, MaskMode, FEATHER_RANGE, GROW_RANGE};
use crate::project::Project;

/// One change to a projector's people mask.
#[derive(Clone, Debug, PartialEq)]
pub enum MaskChange {
    /// Just report the settings.
    Report,
    On(bool),
    Camera(Option<String>),
    Grow(f32),
    Feather(f32),
    Mode(MaskMode, Option<f32>),
    /// "Ignore the projection" on or off.
    IgnoreProjection(bool),
}

/// One step of aligning a camera to a projector.
#[derive(Clone, Debug, PartialEq)]
pub enum AlignStep {
    /// Project dots one at a time and find them in the camera picture (running editor only).
    Start,
    /// Touch the dots: touch `targets` (4 or 9) projected targets with a hand (running editor).
    Touch {
        targets: u8,
    },
    /// Learn how the projection looks to the camera: black, white, red, green, blue and grey,
    /// a few seconds (running editor; needs the alignment).
    Light,
    /// Solve from the points measured so far.
    Solve,
    Clear,
    /// A picture point (as tracking sees it) and the projector image point it shows.
    Point(AlignPoint),
}

fn word(words: &[&str], i: usize) -> Option<String> {
    words.get(i).map(|w| w.to_ascii_lowercase())
}

fn projector(words: &[&str]) -> Result<u32, CoreError> {
    let w = words.get(1).ok_or_else(|| CoreError::Parse("missing projector id".into()))?;
    let digits = w.strip_prefix(['p', 'P']).unwrap_or(w);
    digits.parse().map_err(|_| CoreError::Parse(format!("'{w}' is not a valid projector id")))
}

/// Parses `people-mask …` and `align-camera …`; `None` for any other verb.
pub(crate) fn parse_mask(verb: &str, line: &str, words: &[&str]) -> Option<Result<Command, CoreError>> {
    match verb {
        "people-mask" => Some(parse_people_mask(line, words)),
        "align-camera" => Some(parse_align(line, words)),
        _ => None,
    }
}

fn parse_people_mask(line: &str, words: &[&str]) -> Result<Command, CoreError> {
    let projector = projector(words)?;
    let change = match word(words, 2).as_deref() {
        None => MaskChange::Report,
        Some("on" | "1" | "true" | "yes") => MaskChange::On(true),
        Some("off" | "0" | "false" | "no") => MaskChange::On(false),
        Some("camera") => MaskChange::Camera(camera_name(rest_of_line(line, 3))),
        Some("grow") => MaskChange::Grow(ranged(words, 3, "grow (px)", GROW_RANGE.0, GROW_RANGE.1)?),
        Some("feather") => MaskChange::Feather(ranged(words, 3, "feather (px)", FEATHER_RANGE.0, FEATHER_RANGE.1)?),
        Some("ignore-projection" | "ignore") => MaskChange::IgnoreProjection(match word(words, 3).as_deref() {
            Some("on" | "1" | "true" | "yes") => true,
            Some("off" | "0" | "false" | "no") => false,
            _ => return Err(CoreError::Parse("expected ignore-projection on or off".into())),
        }),
        Some("mode") => match word(words, 3).as_deref() {
            Some("black") => MaskChange::Mode(MaskMode::Black, None),
            Some("dim") if words.len() > 4 => {
                MaskChange::Mode(MaskMode::Dim, Some(ranged(words, 4, "level", 0.0, 1.0)?))
            }
            Some("dim") => MaskChange::Mode(MaskMode::Dim, None),
            _ => return Err(CoreError::Parse("expected mode black or mode dim <0..1>".into())),
        },
        Some(other) => {
            return Err(CoreError::Parse(format!(
                "unknown people-mask setting '{other}' (on, off, camera, grow, feather, mode, ignore-projection)"
            )))
        }
    };
    Ok(Command::PeopleMask { projector, change })
}

fn parse_align(line: &str, words: &[&str]) -> Result<Command, CoreError> {
    let projector = projector(words)?;
    let n = words.len();
    let usage =
        || CoreError::Parse("expected align-camera <projector> <camera> start|touch [4|9]|light|solve|clear".into());
    let last = word(words, n.saturating_sub(1)).ok_or_else(usage)?;
    let touch_at = (3..n).rev().find(|&i| word(words, i).as_deref() == Some("touch"));
    let (step, camera_words) = match last.as_str() {
        _ if touch_at.is_some_and(|i| n - i <= 3) => {
            let i = touch_at.unwrap_or(n);
            let mut targets = 9;
            for w in &words[i + 1..] {
                match w.to_ascii_lowercase().as_str() {
                    "4" => targets = 4,
                    "9" => targets = 9,
                    "hand" | "hands" => {}
                    other => return Err(CoreError::Parse(format!("touch takes 4 or 9 targets, got '{other}'"))),
                }
            }
            (AlignStep::Touch { targets }, i)
        }
        "start" => (AlignStep::Start, n - 1),
        "light" => (AlignStep::Light, n - 1),
        "solve" => (AlignStep::Solve, n - 1),
        "clear" => (AlignStep::Clear, n - 1),
        _ if n >= 7 && word(words, n - 5).as_deref() == Some("point") => {
            let v = |i: usize, what: &str| ranged(words, i, what, -0.5, 1.5);
            let camera = Vec2::new(v(n - 4, "camera x")?, v(n - 3, "camera y")?);
            let projector = Vec2::new(v(n - 2, "projector x")?, v(n - 1, "projector y")?);
            (AlignStep::Point(AlignPoint { camera, projector }), n - 5)
        }
        _ => return Err(usage()),
    };
    if camera_words < 3 {
        return Err(CoreError::Parse("missing camera name (or default)".into()));
    }
    let mut camera_text = rest_of_line(line, 2);
    for w in words[camera_words..].iter().rev() {
        camera_text = camera_text.trim_end().strip_suffix(*w).unwrap_or(camera_text);
    }
    Ok(Command::AlignCamera { projector, camera: camera_name(camera_text.trim()), step })
}

/// Applies `people-mask`.
pub(crate) fn apply_people_mask(
    project: &mut Project,
    projector: u32,
    change: &MaskChange,
) -> Result<String, CoreError> {
    project.projector(projector).ok_or(CoreError::NoProjector(projector))?;
    if *change == MaskChange::Report {
        let m = project.people.mask(projector).cloned();
        return Ok(m.unwrap_or_else(|| crate::people_mask::PeopleMask::new(projector)).describe());
    }
    let m = project.people.mask_mut(projector);
    match change {
        MaskChange::Report => {}
        MaskChange::On(on) => m.enabled = *on,
        MaskChange::Camera(c) => m.camera = c.clone(),
        MaskChange::Grow(v) => m.grow = *v,
        MaskChange::Feather(v) => m.feather = *v,
        MaskChange::Mode(mode, level) => {
            m.mode = *mode;
            if let Some(l) = level {
                m.level = *l;
            }
        }
        MaskChange::IgnoreProjection(on) => m.ignore_projection = *on,
    }
    let m = m.clone();
    m.check().map_err(CoreError::Invalid)?;
    let mut reply = format!("ok {}", m.describe());
    if m.enabled && mapping_note(project, projector, m.camera.as_deref()).is_none() {
        let cam = m.camera.as_deref().unwrap_or("default");
        reply.push_str(&format!(
            " (note: the camera is not aligned to P{projector} yet: align-camera {projector} {cam} start)"
        ));
    }
    Ok(reply)
}

/// How camera `camera` maps onto `projector` from what the project knows (an alignment, or both
/// calibrations), as a short description; `None` if it does not.
pub fn mapping_note(project: &Project, projector: u32, camera: Option<&str>) -> Option<String> {
    let virtual_cal = camera.and_then(|c| project.people.sim.camera(c)).map(|c| c.calibration());
    let cal = virtual_cal.or_else(|| match camera {
        Some(c) => project.space.camera(c).cloned(),
        None => project.space.cameras.iter().find(|c| c.pose.is_some()).cloned(),
    });
    crate::people_mask::mapping(&project.space, projector, camera, cal.as_ref(), None).map(|m| m.source.describe())
}

/// Applies `align-camera` (all but `start`, which needs the running editor).
pub(crate) fn apply_align(
    project: &mut Project,
    projector: u32,
    camera: &Option<String>,
    step: &AlignStep,
) -> Result<String, CoreError> {
    let p = project.projector(projector).ok_or(CoreError::NoProjector(projector))?;
    let size = (p.width, p.height);
    let cam = camera.as_deref().unwrap_or("default camera");
    match step {
        AlignStep::Start | AlignStep::Touch { .. } | AlignStep::Light => Err(CoreError::Invalid(NEEDS_EDITOR.into())),
        AlignStep::Clear => {
            let before = project.space.alignments.len();
            project.space.alignments.retain(|a| !(a.projector == projector && a.camera == *camera));
            Ok(if before == project.space.alignments.len() {
                format!("camera '{cam}' was not aligned to P{projector}")
            } else {
                format!("ok forgot how camera '{cam}' maps onto P{projector}")
            })
        }
        AlignStep::Point(pt) => {
            let existing = project.space.alignment(projector, camera.as_deref()).is_some();
            if !existing && project.space.alignments.len() >= crate::space::MAX_ALIGNMENTS {
                return Err(CoreError::Invalid(format!(
                    "a project keeps at most {} camera alignments; clear one first",
                    crate::space::MAX_ALIGNMENTS
                )));
            }
            let mut a = project
                .space
                .alignment(projector, camera.as_deref())
                .cloned()
                .unwrap_or_else(|| CameraAlignment::new(projector, camera.clone()));
            if a.points.len() >= 64 {
                return Err(CoreError::Invalid("an alignment keeps at most 64 points; clear it first".into()));
            }
            a.points.push(*pt);
            a.homography = None;
            a.error_px = None;
            let n = a.points.len();
            project.space.set_alignment(a);
            Ok(format!("ok point {n} for camera '{cam}' on P{projector}"))
        }
        AlignStep::Solve => {
            let mut a = project
                .space
                .alignment(projector, camera.as_deref())
                .cloned()
                .ok_or_else(|| CoreError::Invalid(format!("camera '{cam}' has no points on P{projector} yet")))?;
            let err = a.solve(size).map_err(CoreError::Invalid)?;
            let n = a.points.len();
            project.space.set_alignment(a);
            Ok(format!("ok camera '{cam}' aligned to P{projector}: {n} points, {err:.1} px rms"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(p: &mut Project, line: &str) -> Result<String, CoreError> {
        Command::parse(line)?.apply(p)
    }

    #[test]
    fn people_mask_commands_change_the_settings() {
        let mut p = Project::default();
        assert!(run(&mut p, "people-mask 1").unwrap().contains("P1 people mask off"));
        assert!(!Command::parse("people-mask 1").unwrap().mutates(), "a report changes nothing");
        let reply = run(&mut p, "people-mask P1 on").unwrap();
        assert!(reply.contains("not aligned to P1 yet: align-camera 1 default start"), "{reply}");
        assert!(p.people.mask(1).unwrap().enabled);
        run(&mut p, "people-mask 1 camera FaceTime HD Camera").unwrap();
        assert_eq!(p.people.mask(1).unwrap().camera.as_deref(), Some("FaceTime HD Camera"));
        run(&mut p, "people-mask 1 camera default").unwrap();
        assert_eq!(p.people.mask(1).unwrap().camera, None);
        run(&mut p, "people-mask 1 grow 60").unwrap();
        run(&mut p, "people-mask 1 feather 12.5").unwrap();
        run(&mut p, "people-mask 1 mode dim 0.3").unwrap();
        let m = p.people.mask(1).unwrap();
        assert_eq!((m.grow, m.feather, m.mode, m.level), (60.0, 12.5, MaskMode::Dim, 0.3));
        run(&mut p, "people-mask 1 mode black").unwrap();
        assert_eq!(p.people.mask(1).unwrap().mode, MaskMode::Black);
        assert!(run(&mut p, "people-mask 1 grow 900").is_err());
        assert!(run(&mut p, "people-mask 1 mode grey").is_err());
        assert!(run(&mut p, "people-mask 9 on").is_err(), "no such projector");
        assert!(run(&mut p, "list").unwrap().contains("P1 people mask on"));
        assert!(run(&mut p, "status").unwrap().contains("people mask on P1"));
        assert_eq!(p.people.masks.len(), 1, "one mask per projector");
    }

    #[test]
    fn only_on_and_off_are_allowed_in_show() {
        for (line, ok) in [
            ("people-mask 1 on", true),
            ("people-mask 1 off", true),
            ("people-mask 1", true),
            ("people-mask 1 grow 10", false),
            ("people-mask 1 camera x", false),
            ("align-camera 1 default solve", false),
        ] {
            assert_eq!(Command::parse(line).unwrap().allowed_in_show(), ok, "{line}");
        }
    }

    #[test]
    fn align_camera_points_solve_and_clear() {
        let mut p = Project::default();
        let corners = [(0.1, 0.1, 0.2, 0.15), (0.9, 0.1, 0.8, 0.12), (0.9, 0.9, 0.85, 0.9), (0.1, 0.9, 0.15, 0.88)];
        for (cx, cy, px, py) in corners {
            run(&mut p, &format!("align-camera 1 FaceTime HD Camera point {cx} {cy} {px} {py}")).unwrap();
        }
        let a = p.space.alignment(1, Some("FaceTime HD Camera")).unwrap();
        assert_eq!(a.points.len(), 4);
        assert!(a.homography.is_none());
        let reply = run(&mut p, "align-camera 1 FaceTime HD Camera solve").unwrap();
        assert!(reply.contains("4 points"), "{reply}");
        assert!(p.space.alignment(1, Some("FaceTime HD Camera")).unwrap().matrix().is_some());
        assert!(run(&mut p, "list").unwrap().contains("camera 'FaceTime HD Camera' on P1: aligned with 4 points"));
        assert_eq!(mapping_note(&p, 1, Some("FaceTime HD Camera")).unwrap(), "aligned (4 points, 0.0 px)");
        assert!(!run(&mut p, "people-mask 1 on").unwrap().contains("note"), "aligned: no note");
        let start = Command::parse("align-camera 1 default start").unwrap();
        assert!(start.is_live() && !start.mutates());
        assert!(start.apply(&mut p).unwrap_err().to_string().contains("running editor"));
        assert!(run(&mut p, "align-camera 1 default solve").is_err(), "no points for the default camera");
        run(&mut p, "align-camera P1 FaceTime HD Camera clear").unwrap();
        assert!(p.space.alignments.is_empty());
        assert!(Command::parse("align-camera 1 start").is_err(), "needs a camera");
        let touch = Command::parse("align-camera 1 Wall cam touch 4").unwrap();
        assert!(touch.is_live() && !touch.mutates());
        assert_eq!(
            touch,
            Command::AlignCamera {
                projector: 1,
                camera: Some("Wall cam".into()),
                step: AlignStep::Touch { targets: 4 }
            }
        );
        let nine = Command::parse("align-camera 2 default touch hand").unwrap();
        assert_eq!(nine, Command::AlignCamera { projector: 2, camera: None, step: AlignStep::Touch { targets: 9 } });
        assert!(Command::parse("align-camera 1 cam touch 7").is_err());
        assert!(Command::parse("align-camera 1 cam point 0.1 0.2 3 0.4").is_err(), "out of range");
    }
}
