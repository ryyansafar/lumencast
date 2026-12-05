//! The LOOK section (design spec §4.5): what the selected surface shows. Advanced controls are
//! only appended at the very end, under a hairline, so toggling Advanced moves nothing.
//!
//! With several surfaces selected the controls show the primary (the one picked last), the
//! header reads `Look · 3 surfaces` and names the values that differ ("Mixed: …"), and a change
//! is copied to every selected surface (only the value that was changed; see [`apply_change`]).
//! That covers the Scene settings and the Viewer block too. A mask has no look: the section
//! explains it and offers Make normal surface.

use eframe::egui::{self, RichText, Vec2};
use lumencast_core::surface::{SCALE_MAX, SCALE_MIN, SPEED_MAX, SPEED_MIN};
use lumencast_core::{Pattern, Role, ScenePreset, Shape, Source, SourceKind, Surface};

use crate::hint::point_name;
use crate::scene_ui;
use crate::source_ui::{self, SourceEnv};
use crate::state::EditorState;
use crate::theme::*;
use crate::widgets;

const PREVIEW: Vec2 = Vec2::new(280.0, 158.0);

fn uses_colours(p: Pattern) -> usize {
    match p {
        Pattern::TestCard => 0,
        Pattern::Solid | Pattern::Grid => 1,
        _ => 2,
    }
}

/// A look value of a surface, as text that can be compared.
type LookValue = fn(&Surface) -> String;

/// The scene settings of a surface showing a Scene.
fn scene_of(s: &Surface) -> Option<(ScenePreset, f32, f32, f32)> {
    match s.source.kind {
        SourceKind::Scene { preset, depth, punch, light } => Some((preset, depth, punch, light)),
        _ => None,
    }
}

