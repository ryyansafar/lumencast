//! The phone camera in the editor: starts and stops its web server (`phone_camera.rs`) to match
//! the preferences, adds each phone that starts sending to the Cameras panel, answers
//! `phone-camera on|off`, and draws the "Add phone camera" card (QR code, address, PIN).

use std::collections::HashSet;
use std::net::IpAddr;
use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText, Vec2};
use lumencast_camera::{phone_key, phone_senders, PhoneSender};

use crate::app::App;
use crate::phone::local_ip;
use crate::phone_camera::{url, PhoneCameraServer, PHONE_CAMERA_PORT};
use crate::phone_cert;
use crate::prefs::Prefs;
use crate::remote::new_pin;
use crate::theme::*;

/// How often the computer's address is looked at again (a new address needs a new certificate).
const ADDRESS_CHECK: Duration = Duration::from_secs(5);
/// The one line the card says under the address.
pub const PHONE_STEPS: &str = "Open in Chrome, tap Advanced → Proceed the first time, then Start camera.";

/// The phone camera server and what the editor knows about the phones.
#[derive(Default)]
pub struct PhoneCamera {
    server: Option<PhoneCameraServer>,
    /// The address the running server's certificate was made for.
    ip: Option<IpAddr>,
    checked: Option<Instant>,
    /// Why the server could not start, if it could not.
    pub error: Option<String>,
    /// Phones already added to the Cameras panel this session (a phone removed there is not
    /// added back while it keeps sending).
    seen: HashSet<String>,
    /// The "Add phone camera" card is open in the Cameras panel.
    pub card_open: bool,
    /// An address to show without a running server (screenshots).
    #[cfg(test)]
    pub shown_url: Option<String>,
}

impl PhoneCamera {
    pub fn running(&self) -> bool {
        self.server.is_some()
    }

    /// Starts or stops the server to match the preferences. Makes a PIN on first use; the
    /// phone remote and the phone camera share it.
    pub fn sync(&mut self, prefs: &mut Prefs, data_dir: &Path) {
        if prefs.phone_camera && prefs.phone_pin.len() != 4 {
            prefs.phone_pin = new_pin();
            prefs.save(data_dir);
        }
        if !prefs.phone_camera {
            self.server = None;
            self.ip = None;
            return;
        }
        if self.server.is_some() && self.checked.is_some_and(|t| t.elapsed() < ADDRESS_CHECK) {
            self.set_pin(&prefs.phone_pin);
            return;
        }
        self.checked = Some(Instant::now());
        let ip = local_ip();
        if self.server.is_none() || self.ip != Some(ip) {
            self.server = None;
            match start(data_dir, ip, &prefs.phone_pin) {
                Ok(server) => {
                    self.server = Some(server);
                    self.ip = Some(ip);
                    self.error = None;
                }
                Err(e) => {
                    log::warn!("phone camera: {e}");
                    self.error = Some(e);
                    // Do not retry every frame: the next click or command tries again.
                    prefs.phone_camera = false;
                }
            }
        }
        self.set_pin(&prefs.phone_pin);
    }

    fn set_pin(&self, pin: &str) {
        if let Some(s) = &self.server {
            s.set_pin(pin);
        }
    }

    /// The address phones open (with the server's real port).
    pub fn url(&self) -> Option<String> {
        #[cfg(test)]
        if let Some(url) = &self.shown_url {
            return Some(url.clone());
        }
        let server = self.server.as_ref()?;
        Some(url(self.ip.unwrap_or_else(local_ip), server.addr.port()))
    }

    /// Phones that started sending since the last call and were not seen before.
    fn newly_sending(&mut self) -> Vec<PhoneSender> {
        let fresh: Vec<PhoneSender> =
            phone_senders().into_iter().filter(|s| s.sending() && !self.seen.contains(&s.name)).collect();
        self.seen.extend(fresh.iter().map(|s| s.name.clone()));
        fresh
    }

    /// One line for `status` and `people`: `phone camera on (https://…:9103/camera), 1 phone
    /// sending: Stage left`, or `None` while it is off and no phone ever sent.
    pub fn describe(&self) -> Option<String> {
        let senders = phone_senders();
        let sending: Vec<&str> = senders.iter().filter(|s| s.sending()).map(|s| s.name.as_str()).collect();
        let stopped: Vec<&str> = senders.iter().filter(|s| !s.sending()).map(|s| s.name.as_str()).collect();
        let mut line = match self.url() {
            Some(url) => format!("phone camera on ({url})"),
            None if senders.is_empty() => return None,
            None => "phone camera off".to_string(),
        };
        match sending.len() {
            0 => line.push_str(", no phone sending"),
            1 => line.push_str(&format!(", 1 phone sending: {}", sending[0])),
            n => line.push_str(&format!(", {n} phones sending: {}", sending.join(", "))),
        }
        if !stopped.is_empty() {
            line.push_str(&format!("; stopped: {}", stopped.join(", ")));
        }
        Some(line)
    }
}

