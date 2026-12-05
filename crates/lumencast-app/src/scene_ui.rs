//! The Look section's Scene controls (design/TROMPE_LOEIL.md): the scene, Depth, Punch, Light,
//! Speed and Colours, then the Viewer block: the wall's real size, where the viewer stands and
//! a sketch of both seen from above (drag the dot to move). Advanced appends the raw numbers.
//! Called from `look::show`, which owns the undo step for every change made here.

use eframe::egui::{self, Align2, Pos2, RichText, Sense, Stroke, Vec2};
use lumencast_core::scene::{DISTANCE_RANGE, HEIGHT_RANGE, OFFSET_RANGE, WALL_RANGE};
use lumencast_core::surface::{SPEED_MAX, SPEED_MIN};
use lumencast_core::{ScenePreset, SourceKind, Surface};

use crate::theme::*;
use crate::widgets;

const SKETCH: Vec2 = Vec2::new(280.0, 96.0);

/// The scene's own controls and the Viewer block. `aspect` is the projector image's aspect;
/// `mixed` names the values that differ between the selected surfaces (`look::mixed`).
/// `follow_hint`: why following the primary viewer cannot work yet (`None`: it can).
pub fn controls(ui: &mut egui::Ui, s: &mut Surface, aspect: f32, mixed: &[&str], follow_hint: Option<&str>) {
    let id = s.id;
    let SourceKind::Scene { preset, depth, punch, light } = &mut s.source.kind else { return };
    widgets::labelled(ui, "Scene", |ui| {
        let shown = if mixed.contains(&"Scene") { "Mixed" } else { preset.label() };
        let combo = egui::ComboBox::from_id_salt(("scene-preset", id)).width(168.0).selected_text(shown);
        combo.show_ui(ui, |ui| {
            for p in ScenePreset::ALL {
                ui.selectable_value(preset, p, p.label());
            }
        });
    });
    widgets::slider_row(ui, "Depth", egui::Slider::new(depth, 0.0..=1.0)).on_hover_text(
        "How deep into the wall (or how far out of it) the illusion goes. Shallow holds up better from the side.",
    );
    widgets::slider_row(ui, "Punch", egui::Slider::new(punch, 0.0..=1.0))
        .on_hover_text("Extra brightness, contrast and colour, for projectors whose black looks grey");
    if preset.uses_light() {
        widgets::slider_row(ui, "Light", egui::Slider::new(light, 0.0..=360.0).suffix("°"))
            .on_hover_text("Where the light comes from: 0° right, 90° above, 180° left");
    }
    let pops_out = preset.pops_out();
    widgets::command_slider_row(ui, "Speed", &mut s.source.speed, 0.0..=5.0, SPEED_MIN..=SPEED_MAX);
    widgets::labelled(ui, "Colours", |ui| {
        // The picker round-trips through another colour type and nudges the floats, so only
        // accept its value when the user actually changed it.
        for color in [&mut s.source.color_a, &mut s.source.color_b] {
            let mut edit = *color;
            if ui.color_edit_button_rgb(&mut edit).changed() {
                *color = edit;
            }
        }
    });
    viewer(ui, s, aspect, pops_out, follow_hint);
}

fn viewer(ui: &mut egui::Ui, s: &mut Surface, aspect: f32, pops_out: bool, follow_hint: Option<&str>) {
    widgets::overline(ui, "Viewer");
    let modes = ["Fixed", "Follow primary viewer"];
    let i = usize::from(s.world.follow_viewer);
    let picked =
        ui.push_id(("viewer-mode", s.id), |ui| widgets::segmented(ui, &modes, Some(i), egui::vec2(140.0, CONTROL_H)));
    if let Some(i) = picked.inner {
        s.world.follow_viewer = i == 1;
    }
    if s.world.follow_viewer {
        let text = follow_hint.unwrap_or("The illusion follows the tracked person nearest the sweet spot; the values below are used while nobody is tracked.");
        ui.label(RichText::new(text).font(caption()).color(if follow_hint.is_some() {
            ui.visuals().warn_fg_color
        } else {
            TEXT_2
        }));
    }
    sketch(ui, s, aspect, pops_out);
    let [mut w, mut h] = s.wall_size(aspect);
    let before = [w, h];
    let range = WALL_RANGE.0..=WALL_RANGE.1;
    let tip = "The surface's real width and height: measure them on the wall";
    widgets::labelled(ui, "Wall size", |ui| {
        ui.add(egui::DragValue::new(&mut w).range(range.clone()).speed(0.01).max_decimals(2).suffix(" m"))
            .on_hover_text(tip);
        ui.label(RichText::new("×").color(TEXT_2));
        ui.add(egui::DragValue::new(&mut h).range(range).speed(0.01).max_decimals(2).suffix(" m")).on_hover_text(tip);
    });
    if [w, h] != before {
        s.world.size = Some([w, h]);
    }
    let v = &mut s.world.viewer;
    widgets::slider_row(ui, "Distance (m)", egui::Slider::new(&mut v.distance, 0.5..=12.0));
    widgets::slider_row(ui, "Eye height (m)", egui::Slider::new(&mut v.height, -1.0..=3.0))
        .on_hover_text("From the surface's bottom edge up to your eyes");
    widgets::slider_row(ui, "Left / right (m)", egui::Slider::new(&mut v.offset, -4.0..=4.0));
    let line = format!(
        "You stand {:.1} m away, eyes {:.1} m high,\noffset {:.1} m. The illusion is right from there.",
        v.distance, v.height, v.offset
    );
    ui.label(RichText::new(line).small().color(TEXT_2));
}

