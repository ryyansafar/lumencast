//! Icons used in the editor's labels: a subset of the Phosphor icon font (MIT, see
//! `assets/LICENSE-phosphor.txt`), installed as a fallback in every font family by
//! `theme::fonts`, so icons render the same on every machine. They are remapped to
//! U+F000..U+F01D because Inter uses Phosphor's original private-use range. The constants are the spec's
//! fixed icon vocabulary (§5.4), so some are not used yet.
#![allow(dead_code)]

pub const UNDO: &str = "\u{F000}";
pub const REDO: &str = "\u{F001}";
pub const ADJUST: &str = "\u{F002}";
pub const RECTANGLE: &str = "\u{F003}";
pub const DRAW: &str = "\u{F004}";
pub const POLYGON: &str = "\u{F005}";
pub const WARNING: &str = "\u{F006}";
pub const CAMERA: &str = "\u{F007}";
pub const CARET_DOWN: &str = "\u{F008}";
pub const CARET_RIGHT: &str = "\u{F009}";
pub const CHECK: &str = "\u{F00A}";
pub const CHECK_CIRCLE: &str = "\u{F00B}";
pub const COPY: &str = "\u{F00C}";
pub const CUBE: &str = "\u{F00D}";
pub const DOTS_THREE: &str = "\u{F00E}";
pub const EYE: &str = "\u{F00F}";
pub const EYE_SLASH: &str = "\u{F010}";
pub const FOLDER_OPEN: &str = "\u{F011}";
pub const GEAR: &str = "\u{F012}";
pub const GRID: &str = "\u{F013}";
pub const IMAGE: &str = "\u{F014}";
pub const LOCK: &str = "\u{F015}";
pub const LOCK_OPEN: &str = "\u{F016}";
pub const MONITOR: &str = "\u{F017}";
pub const PLUGS_CONNECTED: &str = "\u{F018}";
pub const PLUS: &str = "\u{F019}";
pub const PROJECTOR_SCREEN: &str = "\u{F01A}";
pub const ROBOT: &str = "\u{F01B}";
pub const WAVEFORM: &str = "\u{F01C}";
pub const X: &str = "\u{F01D}";

pub const ALL: [&str; 30] = [
    UNDO,
    REDO,
    ADJUST,
    RECTANGLE,
    DRAW,
    POLYGON,
    WARNING,
    CAMERA,
    CARET_DOWN,
    CARET_RIGHT,
    CHECK,
    CHECK_CIRCLE,
    COPY,
    CUBE,
    DOTS_THREE,
    EYE,
    EYE_SLASH,
    FOLDER_OPEN,
    GEAR,
    GRID,
    IMAGE,
    LOCK,
    LOCK_OPEN,
    MONITOR,
    PLUGS_CONNECTED,
    PLUS,
    PROJECTOR_SCREEN,
    ROBOT,
    WAVEFORM,
    X,
];

#[cfg(test)]
mod tests {
    use eframe::egui;

    use super::*;

    #[test]
    fn default_fonts_lack_the_icons_so_the_bundled_font_matters() {
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        assert!(!ctx.fonts_mut(|f| f.has_glyphs(&egui::FontId::proportional(14.0), &ALL.concat())));
    }
}
