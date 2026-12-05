//! Settings ▸ Events out (music): the on/off switch, OSC and MIDI destinations, zones and the
//! live log of what was sent. The sender itself is in `events_out.rs`.

use eframe::egui::{self, RichText};
use lumencast_core::people_events::{EventZone, OscTarget, ZoneArea, FIRST_ZONE_NOTE, MAX_ZONES};

use crate::app::App;
use crate::theme::*;
use crate::widgets;

fn zone_name(existing: &[EventZone]) -> String {
    (1..).map(|i| format!("Zone {i}")).find(|n| !existing.iter().any(|z| &z.name == n)).unwrap_or_default()
}

fn zone_area_text(area: &ZoneArea) -> String {
    match *area {
        ZoneArea::Floor { .. } => "floor".into(),
        ZoneArea::Projector { projector, .. } => format!("P{projector} image"),
    }
}

fn selection_rect(app: &App) -> Option<[f32; 4]> {
    let mut points = app.st.selected_surfaces().into_iter().flat_map(|s| s.shape.points().iter().copied());
    let first = points.next()?;
    let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);
    for p in points {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    x0 = x0.clamp(0.0, 0.99);
    y0 = y0.clamp(0.0, 0.99);
    x1 = x1.clamp(x0 + 0.01, 1.0);
    y1 = y1.clamp(y0 + 0.01, 1.0);
    Some([x0, y0, x1, y1])
}

fn corners(area: &ZoneArea) -> [f32; 4] {
    match *area {
        ZoneArea::Floor { x0, z0, x1, z1 } => [x0, z0, x1, z1],
        ZoneArea::Projector { x0, y0, x1, y1, .. } => [x0, y0, x1, y1],
    }
}

fn set_corners(area: &mut ZoneArea, c: [f32; 4]) {
    match area {
        ZoneArea::Floor { x0, z0, x1, z1 } => {
            (*x0, *z0, *x1, *z1) = (c[0], c[1], c[2], c[3]);
        }
        ZoneArea::Projector { x0, y0, x1, y1, .. } => {
            (*x0, *y0, *x1, *y1) = (c[0], c[1], c[2], c[3]);
        }
    }
}

