//! The LOOK section (design spec §4.5): what the selected surface shows. Advanced controls are
//! only appended at the very end, under a hairline, so toggling Advanced moves nothing.

use eframe::egui::{self, RichText, Vec2};
use lumencast_core::{Pattern, Shape, SourceKind};

use crate::hint::point_name;
use crate::scene_ui;
use crate::source_ui::{self, SourceEnv};
use crate::state::EditorState;
use crate::theme::*;
use crate::widgets;

const PREVIEW: Vec2 = Vec2::new(280.0, 158.0);

fn uses_colours(p: Pattern) -> usize {
    match p {
        Pattern::TestCard | Pattern::Grid => 0,
        Pattern::Solid => 1,
        _ => 2,
    }
}

pub fn show(ui: &mut egui::Ui, st: &mut EditorState, preview: Option<egui::TextureId>, env: &mut SourceEnv) {
    let Some(id) = st.selected else {
        widgets::overline(ui, "Look");
        ui.label(RichText::new("Select a surface to choose what it shows.").color(TEXT_2));
        return;
    };
    let Some(before) = st.project.surface(id).cloned() else { return };
    let mut s = before.clone();
    widgets::overline(ui, &format!("Look · {}", s.name));
    if s.is_mask() {
        mask_look(ui, &mut s);
        if st.advanced {
            widgets::hairline(ui, GAP_12);
            widgets::overline(ui, "Advanced");
            points_table(ui, &mut s, st.current().width, st.current().height);
        }
        commit(ui, st, id, &before, s);
        return;
    }
    match preview {
        Some(tex) => {
            let image =
                egui::Image::from_texture(egui::load::SizedTexture::new(tex, PREVIEW)).corner_radius(RADIUS_CONTROL);
            ui.add(image);
        }
        None => {
            let (r, _) = ui.allocate_exact_size(PREVIEW, egui::Sense::hover());
            ui.painter().rect_filled(r, RADIUS_CONTROL, RASTER);
        }
    }
    let picking_image = source_ui::source_row(ui, &mut s, env);
    let project_dir = st.path.as_deref().and_then(std::path::Path::parent);
    let shown = if picking_image { "Image" } else { s.source.kind.label() };
    let aspect = st.current().aspect();
    match shown {
        "Image" => source_ui::image_controls(ui, &mut s, env, project_dir),
        "Camera" => source_ui::camera_controls(ui, &mut s, env),
        "Scene" => scene_ui::controls(ui, &mut s, aspect),
        _ => {
            widgets::labelled(ui, "Pattern", |ui| {
                egui::ComboBox::from_id_salt("pattern").width(168.0).selected_text(s.source.pattern.label()).show_ui(
                    ui,
                    |ui| {
                        for p in Pattern::ALL {
                            ui.selectable_value(&mut s.source.pattern, p, p.label());
                        }
                    },
                );
            });
            let colours = uses_colours(s.source.pattern);
            if colours > 0 {
                widgets::labelled(ui, "Colours", |ui| {
                    // The picker round-trips through another colour type and nudges the floats, so
                    // only accept its value when the user actually changed it.
                    for color in [&mut s.source.color_a, &mut s.source.color_b].into_iter().take(colours) {
                        let mut edit = *color;
                        if ui.color_edit_button_rgb(&mut edit).changed() {
                            *color = edit;
                        }
                    }
                });
            }
        }
    }
    widgets::slider_row(ui, "Brightness", egui::Slider::new(&mut s.opacity, 0.0..=1.0));
    let animated = !matches!(s.source.pattern, Pattern::TestCard | Pattern::Solid);
    if s.source.kind == SourceKind::Pattern && !picking_image && animated {
        widgets::slider_row(ui, "Speed", egui::Slider::new(&mut s.source.speed, 0.0..=5.0));
        widgets::slider_row(ui, "Size", egui::Slider::new(&mut s.source.scale, 0.2..=4.0));
    }
    if !picking_image && !matches!(s.source.kind, SourceKind::Image { .. }) {
        source_ui::react_controls(ui, &mut s, env, st.advanced);
    }
    if st.advanced {
        widgets::hairline(ui, GAP_12);
        widgets::overline(ui, "Advanced");
        points_table(ui, &mut s, st.current().width, st.current().height);
        if matches!(s.source.kind, SourceKind::Scene { .. }) && !picking_image {
            scene_ui::advanced(ui, &mut s, aspect);
        }
    }
    commit(ui, st, id, &before, s);
}

/// Puts the edited surface back as one undo step (one per drag), if anything changed.
fn commit(ui: &egui::Ui, st: &mut EditorState, id: u32, before: &lumencast_core::Surface, s: lumencast_core::Surface) {
    if s != *before {
        st.checkpoint_gesture(ui.input(|i| i.pointer.any_down()));
        if let Some(target) = st.project.surface_mut(id) {
            *target = s;
        }
    }
}

/// A mask has no look: it explains itself and offers to show content again.
fn mask_look(ui: &mut egui::Ui, s: &mut lumencast_core::Surface) {
    let text = "Mask: pure black over every surface of this projector, whatever the list order. \
                Draw it round anything in front of the wall so it gets no light.";
    ui.label(RichText::new(text).color(TEXT_2));
    if ui.button("Make content").on_hover_text("Show this surface's own look again").clicked() {
        s.role = lumencast_core::Role::Content;
    }
}

/// Points in projector pixels (the file keeps 0..1).
fn points_table(ui: &mut egui::Ui, s: &mut lumencast_core::Surface, w: u32, h: u32) {
    let quad = matches!(s.shape, Shape::Quad { .. });
    ui.label(RichText::new("Points (projector pixels)").color(TEXT_2));
    egui::Grid::new(("points", s.id)).num_columns(3).spacing([GAP_8, GAP_4]).show(ui, |ui| {
        for (i, p) in s.shape.points_mut().iter_mut().enumerate() {
            ui.label(RichText::new(point_name(quad, i)).font(mono()).color(TEXT_3));
            let (mut x, mut y) = (p.x * w as f32, p.y * h as f32);
            let (x0, y0) = (x, y);
            let range = |n: u32| (-0.5 * n as f32)..=(1.5 * n as f32);
            ui.add(egui::DragValue::new(&mut x).speed(1.0).range(range(w)).prefix("x ").max_decimals(1));
            ui.add(egui::DragValue::new(&mut y).speed(1.0).range(range(h)).prefix("y ").max_decimals(1));
            if x != x0 {
                p.x = x / w.max(1) as f32;
            }
            if y != y0 {
                p.y = y / h.max(1) as f32;
            }
            ui.end_row();
        }
    });
}
