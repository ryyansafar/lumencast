//! Small widgets drawn from the theme tokens: overline labels, segmented controls, switches,
//! tool buttons, key caps and hairlines.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

use crate::theme::*;

fn info(resp: &Response, kind: egui::Role, enabled: bool, label: &str, selected: Option<bool>) {
    let label = label.to_string();
    resp.widget_info(|| match selected {
        Some(s) => egui::WidgetInfo::selected(kind, enabled, s, &label),
        None => egui::WidgetInfo::labeled(kind, enabled, &label),
    });
}

/// Section label: 11 px medium, uppercase, letter-spacing +1, `text-3`, in a 32 px row.
pub fn overline(ui: &mut Ui, text: &str) -> Response {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &text.to_uppercase(),
        0.0,
        egui::TextFormat {
            font_id: crate::theme::overline(),
            color: TEXT_3,
            extra_letter_spacing: OVERLINE_LETTER_SPACING,
            ..Default::default()
        },
    );
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), CONTROL_H), Sense::hover());
    ui.painter().galley(Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0), galley, TEXT_3);
    resp
}

/// A horizontal hairline across the available width, with `gap` above and below.
pub fn hairline(ui: &mut Ui, gap: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), gap * 2.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(STROKE_HAIRLINE, LINE));
}

/// A segmented control; returns the index that was clicked (if it is not the selected one).
pub fn segmented(ui: &mut Ui, labels: &[&str], selected: Option<usize>, seg: Vec2) -> Option<usize> {
    let total = Vec2::new(seg.x * labels.len() as f32, seg.y);
    let (outer, _) = ui.allocate_exact_size(total, Sense::hover());
    segmented_at(ui, outer, labels, selected)
}

/// Like [`segmented`], in a given rectangle.
pub fn segmented_at(ui: &mut Ui, outer: Rect, labels: &[&str], selected: Option<usize>) -> Option<usize> {
    let seg_w = outer.width() / labels.len() as f32;
    ui.painter().rect_filled(outer, RADIUS_CONTROL, BG_2);
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let r = Rect::from_min_size(outer.min + Vec2::new(seg_w * i as f32, 0.0), Vec2::new(seg_w, outer.height()));
        let resp = ui.interact(r, ui.scope_id().with(("segment", label, i)), Sense::click());
        let on = selected == Some(i);
        info(&resp, egui::Role::Button, ui.is_enabled(), label, Some(on));
        let inner = r.shrink(2.0);
        let fill = if on {
            ACCENT_DIM
        } else if resp.hovered() && ui.is_enabled() {
            BG_3
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(inner, RADIUS_CONTROL - 2, fill);
        let color = if on { ACCENT } else { TEXT_2 };
        ui.painter().text(inner.center(), Align2::CENTER_CENTER, *label, button(), color);
        if resp.clicked() && !on {
            clicked = Some(i);
        }
    }
    clicked
}

/// An on/off switch, 36 × 20, in a 32 px high hit area.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(36.0, CONTROL_H), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    info(&resp, egui::Role::CheckBox, ui.is_enabled(), label, Some(*on));
    let track = Rect::from_center_size(rect.center(), Vec2::new(36.0, 20.0));
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, HOVER_TIME);
    let fill = if *on { ACCENT_DIM } else { BG_3 };
    ui.painter().rect(
        track,
        CornerRadius::same(10),
        fill,
        Stroke::new(1.0, if *on { ACCENT } else { LINE_STRONG }),
        egui::StrokeKind::Inside,
    );
    let x = egui::lerp(track.left() + 10.0..=track.right() - 10.0, t);
    ui.painter().circle_filled(Pos2::new(x, track.center().y), 7.0, if *on { ACCENT } else { TEXT_3 });
    resp
}

/// A label followed by a switch at the right edge, on one row.
pub fn switch_row(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let width = ui.available_width();
    ui.horizontal(|ui| {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(width - 36.0 - ui.spacing().item_spacing.x, CONTROL_H), Sense::hover());
        ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, label, body(), TEXT_1);
        switch(ui, on, label)
    })
    .inner
}

/// A button of a fixed size with an icon and a label; `active` uses the accent fill.
pub fn tool_button(ui: &mut Ui, size: Vec2, icon: &str, label: &str, active: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    info(&resp, egui::Role::Button, ui.is_enabled(), label, Some(active));
    let (fill, text) = if active {
        (ACCENT_DIM, ACCENT)
    } else if resp.hovered() {
        (BG_3, TEXT_1)
    } else {
        (BG_2, TEXT_1)
    };
    ui.painter().rect_filled(rect, RADIUS_CONTROL, fill);
    let text = if ui.is_enabled() { text } else { TEXT_3 };
    let content = if icon.is_empty() { label.to_string() } else { format!("{icon} {label}") };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, content, button(), text);
    resp
}

/// A filled `accent` button with `on-accent` text.
pub fn primary_button(ui: &mut Ui, size: Vec2, label: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    info(&resp, egui::Role::Button, ui.is_enabled(), label, None);
    let fill = if resp.hovered() { ACCENT.gamma_multiply(0.9) } else { ACCENT };
    ui.painter().rect_filled(rect, RADIUS_CONTROL, fill);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, button(), ON_ACCENT);
    resp
}

