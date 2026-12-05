//! The one bar under the Outputs strip (design spec §4.12): 40 px, overlaying the top of the
//! hint row and stage so it never pushes layout. Priority: recovery, missing display, external
//! change.

use eframe::egui::{self, Color32, Rect, RichText, UiBuilder};
use lumencast_core::OutputTarget;

use crate::app::App;
use crate::autosave;
use crate::health::missing_display_text;
use crate::icons;
use crate::project_io::file_name;
use crate::theme::*;
use crate::widgets;

enum Bar {
    /// The autosave's time, and whether the editor stopped during the show.
    Recovery(String, bool),
    /// The editor stopped during this project's show with nothing unsaved.
    ShowInterrupted,
    Missing {
        projector: u32,
        display: String,
        text: String,
    },
    External(String),
}

impl App {
    fn current_bar(&self) -> Option<Bar> {
        let in_show = self.prefs.show_interrupted(self.st.path.as_deref()) && !self.st.locked();
        if let Some(rec) = &self.files.recovery {
            return Some(Bar::Recovery(autosave::clock(rec.modified), in_show));
        }
        if in_show {
            return Some(Bar::ShowInterrupted);
        }
        for p in &self.st.project.projectors {
            if let OutputTarget::Display { name } = &p.target {
                if !self.out.is_live(p) && !self.ui.missing_dismissed.contains(name) {
                    let text = missing_display_text(name, &p.name);
                    return Some(Bar::Missing { projector: p.id, display: name.clone(), text });
                }
            }
        }
        if self.files.external_change {
            let name = self.st.path.as_deref().map_or_else(|| "The project".into(), file_name);
            return Some(Bar::External(name));
        }
        None
    }

    pub fn bar_under_strip(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let Some(bar) = self.current_bar() else { return };
        let fill: Color32 = match bar {
            Bar::Recovery(..) | Bar::ShowInterrupted => BG_3,
            _ => WARN_DIM,
        };
        egui::Area::new(egui::Id::unique("bar-under-strip")).order(egui::Order::Middle).fixed_pos(rect.min).show(
            ui.ctx(),
            |ui| {
                ui.painter().rect_filled(rect, 0, fill);
                let inner = rect.shrink2(egui::vec2(PANEL_PADDING, 0.0));
                ui.scope_builder(
                    UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| {
                        ui.spacing_mut().interact_size.y = CONTROL_H_SMALL;
                        match &bar {
                            Bar::Recovery(time, in_show) => {
                                let text = if *in_show {
                                    format!("Lumencast closed during the show without saving. Restore your work from {time}?")
                                } else {
                                    format!("Lumencast closed without saving. Restore your work from {time}?")
                                };
                                ui.label(RichText::new(text).color(TEXT_1));
                                ui.add_space(GAP_8);
                                // After a crash during the show the first button gets the show back.
                                if *in_show {
                                    if widgets::primary_button(ui, egui::vec2(220.0, CONTROL_H_SMALL), "Restore and go back to Show").clicked() {
                                        self.restore_into_show();
                                    }
                                    if ui.button("Restore only").clicked() {
                                        self.restore_recovery();
                                    }
                                } else if ui.button("Restore").clicked() {
                                    self.restore_recovery();
                                }
                                if ui.button("Discard").clicked() {
                                    self.discard_recovery();
                                }
                            }
                            Bar::ShowInterrupted => {
                                ui.label(RichText::new("Lumencast closed during the show.").color(TEXT_1));
                                ui.add_space(GAP_8);
                                if widgets::primary_button(ui, egui::vec2(140.0, CONTROL_H_SMALL), "Go back to Show").clicked() {
                                    self.back_to_show();
                                }
                                if ui.button("Not now").clicked() {
                                    self.prefs.note_show(&self.data_dir, None);
                                }
                            }
                            Bar::Missing { projector, display, text } => {
                                ui.label(RichText::new(format!("{} {text}", icons::WARNING)).color(WARN));
                                ui.add_space(GAP_8);
                                if ui.button("Choose display").clicked() {
                                    self.health_action(crate::health::Action::ChooseDisplay(*projector));
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if widgets::icon_button(
                                        ui,
                                        CONTROL_H_SMALL,
                                        icons::X,
                                        "Dismiss (it stays in Health)",
                                    )
                                    .clicked()
                                    {
                                        self.ui.missing_dismissed.insert(display.clone());
                                    }
                                });
                            }
                            Bar::External(name) => {
                                ui.label(RichText::new(format!("{name} was changed outside Lumencast.")).color(WARN));
                                ui.add_space(GAP_8);
                                if ui.button("Reload").clicked() {
                                    self.reload_from_disk();
                                }
                                if ui.button("Keep mine").clicked() {
                                    self.keep_mine();
                                }
                            }
                        }
                    },
                );
            },
        );
    }
}
