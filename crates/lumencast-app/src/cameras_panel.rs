//! The Cameras panel: every camera that watches people (plugged-in webcams, network cameras,
//! movie files played as cameras, the simulation's virtual cameras) as a grid of live pictures
//! with what the people pipeline sees drawn over them (people and their ids, pose skeletons, the
//! silhouette mask, the calibrated floor grid and room positions), plus each camera's tracking
//! settings, "Learn empty room" and "Record test clip". Cameras listed here run while the panel
//! is open; the OS camera prompt only ever comes from a click here. "Add phone camera" shows the
//! QR code a phone scans to send its camera (`phone_camera_live.rs`).

use std::collections::HashMap;

use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke, Vec2};
use lumencast_core::people::{camera_project_floor, CameraPeople, SKELETON};
use lumencast_core::people_setup::{SimMotion, TrackMode, VirtualCamera, MAX_SIM_PEOPLE, VIDEO_CAMERA, VIRTUAL_CAMERA};
use lumencast_core::source::store_media;

use crate::app::App;
use crate::people::{people_cameras, Picture, Recorder};
use crate::theme::*;
use crate::widgets;

/// Thumbnail width in points (pictures are drawn 16:9 or their own shape).
const TILE_W: f32 = 300.0;
/// Longest side of thumbnail textures (pictures are shrunk on the CPU before upload).
const THUMB_MAX: u32 = 384;

/// What the panel draws over the pictures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overlays {
    pub people: bool,
    pub skeletons: bool,
    pub mask: bool,
    pub grid: bool,
    pub room: bool,
}

impl Default for Overlays {
    fn default() -> Self {
        Self { people: true, skeletons: true, mask: false, grid: true, room: true }
    }
}

/// The panel's own state.
#[derive(Default)]
pub struct CamerasPanel {
    pub open: bool,
    pub overlays: Overlays,
    /// The camera shown large, if any.
    pub big: Option<Option<String>>,
    url: String,
    thumbs: HashMap<Option<String>, (egui::TextureHandle, u64)>,
    masks: HashMap<Option<String>, (egui::TextureHandle, u64)>,
}

fn shrink(p: &Picture) -> egui::ColorImage {
    let step = (p.width.max(p.height) / THUMB_MAX).max(1);
    let (w, h) = ((p.width / step).max(1), (p.height / step).max(1));
    let mut px = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let i = (((y * step) * p.width + x * step) * 4) as usize;
            let c = p.rgba.get(i..i + 4).unwrap_or(&[0, 0, 0, 255]);
            px.push(Color32::from_rgb(c[0], c[1], c[2]));
        }
    }
    egui::ColorImage::new([w as usize, h as usize], px)
}

fn mask_image(c: &CameraPeople) -> Option<(egui::ColorImage, u64)> {
    let m = c.mask.as_ref()?;
    let tint = if c.mask_is_fallback { Color32::from_rgb(255, 170, 60) } else { Color32::from_rgb(60, 220, 255) };
    let pixels = m.alpha.iter().map(|a| Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), a / 2)).collect();
    let size = [m.width as usize, m.height as usize];
    Some((egui::ColorImage::new(size, pixels), m.counter))
}

/// A short name for a camera key.
pub fn camera_label(key: &Option<String>) -> String {
    match key.as_deref() {
        None => "Default camera".into(),
        Some(k) if k.starts_with(VIDEO_CAMERA) => {
            format!("{} (video)", lumencast_core::source::file_name(&k[VIDEO_CAMERA.len()..]))
        }
        Some(k) if k.starts_with(VIRTUAL_CAMERA) => format!("{} (SIM)", &k[VIRTUAL_CAMERA.len()..]),
        Some(k) if lumencast_camera::phone_name(k).is_some() => {
            format!("Phone: {}", lumencast_camera::phone_name(k).unwrap_or_default())
        }
        Some(k) => k.to_string(),
    }
}

