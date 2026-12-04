//! Design tokens (design spec §5) and the egui style built from them. Every colour, size and
//! radius in the editor comes from here; nothing else should use colour literals. The whole
//! token set is kept, including tokens no widget uses yet.
#![allow(dead_code)]

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, Style,
    TextStyle, Vec2, Visuals,
};
use egui::epaint::text::{FontTweak, VariationCoords};

// Colours (§5.2).
pub const BG_0: Color32 = Color32::from_rgb(0x0B, 0x0C, 0x0E);
pub const BG_1: Color32 = Color32::from_rgb(0x12, 0x14, 0x17);
pub const BG_2: Color32 = Color32::from_rgb(0x1A, 0x1D, 0x21);
pub const BG_3: Color32 = Color32::from_rgb(0x24, 0x28, 0x30);
pub const RASTER: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
pub const LINE: Color32 = Color32::from_rgb(0x26, 0x2A, 0x31);
pub const LINE_STRONG: Color32 = Color32::from_rgb(0x3A, 0x40, 0x4A);
pub const TEXT_1: Color32 = Color32::from_rgb(0xEC, 0xEE, 0xF1);
pub const TEXT_2: Color32 = Color32::from_rgb(0xA3, 0xAA, 0xB5);
pub const TEXT_3: Color32 = Color32::from_rgb(0x6C, 0x73, 0x7E);
pub const ACCENT: Color32 = Color32::from_rgb(0x3C, 0xD6, 0xF5);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x0F, 0x3A, 0x45);
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x06, 0x18, 0x1D);
pub const LIVE: Color32 = Color32::from_rgb(0x3D, 0xDC, 0x84);
pub const WARN: Color32 = Color32::from_rgb(0xFF, 0xB2, 0x24);
pub const WARN_DIM: Color32 = Color32::from_rgb(0x3D, 0x2C, 0x08);
pub const DANGER: Color32 = Color32::from_rgb(0xFF, 0x4D, 0x4D);
pub const DANGER_DIM: Color32 = Color32::from_rgb(0x3F, 0x14, 0x16);
pub const AGENT: Color32 = Color32::from_rgb(0xA7, 0x8B, 0xFA);
pub const AGENT_DIM: Color32 = Color32::from_rgb(0x2A, 0x22, 0x45);
pub const HANDLE_TL: Color32 = Color32::from_rgb(0xFF, 0x3B, 0x30);
pub const HANDLE_TR: Color32 = Color32::from_rgb(0x34, 0xC7, 0x59);
pub const HANDLE_BR: Color32 = Color32::from_rgb(0x0A, 0x84, 0xFF);
pub const HANDLE_BL: Color32 = Color32::from_rgb(0xFF, 0xD6, 0x0A);
/// Corner handle colours in point order TL, TR, BR, BL (matched to the test card).
pub const HANDLES: [Color32; 4] = [HANDLE_TL, HANDLE_TR, HANDLE_BR, HANDLE_BL];
/// Selection outline on the stage, drawn over a black halo.
pub const OUTLINE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const OUTLINE_HALO: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
/// Text drawn on a solid `DANGER` fill (the Blackout button when on).
pub const ON_DANGER: Color32 = BG_0;
/// Projector guides: the outline of the surfaces that are not selected, and of one under the
/// mouse on the canvas.
pub const GUIDE_OTHER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 110);
pub const GUIDE_HOVER: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
/// Selected surfaces that are not the primary one (the primary is full `ACCENT`).
pub const GUIDE_SELECTED: Color32 = Color32::from_rgba_unmultiplied_const(0x3C, 0xD6, 0xF5, 170);
/// The tint over surfaces being dragged as a whole: 18 % accent.
pub const GUIDE_TINT: Color32 = Color32::from_rgba_unmultiplied_const(0x3C, 0xD6, 0xF5, 46);
/// Nudge and identify flashes (their alpha follows the flash).
pub const GUIDE_FLASH: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);

