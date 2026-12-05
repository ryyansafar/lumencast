//! The cue list's per-frame work in the editor (remote triggers, follow timers, committing looks,
//! on-enter commands, the phone page's state) and the Settings sections for the remotes: Remote
//! control (OSC / WebSocket cues, the phone remote with its PIN, address and QR code) and MIDI
//! (device and Learn buttons).

use eframe::egui::{self, Color32, Rect, RichText, Vec2};
use lumencast_core::cue::{format_number, parse_number};

use crate::actions::Action;
use crate::app::App;
use crate::midi::MidiTarget;
use crate::phone::{self, CueInfo, PhoneState, PHONE_PORT};
use crate::remote::{new_pin, Trigger};
use crate::state::View;
use crate::theme::*;
use crate::widgets;

/// The modules of the QR code for `text` (row by row, true = dark) and its width.
pub fn qr_modules(text: &str) -> Option<(Vec<bool>, usize)> {
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    let width = code.width();
    Some((code.to_colors().iter().map(|c| *c == qrcode::Color::Dark).collect(), width))
}

/// Paints a QR code for `text` filling `rect` (square), with its quiet zone.
pub fn paint_qr(painter: &egui::Painter, rect: Rect, text: &str) {
    let Some((modules, width)) = qr_modules(text) else { return };
    let quiet = 4;
    let cells = (width + 2 * quiet) as f32;
    let cell = rect.width().min(rect.height()) / cells;
    painter.rect_filled(rect, 4, Color32::WHITE);
    for (i, dark) in modules.iter().enumerate() {
        if *dark {
            let (x, y) = ((i % width + quiet) as f32, (i / width + quiet) as f32);
            let r = Rect::from_min_size(rect.min + Vec2::new(x * cell, y * cell), Vec2::splat(cell.ceil()));
            painter.rect_filled(r, 0, Color32::BLACK);
        }
    }
}

/// The phone remote's QR code, address and PIN. Returns true when New PIN was clicked.
pub fn phone_card(ui: &mut egui::Ui, url: &str, pin: &str) -> bool {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(148.0), egui::Sense::hover());
        paint_qr(ui.painter(), rect, url);
        ui.vertical(|ui| {
            ui.label(RichText::new("Open on a phone on the same Wi-Fi:").color(TEXT_2));
            ui.add(egui::Label::new(RichText::new(url).font(mono()).color(TEXT_1)).selectable(true));
            ui.add_space(GAP_8);
            ui.label(RichText::new("PIN").color(TEXT_3).font(caption()));
            ui.label(RichText::new(pin).font(mono_size(SIZE_TITLE)).color(ACCENT));
            ui.button("New PIN").clicked()
        })
        .inner
    })
    .inner
}

impl App {
    /// The cue list's work for this frame. Runs after the keys, before the UI.
    pub(crate) fn cue_frame(&mut self, ctx: &egui::Context, now: f64) {
        self.st.cues.now = now;
        if self.st.view != View::Show {
            self.st.cues.typed.clear();
        }
        if !self.st.cues.panel_shown && !self.st.project.cues.is_empty() {
            self.st.cues.panel_open = true;
            self.st.cues.panel_shown = true;
        }
        self.cue_remote_tick(ctx, now);
    }

    /// The part of the cue list's work that must go on while the editor window is hidden:
    /// remote triggers (OSC, WebSocket, phone, MIDI), follow timers, on-enter commands and the
    /// phone page's state. Runs from `cue_frame`, or from `App::logic` while `ui` does not run.
    pub(crate) fn cue_remote_tick(&mut self, ctx: &egui::Context, now: f64) {
        self.st.cues.now = now;
        self.remote.people_sensors = self.st.project.people.sensors;
        self.remote.sync(&mut self.prefs, &self.data_dir);
        self.phone_camera_tick();
        let (triggers, note) = self.remote.poll(&mut self.prefs, &self.data_dir, now);
        if let Some(note) = note {
            self.st.status = note;
        }
        for t in triggers {
            self.trigger(ctx, t);
        }
        self.st.cue_tick();
        self.st.run_cue_commands();
        if self.remote.phone_running() {
            let st = &self.st;
            self.remote.publish(PhoneState {
                current: st.current_cue().map(CueInfo::of),
                next: st.next_cue().map(CueInfo::of),
                fading: st.cues.player.fade_progress(now),
                blackout: st.blackout,
                show: st.view == View::Show,
                cues: st.project.cues.len(),
                ws_port: 0,
            });
        }
    }

    /// Carries out a remote trigger (allowed in the locked Show view, like the keys).
    fn trigger(&mut self, ctx: &egui::Context, t: Trigger) {
        match t {
            Trigger::Go => self.run_action(ctx, Action::CueGo),
            Trigger::Back => self.run_action(ctx, Action::CueBack),
            Trigger::Release => self.run_action(ctx, Action::CueRelease),
            Trigger::Jump(n) => {
                let _ = self.st.cue_jump(n);
            }
            Trigger::Blackout(on) if on != self.st.blackout => self.run_action(ctx, Action::Blackout),
            Trigger::Blackout(_) => {}
            Trigger::ToggleBlackout => self.run_action(ctx, Action::Blackout),
        }
    }