impl App {
    /// The cameras the panel lists: the project's people cameras and the virtual cameras.
    fn panel_cameras(&self) -> Vec<Option<String>> {
        let mut keys = people_cameras(&self.st.project, &[]);
        if self.st.project.people.sim.enabled {
            for c in &self.st.project.people.sim.cameras {
                if !keys.contains(&Some(c.key())) {
                    keys.push(Some(c.key()));
                }
            }
        }
        keys
    }

    pub(crate) fn cameras_panel(&mut self, ctx: &egui::Context) {
        if !self.ui.cameras.open {
            self.people.panel.clear();
            self.people.panel_masks = false;
            return;
        }
        let keys = self.panel_cameras();
        self.people.panel = keys.clone();
        self.people.panel_masks = self.ui.cameras.overlays.mask;
        let mut open = true;
        egui::Window::new(RichText::new("Cameras").font(emphasis()))
            .open(&mut open)
            .resizable(true)
            .collapsible(true)
            .default_width(2.0 * TILE_W + 40.0)
            .default_height(560.0)
            .show(ctx, |ui| {
                // The toolbar scrolls with the tiles: with the phone camera card open it is tall,
                // and a fixed toolbar left the tiles a sliver of the window.
                egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                    self.cameras_toolbar(ui);
                    ui.add_space(GAP_4);
                    if keys.is_empty() {
                        ui.label(
                            RichText::new(
                                "No camera watches people yet. Add a webcam, a network camera or a video file above, \
                                 or turn on Simulate people.",
                            )
                            .color(TEXT_2),
                        );
                    }
                    if let Some(big) = self.ui.cameras.big.clone().filter(|b| keys.contains(b)) {
                        ui.push_id("big", |ui| self.camera_tile(ui, &big, 2.0 * TILE_W + GAP_8));
                        ui.add_space(GAP_8);
                    }
                    ui.horizontal_wrapped(|ui| {
                        for key in &keys {
                            ui.push_id(("tile", key), |ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(TILE_W);
                                    self.camera_tile(ui, key, TILE_W);
                                });
                            });
                        }
                    });
                });
            });
        self.ui.cameras.open = open;
    }

    fn cameras_toolbar(&mut self, ui: &mut egui::Ui) {
        let locked = self.st.locked();
        ui.add_enabled_ui(!locked, |ui| {
            ui.horizontal(|ui| {
                let names = self.cameras.device_names();
                ui.menu_button("Add camera", |ui| {
                    let add = |key: Option<String>, app: &mut App| {
                        app.st.checkpoint();
                        app.st.project.people.camera_mut(key.as_deref()).tracking = true;
                        app.cameras.request_access();
                    };
                    if ui.button("Default camera").clicked() {
                        add(None, self);
                        ui.close();
                    }
                    for n in &names {
                        if ui.button(n).clicked() {
                            add(Some(n.clone()), self);
                            ui.close();
                        }
                    }
                    if names.is_empty() {
                        ui.label(RichText::new("No webcam listed yet (allow camera access first).").weak());
                    }
                });
                if ui.button("Add video as camera…").on_hover_text("A movie file goes through the same pipeline as a webcam").clicked() {
                    let dialog = rfd::FileDialog::new().add_filter("Movie", &lumencast_core::effects::VIDEO_EXTENSIONS);
                    if let Some(file) = dialog.pick_file() {
                        let dir = self.st.path.as_deref().and_then(std::path::Path::parent);
                        let key = format!("{VIDEO_CAMERA}{}", store_media(dir, &file));
                        self.st.checkpoint();
                        self.st.project.people.camera_mut(Some(&key)).tracking = true;
                    }
                }
                self.phone_camera_button(ui);
            });
            self.phone_camera_card(ui);
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.ui.cameras.url).hint_text("http://… MJPEG camera").desired_width(220.0));
                let url = self.ui.cameras.url.trim().to_string();
                let ok = url.starts_with("http://") || url.starts_with("https://");
                if ui.add_enabled(ok, egui::Button::new("Add camera URL")).clicked() {
                    self.st.checkpoint();
                    self.st.project.people.camera_mut(Some(&url)).tracking = true;
                    self.ui.cameras.url.clear();
                }
            });
            ui.horizontal(|ui| {
                let mut sim = self.st.project.people.sim.clone();
                let wall = self.st.project.space.wall_width();
                ui.checkbox(&mut sim.enabled, "Simulate people").on_hover_text("Mannequins in the 3D room, seen by virtual cameras");
                ui.add_enabled_ui(sim.enabled, |ui| {
                    ui.add(egui::DragValue::new(&mut sim.people).range(1..=MAX_SIM_PEOPLE).suffix(" people"));
                    egui::ComboBox::from_id_salt("sim-motion").width(110.0).selected_text(sim.motion.label()).show_ui(ui, |ui| {
                        for m in SimMotion::ALL {
                            ui.selectable_value(&mut sim.motion, m, m.label());
                        }
                    });
                    if ui.button("Add virtual camera").clicked() {
                        let cam = VirtualCamera::for_wall(sim.next_name(), wall, sim.cameras.len());
                        sim.cameras.push(cam);
                    }
                });
                if sim != self.st.project.people.sim {
                    if sim.cameras.is_empty() {
                        sim.cameras.push(VirtualCamera::for_wall("Cam 1".into(), wall, 0));
                    }
                    self.st.checkpoint();
                    self.st.project.people.sim = sim;
                }
            });
            let sim = &mut self.st.project.people.sim;
            if sim.enabled {
                ui.horizontal(|ui| {
                    let (mut models, mut show) = (sim.through_models, sim.allow_in_show);
                    ui.checkbox(&mut models, "Through the real models")
                        .on_hover_text("Feed the virtual cameras' pictures to the pose and silhouette models instead of exact keypoints");
                    ui.checkbox(&mut show, "Allow simulation in Show").on_hover_text("Off: the locked show never sees simulated people");
                    if (models, show) != (sim.through_models, sim.allow_in_show) {
                        sim.through_models = models;
                        sim.allow_in_show = show;
                    }
                });
            }
            let mut sensors = self.st.project.people.sensors;
            if ui.checkbox(&mut sensors, "Listen for sensors (ESP32 radar, phones, tools on UDP 9100)").changed() {
                self.st.checkpoint();
                self.st.project.people.sensors = sensors;
            }
        });
        let o = &mut self.ui.cameras.overlays;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Show").color(TEXT_2));
            ui.checkbox(&mut o.people, "People");
            ui.checkbox(&mut o.skeletons, "Skeletons");
            ui.checkbox(&mut o.mask, "Silhouette");
            ui.checkbox(&mut o.grid, "Floor grid");
            ui.checkbox(&mut o.room, "Room positions");
        });
    }

    fn camera_tile(&mut self, ui: &mut egui::Ui, key: &Option<String>, width: f32) {
        let frame = self.people.frame();
        let view = frame.cameras.iter().find(|c| c.key == *key).cloned();
        let picture = self.people.picture(key).cloned();
        let aspect = picture.as_ref().map_or(16.0 / 9.0, |p| p.width as f32 / p.height.max(1) as f32);
        let size = Vec2::new(width, width / aspect.clamp(0.5, 3.0));
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, RADIUS_CONTROL, RASTER);
        if let Some(p) = &picture {
            let stale = self.ui.cameras.thumbs.get(key).is_none_or(|(_, c)| *c != p.counter);
            if stale {
                let img = shrink(p);
                match self.ui.cameras.thumbs.get_mut(key) {
                    Some((tex, c)) => {
                        tex.set(img, egui::TextureOptions::LINEAR);
                        *c = p.counter;
                    }
                    None => {
                        let tex = ui.ctx().load_texture(format!("camera {key:?}"), img, egui::TextureOptions::LINEAR);
                        self.ui.cameras.thumbs.insert(key.clone(), (tex, p.counter));
                    }
                }
            }
            if let Some((tex, _)) = self.ui.cameras.thumbs.get(key) {
                // Shown as tracking sees it (Mirror flips it back), so the people, masks and the
                // floor grid drawn on top line up with it.
                let mirrored = self.st.project.people.camera(key.as_deref()).mirror;
                let uv = if mirrored {
                    Rect::from_min_max(Pos2::new(1.0, 0.0), Pos2::new(0.0, 1.0))
                } else {
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))
                };
                painter.image(tex.id(), rect, uv, Color32::WHITE);
            }
        } else {
            let text = match key.as_deref() {
                Some(k) if k.starts_with(VIDEO_CAMERA) => {
                    self.people.video_error(k).unwrap_or_else(|| "Opening the video…".into())
                }
                Some(k) if k.starts_with(VIRTUAL_CAMERA) => "Simulated people (turn on Simulate people)".into(),
                Some(k) if lumencast_camera::phone_name(k).is_some() => {
                    "Waiting for the phone: Add phone camera, scan the QR code, Start camera".into()
                }
                _ => match self.cameras.state(key.as_deref()) {
                    crate::cameras::CameraState::Live | crate::cameras::CameraState::Starting => {
                        "Starting camera…".into()
                    }
                    crate::cameras::CameraState::NeedsAccess => "Camera access not asked for yet".into(),
                    crate::cameras::CameraState::AccessOff | crate::cameras::CameraState::NoPrompt => {
                        "Camera access is off for Lumencast".into()
                    }
                    crate::cameras::CameraState::NotFound => "Camera not found".into(),
                    crate::cameras::CameraState::Lost => "Camera disconnected".into(),
                    crate::cameras::CameraState::Asking => "Asking macOS…".into(),
                    crate::cameras::CameraState::Problem(e) => e,
                },
            };
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, text, caption(), TEXT_3);
        }
        if let Some(v) = &view {
            self.draw_overlays(ui, &painter, rect, key, v);
        }
        if resp.clicked() {
            self.ui.cameras.big = if self.ui.cameras.big.as_ref() == Some(key) { None } else { Some(key.clone()) };
        }
        let resp = resp.on_hover_text("Click to enlarge");
        let _ = resp;
        self.tile_info(ui, key, view.as_ref());
    }

    fn draw_overlays(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        rect: Rect,
        key: &Option<String>,
        v: &CameraPeople,
    ) {
        let o = self.ui.cameras.overlays;
        let at = |p: glam::Vec2| rect.min + Vec2::new(p.x * rect.width(), p.y * rect.height());
        if o.mask {
            if let Some((img, counter)) = mask_image(v) {
                let stale = self.ui.cameras.masks.get(key).is_none_or(|(_, c)| *c != counter);
                if stale {
                    match self.ui.cameras.masks.get_mut(key) {
                        Some((tex, c)) => {
                            tex.set(img, egui::TextureOptions::LINEAR);
                            *c = counter;
                        }
                        None => {
                            let tex = ui.ctx().load_texture(format!("mask {key:?}"), img, egui::TextureOptions::LINEAR);
                            self.ui.cameras.masks.insert(key.clone(), (tex, counter));
                        }
                    }
                }
                if let Some((tex, _)) = self.ui.cameras.masks.get(key) {
                    painter.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
            }
        }
        // "Show mask" of the people masks fed by this camera (the processed mask: grown, held).
        let fed: Vec<u32> =
            self.pmask.masks.iter().filter(|(_, m)| m.camera.as_ref() == Some(&v.key)).map(|(id, _)| *id).collect();
        for id in fed {
            if let Some((tex, _)) = self.pmask.preview_texture(ui.ctx(), id) {
                painter.image(tex, rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
        }
        if o.grid {
            if let Some(cal) = &v.calibration {
                // The same floor grid and main wall as the camera wizard's live check.
                crate::camera_wizard_ui::draw_room_lines(painter, cal, self.st.project.space.wall_size, &at);
            }
        }
        let accent = if v.simulated { Color32::from_rgb(255, 196, 64) } else { ACCENT };
        for p in &v.people {
            if o.people {
                let r = Rect::from_min_max(at(p.bbox[0]), at(p.bbox[1]));
                painter.rect_stroke(r, 2.0, Stroke::new(1.5, accent), egui::StrokeKind::Middle);
                let sim = if v.simulated { " SIM" } else { "" };
                widgets::pill_label(
                    painter,
                    r.left_top() + Vec2::new(0.0, -10.0),
                    &format!("#{}{sim}", p.id),
                    caption(),
                    Color32::BLACK,
                    accent,
                );
            }
            if o.skeletons {
                if let Some(k) = &p.keypoints {
                    for (a, b) in SKELETON {
                        if k[a].score > 0.2 && k[b].score > 0.2 {
                            painter.line_segment(
                                [at(k[a].pos()), at(k[b].pos())],
                                Stroke::new(2.0, Color32::from_rgb(120, 255, 140)),
                            );
                        }
                    }
                    for kp in k.iter().filter(|kp| kp.score > 0.2) {
                        painter.circle_filled(at(kp.pos()), 2.5, Color32::WHITE);
                    }
                }
            }
        }
        if o.room {
            let frame = self.people.frame();
            if let Some(cal) = &v.calibration {
                for person in &frame.room {
                    if let Some(uv) = camera_project_floor(cal, person.feet) {
                        let text = format!("{:.1}, {:.1} m", person.feet.x, person.feet.z);
                        painter.text(
                            at(uv) + Vec2::new(0.0, 6.0),
                            egui::Align2::CENTER_TOP,
                            text,
                            caption(),
                            Color32::WHITE,
                        );
                    }
                }
            }
        }
    }

    fn tile_info(&mut self, ui: &mut egui::Ui, key: &Option<String>, view: Option<&CameraPeople>) {
        let workers = self.people.workers(key);
        let fps = workers.map_or(0.0, |w| w.fps);
        let people = view.map_or(0, |v| v.people.len());
        let cal = if view.is_some_and(|v| v.calibration.is_some()) { "calibrated" } else { "picture only" };
        ui.label(RichText::new(camera_label(key)).font(emphasis()));
        let default = self.people.frame().default_camera.as_ref().filter(|d| key.as_ref() == Some(*d));
        let default = if default.is_some() { " · stands in for Default camera" } else { "" };
        ui.label(
            RichText::new(format!("{fps:.0} fps · {people} people · {cal}{default}")).font(caption()).color(TEXT_2),
        );
        if let Some(status) = workers.map(|w| w.status()).filter(|s| !s.is_empty()) {
            ui.label(RichText::new(status).font(caption()).color(TEXT_3));
        }
        if let Some(name) = key.as_deref().and_then(|k| k.strip_prefix(VIRTUAL_CAMERA)) {
            self.virtual_camera_controls(ui, name);
            return;
        }
        let locked = self.st.locked();
        let mut setup = self.st.project.people.camera(key.as_deref());
        ui.add_enabled_ui(!locked, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut setup.tracking, "Tracking");
                ui.checkbox(&mut setup.pose, "Pose");
                ui.checkbox(&mut setup.mirror, "Mirror").on_hover_text(
                    "The camera's own picture is a mirror image (a phone's selfie view, a camera \
                     looking through a mirror). Tracking and calibration both flip it back.",
                );
                let modes = ["Background", "Motion"];
                let i = usize::from(setup.mode == TrackMode::Motion);
                if let Some(i) = widgets::segmented(ui, &modes, Some(i), Vec2::new(82.0, CONTROL_H)) {
                    setup.mode = if i == 0 { TrackMode::Background } else { TrackMode::Motion };
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Learn empty room")
                    .on_hover_text("Step out of view, then press: the tracker learns the empty room")
                    .clicked()
                {
                    self.people.learn_background(key.as_deref());
                    self.st.status = format!("Learning the empty room on {}", camera_label(key));
                }
                self.record_button(ui, key);
                if ui.button("Remove").clicked() {
                    self.st.checkpoint();
                    self.st.project.people.cameras.retain(|c| c.camera != *key);
                }
            });
        });
        if setup != self.st.project.people.camera(key.as_deref()) {
            self.st.checkpoint();
            *self.st.project.people.camera_mut(key.as_deref()) = setup;
        }
    }

    /// Where a virtual camera stands and looks, and its lens (placed like a projector).
    fn virtual_camera_controls(&mut self, ui: &mut egui::Ui, name: &str) {
        let locked = self.st.locked();
        let sim = &self.st.project.people.sim;
        let Some(i) = sim.cameras.iter().position(|c| c.name == name) else { return };
        let mut cam = sim.cameras[i].clone();
        let mut remove = false;
        ui.add_enabled_ui(!locked, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("At").color(TEXT_2));
                for (v, axis) in [(&mut cam.position.x, "x "), (&mut cam.position.y, "y "), (&mut cam.position.z, "z ")]
                {
                    ui.add(
                        egui::DragValue::new(v)
                            .range(-20.0..=20.0)
                            .speed(0.02)
                            .max_decimals(2)
                            .prefix(axis)
                            .suffix(" m"),
                    );
                }
            });
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut cam.yaw_deg).range(-180.0..=180.0).speed(0.5).prefix("turn ").suffix("°"),
                );
                ui.add(
                    egui::DragValue::new(&mut cam.pitch_deg).range(-89.0..=89.0).speed(0.5).prefix("tilt ").suffix("°"),
                );
                ui.add(
                    egui::DragValue::new(&mut cam.hfov_deg).range(30.0..=120.0).speed(0.5).prefix("lens ").suffix("°"),
                );
            });
            ui.horizontal(|ui| {
                if ui
                    .button("Aim at the room")
                    .on_hover_text("Look at the middle of the floor in front of the wall")
                    .clicked()
                {
                    cam.aim_at(lumencast_core::space::room_target(self.st.project.space.wall_width()));
                }
                remove = self.st.project.people.sim.cameras.len() > 1 && ui.button("Remove").clicked();
            });
        });
        if remove {
            self.st.checkpoint();
            self.st.project.people.sim.cameras.remove(i);
        } else if cam != self.st.project.people.sim.cameras[i] && cam.check().is_ok() {
            self.st.checkpoint_gesture(ui.input(|i| i.pointer.any_down()));
            self.st.project.people.sim.cameras[i] = cam;
        }
    }

    fn record_button(&mut self, ui: &mut egui::Ui, key: &Option<String>) {
        use crate::people::record::{clip_path, RecordState, DEFAULT_SECONDS};
        let mine = self.people.recorder.as_ref().filter(|r| r.camera == *key).map(Recorder::state);
        match mine {
            Some(RecordState::Recording { done, of }) => {
                ui.add(egui::ProgressBar::new(done as f32 / of.max(1) as f32).desired_width(110.0).text("Recording…"));
            }
            Some(RecordState::Finished(path)) => {
                if ui.button("Add clip as camera").on_hover_text(path.display().to_string()).clicked() {
                    let dir = self.st.path.as_deref().and_then(std::path::Path::parent);
                    let key = format!("{VIDEO_CAMERA}{}", store_media(dir, &path));
                    self.st.checkpoint();
                    self.st.project.people.camera_mut(Some(&key)).tracking = true;
                    self.people.recorder = None;
                }
            }
            Some(RecordState::Failed(e)) => {
                ui.label(RichText::new(format!("Recording failed: {e}")).color(ui.visuals().error_fg_color));
            }
            None => {
                let busy =
                    self.people.recorder.as_ref().is_some_and(|r| matches!(r.state(), RecordState::Recording { .. }));
                let hint = format!("Record {DEFAULT_SECONDS} s of this camera to an MP4, to replay it as a camera");
                if ui.add_enabled(!busy, egui::Button::new("Record test clip")).on_hover_text(hint).clicked() {
                    let dir = self
                        .st
                        .path
                        .as_deref()
                        .and_then(std::path::Path::parent)
                        .map(std::path::Path::to_path_buf)
                        .unwrap_or_else(|| self.data_dir.join("test-clips"));
                    self.people.recorder = Some(Recorder::start(key.clone(), clip_path(&dir), DEFAULT_SECONDS));
                }
            }
        }
    }
}
