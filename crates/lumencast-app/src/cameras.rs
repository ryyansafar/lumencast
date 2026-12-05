//! Cameras for camera surfaces and React to movement: started when a surface needs one, stopped
//! when none does. Camera access is only asked for from a click in the editor (the OS prompt must
//! never appear over a fullscreen projector output); until then cameras wait without opening.

use std::sync::{Arc, Mutex};

use eframe::egui::{Color32, Visuals};
use lumencast_camera::{describe, CameraHub, DeviceInfo, Permission, Status};
use lumencast_core::Project;
use lumencast_render::{LiveInputs, VideoFrame};

/// How often the permission answer is read again (it can change in the system settings).
const PERMISSION_CHECK_SECONDS: f64 = 0.5;
/// How long to wait for macOS to answer "Allow camera" before saying it showed no prompt.
pub const ASK_TIMEOUT_SECONDS: f64 = 5.0;
/// Shown when asking for camera access led nowhere.
pub const NO_PROMPT: &str = "macOS didn't show the camera prompt. Open Lumencast from its app icon, or allow it in \
    System Settings → Privacy & Security → Camera.";

/// Where the last "Allow camera" request is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    Idle,
    /// Waiting for the answer since this time.
    Waiting(f64),
    /// No yes came back: macOS said no without a prompt, or never answered.
    Failed,
}

pub struct Cameras {
    /// Created when a camera is first needed, so a project without cameras starts no threads.
    hub: Option<CameraHub>,
    permission: Permission,
    checked_at: Option<f64>,
    ask: Ask,
    /// The answer to the pending request, set on whichever thread the OS answers on.
    answer: Arc<Mutex<Option<bool>>>,
    /// `ctx.input().time` of the last update.
    now: f64,
    /// No real cameras at all (tests and screenshots).
    offline: bool,
    /// Cameras to run besides the project's (the ones the Cameras panel shows).
    pub extra: Vec<Option<String>>,
    /// The camera an open calibration wizard is using, kept apart so the panel's list and the
    /// wizard never overwrite each other.
    pub wizard: Option<String>,
    /// The camera "Align camera to projector" is using (`Some(None)`: the first camera found).
    pub align: Option<Option<String>>,
}

impl Default for Cameras {
    fn default() -> Self {
        Self {
            hub: None,
            permission: Permission::NotAsked,
            checked_at: None,
            ask: Ask::Idle,
            answer: Arc::default(),
            now: 0.0,
            offline: false,
            extra: Vec::new(),
            wizard: None,
            align: None,
        }
    }
}

/// What the Look section says about one camera.
#[derive(Debug)]
pub enum CameraState {
    /// Camera access has not been asked for yet: offer the button.
    NeedsAccess,
    /// "Allow camera" was pressed; macOS has not answered yet.
    Asking,
    /// Asking led nowhere (no prompt appeared, or no answer in time): say so, offer the settings.
    NoPrompt,
    /// Access was refused or turned off in the system settings.
    AccessOff,
    Starting,
    Live,
    /// Unplugged while running: the surface holds its last picture.
    Lost,
    NotFound,
    Problem(String),
}

impl Cameras {
    /// Cameras that never open a device and report `permission` (for tests and screenshots).
    #[cfg(test)]
    pub fn offline(permission: Permission) -> Self {
        Self { offline: true, permission, ..Self::default() }
    }

    /// As if "Allow camera" had been pressed and macOS never showed a prompt (screenshots).
    #[cfg(test)]
    pub fn with_failed_request(self) -> Self {
        Self { ask: Ask::Failed, ..self }
    }

    fn hub(&mut self) -> Option<&mut CameraHub> {
        if self.offline {
            return None;
        }
        Some(self.hub.get_or_insert_with(CameraHub::new))
    }

    /// Call once per frame before rendering: starts and stops cameras to match the project and
    /// returns their pictures and movement for the renderer.
    pub fn update(&mut self, project: &Project, now: f64) -> LiveInputs {
        self.tick_ask(now);
        if self.offline {
            return LiveInputs::default();
        }
        if self.checked_at.is_none_or(|t| now - t >= PERMISSION_CHECK_SECONDS) {
            self.permission = lumencast_camera::permission();
            self.checked_at = Some(now);
        }
        let mut wanted = project.cameras_in_use();
        for c in self.extra.iter().filter(|c| lumencast_core::people_setup::is_hub_camera(c.as_deref())) {
            if !wanted.contains(c) {
                wanted.push(c.clone());
            }
        }
        if let Some(c) = self.align.clone().filter(|c| lumencast_core::people_setup::is_hub_camera(c.as_deref())) {
            if !wanted.contains(&c) {
                wanted.push(c);
            }
        }
        if let Some(name) = &self.wizard {
            let c = Some(name.clone());
            if !wanted.contains(&c) {
                wanted.push(c);
            }
        }
        if wanted.is_empty() && self.hub.is_none() {
            return LiveInputs::default();
        }
        let Some(hub) = self.hub() else { return LiveInputs::default() };
        hub.sync(&wanted);
        let hub = &*hub;
        let frame = |device: Option<&str>| {
            let camera = hub.get(device)?;
            let f = camera.latest_frame()?;
            let source = camera.device().unwrap_or("first camera").to_string();
            Some(VideoFrame { source, counter: f.counter, width: f.width, height: f.height, rgba: f.rgba.clone() })
        };
        LiveInputs::collect(project, frame, |device, sensitivity| hub.get(device).map_or(0.0, |c| c.level(sensitivity)))
    }

