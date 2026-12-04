//! Parsing and applying the calibration commands: `calibrate projector …` and
//! `camera-calibration <name> clear`.

use glam::Vec3;

use crate::command::{num, strip_quotes, Command};
use crate::error::CoreError;
use crate::project::Project;
use crate::space::{set_placement_from_pinhole, ProjectorCalibration, Space};

/// The largest room coordinate a measured point may have, metres.
pub const ROOM_LIMIT: f32 = 100.0;
/// Dots a projector calibration starts with when no number is given.
pub const DEFAULT_DOTS: usize = 8;

/// One step of `calibrate projector <projector> …`.
#[derive(Clone, Debug, PartialEq)]
pub enum CalibStep {
    /// Lay out this many numbered dots on the projector (6..12).
    Start { dots: usize },
    /// Where dot `index` (1-based, as numbered on the projector) landed in the room.
    Dot { index: usize, room: Vec3 },
    /// Solve the lens and pose, and move the projector to where it really is.
    Solve,
    /// Forget the projector's calibration.
    Clear,
}

/// `calibrate projector <projector> start [dots] | dot <n> <x> <y> <z> | solve | clear`.
pub(crate) fn parse_calibrate(words: &[&str]) -> Result<Command, CoreError> {
    if !words.get(1).is_some_and(|w| w.eq_ignore_ascii_case("projector")) {
        return Err(CoreError::Parse("use: calibrate projector <projector> start|dot|solve|clear".into()));
    }
    let w = words.get(2).ok_or_else(|| CoreError::Parse("missing projector id".into()))?;
    let digits = w.strip_prefix(['p', 'P']).unwrap_or(w);
    let projector: u32 = digits.parse().map_err(|_| CoreError::Parse(format!("'{w}' is not a valid projector id")))?;
    let step = match words.get(3).map(|w| w.to_ascii_lowercase()).as_deref() {
        Some("start") => {
            let dots = if words.len() > 4 { num::<usize>(words, 4, "number of dots")? } else { DEFAULT_DOTS };
            if !(6..=12).contains(&dots) {
                return Err(CoreError::Invalid(format!("a calibration uses 6 to 12 dots, got {dots}")));
            }
            CalibStep::Start { dots }
        }
        Some("dot") => {
            let index: usize = num(words, 4, "dot number")?;
            let c = |i: usize, what: &str| -> Result<f32, CoreError> {
                let v: f32 = num(words, i, what)?;
                if v.is_finite() && v.abs() <= ROOM_LIMIT {
                    Ok(v)
                } else {
                    Err(CoreError::Invalid(format!("{what} must be within ±{ROOM_LIMIT} m, got {v}")))
                }
            };
            CalibStep::Dot { index, room: Vec3::new(c(5, "x (m)")?, c(6, "y (m)")?, c(7, "z (m)")?) }
        }
        Some("solve") => CalibStep::Solve,
        Some("clear") => CalibStep::Clear,
        _ => return Err(CoreError::Parse("expected start, dot, solve or clear".into())),
    };
    Ok(Command::CalibrateProjector { projector, step })
}

/// `camera-calibration <name> clear` (the name may have spaces, and quotes around it).
pub(crate) fn parse_camera_calibration(line: &str, words: &[&str]) -> Result<Command, CoreError> {
    let usage = || CoreError::Parse("use: camera-calibration <camera name> clear".into());
    if words.len() < 3 || !words[words.len() - 1].eq_ignore_ascii_case("clear") {
        return Err(usage());
    }
    let rest = line.trim_start().split_once(char::is_whitespace).map_or("", |(_, r)| r).trim_end();
    let name = rest.get(..rest.len().saturating_sub(5)).map(|n| strip_quotes(n).to_string()).unwrap_or_default();
    if name.is_empty() {
        return Err(usage());
    }
    Ok(Command::ClearCameraCalibration { camera: name })
}