// Projector guides, in reference pixels (a 1080-line raster at guide size Medium; the renderer
// scales them to the projector).
pub const GUIDE_OUTLINE: f32 = 2.0;
pub const GUIDE_PRIMARY_OUTLINE: f32 = 3.0;
pub const GUIDE_OTHER_OUTLINE: f32 = 1.5;
pub const GUIDE_HOVER_OUTLINE: f32 = 2.5;
/// The edges at the point being dragged, and an edge being hovered or dragged.
pub const GUIDE_DRAG_EDGE: f32 = 4.0;
pub const GUIDE_POINT_RADIUS: f32 = 9.0;
pub const GUIDE_POINT_WIDTH: f32 = 2.0;
/// A corner under the mouse: its ring grows, with a short crosshair on it.
pub const GUIDE_HOVER_RADIUS: f32 = 14.0;
pub const GUIDE_HOVER_WIDTH: f32 = 3.0;
pub const GUIDE_CROSS_ARM: f32 = 30.0;
/// The ring around the active point: 32 px across.
pub const GUIDE_ACTIVE_RADIUS: f32 = 16.0;
pub const GUIDE_ACTIVE_WIDTH: f32 = 2.0;
/// How far the press pulse grows.
pub const GUIDE_PULSE_RADIUS: f32 = 44.0;
pub const GUIDE_PEN_RADIUS: f32 = 6.0;
/// The pen's "close here" ring on the first point.
pub const GUIDE_CLOSE_RADIUS: f32 = 22.0;
pub const GUIDE_FLASH_WIDTH: f32 = 5.0;

// Spacing (§5.3). Base unit 4; allowed gaps 4, 8, 12, 16, 24, 32.
pub const GAP_4: f32 = 4.0;
pub const GAP_8: f32 = 8.0;
pub const GAP_12: f32 = 12.0;
pub const GAP_16: f32 = 16.0;
pub const GAP_24: f32 = 24.0;
pub const GAP_32: f32 = 32.0;
pub const PANEL_PADDING: f32 = 16.0;
pub const ROW_GAP: f32 = 8.0;
pub const SECTION_GAP: f32 = 24.0;

// Sizes (§4.1, §5.3).
pub const CONTROL_H: f32 = 32.0;
pub const CONTROL_H_SMALL: f32 = 28.0;
pub const LIST_ROW_H: f32 = 36.0;
pub const TOP_BAR_H: f32 = 48.0;
pub const STRIP_H: f32 = 56.0;
pub const HINT_H: f32 = 32.0;
pub const BOTTOM_H: f32 = 32.0;
pub const LEFT_PANEL_W: f32 = 312.0;
pub const BAR_H: f32 = 40.0;
pub const CHIP_H: f32 = 40.0;
pub const STAGE_PADDING: f32 = 24.0;
pub const HIT_MIN: f32 = 32.0;

// Radius (§5.3).
pub const RADIUS_CONTROL: u8 = 6;
pub const RADIUS_CHIP: u8 = 8;
pub const RADIUS_RASTER: u8 = 2;

// Strokes (§5.3).
pub const STROKE_HAIRLINE: f32 = 1.0;
pub const STROKE_SELECTION: f32 = 1.5;
pub const STROKE_HANDLE: f32 = 3.0;

// Type (§5.1): size per token; line heights come from the font metrics (egui has no setting).
pub const SIZE_DISPLAY: f32 = 40.0;
pub const SIZE_TITLE: f32 = 28.0;
pub const SIZE_EMPHASIS: f32 = 15.0;
pub const SIZE_BODY: f32 = 13.5;
pub const SIZE_CAPTION: f32 = 11.5;
pub const SIZE_OVERLINE: f32 = 11.0;
pub const SIZE_MONO: f32 = 12.0;
pub const OVERLINE_LETTER_SPACING: f32 = 0.66;

// Motion (§5.5), seconds.
pub const HOVER_TIME: f32 = 0.08;
pub const POPOVER_TIME: f32 = 0.12;
pub const CHIP_TIME: f32 = 0.16;
pub const AGENT_FLASH_TIME: f32 = 0.6;
pub const TOAST_SECONDS: f64 = 8.0;

const INTER: &[u8] = include_bytes!("../assets/Inter-opsz-wght.ttf");
const GEIST_MONO: &[u8] = include_bytes!("../assets/GeistMono-wght.ttf");
const UNBOUNDED: &[u8] = include_bytes!("../assets/Unbounded-wght.ttf");
const ICONS: &[u8] = include_bytes!("../assets/phosphor-subset.ttf");

pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn display_family() -> FontFamily {
    FontFamily::Name("display".into())
}

pub fn display() -> FontId {
    FontId::new(SIZE_DISPLAY, display_family())
}
pub fn display_title() -> FontId {
    FontId::new(SIZE_TITLE, display_family())
}
pub fn title() -> FontId {
    FontId::new(SIZE_TITLE, semibold())
}
pub fn emphasis() -> FontId {
    FontId::new(SIZE_EMPHASIS, medium())
}
pub fn body() -> FontId {
    FontId::proportional(SIZE_BODY)
}
pub fn button() -> FontId {
    FontId::new(SIZE_BODY, medium())
}
pub fn caption() -> FontId {
    FontId::proportional(SIZE_CAPTION)
}
pub fn overline() -> FontId {
    FontId::new(SIZE_OVERLINE, semibold())
}
pub fn mono() -> FontId {
    FontId::monospace(SIZE_MONO)
}
pub fn mono_size(size: f32) -> FontId {
    FontId::monospace(size)
}