    /// The newest picture of a running camera (`None` = the first camera found).
    pub fn picture(&self, device: Option<&str>) -> Option<crate::people::Picture> {
        let f = self.hub.as_ref()?.get(device)?.latest_frame()?;
        Some(crate::people::Picture { width: f.width, height: f.height, rgba: f.rgba.clone(), counter: f.counter })
    }

    /// Asks for camera access (shows the OS prompt the first time). Call only from a user action.
    /// Asking again after a request led nowhere is allowed.
    pub fn request_access(&mut self) {
        if self.offline || self.permission != Permission::NotAsked || matches!(self.ask, Ask::Waiting(_)) {
            return;
        }
        log::info!("camera: asking macOS for camera access ({})", launched_from());
        *lock(&self.answer) = None;
        self.ask = Ask::Waiting(self.now);
        let answer = self.answer.clone();
        lumencast_camera::request_permission(move |granted| *lock(&answer) = Some(granted));
        // Read the answer again soon.
        self.checked_at = None;
    }

    /// Follows a pending "Allow camera" request: a yes ends it, a no or no answer within
    /// [`ASK_TIMEOUT_SECONDS`] marks it failed so the editor can say what to do instead.
    fn tick_ask(&mut self, now: f64) {
        self.now = now;
        let Ask::Waiting(since) = self.ask else { return };
        match lock(&self.answer).take() {
            Some(true) => {
                log::info!("camera: macOS allowed camera access");
                self.ask = Ask::Idle;
            }
            Some(false) => {
                log::warn!(
                    "camera: macOS answered no to the access request (permission was {:?}; {})",
                    self.permission,
                    launched_from()
                );
                self.ask = Ask::Failed;
            }
            None if now - since >= ASK_TIMEOUT_SECONDS => {
                log::warn!(
                    "camera: no answer from macOS {ASK_TIMEOUT_SECONDS} s after asking for camera access \
                     (permission {:?}; {}); no prompt was shown",
                    self.permission,
                    launched_from()
                );
                self.ask = Ask::Failed;
            }
            None => return,
        }
        self.checked_at = None;
    }

    /// Connected cameras by name (empty until the first list has been read), then the phones
    /// that have sent pictures (`phone:<name>`).
    pub fn device_names(&mut self) -> Vec<String> {
        let mut names: Vec<String> =
            self.hub().map(|h| h.devices().into_iter().map(|d: DeviceInfo| d.name).collect()).unwrap_or_default();
        if !self.offline {
            names.extend(lumencast_camera::phone_senders().into_iter().map(|s| lumencast_camera::phone_key(&s.name)));
        }
        names
    }

    /// The state of the camera called `device` (`None` = the first camera found).
    pub fn state(&self, device: Option<&str>) -> CameraState {
        if let Some(state) = access_state(self.permission, self.ask).filter(|_| needs_access(device)) {
            return state;
        }
        let Some(camera) = self.hub.as_ref().and_then(|h| h.get(device)) else { return CameraState::Starting };
        match camera.status() {
            Status::Starting => CameraState::Starting,
            Status::Live { .. } => CameraState::Live,
            Status::NoPermission => CameraState::AccessOff,
            Status::Missing if camera.latest_frame().is_some() => CameraState::Lost,
            Status::Missing => CameraState::NotFound,
            Status::Error(e) => CameraState::Problem(e),
        }
    }

    /// True if `a` and `b` name the same running camera (e.g. a name and `None`, the first
    /// camera found, when that is the camera with that name).
    pub fn same_device(&self, a: Option<&str>, b: Option<&str>) -> bool {
        let Some(hub) = self.hub.as_ref() else { return false };
        matches!((hub.get(a), hub.get(b)), (Some(x), Some(y)) if std::ptr::eq(x, y))
    }

    /// The newest picture of the camera called `device`, if it is running.
    pub fn frame(&self, device: Option<&str>) -> Option<std::sync::Arc<lumencast_camera::Frame>> {
        self.hub.as_ref()?.get(device)?.latest_frame()
    }

    /// Movement level 0..1 the camera `device` sees with this sensitivity (0 if not running).
    pub fn level(&self, device: Option<&str>, sensitivity: f32) -> f32 {
        self.hub.as_ref().and_then(|h| h.get(device)).map_or(0.0, |c| c.level(sensitivity))
    }

