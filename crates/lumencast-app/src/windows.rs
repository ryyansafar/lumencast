//! The Backups… and Settings… windows from the project menu (design spec §3.1, §4.10). Settings
//! also holds the projector guide size, Reduce motion and the cue remotes (`remote_ui.rs`).

use eframe::egui::{self, RichText};
use lumencast_core::Project;

use crate::app::App;
use crate::autosave;
use crate::prefs::GuideSize;
use crate::project_io::show_in_folder;
use crate::theme::*;
use crate::widgets;

impl App {
    pub fn windows(&mut self, ctx: &egui::Context) {
        if self.st.locked() {
            return;
        }
        let mut open = self.ui.backups_open;
        egui::Window::new(RichText::new("Backups").font(emphasis()))
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                self.backups_list(ui);
            });
        self.ui.backups_open = open;
        let mut open = self.ui.settings_open;
        egui::Window::new(RichText::new("Settings").font(emphasis()))
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                ui.label(RichText::new("AI: off. Nothing leaves this computer.").color(TEXT_2));
                ui.add_space(GAP_8);
                let mut on = !self.prefs.agents_off;
                if ui.checkbox(&mut on, "Agent access (local programs can read and change this project)").changed() {
                    self.prefs.agents_off = !on;
                    self.prefs.save(&self.data_dir);
                }
                if let Some(c) = &self.control {
                    ui.label(RichText::new(c.label()).font(mono()).color(TEXT_3));
                }
                ui.add_space(GAP_12);
                widgets::overline(ui, "Projector guides");
                let sizes: Vec<&str> = GuideSize::ALL.iter().map(|g| g.label()).collect();
                let current = GuideSize::ALL.iter().position(|g| *g == self.prefs.guide_size);
                widgets::labelled(ui, "Guide size", |ui| {
                    if let Some(i) = widgets::segmented(ui, &sizes, current, egui::vec2(80.0, CONTROL_H)) {
                        self.prefs.guide_size = GuideSize::ALL[i];
                        self.prefs.save(&self.data_dir);
                    }
                });
                ui.label(RichText::new("Large is easier to see on a far wall.").color(TEXT_3).font(caption()));
                let mut reduce = self.prefs.reduce_motion;
                if widgets::switch_row(ui, &mut reduce, "Reduce motion (no pulses or fades)").changed() {
                    self.prefs.reduce_motion = reduce;
                    self.fx.reduce_motion = reduce;
                    self.prefs.save(&self.data_dir);
                }
                self.remote_settings(ui);
                self.events_settings(ui);
            });
        self.ui.settings_open = open;
    }

    fn backups_list(&mut self, ui: &mut egui::Ui) {
        let Some(path) = self.st.path.clone() else {
            ui.label(
                RichText::new("Save the project first; a backup is made on every Save and when the show starts.")
                    .color(TEXT_2),
            );
            return;
        };
        let backups = autosave::list_backups(&path);
        if backups.is_empty() {
            ui.label(
                RichText::new("No backups yet. One is made on every Save and when the show starts.").color(TEXT_2),
            );
            return;
        }
        let today = autosave::today();
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            egui::Grid::new("backups").num_columns(4).spacing([GAP_12, GAP_8]).show(ui, |ui| {
                for b in backups.iter().take(autosave::KEEP_BACKUPS) {
                    ui.label(RichText::new(b.label(&today)).font(mono()).color(TEXT_1));
                    let summary =
                        Project::load(&b.path).map(|p| autosave::summary(&p)).unwrap_or_else(|e| e.to_string());
                    ui.label(RichText::new(summary).color(TEXT_2));
                    if ui.button("Open copy").clicked() {
                        match Project::load(&b.path) {
                            Ok(p) => {
                                self.load_project(p, None);
                                self.st.status = format!("Opened a copy of the {} backup", b.label(&today));
                                self.ui.backups_open = false;
                            }
                            Err(e) => self.st.status = format!("Could not open the backup: {e}"),
                        }
                    }
                    if ui.button("Show in folder").clicked() {
                        show_in_folder(&b.path);
                    }
                    ui.end_row();
                }
            });
        });
    }
}
