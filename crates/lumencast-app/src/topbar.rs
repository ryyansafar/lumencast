//! The top bar (design spec §4.3): logo, project menu, Save, Undo / Redo, the Map | Room | Show
//! switch, Guides on projector, Help (`?`), Advanced and Blackout. Fixed 48 px in every view and
//! mode. On Windows and Linux the menu bar (File … Help) takes the logo's and the project menu's
//! place at the top left (the window title names the project there); nothing in the bar moves
//! when Advanced is switched.

use eframe::egui::{self, Align2, Pos2, Rect, RichText, Sense, Stroke, UiBuilder, Vec2};
use lumencast_core::sample;

use crate::actions::Action;
use crate::app::App;
use crate::icons;
use crate::menubar::{self, MenuStyle};
use crate::state::View;
use crate::theme::*;
use crate::widgets;

const LOGO: &[u8] = include_bytes!("../assets/logo-48.rgba");
pub const BLACKOUT_SIZE: Vec2 = Vec2::new(148.0, CONTROL_H);
const VIEW_SEGMENT: Vec2 = Vec2::new(88.0, CONTROL_H);
/// What the top bar says instead of the Guides switch in Show (guides never show there).
pub const GUIDES_OFF_IN_SHOW: &str = "Guides: off during the show";

pub const LOCKED_REASON: &str = "The show is locked. Hold Unlock (or press ⌘L twice) to make changes.";

/// `⌘` on macOS, `Ctrl+` elsewhere.
pub fn cmd() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl+"
    }
}

fn logo(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::unique("lumencast-logo");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let image = egui::ColorImage::from_rgba_unmultiplied([48, 48], LOGO);
    let t = ctx.load_texture("lumencast-logo", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// The Blackout button: rest = danger outline and text, on = solid danger fill.
pub fn blackout_button(ui: &mut egui::Ui, rect: Rect, on: bool) -> egui::Response {
    let resp = ui.interact(rect, ui.scope_id().with("blackout"), Sense::click());
    let label = if on { "BLACKOUT ON" } else { "BLACKOUT" };
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, "BLACKOUT"));
    let p = ui.painter();
    let text_color = if on { ON_DANGER } else { DANGER };
    if on {
        p.rect_filled(rect, RADIUS_CONTROL, DANGER);
    } else {
        if resp.hovered() {
            p.rect_filled(rect, RADIUS_CONTROL, DANGER.gamma_multiply(0.16));
        }
        p.rect_stroke(rect, RADIUS_CONTROL, Stroke::new(STROKE_HAIRLINE, DANGER), egui::StrokeKind::Inside);
    }
    let text = Pos2::new(rect.center().x - 12.0, rect.center().y);
    p.text(text, Align2::CENTER_CENTER, label, egui::FontId::new(SIZE_BODY, semibold()), text_color);
    widgets::keycap(p, Pos2::new(rect.right() - 20.0, rect.center().y), "B", text_color);
    resp.on_hover_text(format!("Black out every projector now (B or {}B). Press again to bring the light back.", cmd()))
}

impl App {
    pub fn top_bar(&mut self, ui: &mut egui::Ui, rect: Rect, now: f64) {
        ui.painter().rect_filled(rect, 0, BG_1);
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(STROKE_HAIRLINE, LINE));
        let cy = rect.center().y;
        let locked = self.st.locked();

        let in_window = self.menu_style == MenuStyle::InWindow;
        let start = if in_window {
            let bar = Rect::from_min_size(
                Pos2::new(rect.left() + GAP_8, rect.top()),
                Vec2::new(menubar::bar_width(ui.ctx()), rect.height()),
            );
            self.in_window_menu_bar(ui, bar);
            bar.right() + GAP_8
        } else {
            let logo_rect =
                Rect::from_center_size(Pos2::new(rect.left() + PANEL_PADDING + 12.0, cy), Vec2::splat(24.0));
            ui.painter().image(
                logo(ui.ctx()).id(),
                logo_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                egui::Color32::WHITE,
            );
            logo_rect.right() + GAP_8
        };

