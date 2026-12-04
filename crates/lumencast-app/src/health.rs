//! Show-day checks for the Health pill (design spec §4.4, §6.4): only what the app can verify.

use lumencast_core::{OutputTarget, Project};
use lumencast_render::displays::{self, Display};

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    ChooseDisplay(u32),
    HowToFix,
    /// Select the surface that uses the camera, so its camera dropdown is in view.
    ChooseCamera(u32),
    Save,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub text: String,
    pub action: Option<Action>,
}

/// Everything the checks look at.
pub struct Input<'a> {
    pub project: &'a Project,
    pub displays: &'a [Display],
    /// Output frame rate now and whether it stayed below 90 % of 60 fps for 2 s.
    pub fps: f32,
    pub slow: bool,
    /// Cameras in use that are not available: (name, a surface using it).
    pub missing_cameras: Vec<(String, u32)>,
    pub unsaved_minutes: Option<u64>,
    pub autosave_error: Option<&'a str>,
}

/// Mirrored displays share the same position and size.
pub fn mirrored(displays: &[Display]) -> bool {
    displays
        .iter()
        .enumerate()
        .any(|(i, a)| displays[i + 1..].iter().any(|b| (a.x, a.y, a.width, a.height) == (b.x, b.y, b.width, b.height)))
}

/// `EPSON PJ is not connected. Projector 2 is showing in a preview window.`
pub fn missing_display_text(display: &str, projector: &str) -> String {
    format!("{display} is not connected. {projector} is showing in a preview window.")
}

pub fn items(i: &Input) -> Vec<Item> {
    let mut out = Vec::new();
    for p in &i.project.projectors {
        if let OutputTarget::Display { name } = &p.target {
            if displays::find(i.displays, name).is_none() {
                out.push(Item { text: missing_display_text(name, &p.name), action: Some(Action::ChooseDisplay(p.id)) });
            }
        }
    }
    if mirrored(i.displays) {
        out.push(Item {
            text: "Your displays are mirrored. Projectors need an extended display.".into(),
            action: Some(Action::HowToFix),
        });
    }
    if i.slow {
        for p in i.project.projectors.iter().filter(|p| p.target != OutputTarget::RoomOnly) {
            out.push(Item {
                text: format!("{} is running at {:.0} fps (display is 60).", p.name, i.fps),
                action: None,
            });
        }
    }
    for (name, surface) in &i.missing_cameras {
        out.push(Item {
            text: format!("Camera \"{name}\" is not available."),
            action: Some(Action::ChooseCamera(*surface)),
        });
    }
    if let Some(m) = i.unsaved_minutes.filter(|m| *m >= 4) {
        out.push(Item { text: format!("Changes not saved for {m} minutes."), action: Some(Action::Save) });
    }
    if let Some(e) = i.autosave_error {
        out.push(Item { text: format!("Autosave failed: {e}."), action: None });
    }
    out
}

/// The pill's wording: `All good`, `1 warning`, `2 warnings`.
pub fn pill_text(count: usize) -> String {
    match count {
        0 => "All good".into(),
        1 => "1 warning".into(),
        n => format!("{n} warnings"),
    }
}

pub const HOW_TO_FIX: &str = "macOS: System Settings → Displays → choose the projector → Use as: Extended display. \
Windows: press Win+P → Extend. Linux: your desktop's display settings → Join displays.";

#[cfg(test)]
mod tests {
    use super::*;

    fn display(name: &str, x: i32) -> Display {
        Display { name: name.into(), x, y: 0, width: 1920, height: 1080, scale: 1.0, primary: x == 0 }
    }

    #[test]
    fn checks_report_what_the_app_can_verify() {
        let mut p = Project::default();
        p.projectors[0].target = OutputTarget::Display { name: "EPSON PJ".into() };
        let displays = [display("Built-in", 0)];
        let input = Input {
            project: &p,
            displays: &displays,
            fps: 41.0,
            slow: true,
            missing_cameras: vec![("FaceTime HD".into(), 1)],
            unsaved_minutes: Some(4),
            autosave_error: Some("disk is full"),
        };
        let texts: Vec<String> = items(&input).into_iter().map(|i| i.text).collect();
        assert_eq!(
            texts,
            [
                "EPSON PJ is not connected. Projector 1 is showing in a preview window.",
                "Projector 1 is running at 41 fps (display is 60).",
                "Camera \"FaceTime HD\" is not available.",
                "Changes not saved for 4 minutes.",
                "Autosave failed: disk is full.",
            ]
        );
        let ok =
            Input { slow: false, missing_cameras: vec![], unsaved_minutes: Some(3), autosave_error: None, ..input };
        assert_eq!(items(&ok).len(), 1);
        assert_eq!(pill_text(0), "All good");
        assert_eq!(pill_text(2), "2 warnings");
        assert!(mirrored(&[display("A", 0), display("B", 0)]));
        assert!(!mirrored(&[display("A", 0), display("B", 1920)]));
    }
}