    /// One line for the bottom bar and its colour, or `None` when no camera is in use.
    pub fn status_line(&self, visuals: &Visuals) -> Option<(String, Color32)> {
        let hub = self.hub.as_ref()?;
        hub.cameras().next()?;
        let any_local = hub.cameras().any(|c| needs_access(c.device()));
        let text = match access_state(self.permission, self.ask).filter(|_| any_local) {
            Some(CameraState::Asking) => Some("camera: asking macOS…"),
            Some(CameraState::NoPrompt) => Some("camera: macOS didn't show the camera prompt (see Look)"),
            Some(CameraState::AccessOff) => Some("camera access is turned off for Lumencast"),
            Some(_) => Some("camera: waiting for access (select the surface and press Allow camera)"),
            None => None,
        };
        if let Some(text) = text {
            return Some((text.into(), visuals.warn_fg_color));
        }
        let mut color = visuals.weak_text_color();
        let parts: Vec<String> = hub
            .cameras()
            .map(|c| {
                match c.status() {
                    Status::Live { .. } | Status::Starting => {}
                    Status::Error(_) => color = visuals.error_fg_color,
                    _ => color = visuals.warn_fg_color,
                }
                format!("camera {}", describe(c))
            })
            .collect();
        Some((parts.join("  ·  "), color))
    }
}

impl Cameras {
    /// True if the camera is in use but cannot deliver pictures (not found or unplugged), for
    /// the Health pill.
    pub fn is_unavailable(&self, device: Option<&str>) -> bool {
        matches!(self.state(device), CameraState::Lost | CameraState::NotFound)
    }
}

/// Plugged-in cameras need the computer's camera access; network and phone cameras do not.
pub fn needs_access(device: Option<&str>) -> bool {
    !device.is_some_and(|d| lumencast_camera::is_url(d) || lumencast_camera::phone_name(d).is_some())
}

/// True for a phone sending to the phone camera page (`phone:<name>`).
pub fn is_phone(device: Option<&str>) -> bool {
    device.is_some_and(|d| lumencast_camera::phone_name(d).is_some())
}

/// What camera access alone says, before any camera is looked at (`None`: access is granted).
fn access_state(permission: Permission, ask: Ask) -> Option<CameraState> {
    match (permission, ask) {
        (Permission::Granted, _) => None,
        (_, Ask::Waiting(_)) => Some(CameraState::Asking),
        (Permission::Denied, _) => Some(CameraState::AccessOff),
        (Permission::NotAsked, Ask::Failed) => Some(CameraState::NoPrompt),
        (Permission::NotAsked, Ask::Idle) => Some(CameraState::NeedsAccess),
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// For the log: macOS attributes camera access to the app bundle, or to the terminal app when
/// the binary was started from a shell.
fn launched_from() -> String {
    match std::env::current_exe() {
        Ok(p) if p.to_string_lossy().contains(".app/Contents/MacOS/") => format!("app bundle {}", p.display()),
        Ok(p) => format!("not an app bundle: {} (macOS asks on behalf of the terminal, if at all)", p.display()),
        Err(e) => format!("executable unknown: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Offline cameras with a request in flight, as if "Allow camera" had been pressed at `at`.
    fn asking(at: f64) -> Cameras {
        Cameras { ask: Ask::Waiting(at), now: at, ..Cameras::offline(Permission::NotAsked) }
    }

    #[test]
    fn allow_camera_never_fails_silently() {
        let project = Project::default();
        let mut c = asking(10.0);
        c.update(&project, 12.0);
        assert!(matches!(c.state(None), CameraState::Asking), "asking macOS… while waiting");
        c.update(&project, 15.1);
        assert!(matches!(c.state(None), CameraState::NoPrompt), "no answer within 5 s");

        let mut c = asking(10.0);
        *lock(&c.answer) = Some(false);
        c.update(&project, 10.1);
        assert!(matches!(c.state(None), CameraState::NoPrompt), "a no without a prompt");
        c.permission = Permission::Denied;
        assert!(matches!(c.state(None), CameraState::AccessOff), "a no the user gave in the prompt");

        let mut c = asking(10.0);
        *lock(&c.answer) = Some(true);
        c.update(&project, 10.1);
        c.permission = Permission::Granted;
        assert!(matches!(c.state(None), CameraState::Starting));
        assert!(NO_PROMPT.contains("System Settings → Privacy & Security → Camera"));
    }

    #[test]
    fn phone_and_network_cameras_need_no_camera_access() {
        let c = Cameras::offline(Permission::NotAsked);
        assert!(matches!(c.state(None), CameraState::NeedsAccess));
        assert!(matches!(c.state(Some("FaceTime HD Camera")), CameraState::NeedsAccess));
        assert!(matches!(c.state(Some("phone:Stage left")), CameraState::Starting));
        assert!(matches!(c.state(Some("http://10.0.0.5/stream")), CameraState::Starting));
        assert!(is_phone(Some("phone:x")) && !is_phone(Some("x")) && !is_phone(None));
    }
}
