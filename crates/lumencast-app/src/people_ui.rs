//! The Look section's controls for the sources that follow people: the effect (Silhouette,
//! Follow spot, Footsteps, Drawable wall), its settings, and the camera view shared by all four
//! (which camera, mirror, flip, crop and fit, picture or room). Live actions (Clear drawing,
//! Save drawing as PNG, open the Cameras panel) are handed back in [`SourceEnv`].

use eframe::egui::{self, RichText};
use lumencast_core::effects::{
    Backdrop, BrushStyle, CameraView, DrawingFx, FollowSpotFx, FootstepsFx, FxSpace, Palette, PalettePos, SilhouetteFx,
    SilhouetteStyle, SpotAt, ViewFit, BRUSH_RANGE, DRAW_FADE_RANGE, HOLD_RANGE, MAX_SWATCHES, REACH_RANGE,
    SPOT_SIZE_RANGE, STEP_FADE_RANGE, STEP_SIZE_RANGE, STEP_SPACING_RANGE, THRESHOLD_RANGE, TRAIL_RANGE,
};
use lumencast_core::source::{file_name, store_media, IMAGE_EXTENSIONS};
use lumencast_core::{SourceKind, Surface};

use crate::source_ui::SourceEnv;
use crate::theme::*;
use crate::widgets;

/// A live action asked for from the people controls this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PeopleAction {
    ClearDrawing,
    SaveDrawing,
    OpenCameras,
}