/// The look values that differ between the selected surfaces, by their label in this section.
/// Scene settings and the Viewer block are compared between the surfaces showing a scene only
/// (the others have none; "Source" already says they differ).
pub fn mixed(surfaces: &[&Surface]) -> Vec<&'static str> {
    let differs = |list: &[&Surface], f: LookValue| list.windows(2).any(|w| f(w[0]) != f(w[1]));
    let checks: [(&'static str, LookValue); 9] = [
        ("Mask", |s| s.is_mask().to_string()),
        ("Source", |s| s.source.kind.label().into()),
        ("Pattern", |s| format!("{:?}", s.source.pattern)),
        ("Colours", |s| format!("{:?}{:?}", s.source.color_a, s.source.color_b)),
        ("Brightness", |s| s.opacity.to_string()),
        ("Speed", |s| s.source.speed.to_string()),
        ("Size", |s| s.source.scale.to_string()),
        ("React to movement", |s| format!("{:?}", s.react)),
        ("Soft edges", |s| format!("{:?}", s.soft_edges)),
    ];
    let scenes: Vec<&Surface> = surfaces.iter().copied().filter(|s| scene_of(s).is_some()).collect();
    let scene_checks: [(&'static str, LookValue); 6] = [
        ("Scene", |s| format!("{:?}", scene_of(s).map(|v| v.0))),
        ("Depth", |s| format!("{:?}", scene_of(s).map(|v| v.1))),
        ("Contrast", |s| format!("{:?}", scene_of(s).map(|v| v.2))),
        ("Light", |s| format!("{:?}", scene_of(s).map(|v| v.3))),
        ("Wall size", |s| format!("{:?}", s.world.size)),
        ("Viewer", |s| format!("{:?}", s.world.viewer)),
    ];
    let plain = checks.iter().filter(|(_, f)| differs(surfaces, *f));
    let scene = scene_checks.iter().filter(|(_, f)| differs(&scenes, *f));
    plain.chain(scene).map(|(label, _)| *label).collect()
}

/// Copies the source kind that changed from `b` to `a` onto `t`: whole, except that a scene
/// setting changed on a scene only changes that setting of a target showing a scene too (so
/// the targets keep their own scene, depth, punch and light).
fn apply_kind(b: &SourceKind, a: &SourceKind, t: &mut SourceKind) {
    if a == b {
        return;
    }
    match (b, a, t) {
        (
            SourceKind::Scene { preset: bp, depth: bd, punch: bu, light: bl },
            SourceKind::Scene { preset: ap, depth: ad, punch: au, light: al },
            SourceKind::Scene { preset, depth, punch, light },
        ) => {
            if ap != bp {
                *preset = *ap;
            }
            if ad != bd {
                *depth = *ad;
            }
            if au != bu {
                *punch = *au;
            }
            if al != bl {
                *light = *al;
            }
        }
        (_, a, t) => *t = a.clone(),
    }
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
    if after.role != before.role {
        target.role = after.role;
    }
    if after.mask_edge.feather != before.mask_edge.feather {
        target.mask_edge.feather = after.mask_edge.feather;
    }
    if after.mask_edge.grow != before.mask_edge.grow {
        target.mask_edge.grow = after.mask_edge.grow;
    }
    crate::soft_edges_ui::apply_change(before, after, target);
    if after.world.size != before.world.size {
        target.world.size = after.world.size;
    }
    if after.world.follow_viewer != before.world.follow_viewer {
        target.world.follow_viewer = after.world.follow_viewer;
    }
    let (bv, av, tv) = (&before.world.viewer, &after.world.viewer, &mut target.world.viewer);
    if av.distance != bv.distance {
        tv.distance = av.distance;
    }
    if av.height != bv.height {
        tv.height = av.height;
    }
    if av.offset != bv.offset {
        tv.offset = av.offset;
    }
    let (b, a) = (&before.source, &after.source);
    let t = &mut target.source;
    apply_kind(&b.kind, &a.kind, &mut t.kind);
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
    if s.is_mask() {
        mask_look(ui, &mut s);
        if st.advanced {
            widgets::hairline(ui, GAP_12);
            widgets::overline(ui, "Advanced");
            points_table(ui, &mut s, st.current().width, st.current().height);
        }
        commit(ui, st, &before, s, &others);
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
    let shown = source_ui::source_row(ui, &mut s, env);
    let picking_file = matches!((shown, &s.source.kind), ("Image", k) if !matches!(k, SourceKind::Image { .. }))
        || matches!((shown, &s.source.kind), ("Video", k) if !matches!(k, SourceKind::Video { .. }));
    let project_dir = st.path.as_deref().and_then(std::path::Path::parent);
    let aspect = st.current().aspect();
    match shown {
        "Image" => source_ui::image_controls(ui, &mut s, env, project_dir),
        "Video" => {
            if crate::video_ui::video_controls(ui, &mut s, env, project_dir) {
                source_ui::clear_pending(ui, s.id);
            }
        }
        "Camera" => source_ui::camera_controls(ui, &mut s, env),
        "Scene" => {
            let room = lumencast_core::people::surface_room(&st.project, s.id).is_some();
            let watched =
                !st.project.space.cameras.is_empty() || st.project.people.sim.enabled || st.project.people.sensors;
            let hint = if !room {
                Some("Calibrate the room to follow viewers (or measure the wall); the fixed viewer is used until then.")
            } else if !watched {
                Some("Calibrate a camera to follow viewers; the fixed viewer is used until then.")
            } else {
                None
            };
            scene_ui::controls(ui, &mut s, aspect, &mixed, hint)
        }
        "People" => crate::people_ui::controls(ui, &mut s, env, project_dir),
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
    if s.source.kind == SourceKind::Pattern && !picking_file && animated {
        widgets::command_slider_row(ui, "Speed", &mut s.source.speed, 0.0..=5.0, SPEED_MIN..=SPEED_MAX);
        widgets::command_slider_row(ui, "Size", &mut s.source.scale, 0.2..=4.0, SCALE_MIN..=SCALE_MAX);
    }
    if !picking_file && !matches!(s.source.kind, SourceKind::Image { .. }) {
        source_ui::react_controls(ui, &mut s, env, st.advanced);
    }
    crate::soft_edges_ui::controls(ui, &mut s, &mixed);
    if st.advanced {
        widgets::hairline(ui, GAP_12);
        widgets::overline(ui, "Advanced");
        points_table(ui, &mut s, st.current().width, st.current().height);
        if matches!(s.source.kind, SourceKind::Scene { .. }) && !picking_file {
            scene_ui::advanced(ui, &mut s, aspect);
        }
    }
    commit(ui, st, &before, s, &others);
}

/// Puts the edited primary surface back and copies the change onto the `others` selected, as
/// one undo step (one per drag), if anything changed.
fn commit(ui: &egui::Ui, st: &mut EditorState, before: &Surface, s: Surface, others: &[u32]) {
    if s != *before {
        st.checkpoint_gesture(ui.input(|i| i.pointer.any_down()));
        for other in others {
            if let Some(target) = st.project.surface_mut(*other) {
                apply_change(before, &s, target);
            }
        }
        if let Some(target) = st.project.surface_mut(s.id) {
            *target = s;
        }
    }
}

/// A mask has no look: it explains itself and offers to show content again.
fn mask_look(ui: &mut egui::Ui, s: &mut Surface) {
    let text = "Mask: pure black over every surface of this projector, whatever the list order. \
                Draw it round anything in front of the wall so it gets no light.";
    ui.label(RichText::new(text).color(TEXT_2));
    let (feather, grow) = (lumencast_core::surface::FEATHER_RANGE, lumencast_core::surface::GROW_RANGE);
    let e = &mut s.mask_edge;
    widgets::slider_row(ui, "Feather", egui::Slider::new(&mut e.feather, feather.0..=feather.1).suffix(" px"))
        .on_hover_text("A soft edge this many projector pixels wide (0: a hard edge)");
    widgets::slider_row(ui, "Grow", egui::Slider::new(&mut e.grow, grow.0..=grow.1).suffix(" px"))
        .on_hover_text("Moves the mask's edge out (more black) or in (less), in projector pixels");
    if ui.button("Make normal surface").on_hover_text("Show this surface's own look again").clicked() {
        s.role = Role::Content;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swatch_counts_match_the_patterns_shaders() {
        assert_eq!(uses_colours(Pattern::TestCard), 0);
        assert_eq!(uses_colours(Pattern::Solid), 1);
        assert_eq!(uses_colours(Pattern::Grid), 1, "outline grid uses colour A");
        assert_eq!(uses_colours(Pattern::Rings), 2);
        assert_eq!(uses_colours(Pattern::Pulse), 2);
    }
}
