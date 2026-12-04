//! The LOOK section (design spec §4.5): what the selected surface shows. Advanced controls are
//! only appended at the very end, under a hairline, so toggling Advanced moves nothing.
//!
//! With several surfaces selected the controls show the primary (the one picked last), the
//! header reads `Look · 3 surfaces` and names the values that differ ("Mixed: …"), and a change
//! is copied to every selected surface (only the value that was changed; see [`apply_change`]).

use eframe::egui::{self, RichText, Vec2};
use lumencast_core::{Pattern, Shape, Source, SourceKind, Surface};

use crate::hint::point_name;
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

/// A look value of a surface, as text that can be compared.
type LookValue = fn(&Surface) -> String;

/// The look values that differ between the selected surfaces, by their label in this section.
pub fn mixed(surfaces: &[&Surface]) -> Vec<&'static str> {
    let differs = |f: LookValue| surfaces.windows(2).any(|w| f(w[0]) != f(w[1]));
    let checks: [(&'static str, LookValue); 7] = [
        ("Source", |s| s.source.kind.label().into()),
        ("Pattern", |s| format!("{:?}", s.source.pattern)),
        ("Colours", |s| format!("{:?}{:?}", s.source.color_a, s.source.color_b)),
        ("Brightness", |s| s.opacity.to_string()),
        ("Speed", |s| s.source.speed.to_string()),
        ("Size", |s| s.source.scale.to_string()),
        ("React to movement", |s| format!("{:?}", s.react)),
    ];
    checks.iter().filter(|(_, f)| differs(*f)).map(|(label, _)| *label).collect()
}

/// Copies what changed between `before` and `after` (the primary surface, as edited here) onto
/// another selected surface, value by value: a value that differs between the selected surfaces
/// stays as it is unless that very value was changed. Never the shape or the name.
pub fn apply_change(before: &Surface, after: &Surface, target: &mut Surface) {
    if after.opacity != before.opacity {
        target.opacity = after.opacity;
    }
    if after.react != before.react {
        target.react = after.react.clone();
    }
    let (b, a) = (&before.source, &after.source);
    let t = &mut target.source;
    if a.kind != b.kind {
        t.kind = a.kind.clone();
    }
    if a.pattern != b.pattern {
        t.pattern = a.pattern;
    }
    if a.color_a != b.color_a {
        t.color_a = a.color_a;
    }
    if a.color_b != b.color_b {
        t.color_b = a.color_b;
    }
    if a.speed != b.speed {
        t.speed = a.speed;
    }
    if a.scale != b.scale {
        t.scale = a.scale;
    }
    // A source setting not listed above changed: copy the whole source. (The update syntax
    // keeps working when `Source` gains a field.)
    #[allow(clippy::needless_update)]
    let known = Source {
        kind: a.kind.clone(),
        pattern: a.pattern,
        color_a: a.color_a,
        color_b: a.color_b,
        speed: a.speed,
        scale: a.scale,
        ..b.clone()
    };
    if known != *a {
        *t = a.clone();
    }
}

pub fn show(ui: &mut egui::Ui, st: &mut EditorState, preview: Option<egui::TextureId>, env: &mut SourceEnv) {
    let Some(id) = st.primary() else {
        widgets::overline(ui, "Look");
        ui.label(RichText::new("Select a surface to choose what it shows.").color(TEXT_2));
        return;
    };
    let Some(before) = st.project.surface(id).cloned() else { return };
    let mut s = before.clone();
    let others: Vec<u32> = st.selected_surfaces().iter().map(|s| s.id).filter(|o| *o != id).collect();
    let count = others.len() + 1;
    let mixed = mixed(&st.selected_surfaces());
    if count > 1 {
        widgets::overline(ui, &format!("Look · {count} surfaces"));
        let text = if mixed.is_empty() {
            format!("A change applies to all {count}.")
        } else {
            format!("Mixed: {}. A change applies to all {count}.", mixed.join(", "))
        };
        ui.label(RichText::new(text).font(caption()).color(TEXT_2));
    } else {
        widgets::overline(ui, &format!("Look · {}", s.name));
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
    match shown {
        "Image" => source_ui::image_controls(ui, &mut s, env, project_dir),
        "Camera" => source_ui::camera_controls(ui, &mut s, env),
        _ => {
            widgets::labelled(ui, "Pattern", |ui| {
                let shown = if mixed.contains(&"Pattern") { "Mixed" } else { s.source.pattern.label() };
                egui::ComboBox::from_id_salt("pattern").width(168.0).selected_text(shown).show_ui(ui, |ui| {
                    for p in Pattern::ALL {
                        ui.selectable_value(&mut s.source.pattern, p, p.label());
                    }
                });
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
    }
    if s != before {
        st.checkpoint_gesture(ui.input(|i| i.pointer.any_down()));
        for other in others {
            if let Some(target) = st.project.surface_mut(other) {
                apply_change(&before, &s, target);
            }
        }
        if let Some(target) = st.project.surface_mut(id) {
            *target = s;
        }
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
