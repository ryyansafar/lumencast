//! The left panel (design spec §4.5): SURFACES (tools, list, Duplicate and the … menu) on top,
//! and below it LOOK for the selected surface, or the projector's room placement in Room view.

use eframe::egui::{self, Align2, Pos2, Rect, RichText, Sense, Stroke, UiBuilder, Vec2};
use lumencast_core::{Shape, SourceKind};

use crate::app::App;
use crate::icons;
use crate::look;
use crate::room_panel;
use crate::source_ui::SourceEnv;
use crate::state::{EditorState, Tool, View};
use crate::theme::*;
use crate::toasts::Toast;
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
                let selected = self.st.selected.is_some();
                if self.st.view == View::Room && !selected {
                    room_panel::show(ui, &mut self.st, &self.room_status);
                } else {
                    let preview = self.st.selected.and_then(|id| {
                        self.engine.compositor.content_view(id).map(|v| self.tex.preview(&self.rs, id, v))
                    });
                    let image = self.st.selected.and_then(|id| match &self.st.project.surface(id)?.source.kind {
                        SourceKind::Image { path } => self.engine.compositor.image_status(path),
                        _ => None,
                    });
                    let mut env = SourceEnv { cameras: &mut self.cameras, image };
                    look::show(ui, &mut self.st, preview, &mut env);
                }
                ui.add_space(PANEL_PADDING);
            });
        });
    }

    fn surfaces_section(&mut self, ui: &mut egui::Ui) {
        widgets::overline(ui, "Surfaces");
        ui.horizontal(|ui| {
            for (tool, icon, label, tip) in [
                (Tool::Select, icons::ADJUST, "Adjust", "Select and move surfaces (V)"),
                (Tool::Rect, icons::RECTANGLE, "Rectangle", "Drag out a four-corner surface (R)"),
                (Tool::Pen, icons::DRAW, "Draw shape", "Click points to draw any outline (P)"),
            ] {
                if widgets::tool_button(ui, TOOL, icon, label, self.st.tool == tool).on_hover_text(tip).clicked() {
                    self.st.tool = tool;
                }
            }
        });
        crate::masks::tool_row(ui, &mut self.st, TOOL);
        ui.add_space(GAP_4);
        let drawing = self.canvas.is_drawing() || self.st.tool != Tool::Select;
        let surfaces = self.st.current().surfaces.clone();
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
                        self.surface_row(ui, s);
                    }
                });
        }
        ui.add_space(GAP_8);
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = CONTROL_H_SMALL;
            let has = self.st.selected.is_some();
            let dup = ui.add_enabled_ui(has, |ui| {
                ui.add_sized(Vec2::new(120.0, CONTROL_H_SMALL), egui::Button::new(format!("{} Duplicate", icons::COPY)))
            });
            if dup.inner.on_hover_text(format!("Duplicate ({}D)", crate::topbar::cmd())).clicked() {
                duplicate(&mut self.st);
            }
            ui.add_enabled_ui(has, |ui| {
                ui.menu_button(icons::DOTS_THREE, |ui| self.surface_menu(ui)).response.on_hover_text("More");
            });
        });
    }

    fn surface_row(&mut self, ui: &mut egui::Ui, s: &lumencast_core::Surface) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), LIST_ROW_H), Sense::click());
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, self.st.selected == Some(s.id), &s.name)
        });
        let selected = self.st.selected == Some(s.id);
        if selected {
            ui.painter().rect_filled(rect, RADIUS_CONTROL, BG_3);
            let bar = Rect::from_min_size(rect.min, Vec2::new(2.0, rect.height()));
            ui.painter().rect_filled(bar, 0, ACCENT);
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
        } else {
            let color = if s.enabled { TEXT_1 } else { TEXT_3 };
            let clip = Rect::from_min_max(Pos2::new(name_x, rect.top()), Pos2::new(rect.right() - 44.0, rect.bottom()));
            ui.painter().with_clip_rect(clip).text(
                Pos2::new(name_x, rect.center().y),
                Align2::LEFT_CENTER,
                &s.name,
                body(),
                color,
            );
        }
        if eye_resp.on_hover_text("Show or hide on the projector").clicked() {
            self.st.checkpoint();
            if let Some(t) = self.st.project.surface_mut(s.id) {
                t.enabled = !t.enabled;
            }
        } else if resp.double_clicked() {
            self.ui.renaming = Some((s.id, s.name.clone()));
        } else if resp.clicked() {
            self.st.select_surface(Some(s.id));
            self.st.tool = Tool::Select;
        }
    }

    fn surface_menu(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.st.selected else { return };
        if ui.button("Rename").clicked() {
            let name = self.st.project.surface(id).map(|s| s.name.clone()).unwrap_or_default();
            self.ui.renaming = Some((id, name));
            ui.close();
        }
        if ui.button("Bring to front").clicked() {
            self.reorder(id, true);
            ui.close();
        }
        if ui.button("Send to back").clicked() {
            self.reorder(id, false);
            ui.close();
        }
        if crate::masks::role_button(ui, &mut self.st, id).is_some_and(|r| r.clicked()) {
            ui.close();
        }
        if ui.button(RichText::new("Delete").color(DANGER)).clicked() {
            self.delete_selected();
            ui.close();
        }
    }

    fn reorder(&mut self, id: u32, front: bool) {
        let p = self.st.current();
        let Some(i) = p.surfaces.iter().position(|s| s.id == id) else { return };
        if (front && i + 1 == p.surfaces.len()) || (!front && i == 0) {
            return;
        }
        self.st.checkpoint();
        let surfaces = &mut self.st.current_mut().surfaces;
        let s = surfaces.remove(i);
        if front {
            surfaces.push(s);
        } else {
            surfaces.insert(0, s);
        }
    }

    /// Deletes the selected surface with an Undo toast.
    pub fn delete_selected(&mut self) {
        let Some(name) = self.st.selected.and_then(|id| self.st.project.surface(id)).map(|s| s.name.clone()) else {
            return;
        };
        self.st.delete_selected();
        self.ui.toasts.push(Toast::undo(&format!("{name} deleted"), self.st.undo_depth()));
    }
}

pub fn duplicate(st: &mut EditorState) {
    let Some(src) = st.selected.and_then(|id| st.project.surface(id)).cloned() else { return };
    st.checkpoint();
    let name = format!("{} copy", src.name);
    let added = match src.shape.translated(glam::Vec2::splat(0.03)) {
        Shape::Quad { corners } => st.project.add_quad(st.projector, &name, corners),
        Shape::Polygon { points } => st.project.add_polygon(st.projector, &name, points),
    };
    if let Ok(id) = added {
        if let Some(s) = st.project.surface_mut(id) {
            s.source = src.source.clone();
            s.react = src.react.clone();
            s.opacity = src.opacity;
            s.role = src.role;
            s.world = src.world.clone();
        }
        st.selected = Some(id);
    }
}
