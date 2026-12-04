//! The Look section's source controls: Pattern | Image | Camera, and React to movement. Called
//! from `inspector::look_section`, which owns the undo step for every change made here.

use std::path::Path;

use eframe::egui::{self, RichText, Vec2};
use lumencast_core::source::{file_name, store_media, IMAGE_EXTENSIONS};
use lumencast_core::{React, ReactTarget, SourceKind, Surface};
use lumencast_render::ImageStatus;

use crate::cameras::{CameraState, Cameras, NO_PROMPT};
use crate::theme::{CONTROL_H, TEXT_2};
use crate::widgets;

/// What the source controls need from the app besides the surface itself.
pub struct SourceEnv<'a> {
    pub cameras: &'a mut Cameras,
    /// How the selected surface's image file is doing, from the renderer.
    pub image: Option<ImageStatus>,
}

/// Remembers that the user picked Image for a surface but has not chosen a file yet (the surface
/// keeps showing its old content until a file is chosen or dropped).
fn pending_image(surface: u32) -> egui::Id {
    egui::Id::unique(("lumencast-image-pending", surface))
}

/// The last scene a surface showed in this session, so Scene brings back its settings.
fn last_scene(surface: u32) -> egui::Id {
    egui::Id::unique(("lumencast-last-scene", surface))
}

/// The segmented `Pattern | Image | Camera | Scene` row. Returns true while Image is picked
/// without a file yet.
pub fn source_row(ui: &mut egui::Ui, s: &mut Surface, env: &mut SourceEnv) -> bool {
    let pending_id = pending_image(s.id);
    let mut pending = ui.data(|d| d.get_temp::<bool>(pending_id)).unwrap_or(false)
        && !matches!(s.source.kind, SourceKind::Image { .. });
    if matches!(s.source.kind, SourceKind::Scene { .. }) {
        let kind = s.source.kind.clone();
        ui.data_mut(|d| d.insert_temp(last_scene(s.id), kind));
    }
    let current = if pending { "Image" } else { s.source.kind.label() };
    ui.label(RichText::new("Source").color(TEXT_2));
    let labels = ["Pattern", "Image", "Camera", "Scene"];
    let selected = labels.iter().position(|l| *l == current);
    if let Some(label) = widgets::segmented(ui, &labels, selected, Vec2::new(70.0, CONTROL_H)).map(|i| labels[i]) {
        pending = false;
        match label {
            "Pattern" => s.source.kind = SourceKind::Pattern,
            "Camera" => {
                s.source.kind = SourceKind::camera();
                // A click in the editor is the right moment for the OS camera prompt.
                env.cameras.request_access();
            }
            "Scene" => {
                let remembered = ui.data(|d| d.get_temp::<SourceKind>(last_scene(s.id)));
                s.source.kind = remembered.unwrap_or_else(|| SourceKind::scene(lumencast_core::ScenePreset::Window));
            }
            _ => pending = true,
        }
    }
    ui.data_mut(|d| d.insert_temp(pending_id, pending));
    pending
}

/// Lets the user pick a PNG or JPEG; the path is stored relative to the project when inside its
/// folder.
fn choose_image(project_dir: Option<&Path>) -> Option<String> {
    let file = rfd::FileDialog::new().add_filter("PNG or JPEG image", &IMAGE_EXTENSIONS).pick_file()?;
    Some(store_media(project_dir, &file))
}

/// File name, size or problem, and the Choose / Locate / Remove buttons.
pub fn image_controls(ui: &mut egui::Ui, s: &mut Surface, env: &SourceEnv, project_dir: Option<&Path>) {
    let SourceKind::Image { path } = &s.source.kind else {
        ui.label(RichText::new("Drop a PNG or JPG on the surface, or choose a file.").weak());
        if ui.button("Choose file…").clicked() {
            if let Some(path) = choose_image(project_dir) {
                s.source.kind = SourceKind::Image { path };
                ui.data_mut(|d| d.insert_temp(pending_image(s.id), false));
            }
        }
        return;
    };
    let name = file_name(path).to_string();
    let (text, locate) = match &env.image {
        Some(ImageStatus::Ready { width, height }) => (RichText::new(format!("{name} · {width}×{height}")), false),
        Some(ImageStatus::Missing(_)) => {
            (RichText::new(format!("{name} can't be found.")).color(ui.visuals().warn_fg_color), true)
        }
        Some(ImageStatus::Unreadable(_)) => {
            let text = format!("{name} can't be read (PNG or JPG only).");
            (RichText::new(text).color(ui.visuals().error_fg_color), true)
        }
        Some(ImageStatus::Loading) | None => (RichText::new(format!("{name} · loading…")).weak(), false),
    };
    ui.label(text).on_hover_text(path.as_str());
    ui.horizontal(|ui| {
        if ui.button(if locate { "Locate…" } else { "Replace…" }).clicked() {
            if let Some(path) = choose_image(project_dir) {
                s.source.kind = SourceKind::Image { path };
            }
        }
        if ui.button("Remove").on_hover_text("Show the pattern again").clicked() {
            s.source.kind = SourceKind::Pattern;
        }
    });
}