    /// Settings ▸ Remote control and MIDI.
    pub fn remote_settings(&mut self, ui: &mut egui::Ui) {
        ui.add_space(GAP_12);
        widgets::overline(ui, "Remote control");
        let mut osc = self.prefs.remote_cues;
        if widgets::switch_row(ui, &mut osc, "OSC and WebSocket cues (no PIN)").changed() {
            self.prefs.remote_cues = osc;
            self.prefs.save(&self.data_dir);
        }
        ui.label(
            RichText::new("Show control apps: OSC /lumencast/go, /lumencast/back, /lumencast/cue 2.5 on UDP 9000; JSON on ws:9101. Anyone on the network can send: use it on trusted networks.")
                .color(TEXT_3)
                .font(caption()),
        );
        let mut phone_on = self.prefs.phone_remote;
        if widgets::switch_row(ui, &mut phone_on, "Phone remote (PIN, local network only)").changed() {
            self.prefs.phone_remote = phone_on;
            self.prefs.save(&self.data_dir);
        }
        if let Some(e) = &self.remote.phone_error {
            ui.label(RichText::new(e).color(DANGER).font(caption()));
        }
        if self.prefs.phone_remote && self.remote.phone_running() {
            let url = phone::url(phone::local_ip(), PHONE_PORT);
            if phone_card(ui, &url, &self.prefs.phone_pin) {
                self.prefs.phone_pin = new_pin();
                self.prefs.save(&self.data_dir);
            }
        }
        if let Some(listening) = self.remote.listening() {
            ui.label(RichText::new(format!("Listening: {listening}")).color(TEXT_3).font(caption()));
        }
        if let Some(refused) = &self.remote.refused {
            ui.label(RichText::new(format!("Last refused: {refused}")).color(WARN).font(caption()));
        }
        self.midi_settings(ui);
    }

    fn midi_settings(&mut self, ui: &mut egui::Ui) {
        ui.add_space(GAP_12);
        widgets::overline(ui, "MIDI");
        let current = self.prefs.midi.device.clone();
        let mut chosen = current.clone();
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("midi-device")
                .selected_text(current.clone().unwrap_or_else(|| "Off".into()))
                .width(220.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut chosen, None, "Off");
                    let mut names = self.remote.midi.available.clone();
                    if let Some(c) = &current {
                        if !names.contains(c) {
                            names.push(c.clone());
                        }
                    }
                    for n in names {
                        ui.selectable_value(&mut chosen, Some(n.clone()), n);
                    }
                });
            if ui.button("Refresh").clicked() || !self.remote.midi.listed {
                self.remote.midi.scan();
            }
        });
        if chosen != current {
            self.prefs.midi.device = chosen;
            self.prefs.save(&self.data_dir);
        }
        ui.label(RichText::new(&self.remote.midi.status).color(TEXT_3).font(caption()));
        if self.prefs.midi.device.is_none() {
            return;
        }
        let mut targets = vec![MidiTarget::Go, MidiTarget::Back, MidiTarget::Release, MidiTarget::Blackout];
        targets.extend(
            self.prefs.midi.mappings.iter().filter_map(|m| matches!(m.target, MidiTarget::Cue(_)).then_some(m.target)),
        );
        egui::Grid::new("midi-map").num_columns(3).spacing([GAP_12, GAP_4]).show(ui, |ui| {
            for t in targets {
                ui.label(RichText::new(t.label()).color(TEXT_1));
                let learning = self.remote.midi.mapper.learning == Some(t);
                let mapped = self.prefs.midi.trigger_of(t).map_or("not set".into(), |k| k.label());
                ui.label(
                    RichText::new(if learning { "press a key…".to_string() } else { mapped })
                        .font(mono())
                        .color(if learning { ACCENT } else { TEXT_2 }),
                );
                ui.horizontal(|ui| {
                    if ui.selectable_label(learning, "Learn").clicked() {
                        self.remote.midi.mapper.learning = if learning { None } else { Some(t) };
                    }
                    if ui.small_button("Clear").clicked() {
                        self.prefs.midi.unmap(t);
                        self.prefs.save(&self.data_dir);
                    }
                });
                ui.end_row();
            }
        });
        ui.horizontal(|ui| {
            let id = egui::Id::unique("midi-cue-number");
            let mut text: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
            ui.label(RichText::new("Key for cue").color(TEXT_2));
            ui.add(egui::TextEdit::singleline(&mut text).desired_width(56.0).hint_text("2.5"));
            if ui.button("Learn").clicked() {
                match parse_number(&text) {
                    Ok(n) => self.remote.midi.mapper.learning = Some(MidiTarget::Cue(n)),
                    Err(e) => self.st.status = format!("MIDI: {e}"),
                }
            }
            ui.data_mut(|d| d.insert_temp(id, text));
        });
        if let Some(MidiTarget::Cue(n)) = self.remote.midi.mapper.learning {
            ui.label(
                RichText::new(format!("Press the key for cue {}", format_number(n))).color(ACCENT).font(caption()),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_qr_code_encodes_the_phone_address() {
        let url = phone::url("192.168.1.20".parse().unwrap(), PHONE_PORT);
        let (modules, width) = qr_modules(&url).unwrap();
        assert_eq!(modules.len(), width * width);
        // Draw it as a picture (4 px per module, quiet zone) and read it back with a decoder.
        let (scale, quiet) = (4, 4);
        let side = (width + 2 * quiet) * scale;
        let mut img = rqrr::PreparedImage::prepare_from_greyscale(side, side, |x, y| {
            let (mx, my) = ((x / scale) as isize - quiet as isize, (y / scale) as isize - quiet as isize);
            let inside = (0..width as isize).contains(&mx) && (0..width as isize).contains(&my);
            if inside && modules[my as usize * width + mx as usize] {
                0
            } else {
                255
            }
        });
        let grids = img.detect_grids();
        assert_eq!(grids.len(), 1, "one QR code found");
        let (_, text) = grids[0].decode().unwrap();
        assert_eq!(text, "http://192.168.1.20:9102/remote");
    }
}
