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
    /// Info notes do not make the Health pill a warning.
    pub warning: bool,
}

fn item(text: String, action: Option<Action>) -> Item {
    Item { text, action, warning: true }
}

fn info(text: String, action: Option<Action>) -> Item {
    Item { text, action, warning: false }
}

/// Everything the checks look at.
pub struct Input<'a> {
    pub project: &'a Project,
    pub displays: &'a [Display],
    /// Output frame rate now and the projectors that stayed more than 20% below their
    /// expected rate for 3 s.
    pub fps: f32,
    pub slow: Vec<u32>,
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
                out.push(item(missing_display_text(name, &p.name), Some(Action::ChooseDisplay(p.id))));
            }
        }
    }
    if mirrored(i.displays) {
        out.push(item(
            "Your displays are mirrored. Projectors need an extended display.".into(),
            Some(Action::HowToFix),
        ));
    }
    for id in &i.slow {
        if let Some(p) = i.project.projector(*id).filter(|p| p.target != OutputTarget::RoomOnly) {
            out.push(item(format!("{} is running at {:.0} fps (below its display's rate).", p.name, i.fps), None));
        }
    }
    for (name, surface) in &i.missing_cameras {
        out.push(item(format!("Camera \"{name}\" is not available."), Some(Action::ChooseCamera(*surface))));
    }
    if let Some(m) = i.unsaved_minutes.filter(|m| *m >= 4) {
        if i.autosave_error.is_none() {
            out.push(info(format!("Not saved to the project file for {m} min (autosaved)."), Some(Action::Save)));
        }
    }
    if let Some(e) = i.autosave_error {
        out.push(item(format!("Autosave failed: {e}."), None));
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
            slow: vec![1],
            missing_cameras: vec![("FaceTime HD".into(), 1)],
            unsaved_minutes: Some(4),
            autosave_error: Some("disk is full"),
        };
        let texts: Vec<String> = items(&input).into_iter().map(|i| i.text).collect();
        assert_eq!(
            texts,
            [
                "EPSON PJ is not connected. Projector 1 is showing in a preview window.",
                "Projector 1 is running at 41 fps (below its display's rate).",
                "Camera \"FaceTime HD\" is not available.",
                "Autosave failed: disk is full.",
            ]
        );
        let ok =
            Input { slow: vec![], missing_cameras: vec![], unsaved_minutes: Some(4), autosave_error: None, ..input };
        assert_eq!(items(&ok).len(), 2);
        let note = items(&ok).into_iter().find(|i| i.text.contains("autosaved")).expect("autosave note");
        assert!(!note.warning);
        assert_eq!(note.text, "Not saved to the project file for 4 min (autosaved).");
        assert_eq!(pill_text(0), "All good");
        assert_eq!(pill_text(2), "2 warnings");
        assert!(mirrored(&[display("A", 0), display("B", 0)]));
        assert!(!mirrored(&[display("A", 0), display("B", 1920)]));
    }
}
