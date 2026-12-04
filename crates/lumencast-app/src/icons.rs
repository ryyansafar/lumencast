//! Icons used in the editor's labels: a subset of the Phosphor icon font (MIT, see
//! `assets/LICENSE-phosphor.txt`), installed as a fallback in every font family by
//! `theme::fonts`, so icons render the same on every machine. The constants are the spec's
//! fixed icon vocabulary (§5.4), so some are not used yet.
#![allow(dead_code)]

pub const UNDO: &str = "\u{E038}";
pub const REDO: &str = "\u{E036}";
pub const ADJUST: &str = "\u{E1DC}";
pub const RECTANGLE: &str = "\u{E3F0}";
pub const DRAW: &str = "\u{E3B4}";
pub const POLYGON: &str = "\u{E6D0}";
pub const WARNING: &str = "\u{E4E0}";
pub const CAMERA: &str = "\u{E10E}";
pub const CARET_DOWN: &str = "\u{E136}";
pub const CARET_RIGHT: &str = "\u{E13A}";
pub const CHECK: &str = "\u{E182}";
pub const CHECK_CIRCLE: &str = "\u{E184}";
pub const COPY: &str = "\u{E1CA}";
pub const CUBE: &str = "\u{E1DA}";
pub const DOTS_THREE: &str = "\u{E1FE}";
pub const EYE: &str = "\u{E220}";
pub const EYE_SLASH: &str = "\u{E224}";
pub const FOLDER_OPEN: &str = "\u{E256}";
pub const GEAR: &str = "\u{E270}";
pub const GRID: &str = "\u{E296}";
pub const IMAGE: &str = "\u{E2CA}";
pub const LOCK: &str = "\u{E2FA}";
pub const LOCK_OPEN: &str = "\u{E306}";
pub const MONITOR: &str = "\u{E32E}";
pub const PLUGS_CONNECTED: &str = "\u{EB5A}";
pub const PLUS: &str = "\u{E3D4}";
pub const PROJECTOR_SCREEN: &str = "\u{E658}";
pub const ROBOT: &str = "\u{E762}";
pub const WAVEFORM: &str = "\u{E802}";
pub const X: &str = "\u{E4F6}";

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