        let left = Rect::from_min_max(Pos2::new(start, rect.top()), Pos2::new(rect.center().x - 140.0, rect.bottom()));
        ui.scope_builder(
            UiBuilder::new().max_rect(left).layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = GAP_8;
                if !in_window {
                    self.project_menu(ui, locked);
                }
                let dirty = self.st.dirty;
                let save = ui.add_enabled_ui(dirty, |ui| {
                    let text =
                        RichText::new(if dirty { "Save" } else { "Saved" }).color(if dirty { TEXT_1 } else { TEXT_3 });
                    ui.add_sized(Vec2::new(64.0, CONTROL_H), egui::Button::new(text))
                });
                if save.inner.on_hover_text("Autosaves every 30 seconds while you work.").clicked() {
                    self.save();
                }
                let editable = !locked;
                let undo = ui.add_enabled_ui(editable && self.st.can_undo(), |ui| {
                    widgets::icon_button(ui, CONTROL_H, icons::UNDO, &format!("Undo ({}Z)", cmd()))
                });
                if undo.inner.clicked() {
                    self.st.undo();
                }
                let redo = ui.add_enabled_ui(editable && self.st.can_redo(), |ui| {
                    widgets::icon_button(ui, CONTROL_H, icons::REDO, &format!("Redo (⇧{}Z)", cmd()))
                });
                if redo.inner.clicked() {
                    self.st.redo();
                }
            },
        );

        let views =
            Rect::from_center_size(Pos2::new(rect.center().x, cy), Vec2::new(VIEW_SEGMENT.x * 3.0, VIEW_SEGMENT.y));
        let current = match self.st.view {
            View::Map => 0,
            View::Room => 1,
            View::Show => 2,
        };
        if let Some(i) = widgets::segmented_at(ui, views, &["Map", "Room", "Show"], Some(current)) {
            self.switch_view(i, now);
        }

        let blackout = Rect::from_min_size(
            Pos2::new(rect.right() - PANEL_PADDING - BLACKOUT_SIZE.x, cy - BLACKOUT_SIZE.y / 2.0),
            BLACKOUT_SIZE,
        );
        if blackout_button(ui, blackout, self.st.blackout).clicked() {
            self.toggle_blackout();
        }
        let adv = Rect::from_min_max(
            Pos2::new(views.right() + GAP_16, rect.top()),
            Pos2::new(blackout.left() - GAP_16, rect.bottom()),
        );
        ui.scope_builder(
            UiBuilder::new().max_rect(adv).layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| {
                let mut advanced = self.st.advanced;
                if widgets::switch(ui, &mut advanced, "Advanced").changed() {
                    self.st.advanced = advanced;
                    self.prefs.advanced = advanced;
                    self.prefs.save(&self.data_dir);
                }
                ui.label(RichText::new("Advanced").color(TEXT_2));
                ui.add_space(GAP_4);
                if let Some(action) = help_button(ui) {
                    self.run_action(ui.ctx(), action);
                }
                ui.add_space(GAP_4);
                // Guides never reach the projectors in Show: no switch that could say otherwise.
                if self.st.locked() {
                    ui.label(RichText::new(GUIDES_OFF_IN_SHOW).color(TEXT_3))
                        .on_hover_text("The projectors show only the show. Unlock to line things up again.");
                    return;
                }
                let mut guides = self.st.guides;
                let tip = "Show the shape you are editing on the projectors: its outline, its points and a \
                    crosshair through the point you move, so you can line it up with the real wall (G). \
                    Never shown in Show or during Blackout.";
                if widgets::switch(ui, &mut guides, "Guides on projector").on_hover_text(tip).changed() {
                    self.toggle_guides();
                }
                ui.label(RichText::new("Guides on projector").color(TEXT_2)).on_hover_text(tip);
            },
        );
    }

    /// Map, Room or Show from the switch or the keys 1, 2, 3. Leaving Show needs Unlock.
    pub fn switch_view(&mut self, index: usize, now: f64) {
        if self.st.locked() {
            if index != 2 {
                self.st.status = LOCKED_REASON.into();
            }
            return;
        }
        match index {
            0 => self.st.view = View::Map,
            1 => self.st.view = View::Room,
            _ => self.request_show(now),
        }
    }

    pub fn toggle_blackout(&mut self) {
        self.st.blackout = !self.st.blackout;
        if !self.st.blackout {
            self.st.project.projectors.iter_mut().for_each(|p| p.blackout = false);
        }
        self.st.status = if self.st.blackout { "Blackout on".into() } else { "Blackout off".into() };
    }

    /// The project menu: the file name with New, Open, samples, Save as, Backups and Settings (the
    /// same actions as the File menu).
    fn project_menu(&mut self, ui: &mut egui::Ui, locked: bool) {
        let name = format!("{}{} {}", self.st.file_name(), if self.st.dirty { " •" } else { "" }, icons::CARET_DOWN);
        let title = RichText::new(name).font(emphasis()).color(TEXT_1);
        ui.scope(|ui| {
            ui.set_max_width(240.0);
            ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
            ui.menu_button(title, |ui| {
                ui.set_min_width(200.0);
                ui.add_enabled_ui(!locked, |ui| {
                    if ui.button("New").clicked() {
                        self.new_project();
                        ui.close();
                    }
                    if ui.button("Open…").clicked() {
                        ui.close();
                        self.open_dialog();
                    }
                    ui.menu_button("Open sample", |ui| {
                        if ui.button("Boxes and wall").clicked() {
                            self.open_sample(sample::boxes_and_wall(), None, false);
                            ui.close();
                        }
                        if ui.button("One wall").clicked() {
                            self.open_sample(sample::one_wall(), None, false);
                            ui.close();
                        }
                    });
                    if ui.button("Save as…").clicked() {
                        ui.close();
                        self.save_as();
                    }
                    if ui.button("Backups…").clicked() {
                        self.ui.backups_open = true;
                        ui.close();
                    }
                })
                .response
                .on_disabled_hover_text(LOCKED_REASON);
                if ui
                    .add_enabled(!locked, egui::Button::new("Settings…"))
                    .on_disabled_hover_text(LOCKED_REASON)
                    .clicked()
                {
                    self.ui.settings_open = true;
                    ui.close();
                }
            });
        });
    }
}

/// The `?` button: Keyboard Shortcuts, User Guide and Report a Problem.
fn help_button(ui: &mut egui::Ui) -> Option<Action> {
    let mut chosen = None;
    let text = RichText::new("?").font(egui::FontId::new(SIZE_EMPHASIS, semibold())).color(TEXT_2);
    let resp = ui.scope(|ui| {
        ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        ui.spacing_mut().button_padding = Vec2::new(GAP_8, 6.0);
        ui.menu_button(text, |ui| {
            ui.set_min_width(220.0);
            for (label, action) in [
                ("Keyboard Shortcuts", Action::Shortcuts),
                ("User Guide", Action::UserGuide),
                ("Report a Problem", Action::ReportProblem),
            ] {
                let button = egui::Button::new(label).shortcut_text(crate::keys::shortcut_text(action));
                if ui.add(button).clicked() {
                    chosen = Some(action);
                }
            }
        })
    });
    resp.inner.response.on_hover_text("Help: keyboard shortcuts (?), the user guide, report a problem");
    chosen
}
