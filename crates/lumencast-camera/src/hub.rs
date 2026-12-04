//! The cameras a project needs, started and stopped as surfaces start and stop using them, plus
//! a device list that refreshes itself in the background.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::capture::{lock, Camera};
use crate::{list_devices, DeviceInfo, Status};

/// How often the device list is refreshed (each read leaks a few tiny strings inside the macOS
/// backend, so not more often than a person needs to see a newly plugged camera).
const DEVICE_REFRESH: Duration = Duration::from_secs(5);

/// The device list as last read: `None` until the first read finished.
type Devices = Arc<Mutex<Option<Result<Vec<DeviceInfo>, String>>>>;

/// Running cameras, keyed by what was asked for (`None` = the first camera found). A camera
/// keeps its key while it runs, so an unplugged camera holds its last picture. When "the first
/// camera" and that same device are both wanted, they share one camera instead of opening the
/// device twice.
pub struct CameraHub {
    cameras: Vec<Camera>,
    /// The device "the first camera" currently shares, if any.
    alias: Option<String>,
    devices: Devices,
    stop: Arc<AtomicBool>,
}

impl Default for CameraHub {
    fn default() -> Self {
        Self::new()
    }
}

impl CameraHub {
    /// Starts reading the device list in the background. No camera is opened yet.
    pub fn new() -> Self {
        let devices: Devices = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let (list, done) = (devices.clone(), stop.clone());
        let spawned = thread::Builder::new().name("camera-devices".into()).spawn(move || {
            while !done.load(Ordering::Relaxed) {
                let found = list_devices();
                *lock(&list) = Some(found);
                for _ in 0..DEVICE_REFRESH.as_millis() / 100 {
                    if done.load(Ordering::Relaxed) {
                        return;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
        });
        if let Err(e) = spawned {
            *lock(&devices) = Some(Err(format!("could not list cameras: {e}")));
        }
        Self { cameras: Vec::new(), alias: None, devices, stop }
    }

    /// Connected cameras as last read (empty until the first read finished or if it failed).
    pub fn devices(&self) -> Vec<DeviceInfo> {
        lock(&self.devices).as_ref().and_then(|r| r.as_ref().ok()).cloned().unwrap_or_default()
    }

    /// Why the device list is empty, if reading it failed.
    pub fn device_error(&self) -> Option<String> {
        lock(&self.devices).as_ref().and_then(|r| r.as_ref().err()).cloned()
    }

    /// Starts the cameras in `wanted` that are not running yet and stops the others.
    pub fn sync(&mut self, wanted: &[Option<String>]) {
        let first = self.devices().first().map(|d| d.name.clone());
        self.alias =
            first.filter(|name| wanted.contains(&None) && wanted.iter().any(|w| w.as_deref() == Some(name.as_str())));
        let needed: Vec<&Option<String>> = wanted.iter().filter(|w| !(w.is_none() && self.alias.is_some())).collect();
        self.cameras.retain(|c| needed.iter().any(|w| w.as_deref() == c.device()));
        for w in needed {
            if !self.cameras.iter().any(|c| c.device() == w.as_deref()) {
                self.cameras.push(Camera::start(w.clone()));
            }
        }
    }

    /// The running camera for `wanted` (`None` = the first camera found).
    pub fn get(&self, wanted: Option<&str>) -> Option<&Camera> {
        let key = wanted.or(self.alias.as_deref());
        self.cameras.iter().find(|c| c.device() == key)
    }

    pub fn cameras(&self) -> impl Iterator<Item = &Camera> {
        self.cameras.iter()
    }

    /// One line for a status bar, e.g. `FaceTime HD Camera · 30 fps`, or `None` without cameras.
    pub fn summary(&self) -> Option<String> {
        let parts: Vec<String> = self.cameras().map(describe).collect();
        (!parts.is_empty()).then(|| parts.join("  ·  "))
    }
}

impl Drop for CameraHub {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// A short description of a camera's state for status bars and logs.
pub fn describe(camera: &Camera) -> String {
    let name = camera.name();
    match camera.status() {
        Status::Live { fps } => format!("{name} · {fps:.0} fps"),
        Status::Starting => format!("{name} · starting…"),
        Status::NoPermission => format!("{name} · no camera access"),
        Status::Missing if camera.latest_frame().is_some() => format!("{name} disconnected · showing the last picture"),
        Status::Missing => format!("{name} · not found"),
        Status::Error(e) => format!("{name} · {e}"),
    }
}