/// The effects offered under People, with the kind each one starts as.
fn effects() -> [(&'static str, SourceKind); 4] {
    [
        ("Silhouette", SourceKind::Silhouette(Box::default())),
        ("Follow spot", SourceKind::FollowSpot(FollowSpotFx::default())),
        ("Footsteps", SourceKind::Footsteps(FootstepsFx::default())),
        ("Drawable wall", SourceKind::Drawing(DrawingFx::default())),
    ]
}

fn unit(ui: &mut egui::Ui, label: &str, v: &mut f32) {
    widgets::slider_row(ui, label, egui::Slider::new(v, 0.0..=1.0));
}

/// A slider with its unit in the label ("Brush (m)"), so the value field stays narrow.
fn ranged(ui: &mut egui::Ui, label: &str, v: &mut f32, (lo, hi): (f32, f32), unit: &str) {
    let label = if unit.trim().is_empty() { label.to_string() } else { format!("{label} ({})", unit.trim()) };
    widgets::slider_row(ui, &label, egui::Slider::new(v, lo..=hi));
}

fn colours(ui: &mut egui::Ui, s: &mut Surface, label: &str) {
    widgets::labelled(ui, label, |ui| {
        for color in [&mut s.source.color_a, &mut s.source.color_b] {
            let mut edit = *color;
            if ui.color_edit_button_rgb(&mut edit).changed() {
                *color = edit;
            }
        }
    });
}

/// The effect picker and its settings.
pub fn controls(ui: &mut egui::Ui, s: &mut Surface, env: &mut SourceEnv, project_dir: Option<&std::path::Path>) {
    let current = s.source.kind.label();
    widgets::labelled(ui, "Effect", |ui| {
        egui::ComboBox::from_id_salt(("people-effect", s.id)).width(168.0).selected_text(current).show_ui(ui, |ui| {
            for (label, kind) in effects() {
                if ui.selectable_label(current == label, label).clicked() && current != label {
                    let view = s.source.kind.camera_view().cloned();
                    s.source.kind = kind;
                    if let (Some(v), Some(slot)) = (view, s.source.kind.camera_view_mut()) {
                        *slot = v;
                    }
                }
            }
        });
    });
    let id = s.id;
    let label = match &mut s.source.kind {
        SourceKind::Silhouette(fx) => {
            silhouette(ui, id, fx, project_dir);
            (fx.palette == Palette::Surface).then_some("Colours")
        }
        SourceKind::FollowSpot(fx) => {
            spot(ui, id, fx);
            Some("Colours")
        }
        SourceKind::Footsteps(fx) => {
            steps(ui, fx);
            Some("Left, right")
        }
        SourceKind::Drawing(fx) => {
            drawing(ui, fx, env);
            Some("Left, right")
        }
        _ => None,
    };
    if let Some(label) = label {
        colours(ui, s, label);
    }
    if let Some(view) = s.source.kind.camera_view_mut() {
        camera_view(ui, id, view, env);
    }
}

fn silhouette(ui: &mut egui::Ui, id: u32, fx: &mut SilhouetteFx, project_dir: Option<&std::path::Path>) {
    widgets::labelled(ui, "Style", |ui| {
        egui::ComboBox::from_id_salt(("sil-style", id)).width(168.0).selected_text(fx.style.label()).show_ui(
            ui,
            |ui| {
                for st in SilhouetteStyle::ALL {
                    ui.selectable_value(&mut fx.style, st, st.label());
                }
            },
        );
    });
    widgets::labelled(ui, "Palette", |ui| {
        egui::ComboBox::from_id_salt(("sil-palette", id)).width(168.0).selected_text(fx.palette.label()).show_ui(
            ui,
            |ui| {
                for p in Palette::ALL {
                    ui.selectable_value(&mut fx.palette, p, p.label());
                }
            },
        );
    });
    for (label, name) in fx.style_sliders() {
        if let Some(v) = fx.param_mut(name) {
            unit(ui, label, v);
        }
    }
    match fx.style {
        SilhouetteStyle::Neon => {
            let mut lines = fx.lines as f32;
            if widgets::slider_row(ui, "Lines", egui::Slider::new(&mut lines, 1.0..=3.0).step_by(1.0)).changed() {
                fx.lines = lines.round().clamp(1.0, 3.0) as u32;
            }
        }
        SilhouetteStyle::Ripples => {
            ui.checkbox(&mut fx.distort, "Bend the backdrop instead of drawing light");
        }
        SilhouetteStyle::Reveal => {
            ui.checkbox(&mut fx.cutout, "Cut-out: show it everywhere except the people");
        }
        _ => {}
    }
    if fx.style == SilhouetteStyle::Reveal || (fx.style == SilhouetteStyle::Ripples && fx.distort) {
        backdrop(ui, id, fx, project_dir);
    }
    ui.horizontal(|ui| {
        if fx.style != SilhouetteStyle::Echoes {
            ui.checkbox(&mut fx.echo, "Echo trail");
        }
        if fx.style != SilhouetteStyle::Neon {
            ui.checkbox(&mut fx.outline, "Outline");
        }
    });
    if fx.echo || fx.style == SilhouetteStyle::Echoes {
        ranged(ui, "Trail", &mut fx.trail, TRAIL_RANGE, " s");
    }
    ranged(ui, "Mask level", &mut fx.threshold, THRESHOLD_RANGE, "");
    unit(ui, "Feather", &mut fx.feather);
}

fn backdrop(ui: &mut egui::Ui, id: u32, fx: &mut SilhouetteFx, project_dir: Option<&std::path::Path>) {
    let labels = ["Pattern", "Image", "Video"];
    let selected = match fx.backdrop {
        Backdrop::Pattern => 0,
        Backdrop::Image { .. } => 1,
        Backdrop::Video { .. } => 2,
    };
    ui.label(RichText::new("Shows through").color(TEXT_2));
    let picked = ui.push_id(("backdrop", id), |ui| {
        widgets::segmented(ui, &labels, Some(selected), egui::vec2(280.0 / 3.0, CONTROL_H))
    });
    if let Some(i) = picked.inner {
        let pick = |filter: &str, ext: &[&str]| {
            let file = rfd::FileDialog::new().add_filter(filter, ext).pick_file()?;
            Some(store_media(project_dir, &file))
        };
        match i {
            0 => fx.backdrop = Backdrop::Pattern,
            1 => {
                if let Some(path) = pick("PNG or JPEG image", &IMAGE_EXTENSIONS) {
                    fx.backdrop = Backdrop::Image { path };
                }
            }
            _ => {
                let chosen = pick("Movie (MP4 or MOV)", &lumencast_core::effects::VIDEO_EXTENSIONS)
                    .or_else(|| crate::video_ui::sample_clips().first().map(|(_, p)| p.to_string_lossy().into_owned()));
                if let Some(path) = chosen {
                    fx.backdrop = Backdrop::Video { path };
                }
            }
        }
    }
    let note = match &fx.backdrop {
        Backdrop::Pattern => "The surface's own pattern (its Pattern settings).".to_string(),
        Backdrop::Image { path } | Backdrop::Video { path } => file_name(path).to_string(),
    };
    ui.label(RichText::new(note).font(caption()).color(TEXT_3)).on_hover_text(format!("S{id}"));
}

fn spot(ui: &mut egui::Ui, id: u32, fx: &mut FollowSpotFx) {
    ranged(ui, "Size", &mut fx.size, SPOT_SIZE_RANGE, " m");
    unit(ui, "Softness", &mut fx.softness);
    unit(ui, "Intensity", &mut fx.intensity);
    widgets::labelled(ui, "On the", |ui| {
        egui::ComboBox::from_id_salt(("spot-at", id)).width(168.0).selected_text(fx.at.label()).show_ui(ui, |ui| {
            for a in SpotAt::ALL {
                ui.selectable_value(&mut fx.at, a, a.label());
            }
        });
    });
}

fn steps(ui: &mut egui::Ui, fx: &mut FootstepsFx) {
    ranged(ui, "Every", &mut fx.spacing, STEP_SPACING_RANGE, " m");
    ranged(ui, "Fade", &mut fx.fade, STEP_FADE_RANGE, " s");
    ranged(ui, "Size", &mut fx.size, STEP_SIZE_RANGE, " m");
}

fn drawing(ui: &mut egui::Ui, fx: &mut DrawingFx, env: &mut SourceEnv) {
    let styles = ["Marker", "Spray"];
    let cur = usize::from(fx.style == BrushStyle::Spray);
    widgets::labelled(ui, "Brush", |ui| {
        let picked =
            ui.push_id("brush-style", |ui| widgets::segmented(ui, &styles, Some(cur), egui::vec2(72.0, CONTROL_H)));
        if let Some(i) = picked.inner {
            fx.style = if i == 0 { BrushStyle::Marker } else { BrushStyle::Spray };
        }
    });
    ranged(ui, "Size", &mut fx.brush, BRUSH_RANGE, " m");
    if fx.style == BrushStyle::Spray {
        unit(ui, "Spread", &mut fx.spread);
    }
    ranged(ui, "Fade", &mut fx.fade, DRAW_FADE_RANGE, " s");
    ui.label(RichText::new("Fade 0 keeps strokes until cleared.").font(caption()).color(TEXT_3));
    ranged(ui, "Reach", &mut fx.reach, REACH_RANGE, " m");
    ranged(ui, "Hold", &mut fx.hold, HOLD_RANGE, " s");
    if fx.style == BrushStyle::Spray {
        ui.checkbox(&mut fx.drips, "Let heavy paint drip").on_hover_text("Thin runs trickle down where spray pools");
    }
    palette_controls(ui, fx);
    ui.horizontal(|ui| {
        if ui.button("Clear drawing").clicked() {
            env.people_action = Some(PeopleAction::ClearDrawing);
        }
        if ui.button("Save as PNG…").on_hover_text("Strokes are not saved with the project").clicked() {
            env.people_action = Some(PeopleAction::SaveDrawing);
        }
    });
}

/// The on-wall colour palette: on/off, where it sits, and the editable swatches.
fn palette_controls(ui: &mut egui::Ui, fx: &mut DrawingFx) {
    widgets::hairline(ui, GAP_8);
    ui.checkbox(&mut fx.palette.on, "Colour palette on the wall")
        .on_hover_text("A strip of swatches people hover over to pick a colour");
    if !fx.palette.on {
        return;
    }
    let places = ["Bottom", "Top"];
    let cur = usize::from(fx.palette.position == PalettePos::Top);
    widgets::labelled(ui, "Strip", |ui| {
        let picked =
            ui.push_id("palette-pos", |ui| widgets::segmented(ui, &places, Some(cur), egui::vec2(64.0, CONTROL_H)));
        if let Some(i) = picked.inner {
            fx.palette.position = if i == 0 { PalettePos::Bottom } else { PalettePos::Top };
        }
    });
    ui.horizontal_wrapped(|ui| {
        for color in &mut fx.palette.colors {
            let mut edit = *color;
            if ui.color_edit_button_rgb(&mut edit).changed() {
                *color = edit;
            }
        }
    });
    ui.horizontal(|ui| {
        if fx.palette.colors.len() < MAX_SWATCHES && ui.button("Add colour").clicked() {
            fx.palette.colors.push(*fx.palette.colors.last().unwrap_or(&[1.0, 1.0, 1.0]));
        }
        if fx.palette.colors.len() > 1 && ui.button("Remove last").clicked() {
            fx.palette.colors.pop();
        }
    });
    ui.label(RichText::new("Hover a swatch to paint in that colour.").font(caption()).color(TEXT_3));
}

fn camera_view(ui: &mut egui::Ui, id: u32, view: &mut CameraView, env: &mut SourceEnv) {
    widgets::hairline(ui, GAP_8);
    let names = env.cameras.device_names();
    widgets::labelled(ui, "Camera", |ui| {
        let shown = crate::cameras_panel::camera_label(&view.camera);
        egui::ComboBox::from_id_salt(("fx-camera", id)).width(168.0).selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut view.camera, None, "Default camera");
            for n in &names {
                ui.selectable_value(&mut view.camera, Some(n.clone()), n);
            }
            for extra in env.people_cameras.iter().filter(|c| c.is_some()) {
                if !names.iter().any(|n| Some(n) == extra.as_ref()) {
                    ui.selectable_value(&mut view.camera, extra.clone(), crate::cameras_panel::camera_label(extra));
                }
            }
        });
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut view.mirror, "Mirror").on_hover_text("On for a camera that faces the people");
        ui.checkbox(&mut view.flip, "Flip");
        let fits = ["Fill", "Stretch"];
        let i = usize::from(view.fit == ViewFit::Stretch);
        let picked = ui.push_id(("fit", id), |ui| widgets::segmented(ui, &fits, Some(i), egui::vec2(60.0, CONTROL_H)));
        if let Some(i) = picked.inner {
            view.fit = if i == 0 { ViewFit::Fill } else { ViewFit::Stretch };
        }
    });
    widgets::labelled(ui, "Placement", |ui| {
        egui::ComboBox::from_id_salt(("fx-space", id)).width(168.0).selected_text(view.space.label()).show_ui(
            ui,
            |ui| {
                for sp in FxSpace::ALL {
                    ui.selectable_value(&mut view.space, sp, sp.label());
                }
            },
        );
    });
    let mut crop = view.crop;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Crop").color(TEXT_2));
        for (v, name) in crop.iter_mut().zip(["x0", "y0", "x1", "y1"]) {
            ui.add(egui::DragValue::new(v).range(0.0..=1.0).speed(0.005).max_decimals(2).prefix(format!("{name} ")));
        }
    });
    if crop[2] - crop[0] >= 0.05 && crop[3] - crop[1] >= 0.05 {
        view.crop = crop;
    }
    if let Some(line) = &env.people_status {
        ui.label(RichText::new(line).font(caption()).color(TEXT_2));
    }
    if ui.button("Open Cameras panel").clicked() {
        env.people_action = Some(PeopleAction::OpenCameras);
    }
}
