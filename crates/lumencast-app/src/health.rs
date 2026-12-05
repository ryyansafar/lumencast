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
    /// The locked Show view: every output that is not on a projector is a warning there.
    pub show: bool,
    /// Blackout for every output (the Blackout button), and projectors blacked out on their own.
    pub blackout: bool,
    /// Outputs that are not on a projector: a preview window (open or closed) or the 3D room.
    pub outputs: Vec<OutputNote>,
    /// The project has no file yet (`Untitled`), and whether it has unsaved changes.
    pub untitled: bool,
    pub dirty: bool,
    /// "Don't light people" problems (camera lost, not aligned, covering too much).
    pub people_masks: Vec<String>,
    /// Music-event output problems (a missing MIDI port, OSC send failures).
    pub events_out: Vec<String>,
}

/// Where an output goes when it is not a connected projector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputIssue {
    /// A preview window on this screen.
    PreviewOnly,
    /// A preview window that was closed: the image goes nowhere.
    PreviewClosed,
    /// Only the 3D practice room.
    RoomOnly,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OutputNote {
    /// `P2 Wall`.
    pub label: String,
    pub issue: OutputIssue,
}

/// `P2 Wall: preview window closed, not on any projector`.
pub fn output_text(note: &OutputNote) -> String {
    let what = match note.issue {
        OutputIssue::PreviewOnly => "only in a preview window, not on a projector",
        OutputIssue::PreviewClosed => "preview window closed, not on any projector",
        OutputIssue::RoomOnly => "only in the 3D room, not on a projector",
    };
    format!("{}: {what}", note.label)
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
    if i.blackout {
        out.push(item("Blackout on".into(), None));
    }
    for p in i.project.projectors.iter().filter(|p| p.blackout && !i.blackout) {
        out.push(item(format!("Blackout on for P{} {}", p.id, p.name), None));
    }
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
    if i.show {
        out.extend(i.outputs.iter().map(|o| item(output_text(o), None)));
    }
    out.extend(i.people_masks.iter().map(|w| item(w.clone(), None)));
    out.extend(i.events_out.iter().map(|w| item(w.clone(), None)));
    for (name, surface) in &i.missing_cameras {
        out.push(item(format!("Camera \"{name}\" is not available."), Some(Action::ChooseCamera(*surface))));
    }
    if i.show && i.untitled {
        out.push(item("Not saved: this project has no file yet (Untitled)".into(), Some(Action::Save)));
    } else if i.show && i.dirty {
        out.push(item("Unsaved changes (autosaved, not in the project file)".into(), Some(Action::Save)));
    } else if let Some(m) = i.unsaved_minutes.filter(|m| *m >= 4) {
        if i.autosave_error.is_none() {
            out.push(info(format!("Not saved to the project file for {m} min (autosaved)."), Some(Action::Save)));
        }
    }
    if let Some(e) = i.autosave_error {
        out.push(item(format!("Autosave failed: {e}."), None));
    }
    out
}

/// The Show view's one-line health: `All good`, or every warning named:
/// `2 warnings: Blackout on · P2 Wall: preview window closed, not on any projector`.
pub fn show_line(items: &[Item]) -> String {
    let warnings: Vec<&str> = items.iter().filter(|i| i.warning).map(|i| i.text.trim_end_matches('.')).collect();
    if warnings.is_empty() {
        return pill_text(0);
    }
    format!("{}: {}", pill_text(warnings.len()), warnings.join(" · "))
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
            show: false,
            blackout: false,
            outputs: vec![],
            untitled: false,
            dirty: false,
            people_masks: vec!["People mask on P1: camera lost".into()],
            events_out: vec![],
        };
        let texts: Vec<String> = items(&input).into_iter().map(|i| i.text).collect();
        assert_eq!(
            texts,
            [
                "EPSON PJ is not connected. Projector 1 is showing in a preview window.",
                "Projector 1 is running at 41 fps (below its display's rate).",
                "People mask on P1: camera lost",
                "Camera \"FaceTime HD\" is not available.",
                "Autosave failed: disk is full.",
            ]
        );
        let ok = Input {
            slow: vec![],
            missing_cameras: vec![],
            unsaved_minutes: Some(4),
            autosave_error: None,
            people_masks: vec![],
            ..input
        };
        assert_eq!(items(&ok).len(), 2);
        let note = items(&ok).into_iter().find(|i| i.text.contains("autosaved")).expect("autosave note");
        assert!(!note.warning);
        assert_eq!(note.text, "Not saved to the project file for 4 min (autosaved).");
        assert_eq!(pill_text(0), "All good");
        assert_eq!(pill_text(2), "2 warnings");
        assert!(mirrored(&[display("A", 0), display("B", 0)]));
        assert!(!mirrored(&[display("A", 0), display("B", 1920)]));
    }

    fn quiet(p: &Project) -> Input<'_> {
        Input {
            project: p,
            displays: &[],
            fps: 60.0,
            slow: vec![],
            missing_cameras: vec![],
            unsaved_minutes: None,
            autosave_error: None,
            show: false,
            blackout: false,
            outputs: vec![],
            untitled: false,
            dirty: false,
            people_masks: vec![],
            events_out: vec![],
        }
    }

    #[test]
    fn show_never_says_all_good_while_something_is_off() {
        let p = Project::default();
        assert_eq!(show_line(&items(&quiet(&p))), "All good");
        let closed = OutputNote { label: "P2 Wall".into(), issue: OutputIssue::PreviewClosed };
        let room = OutputNote { label: "P3 Floor".into(), issue: OutputIssue::RoomOnly };
        let preview = OutputNote { label: "P1 Main".into(), issue: OutputIssue::PreviewOnly };
        let edit = Input { blackout: true, outputs: vec![closed.clone(), room.clone()], untitled: true, ..quiet(&p) };
        let texts: Vec<String> = items(&edit).into_iter().map(|i| i.text).collect();
        assert_eq!(texts, ["Blackout on"], "the editor's chips already say where each output goes");
        let show = Input { show: true, ..edit };
        let all = items(&show);
        assert!(all.iter().all(|i| i.warning));
        assert_eq!(
            show_line(&all),
            "4 warnings: Blackout on · P2 Wall: preview window closed, not on any projector · \
             P3 Floor: only in the 3D room, not on a projector · Not saved: this project has no file yet (Untitled)"
        );
        let dirty = Input { show: true, outputs: vec![preview], dirty: true, ..quiet(&p) };
        assert_eq!(
            show_line(&items(&dirty)),
            "2 warnings: P1 Main: only in a preview window, not on a projector · \
             Unsaved changes (autosaved, not in the project file)"
        );
        let mut one = Project::default();
        one.projectors[0].blackout = true;
        assert_eq!(show_line(&items(&quiet(&one))), "1 warning: Blackout on for P1 Projector 1");
    }
}