fn start(data_dir: &Path, ip: IpAddr, pin: &str) -> Result<PhoneCameraServer, String> {
    let id = phone_cert::load_or_create(data_dir, &phone_cert::wanted_names(&[ip]))?;
    PhoneCameraServer::start(PHONE_CAMERA_PORT, pin, phone_cert::server_config(&id)?)
}

impl App {
    /// The phone camera's work for this frame (runs while the editor window is hidden too).
    pub(crate) fn phone_camera_tick(&mut self) {
        self.remote.phone_camera.sync(&mut self.prefs, &self.data_dir);
        for phone in self.remote.phone_camera.newly_sending() {
            let key = phone_key(&phone.name);
            let known = self.st.project.people.cameras.iter().any(|c| c.camera.as_deref() == Some(key.as_str()));
            if known {
                continue;
            }
            if self.st.locked() {
                self.st.status = format!("Phone camera \"{}\" is sending; unlock to add it to Cameras", phone.name);
                continue;
            }
            self.st.checkpoint();
            self.st.project.people.camera_mut(Some(&key)).tracking = true;
            self.st.status = format!("Phone camera \"{}\" connected: it is in the Cameras panel", phone.name);
        }
    }

    /// `phone-camera [on|off]`.
    pub(crate) fn phone_camera_command(&mut self, on: Option<bool>) -> String {
        if let Some(on) = on {
            self.prefs.phone_camera = on;
            self.prefs.save(&self.data_dir);
            self.remote.phone_camera.sync(&mut self.prefs, &self.data_dir);
            if let Some(e) = &self.remote.phone_camera.error.clone().filter(|_| on) {
                return format!("error: {e}");
            }
        }
        let pc = &self.remote.phone_camera;
        match (pc.describe(), pc.running()) {
            (Some(line), true) => format!("{line}; PIN {}", self.prefs.phone_pin),
            (Some(line), false) => line,
            (None, _) => "phone camera off".into(),
        }
    }

    /// The "Add phone camera" button and, when it is open, the card under it.
    pub(crate) fn phone_camera_button(&mut self, ui: &mut egui::Ui) {
        let open = self.remote.phone_camera.card_open;
        if ui
            .selectable_label(open, "Add phone camera")
            .on_hover_text("Use a phone's camera: scan a QR code, no app to install")
            .clicked()
        {
            self.remote.phone_camera.card_open = !open;
            if !open && !self.prefs.phone_camera {
                self.phone_camera_command(Some(true));
            }
        }
    }

    pub(crate) fn phone_camera_card(&mut self, ui: &mut egui::Ui) {
        if !self.remote.phone_camera.card_open {
            return;
        }
        egui::Frame::group(ui.style()).show(ui, |ui| {
            if let Some(e) = &self.remote.phone_camera.error {
                ui.label(RichText::new(e).color(DANGER).font(caption()));
            }
            match self.remote.phone_camera.url() {
                Some(url) => self.phone_camera_qr(ui, &url),
                None => {
                    if ui.button("Turn on the phone camera").clicked() {
                        self.phone_camera_command(Some(true));
                    }
                }
            }
            for s in phone_senders() {
                let (text, color) = if s.sending() {
                    (format!("{}: sending", s.name), LIVE)
                } else {
                    (format!("{}: phone camera stopped sending", s.name), WARN)
                };
                ui.label(RichText::new(text).font(caption()).color(color));
            }
        });
    }

    fn phone_camera_qr(&mut self, ui: &mut egui::Ui, url: &str) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(148.0), egui::Sense::hover());
            crate::remote_ui::paint_qr(ui.painter(), rect, url);
            ui.vertical(|ui| {
                ui.label(RichText::new("Scan with a phone on the same Wi-Fi:").color(TEXT_2));
                ui.add(egui::Label::new(RichText::new(url).font(mono()).color(TEXT_1)).selectable(true));
                ui.label(RichText::new(PHONE_STEPS).color(TEXT_3).font(caption()));
                ui.add_space(GAP_4);
                ui.label(RichText::new("PIN").color(TEXT_3).font(caption()));
                ui.label(RichText::new(&self.prefs.phone_pin).font(mono_size(SIZE_TITLE)).color(ACCENT));
                ui.horizontal(|ui| {
                    if ui.button("New PIN").on_hover_text("Also changes the phone remote's PIN").clicked() {
                        self.prefs.phone_pin = new_pin();
                        self.prefs.save(&self.data_dir);
                    }
                    if ui.button("Turn off").on_hover_text("Stop listening for phones").clicked() {
                        self.phone_camera_command(Some(false));
                        self.remote.phone_camera.card_open = false;
                    }
                });
            });
        });
    }
}
