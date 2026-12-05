//! The left panel (design spec §4.5): SURFACES (tools, list, Duplicate and the … menu) on top,
//! and below it LOOK for the selected surfaces, or the projector's room placement in Room view.
//!
//! The list selects like a file list: click for just that surface, Cmd/Ctrl-click adds or
//! removes one, Shift-click selects the range from the primary, double-click renames,
//! right-click opens the same menu as the canvas. Locked surfaces can be selected here.

use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, UiBuilder, Vec2};
use lumencast_core::{Shape, SourceKind};

use crate::app::App;
use crate::icons;
use crate::look;
use crate::menus::{self, Action};
use crate::room_panel;
use crate::source_ui::SourceEnv;
use crate::state::{Tool, View};
use crate::theme::*;
use crate::widgets;

const TOOL: Vec2 = Vec2::new(88.0, CONTROL_H);
const MAX_ROWS: f32 = 6.0;

impl App {
    pub fn left_panel(&mut self, ui: &mut egui::Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 0, BG_1);
        ui.painter().vline(rect.right() - 0.5, rect.y_range(), Stroke::new(STROKE_HAIRLINE, LINE));
        let inner = rect.shrink2(Vec2::new(PANEL_PADDING, 0.0));
        ui.scope_builder(UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            egui::ScrollArea::vertical().id_salt("left-panel").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(inner.width());
                self.surfaces_section(ui);
                widgets::hairline(ui, GAP_12);
                let primary = self.st.primary();
                if self.st.view == View::Room && primary.is_none() {
                    room_panel::show(ui, &mut self.st, &self.room_status);
                    self.space_panel(ui);
                } else {
                    let preview = primary.and_then(|id| {
                        self.engine.compositor.content_view(id).map(|v| self.tex.preview(&self.rs, id, v))
                    });
                    let kind = primary.and_then(|id| Some(self.st.project.surface(id)?.source.kind.clone()));
                    let media = &self.engine.compositor.media;
                    let image = match &kind {
                        Some(SourceKind::Image { path }) => media.image_status(path),
                        _ => None,
                    };
                    let video = match &kind {
                        Some(SourceKind::Video { path, .. }) => media.video_status(path),
                        _ => None,
                    };
                    let people_status = primary.and_then(|id| self.people_status(id));
                    let mut people_cameras = crate::people::people_cameras(&self.st.project, &[]);
                    people_cameras.extend(self.st.project.people.sim.cameras.iter().map(|c| Some(c.key())));
                    let mut env =
                        SourceEnv { image, video, people_status, people_cameras, ..SourceEnv::new(&mut self.cameras) };
                    look::show(ui, &mut self.st, preview, &mut env);
                    let (action, transport) = (env.people_action, env.transport);
                    if let (Some(SourceKind::Drawing(_)), Some(id)) = (&kind, primary) {
                        if let Some(owner) = self.st.project.owner_of(id) {
                            widgets::hairline(ui, GAP_8);
                            self.drawing_camera_block(ui, owner, "look");
                        }
                    }
                    if let (Some(a), Some(id)) = (action, primary) {
                        self.people_action(id, a);
                    }
                    if let (Some(t), Some(SourceKind::Video { path, .. })) = (transport, &kind) {
                        self.video_transport(path, t);
                    }
                }
                ui.add_space(PANEL_PADDING);
            });
        });
    }

    /// One line about how people source `id` sees people now (camera, mode, people).
    pub(crate) fn people_status(&self, id: u32) -> Option<String> {
        let s = self.st.project.surface(id)?;
        let view = s.source.kind.camera_view()?;
        let frame = self.people.frame();
        let Some(cam) = frame.camera(view.camera.as_deref()) else {
            return Some(
                "No picture from this camera yet: allow camera access, or try Simulate people in the Cameras panel."
                    .into(),
            );
        };
        let mapping = lumencast_core::effects::FxMapping::of(&self.st.project, s, view, Some(cam));
        let mode = if mapping.aligned {
            "Aligned to the projector: people land where its light meets them"
        } else if mapping.is_room() {
            "Room mode: placed by the calibration"
        } else if view.space == lumencast_core::effects::FxSpace::Picture {
            "Camera picture mapped onto the surface"
        } else {
            "Camera picture mapped onto the surface (align the camera to the projector for exact placement)"
        };
        let mask = match (&cam.mask, cam.mask_is_fallback) {
            (Some(_), true) => " · tracker silhouette",
            _ => "",
        };
        Some(format!("{}{mask}. {mode}.", following(cam)))
    }

    /// Carries out a live action from the people controls.
    pub(crate) fn people_action(&mut self, id: u32, a: crate::people_ui::PeopleAction) {
        use crate::people_ui::PeopleAction;
        match a {
            PeopleAction::ClearDrawing => {
                self.engine.compositor.clear_drawing(id);
                self.st.status = format!("Cleared the drawing on S{id}");
            }
            PeopleAction::SaveDrawing => {
                let name = format!("drawing-S{id}.png");
                let Some(path) = rfd::FileDialog::new().add_filter("PNG", &["png"]).set_file_name(name).save_file()
                else {
                    return;
                };
                let Some(target) = self.engine.compositor.content(id) else { return };
                self.st.status =
                    match lumencast_render::snapshot::save_png(&self.rs.device, &self.rs.queue, target, &path) {
                        Ok(()) => format!("Saved {}", crate::project_io::file_name(&path)),
                        Err(e) => format!("Could not save the drawing: {e}"),
                    };
            }
            PeopleAction::OpenCameras => {
                self.ui.cameras.open = true;
                self.cameras.request_access();
            }
        }
    }

    /// Play, pause, restart or seek the video `path` (live, never saved).
    pub(crate) fn video_transport(&mut self, path: &str, t: crate::video_ui::Transport) {
        use crate::video_ui::Transport;
        let Some(player) = self.engine.compositor.media.video_player(path) else { return };
        match t {
            Transport::Play => player.play(),
            Transport::Pause => player.pause(),
            Transport::Restart => player.restart(),
            Transport::Seek(at) => player.seek(at),
        }
    }

    fn surfaces_section(&mut self, ui: &mut egui::Ui) {
        widgets::overline(ui, "Surfaces").on_hover_text(LIST_TIP);
        ui.horizontal(|ui| {
            for (tool, icon, label, tip) in [
                (Tool::Select, icons::ADJUST, "Adjust", "Select and move surfaces"),
                (Tool::Rect, icons::RECTANGLE, "Rectangle", "Drag out a four-corner surface"),
                (Tool::Pen, icons::DRAW, "Draw shape", "Click points to draw any outline"),
            ] {
                let tip = crate::menus::tip(tip, crate::actions::Action::Tool(tool));
                if widgets::tool_button(ui, TOOL, icon, label, self.st.tool == tool).on_hover_text(tip).clicked() {
                    self.st.tool = tool;
                }
            }
        });
        crate::masks::tool_row(ui, &mut self.st, TOOL);
        ui.add_space(GAP_4);
        let drawing = self.canvas.is_drawing() || self.st.tool != Tool::Select;
        let surfaces = self.st.current().surfaces.clone();
        let mut chosen = None;
        if surfaces.is_empty() {
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), LIST_ROW_H), Sense::hover());
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, "No surfaces yet.", body(), TEXT_2);
        } else {
            egui::ScrollArea::vertical()
                .id_salt("surface-list")
                .max_height(LIST_ROW_H * MAX_ROWS)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if drawing {
                        ui.multiply_opacity(0.6);
                    }
                    for s in &surfaces {
                        chosen = self.surface_row(ui, s).or(chosen);
                    }
                });
        }
        ui.add_space(GAP_8);
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = CONTROL_H_SMALL;
            let has = !self.st.selection.is_empty();
            let dup = ui.add_enabled_ui(has, |ui| {
                ui.add_sized(Vec2::new(120.0, CONTROL_H_SMALL), egui::Button::new(format!("{} Duplicate", icons::COPY)))
            });
            if dup.inner.on_hover_text(menus::tip("Duplicate the selected surfaces", Action::Duplicate)).clicked() {
                chosen = Some(Action::Duplicate);
            }
            let more = ui.menu_button(icons::DOTS_THREE, |ui| menus::surface_items(ui, &self.st));
            more.response.on_hover_text("More: the same menu as a right-click on a surface");
            if let Some(Some(a)) = more.inner {
                chosen = Some(a);
            }
        });
        if let Some(action) = chosen {
            self.run_action(ui.ctx(), action);
        }
    }

    /// One row of the list. Returns the menu action picked on it, if any.
    fn surface_row(&mut self, ui: &mut egui::Ui, s: &lumencast_core::Surface) -> Option<Action> {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), LIST_ROW_H), Sense::click());
        let selected = self.st.selection.contains(s.id);
        let primary = self.st.selection.primary() == Some(s.id);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &s.name));
        if selected {
            ui.painter().rect_filled(rect, RADIUS_CONTROL, BG_3);
            let bar = Rect::from_min_size(rect.min, Vec2::new(2.0, rect.height()));
            ui.painter().rect_filled(bar, 0, if primary { ACCENT } else { ACCENT_DIM });
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, RADIUS_CONTROL, BG_2);
        }
        let eye = Rect::from_center_size(Pos2::new(rect.left() + 18.0, rect.center().y), Vec2::splat(28.0));
        let eye_resp = ui.interact(eye, ui.scope_id().with(("eye", s.id)), Sense::click());
        let eye_icon = if s.enabled { icons::EYE } else { icons::EYE_SLASH };
        let eye_color = if eye_resp.hovered() {
            TEXT_1
        } else if s.enabled {
            TEXT_2
        } else {
            TEXT_3
        };
        ui.painter().text(eye.center(), Align2::CENTER_CENTER, eye_icon, egui::FontId::proportional(16.0), eye_color);
        // The lock shows while locked, or on hover so it can be clicked.
        let lock = Rect::from_center_size(Pos2::new(rect.right() - 62.0, rect.center().y), Vec2::splat(24.0));
        let lock_resp = ui.interact(lock, ui.scope_id().with(("lock", s.id)), Sense::click());
        if s.locked || resp.hovered() || lock_resp.hovered() {
            let icon = if s.locked { icons::LOCK } else { icons::LOCK_OPEN };
            let color = if lock_resp.hovered() { TEXT_1 } else { TEXT_3 };
            ui.painter().text(lock.center(), Align2::CENTER_CENTER, icon, egui::FontId::proportional(14.0), color);
        }
        let id_x = rect.left() + 36.0;
        ui.painter().text(
            Pos2::new(id_x, rect.center().y),
            Align2::LEFT_CENTER,
            format!("S{}", s.id),
            mono_size(SIZE_CAPTION),
            TEXT_3,
        );
        let name_x = id_x + 28.0;
        let painted =
            crate::masks::row_icon(ui.painter(), Pos2::new(rect.right() - GAP_8 - 7.0, rect.center().y), s, TEXT_3);
        let source = match s.source.kind {
            _ if painted => "   ",
            SourceKind::Pattern => icons::GRID,
            SourceKind::Image { .. } => icons::IMAGE,
            SourceKind::Camera { .. } => icons::CAMERA,
            SourceKind::Scene { .. } => "",
            SourceKind::Video { .. } => icons::MONITOR,
            SourceKind::Silhouette(_)
            | SourceKind::FollowSpot(_)
            | SourceKind::Footsteps(_)
            | SourceKind::Drawing(_) => icons::WAVEFORM,
        };
        let shape = if matches!(s.shape, Shape::Quad { .. }) { "" } else { icons::POLYGON };
        ui.painter().text(
            Pos2::new(rect.right() - GAP_8, rect.center().y),
            Align2::RIGHT_CENTER,
            format!("{shape} {source}"),
            body(),
            TEXT_3,
        );
        let renaming = self.ui.renaming.as_ref().is_some_and(|(id, _)| *id == s.id);
        if renaming {
            self.rename_field(ui, rect, name_x, s);
        } else {
            let color = if s.enabled { TEXT_1 } else { TEXT_3 };
            let clip = Rect::from_min_max(Pos2::new(name_x, rect.top()), Pos2::new(lock.left() - GAP_4, rect.bottom()));
            ui.painter().with_clip_rect(clip).text(
                Pos2::new(name_x, rect.center().y),
                Align2::LEFT_CENTER,
                &s.name,
                body(),
                color,
            );
        }
        let lock_tip = if s.locked {
            "Unlock: mouse drags move it again"
        } else {
            "Lock: mouse drags on the stage leave it alone"
        };
        if eye_resp.on_hover_text(menus::tip("Show or hide on the projector", Action::ToggleHidden)).clicked() {
            self.st.checkpoint();
            if let Some(t) = self.st.project.surface_mut(s.id) {
                t.enabled = !t.enabled;
            }
        } else if lock_resp.on_hover_text(menus::tip(lock_tip, Action::ToggleLocked)).clicked() {
            self.st.checkpoint();
            if let Some(t) = self.st.project.surface_mut(s.id) {
                t.locked = !t.locked;
            }
        } else if resp.double_clicked() {
            self.ui.renaming = Some((s.id, s.name.clone()));
        } else if resp.clicked() {
            self.click_row(ui, s.id);
        }
        if resp.secondary_clicked() && !selected {
            self.st.select_surface(Some(s.id));
        }
        egui::Popup::context_menu(&resp).show(|ui| menus::surface_items(ui, &self.st)).and_then(|r| r.inner)
    }

    /// Click: just this surface; Cmd/Ctrl-click: add or remove it; Shift-click: the range from
    /// the primary to this one.
    fn click_row(&mut self, ui: &egui::Ui, id: u32) {
        let m = ui.input(|i| i.modifiers);
        self.st.tool = Tool::Select;
        if m.command {
            self.st.selection.toggle(id);
        } else if let (true, Some(from)) = (m.shift, self.st.selection.primary()) {
            let ids = self.st.surface_ids();
            let (a, b) = (ids.iter().position(|x| *x == from), ids.iter().position(|x| *x == id));
            if let (Some(a), Some(b)) = (a, b) {
                // From the primary to the clicked row, which becomes the primary.
                let range: Vec<u32> =
                    if a <= b { ids[a..=b].to_vec() } else { ids[b..=a].iter().rev().copied().collect() };
                self.st.selection.set(range);
            }
        } else {
            self.st.select_surface(Some(id));
            // Find it on the wall: an identify-style pulse on the projector.
            let now = ui.input(|i| i.time);
            self.fx.start(crate::guide_fx::Target::Surface(id), crate::guide_fx::Kind::Identify, now);
        }
    }

    fn rename_field(&mut self, ui: &mut egui::Ui, rect: Rect, name_x: f32, s: &lumencast_core::Surface) {
        let field = Rect::from_min_max(
            Pos2::new(name_x - 4.0, rect.top() + 4.0),
            Pos2::new(rect.right() - 40.0, rect.bottom() - 4.0),
        );
        let mut text = self.ui.renaming.as_ref().map(|r| r.1.clone()).unwrap_or_default();
        let edit = ui.put(field, egui::TextEdit::singleline(&mut text));
        // Focus the field once when renaming starts. Requesting it every frame took the focus
        // straight back after Enter, so the new name was never committed.
        let focused_key = ui.scope_id().with(("rename-focused", s.id));
        if !ui.data(|d| d.get_temp::<bool>(focused_key).unwrap_or(false)) {
            edit.request_focus();
            ui.data_mut(|d| d.insert_temp(focused_key, true));
        }
        let cancel = edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape));
        let done = edit.lost_focus() || cancel;
        if cancel {
            text = s.name.clone();
        }
        if done {
            ui.data_mut(|d| d.remove::<bool>(focused_key));
        }
        self.ui.renaming = Some((s.id, text.clone()));
        if done {
            if !text.trim().is_empty() && text != s.name {
                self.st.checkpoint();
                if let Some(t) = self.st.project.surface_mut(s.id) {
                    t.name = text;
                }
            }
            self.ui.renaming = None;
        }
    }
}

const LIST_TIP: &str = "Click: select · Cmd/Ctrl-click: add or remove · Shift-click: a range · \
    double-click: rename · right-click: more";

/// `Following: Simulation (3 people)` or `Following: FaceTime HD Camera (1 person)`.
pub fn following(cam: &lumencast_core::people::CameraPeople) -> String {
    let n = cam.people.len();
    let people = if n == 1 { "1 person".to_string() } else { format!("{n} people") };
    let who = if cam.simulated { "Simulation".to_string() } else { cam.label.clone() };
    format!("Following: {who} ({people})")
}