/// A button without a fill at rest (hover shows `bg-3`).
pub fn ghost_button(ui: &mut Ui, label: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), button(), color);
    let size = Vec2::new(galley.size().x + 2.0 * GAP_12, CONTROL_H);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    info(&resp, egui::Role::Button, ui.is_enabled(), label, None);
    if resp.hovered() && ui.is_enabled() {
        ui.painter().rect_filled(rect, RADIUS_CONTROL, BG_3);
    }
    let color = if ui.is_enabled() { color } else { TEXT_3 };
    ui.painter().galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, color);
    resp
}

/// An icon-only button (Undo, Redo, eye, overflow): 32 × 32 unless `size` says otherwise.
pub fn icon_button(ui: &mut Ui, size: f32, icon: &str, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    info(&resp, egui::Role::Button, ui.is_enabled(), tooltip, None);
    if resp.hovered() && ui.is_enabled() {
        ui.painter().rect_filled(rect, RADIUS_CONTROL, BG_3);
    }
    let color = if ui.is_enabled() { TEXT_1 } else { TEXT_3 };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(16.0), color);
    resp.on_hover_text(tooltip)
}

/// A key cap, e.g. the `B` on the Blackout button.
pub fn keycap(painter: &egui::Painter, center: Pos2, key: &str, color: Color32) {
    let galley = painter.layout_no_wrap(key.to_string(), mono_size(SIZE_CAPTION), color);
    let r = Rect::from_center_size(center, Vec2::new((galley.size().x + 8.0).max(18.0), 18.0));
    painter.rect_stroke(r, 4, Stroke::new(1.0, color), egui::StrokeKind::Inside);
    painter.galley(r.center() - galley.size() / 2.0, galley, color);
}

/// Diagonal hatch lines over `rect` (blackout chips).
pub fn hatch(painter: &egui::Painter, rect: Rect, color: Color32) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let step = 8.0;
    let mut x = rect.left() - rect.height();
    while x < rect.right() {
        let a = Pos2::new(x, rect.bottom());
        let b = Pos2::new(x + rect.height(), rect.top());
        painter.line_segment([a, b], Stroke::new(1.0, color));
        x += step;
    }
}

/// A dashed rounded-rectangle-ish border (straight dashes along each edge).
pub fn dashed_rect(painter: &egui::Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.0, color);
    let r = rect.shrink(0.5);
    let edges = [
        [r.left_top(), r.right_top()],
        [r.right_top(), r.right_bottom()],
        [r.right_bottom(), r.left_bottom()],
        [r.left_bottom(), r.left_top()],
    ];
    for e in edges {
        painter.extend(egui::Shape::dashed_line(&e, stroke, 4.0, 3.0));
    }
}

const LABEL_W: f32 = 96.0;
const VALUE_W: f32 = 56.0;

/// A slider whose rail covers the common range but whose numeric field accepts the wider
/// command range. Existing values outside the rail are shown, never clamped by opening the editor.
pub fn command_slider_row(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    rail: std::ops::RangeInclusive<f32>,
    edit: std::ops::RangeInclusive<f32>,
) -> Response {
    let width = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let mut row = |ui: &mut Ui, offset: f32| {
        ui.spacing_mut().slider_width = width - offset - VALUE_W - 2.0 * gap;
        let rail_response = ui.add(
            egui::Slider::new(&mut *value, rail.clone())
                .clamping(egui::SliderClamping::Never)
                .show_value(false)
                .max_decimals(2),
        );
        let edit_response =
            ui.add(egui::DragValue::new(value).range(edit.clone()).clamp_existing_to_range(false).max_decimals(2));
        rail_response.union(edit_response)
    };
    let text_w = ui.painter().layout_no_wrap(label.to_string(), body(), TEXT_2).size().x;
    if text_w > LABEL_W - GAP_4 {
        ui.label(egui::RichText::new(label).color(TEXT_2));
        return row(ui, 0.0);
    }
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(LABEL_W, CONTROL_H), Sense::hover());
        ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, label, body(), TEXT_2);
        row(ui, LABEL_W)
    })
    .inner
}

/// A label with a slider to its right (as in the spec's wireframes). A label too long for the
/// 96 px column goes on its own line above a full-width slider.
pub fn slider_row(ui: &mut Ui, label: &str, slider: egui::Slider<'_>) -> Response {
    let width = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let text_w = ui.painter().layout_no_wrap(label.to_string(), body(), TEXT_2).size().x;
    if text_w > LABEL_W - GAP_4 {
        ui.label(egui::RichText::new(label).color(TEXT_2));
        ui.spacing_mut().slider_width = width - VALUE_W - gap;
        return ui.add(slider.show_value(true).max_decimals(2));
    }
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(LABEL_W, CONTROL_H), Sense::hover());
        ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, label, body(), TEXT_2);
        ui.spacing_mut().slider_width = width - LABEL_W - VALUE_W - 2.0 * gap;
        ui.add(slider.show_value(true).max_decimals(2))
    })
    .inner
}

/// A label with a widget to its right, the label in a fixed 96 px column.
pub fn labelled<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(LABEL_W, CONTROL_H), Sense::hover());
        ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, label, body(), TEXT_2);
        add(ui)
    })
    .inner
}

/// Paints `text` in a pill of `fill` centred at `at` (canvas labels).
pub fn pill_label(painter: &egui::Painter, at: Pos2, text: &str, font: FontId, color: Color32, fill: Color32) -> Rect {
    let galley = painter.layout_no_wrap(text.to_string(), font, color);
    let pill = Rect::from_center_size(at, galley.size() + Vec2::new(12.0, 6.0));
    painter.rect_filled(pill, CornerRadius::same(255), fill);
    painter.galley(pill.center() - galley.size() / 2.0, galley, color);
    pill
}