/// Applies `calibrate projector …`.
pub(crate) fn apply_calibrate(project: &mut Project, projector: u32, step: &CalibStep) -> Result<String, CoreError> {
    let p = project.projector(projector).ok_or(CoreError::NoProjector(projector))?.clone();
    let missing = || {
        CoreError::Invalid(format!(
            "P{projector} has no calibration; start one with 'calibrate projector P{projector} start'"
        ))
    };
    match step {
        CalibStep::Start { dots } => {
            let cal = ProjectorCalibration::start(&p, *dots);
            let mut lines = vec![format!(
                "P{projector}: {} numbered dots on the projector; tell where each lands with \
                 'calibrate projector P{projector} dot <n> <x> <y> <z>' (room metres), then 'solve':",
                cal.dots.len()
            )];
            for (i, d) in cal.dots.iter().enumerate() {
                let (x, y) = (d.image.x * p.width as f32, d.image.y * p.height as f32);
                lines.push(format!("  dot {}  at {:.3} {:.3} ({x:.0}, {y:.0} px)", i + 1, d.image.x, d.image.y));
            }
            project.space.projectors.retain(|c| c.projector != projector);
            project.space.projectors.push(cal);
            Ok(lines.join("\n"))
        }
        CalibStep::Dot { index, room } => {
            let cal = project.space.projector_mut(projector).ok_or_else(missing)?;
            let n = cal.dots.len();
            let dot = index
                .checked_sub(1)
                .and_then(|i| cal.dots.get_mut(i))
                .ok_or_else(|| CoreError::Invalid(format!("P{projector} has dots 1 to {n}, not {index}")))?;
            dot.room = Some(*room);
            let measured = cal.measured();
            Ok(format!(
                "ok P{projector} dot {index} at {:.3} {:.3} {:.3} m ({measured} of {n} measured)",
                room.x, room.y, room.z
            ))
        }
        CalibStep::Solve => {
            let mut cal = project.space.projector(projector).ok_or_else(missing)?.clone();
            let solution = cal.solve(&p.placement).map_err(|e| CoreError::Invalid(format!("P{projector}: {e}")))?;
            let pose = cal.pose.expect("solved");
            let target = project.projector_mut(projector).expect("checked above");
            set_placement_from_pinhole(&mut target.placement, &cal.intrinsics, &pose);
            let pl = target.placement.clone();
            let errors = cal.dot_errors_px();
            *project.space.projector_mut(projector).expect("exists") = cal;
            let moved = Space::sync_anchors(project);
            let worst =
                errors.iter().enumerate().filter_map(|(i, e)| e.map(|e| (i + 1, e))).max_by(|a, b| a.1.total_cmp(&b.1));
            let mut reply = format!(
                "P{projector} calibrated: {:.1} px rms over {} dots",
                solution.rms_px,
                solution.residuals_px.len()
            );
            if let Some((i, e)) = worst {
                reply.push_str(&format!(" (worst: dot {i}, {e:.1} px)"));
            }
            let lens = if solution.unknowns == crate::calib::Unknowns::Lens {
                ""
            } else {
                " (all dots on one plane: lens shift kept from the placement)"
            };
            reply.push_str(&format!(
                "; throw ratio {:.2}, lens shift {:.2}{lens}; lens at {:.2} {:.2} {:.2} m",
                pl.throw_ratio, pl.lens_shift_v, pose.position.x, pose.position.y, pose.position.z
            ));
            if !moved.is_empty() {
                let ids: Vec<String> = moved.iter().map(|id| format!("S{id}")).collect();
                reply.push_str(&format!("; surfaces drawn on the scan follow: {}", ids.join(" ")));
            }
            Ok(reply)
        }
        CalibStep::Clear => {
            let before = project.space.projectors.len();
            project.space.projectors.retain(|c| c.projector != projector);
            if before == project.space.projectors.len() {
                return Err(missing());
            }
            Ok(format!("cleared the calibration of P{projector}"))
        }
    }
}

/// Applies `camera-calibration <name> clear`.
pub(crate) fn apply_clear_camera(project: &mut Project, camera: &str) -> Result<String, CoreError> {
    let before = project.space.cameras.len();
    project.space.cameras.retain(|c| c.camera != camera);
    if before == project.space.cameras.len() {
        let known: Vec<String> = project.space.cameras.iter().map(|c| format!("'{}'", c.camera)).collect();
        let hint = if known.is_empty() {
            "no camera is calibrated".to_string()
        } else {
            format!("calibrated: {}", known.join(", "))
        };
        return Err(CoreError::Invalid(format!("camera '{camera}' is not calibrated ({hint})")));
    }
    Ok(format!("cleared the calibration of camera '{camera}'"))
}