fn weight(bytes: &'static [u8], wght: f32) -> FontData {
    FontData::from_static(bytes)
        .tweak(FontTweak { coords: VariationCoords::new([(b"wght", wght)]), ..FontTweak::default() })
}

fn inter(wght: f32) -> FontData {
    FontData::from_static(INTER)
        .tweak(FontTweak { coords: VariationCoords::new([(b"wght", wght), (b"opsz", 14.0)]), ..FontTweak::default() })
}

/// Inter (400, 500, 600), Geist Mono and Unbounded from their variable fonts, with the icon
/// font as a fallback in every family so icons render inline. The subset is remapped to
/// U+F000..U+F01D because Inter uses Phosphor's original private-use codepoints for alternate
/// glyphs. Inter covers the key symbols (⌘ ⇧ ⌥) and sits behind Geist Mono and Unbounded
/// for the glyphs they lack. egui's own fonts stay as the last fallback for symbols the
/// families lack.
pub fn fonts() -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let defaults_prop = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let defaults_mono = defs.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    for (name, data) in [
        ("lc-regular", inter(400.0)),
        ("lc-medium", inter(500.0)),
        ("lc-semibold", inter(600.0)),
        ("lc-mono", weight(GEIST_MONO, 400.0)),
        ("lc-display", weight(UNBOUNDED, 600.0)),
        ("lc-icons", FontData::from_static(ICONS)),
    ] {
        defs.font_data.insert(name.into(), data.into());
    }
    let family = |first: &str, rest: &[String]| {
        let mut v = vec![first.to_string(), "lc-icons".to_string()];
        v.extend(rest.iter().cloned());
        v
    };
    defs.families.insert(FontFamily::Proportional, family("lc-regular", &defaults_prop));
    let mut weight_fallbacks = vec!["lc-regular".to_string()];
    weight_fallbacks.extend(defaults_prop.iter().cloned());
    defs.families.insert(medium(), family("lc-medium", &weight_fallbacks));
    defs.families.insert(semibold(), family("lc-semibold", &weight_fallbacks));
    defs.families.insert(display_family(), family("lc-display", &weight_fallbacks));
    let mut mono_fallbacks = vec!["lc-regular".to_string()];
    mono_fallbacks.extend(defaults_mono);
    defs.families.insert(FontFamily::Monospace, family("lc-mono", &mono_fallbacks));
    defs
}

fn radius(r: u8) -> CornerRadius {
    CornerRadius::same(r)
}

/// The editor's visuals (§5.2 egui mapping).
pub fn visuals() -> Visuals {
    let mut v = Visuals::dark();
    v.panel_fill = BG_1;
    v.window_fill = BG_1;
    v.window_stroke = Stroke::new(STROKE_HAIRLINE, LINE_STRONG);
    v.window_corner_radius = radius(RADIUS_CHIP);
    v.menu_corner_radius = radius(RADIUS_CHIP);
    v.window_shadow = Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(120) };
    v.popup_shadow = Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(110) };
    v.extreme_bg_color = BG_0;
    v.text_edit_bg_color = Some(BG_2);
    v.faint_bg_color = BG_2;
    v.override_text_color = None;
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = WARN;
    v.error_fg_color = DANGER;
    v.selection.bg_fill = ACCENT_DIM;
    v.selection.stroke = Stroke::new(STROKE_HAIRLINE, ACCENT);
    v.slider_trailing_fill = true;
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = BG_1;
    w.noninteractive.weak_bg_fill = BG_1;
    w.noninteractive.bg_stroke = Stroke::new(STROKE_HAIRLINE, LINE);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_2);
    w.inactive.bg_fill = BG_2;
    w.inactive.weak_bg_fill = BG_2;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT_1);
    w.hovered.bg_fill = BG_3;
    w.hovered.weak_bg_fill = BG_3;
    w.hovered.bg_stroke = Stroke::new(STROKE_HAIRLINE, LINE_STRONG);
    w.hovered.fg_stroke = Stroke::new(1.0, TEXT_1);
    w.active.bg_fill = ACCENT_DIM;
    w.active.weak_bg_fill = ACCENT_DIM;
    w.active.bg_stroke = Stroke::new(STROKE_HAIRLINE, ACCENT);
    w.active.fg_stroke = Stroke::new(1.0, TEXT_1);
    w.open.bg_fill = BG_3;
    w.open.weak_bg_fill = BG_3;
    w.open.bg_stroke = Stroke::new(STROKE_HAIRLINE, LINE_STRONG);
    w.open.fg_stroke = Stroke::new(1.0, TEXT_1);
    for wv in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        wv.corner_radius = radius(RADIUS_CONTROL);
        wv.expansion = 0.0;
    }
    v
}