/// A dropdown of connected cameras; `None` is the first camera found.
fn camera_combo(ui: &mut egui::Ui, salt: (&str, u32), device: &mut Option<String>, names: &[String]) {
    let shown = device.clone().unwrap_or_else(|| "Default camera".into());
    egui::ComboBox::from_id_salt(salt).width(220.0).selected_text(shown).show_ui(ui, |ui| {
        ui.selectable_value(device, None, "Default camera").on_hover_text("The first camera found");
        for name in names {
            ui.selectable_value(device, Some(name.clone()), name);
        }
        if let Some(missing) = device.clone().filter(|d| !names.contains(d)) {
            ui.selectable_value(device, Some(missing.clone()), format!("{missing} (not connected)"));
        }
    });
}

/// One line about the camera, in the wording of the design spec, with its one action.
fn camera_state_line(ui: &mut egui::Ui, cameras: &mut Cameras, device: Option<&str>) {
    let (warn, error) = (ui.visuals().warn_fg_color, ui.visuals().error_fg_color);
    let settings_button = |ui: &mut egui::Ui| {
        if ui.button("Open system settings").clicked() {
            if let Err(e) = lumencast_camera::open_privacy_settings() {
                log::warn!("{e}");
            }
        }
    };
    match cameras.state(device) {
        CameraState::NeedsAccess => {
            ui.label("Lumencast needs to use the camera.");
            if ui.button("Allow camera").clicked() {
                cameras.request_access();
            }
        }
        CameraState::Asking => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Asking macOS…").weak());
            });
        }
        CameraState::NoPrompt => {
            ui.label(RichText::new(NO_PROMPT).color(warn));
            ui.horizontal(|ui| {
                settings_button(ui);
                if ui.button("Try again").clicked() {
                    cameras.request_access();
                }
            });
        }
        CameraState::AccessOff => {
            ui.label(RichText::new("Camera access is turned off for Lumencast.").color(warn));
            settings_button(ui);
        }
        CameraState::Starting => {
            ui.label(RichText::new("Starting camera…").weak());
        }
        CameraState::Live => {}
        CameraState::Lost => {
            ui.label(RichText::new("Camera disconnected. Showing the last picture.").color(warn));
        }
        CameraState::NotFound => {
            ui.label(RichText::new("No camera found. Plug one in or pick another source.").color(warn));
        }
        CameraState::Problem(e) => {
            ui.label(RichText::new(format!("Camera problem: {e}")).color(error));
        }
    }
}

/// Camera dropdown, Mirror and the camera's state.
pub fn camera_controls(ui: &mut egui::Ui, s: &mut Surface, env: &mut SourceEnv) {
    let names = env.cameras.device_names();
    let SourceKind::Camera { device, mirror } = &mut s.source.kind else { return };
    ui.horizontal(|ui| {
        ui.label("Camera");
        camera_combo(ui, ("camera-device", s.id), device, &names);
    });
    ui.checkbox(mirror, "Mirror").on_hover_text("Flip the picture left to right, like a mirror");
    let device = device.clone();
    camera_state_line(ui, env.cameras, device.as_deref());
}

/// "React to movement": the switch, and when on the camera, meter, sensitivity and target.
pub fn react_controls(ui: &mut egui::Ui, s: &mut Surface, env: &mut SourceEnv, advanced: bool) {
    let mut on = s.react.is_some();
    if widgets::switch_row(ui, &mut on, "React to movement").changed() {
        s.react = on.then(React::default);
        if on {
            env.cameras.request_access();
        }
    }
    ui.label(RichText::new("Movement seen by the camera drives this surface.").small().color(TEXT_2));
    let shows_camera = matches!(s.source.kind, SourceKind::Camera { .. });
    let camera = s.camera().map(|d| d.map(str::to_string));
    let Some(react) = s.react.as_mut() else { return };
    if !shows_camera {
        let names = env.cameras.device_names();
        ui.horizontal(|ui| {
            ui.label("Camera");
            camera_combo(ui, ("react-device", s.id), &mut react.device, &names);
        });
        camera_state_line(ui, env.cameras, react.device.as_deref());
    }
    let level = camera.map_or(0.0, |d| env.cameras.level(d.as_deref(), react.sensitivity));
    ui.add(
        egui::ProgressBar::new(level)
            .desired_height(12.0)
            .desired_width(ui.available_width())
            .fill(crate::theme::ACCENT),
    )
    .on_hover_text(format!("Movement right now: {:.0} %", level * 100.0));
    widgets::slider_row(ui, "Sensitivity", egui::Slider::new(&mut react.sensitivity, 0.0..=1.0));
    ui.horizontal(|ui| {
        ui.label("Movement changes");
        egui::ComboBox::from_id_salt(("react-target", s.id)).selected_text(react.target.label()).show_ui(ui, |ui| {
            for t in ReactTarget::ALL {
                let usable = t == ReactTarget::Brightness || !shows_camera;
                ui.add_enabled_ui(usable, |ui| ui.selectable_value(&mut react.target, t, t.label()))
                    .response
                    .on_disabled_hover_text("Speed and size change patterns only");
            }
        });
    });
    if advanced {
        widgets::slider_row(ui, "Rest level", egui::Slider::new(&mut react.rest, 0.0..=1.0))
            .on_hover_text("How much of the effect is left when nothing moves");
    }
}