/// The wall and the viewer seen from above, with the viewer's field of view onto the wall.
fn sketch(ui: &mut egui::Ui, s: &mut Surface, aspect: f32, pops_out: bool) {
    let (rect, resp) = ui.allocate_exact_size(SKETCH, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, RADIUS_CONTROL, BG_0);
    let [w, _] = s.wall_size(aspect);
    let v = s.world.viewer;
    let wall_y = rect.top() + 24.0;
    let span = (0.5 * w).max(v.offset.abs()) * 1.2 + 0.3;
    let reach = v.distance.max(4.0) * 1.15;
    let scale = ((rect.width() - 24.0) / (2.0 * span)).min((rect.bottom() - 12.0 - wall_y) / reach);
    let at = |x: f32, z: f32| Pos2::new(rect.center().x + x * scale, wall_y + z * scale);
    let (eye, left, right) = (at(v.offset, v.distance), at(-0.5 * w, 0.0), at(0.5 * w, 0.0));
    painter.add(egui::Shape::convex_polygon(vec![eye, left, right], ACCENT_DIM, Stroke::NONE));
    for end in [left, right] {
        painter.line_segment([eye, end], Stroke::new(1.0, TEXT_3));
        if !pops_out {
            // The scene goes on behind the wall.
            let beyond = end + (end - eye).normalized() * 16.0;
            painter.extend(egui::Shape::dashed_line(&[end, beyond], Stroke::new(1.0, TEXT_3), 3.0, 3.0));
        }
    }
    painter.line_segment([left, right], Stroke::new(3.0, TEXT_1));
    let label = format!("wall {w:.1} m");
    painter.text(Pos2::new(rect.center().x, wall_y - 6.0), Align2::CENTER_BOTTOM, label, caption(), TEXT_2);
    painter.circle_filled(eye, 5.0, ACCENT);
    painter.text(eye + Vec2::new(9.0, 0.0), Align2::LEFT_CENTER, "you", caption(), TEXT_2);
    let resp = resp.on_hover_text("Seen from above: the wall and where you stand. Drag the dot to move.");
    if resp.dragged() || resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let round = |x: f32| (x * 20.0).round() / 20.0;
            let v = &mut s.world.viewer;
            v.offset = round((p.x - rect.center().x) / scale).clamp(OFFSET_RANGE.0, OFFSET_RANGE.1);
            v.distance = round((p.y - wall_y) / scale).clamp(DISTANCE_RANGE.0.max(0.5), DISTANCE_RANGE.1);
        }
    }
}

/// Advanced: the raw numbers, with the full ranges the file allows.
pub fn advanced(ui: &mut egui::Ui, s: &mut Surface, aspect: f32) {
    ui.label(RichText::new("Viewer and wall (metres)").color(TEXT_2));
    let [mut w, mut h] = s.wall_size(aspect);
    let before = [w, h];
    let v = &mut s.world.viewer;
    let value = |ui: &mut egui::Ui, x: &mut f32, (lo, hi): (f32, f32)| {
        ui.add(egui::DragValue::new(x).range(lo..=hi).speed(0.005).max_decimals(3));
    };
    egui::Grid::new(("viewer-raw", s.id)).num_columns(4).spacing([GAP_8, GAP_4]).show(ui, |ui| {
        ui.label(RichText::new("width").font(mono()).color(TEXT_3));
        value(ui, &mut w, WALL_RANGE);
        ui.label(RichText::new("height").font(mono()).color(TEXT_3));
        value(ui, &mut h, WALL_RANGE);
        ui.end_row();
        ui.label(RichText::new("distance").font(mono()).color(TEXT_3));
        value(ui, &mut v.distance, DISTANCE_RANGE);
        ui.label(RichText::new("eyes").font(mono()).color(TEXT_3));
        value(ui, &mut v.height, HEIGHT_RANGE);
        ui.end_row();
        ui.label(RichText::new("offset").font(mono()).color(TEXT_3));
        value(ui, &mut v.offset, OFFSET_RANGE);
        ui.end_row();
    });
    if [w, h] != before {
        s.world.size = Some([w, h]);
    }
    let [x, y, z] = s.eye(aspect);
    ui.label(
        RichText::new(format!("eye in the wall's frame: x {x:.3}  y {y:.3}  z {z:.3}")).font(mono()).color(TEXT_2),
    );
    if s.world.size.is_some()
        && ui.button("Size from the shape").on_hover_text("3 m wide, as tall as the shape suggests").clicked()
    {
        s.world.size = None;
    }
}