/// The editor's style: visuals, text styles and spacing (§5.1, §5.3).
pub fn style() -> Style {
    let mut s = Style { visuals: visuals(), ..Style::default() };
    s.text_styles = [
        (TextStyle::Small, caption()),
        (TextStyle::Body, body()),
        (TextStyle::Button, button()),
        (TextStyle::Heading, title()),
        (TextStyle::Monospace, mono()),
        (TextStyle::Name("display".into()), display()),
        (TextStyle::Name("emphasis".into()), emphasis()),
    ]
    .into();
    let sp = &mut s.spacing;
    sp.item_spacing = Vec2::new(GAP_8, GAP_8);
    sp.button_padding = Vec2::new(GAP_12, 7.0);
    sp.interact_size.y = CONTROL_H;
    sp.window_margin = Margin::same(PANEL_PADDING as i8);
    sp.menu_margin = Margin::same(GAP_8 as i8);
    sp.slider_width = 168.0;
    sp.icon_width = 16.0;
    sp.icon_width_inner = 8.0;
    sp.combo_width = 168.0;
    sp.scroll = egui::style::ScrollStyle { bar_width: 6.0, ..egui::style::ScrollStyle::floating() };
    s.animation_time = HOVER_TIME;
    s
}

/// Installs the fonts and the style. Call once at start-up.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_global_style(style());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_follows_the_spec() {
        let s = style();
        assert_eq!(s.spacing.item_spacing, Vec2::new(8.0, 8.0));
        assert_eq!(s.spacing.interact_size.y, 32.0);
        assert_eq!(s.visuals.panel_fill, BG_1);
        assert_eq!(s.visuals.selection.stroke.color, ACCENT);
        assert_eq!(s.text_styles[&TextStyle::Body].size, SIZE_BODY);
        assert_eq!(s.text_styles[&TextStyle::Name("display".into())].size, 40.0);
    }

    #[test]
    fn bundled_variable_fonts_have_the_expected_axes() {
        let defs = fonts();
        let axes = |name: &str| {
            defs.font_data[name]
                .variation_axes()
                .iter()
                .map(|axis| (axis.tag.to_be_bytes(), axis.range.min, axis.range.max))
                .collect::<Vec<_>>()
        };
        assert!(axes("lc-regular").contains(&(*b"opsz", 14.0, 32.0)));
        assert!(axes("lc-regular").contains(&(*b"wght", 100.0, 900.0)));
        assert_eq!(axes("lc-mono"), [(*b"wght", 100.0, 900.0)]);
        assert_eq!(axes("lc-display"), [(*b"wght", 200.0, 900.0)]);
    }

    #[test]
    fn icon_font_follows_the_text_face_and_uses_a_clear_private_use_range() {
        let defs = fonts();
        for (family, text_face) in [
            (FontFamily::Proportional, "lc-regular"),
            (medium(), "lc-medium"),
            (semibold(), "lc-semibold"),
            (display_family(), "lc-display"),
            (FontFamily::Monospace, "lc-mono"),
        ] {
            let fonts = &defs.families[&family];
            assert_eq!(fonts.first().map(String::as_str), Some(text_face), "{family:?}");
            assert_eq!(fonts.get(1).map(String::as_str), Some("lc-icons"), "{family:?}");
        }
        for icon in crate::icons::ALL {
            let c = icon.chars().next().unwrap() as u32;
            assert!((0xF000..=0xF01D).contains(&c), "{c:04X} is outside the remapped icon range");
        }
    }

    #[test]
    fn bundled_fonts_cover_text_and_icons() {
        let ctx = egui::Context::default();
        install(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        let all = crate::icons::ALL.concat();
        for font in [body(), button(), display(), display_title(), mono()] {
            assert!(ctx.fonts_mut(|f| f.has_glyphs(&font, &all)), "{font:?} lacks icons");
            assert!(ctx.fonts_mut(|f| f.has_glyphs(&font, "Adjust 1920×1200 · BLACKOUT")), "{font:?}");
            assert!(ctx.fonts_mut(|f| f.has_glyphs(&font, "⌘⇧⌥")), "{font:?} lacks the shortcut symbols");
        }
    }
}