impl App {
    /// Settings ▸ Events out (music).
    pub fn events_settings(&mut self, ui: &mut egui::Ui) {
        ui.add_space(GAP_12);
        widgets::overline(ui, "Events out (music)");
        let original = self.st.project.events.clone();
        let mut events = original.clone();
        let mut enabled = events.enabled;
        if widgets::switch_row(ui, &mut enabled, "Send people events").changed() {
            events.enabled = enabled;
            if cfg!(target_os = "macos") && enabled && !events.midi_virtual && events.midi_port.is_none() {
                events.midi_virtual = true;
            }
        }
        ui.label(
            RichText::new("OSC and MIDI messages when people enter, leave, or walk in and out of zones. Works with simulated people.")
                .color(TEXT_3)
                .font(caption()),
        );

        if events.osc_targets.is_empty() {
            events.osc_targets.push(OscTarget::default());
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("OSC to").color(TEXT_2));
            let target = &mut events.osc_targets[0];
            ui.add(egui::TextEdit::singleline(&mut target.host).desired_width(110.0).hint_text("127.0.0.1"));
            ui.label(RichText::new("port").color(TEXT_3));
            ui.add(egui::DragValue::new(&mut target.port).range(1..=65535).speed(1));
        });

        let off = "off";
        let virtual_port = "virtual";
        let current = if events.midi_virtual {
            virtual_port.to_string()
        } else {
            events.midi_port.clone().unwrap_or_else(|| off.into())
        };
        let mut chosen = current.clone();
        ui.horizontal(|ui| {
            ui.label(RichText::new("MIDI to").color(TEXT_2));
            egui::ComboBox::from_id_salt("events-midi-out")
                .selected_text(if current == virtual_port { "Lumencast (virtual)".into() } else { current.clone() })
                .width(180.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut chosen, off.into(), "Off");
                    if cfg!(target_os = "macos") || events.midi_virtual {
                        ui.selectable_value(&mut chosen, virtual_port.into(), "Lumencast (virtual)");
                    }
                    let mut names = self.events_out.midi_ports.clone();
                    if let Some(port) = &events.midi_port {
                        if !names.contains(port) {
                            names.push(port.clone());
                        }
                    }
                    for name in names {
                        ui.selectable_value(&mut chosen, name.clone(), name);
                    }
                });
            ui.label(RichText::new("channel").color(TEXT_3));
            ui.add(egui::DragValue::new(&mut events.midi_channel).range(1..=16).speed(0.05));
        });
        if chosen != current {
            events.midi_virtual = chosen == virtual_port;
            events.midi_port = if chosen == off || chosen == virtual_port { None } else { Some(chosen.clone()) };
        }

        ui.label(RichText::new(self.events_out.output_status(&events)).font(caption()).color(TEXT_3));
        if let Some(problem) = self.events_out.problem(&events) {
            ui.label(RichText::new(problem).font(caption()).color(WARN));
        }

        ui.add_space(GAP_8);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Zones").color(TEXT_1).font(emphasis()));
            let full = events.zones.len() >= MAX_ZONES;
            ui.add_enabled_ui(!full, |ui| {
                if ui.button("Add floor zone").clicked() {
                    let wall = self.st.project.space.wall_width();
                    let x = wall * 0.5;
                    events.zones.push(EventZone::floor(&zone_name(&events.zones), x - 0.5, 1.0, x + 0.5, 2.0));
                }
                if ui.button("Add from current projector").on_hover_text("The selected shapes' rectangle in the projector being edited, or a centred rectangle; drag the numbers to fit").clicked() {
                    let p = self.st.projector;
                    let [x0, y0, x1, y1] = selection_rect(self).unwrap_or([0.25, 0.25, 0.75, 0.75]);
                    events.zones.push(EventZone::projector(&zone_name(&events.zones), p, x0, y0, x1, y1));
                }
            });
        });

        let mut remove = None;
        for (index, zone) in events.zones.iter_mut().enumerate() {
            ui.push_id(("events-zone", index), |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut zone.name).desired_width(86.0));
                    ui.label(RichText::new(zone_area_text(&zone.area)).font(caption()).color(TEXT_3));
                    let mut c = corners(&zone.area);
                    let (speed, lo, hi) = match zone.area {
                        ZoneArea::Floor { .. } => (0.05, -50.0, 50.0),
                        ZoneArea::Projector { .. } => (0.01, 0.0, 1.0),
                    };
                    for v in &mut c {
                        ui.add(egui::DragValue::new(v).speed(speed).range(lo..=hi).max_decimals(2));
                    }
                    set_corners(&mut zone.area, c);
                    let mut note = zone.midi_note.unwrap_or(FIRST_ZONE_NOTE.saturating_add(index as u8));
                    if ui.add(egui::DragValue::new(&mut note).range(0..=127).prefix("note ").speed(0.2)).changed() {
                        zone.midi_note = Some(note);
                    }
                    if ui.small_button("×").on_hover_text("Delete this zone").clicked() {
                        remove = Some(index);
                    }
                });
            });
        }
        if let Some(index) = remove {
            events.zones.remove(index);
        }
        if events.zones.is_empty() {
            ui.label(
                RichText::new("No zones yet. Person enter, leave and count events are sent without one.")
                    .font(caption())
                    .color(TEXT_3),
            );
        }

        ui.horizontal(|ui| {
            if ui.button("Test").on_hover_text("Send one of every message now").clicked() {
                self.events_out.test(&events, self.now);
            }
            ui.label(RichText::new("Latest events:").font(caption()).color(TEXT_3));
        });
        if self.events_out.log.is_empty() {
            ui.label(
                RichText::new("Nothing sent yet. Turn on Simulate people in the Cameras panel to try it.")
                    .font(caption())
                    .color(TEXT_3),
            );
        } else {
            for line in self.events_out.log.iter().rev().take(8) {
                ui.label(RichText::new(line).font(mono()).color(TEXT_2));
            }
        }

        if events != original {
            self.st.checkpoint();
            self.st.project.events = events;
        }
    }
}
