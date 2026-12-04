//! Camera permission. Only macOS asks the user; elsewhere access is assumed and a blocked camera
//! shows up as an error when it is opened.
//!
//! The OS prompt appears the first time an app opens a camera, so cameras are never opened while
//! the answer is [`Permission::NotAsked`]: the host calls [`request_permission`] from a user
//! action (a button in the editor), never on its own over a fullscreen projector output. An
//! unbundled binary started from a terminal is attributed to the terminal app by macOS.

use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Granted,
    /// The user has not been asked yet.
    NotAsked,
    /// Turned off in the system settings (or restricted by the administrator).
    Denied,
}

/// The current answer, without asking.
#[cfg(target_os = "macos")]
pub fn permission() -> Permission {
    use nokhwa_bindings_macos::{current_authorization_status, AVAuthorizationStatus};
    match current_authorization_status() {
        AVAuthorizationStatus::Authorized => Permission::Granted,
        AVAuthorizationStatus::NotDetermined => Permission::NotAsked,
        AVAuthorizationStatus::Denied | AVAuthorizationStatus::Restricted => Permission::Denied,
    }
}

#[cfg(not(target_os = "macos"))]
pub fn permission() -> Permission {
    Permission::Granted
}

/// Asks for camera access (shows the OS prompt if the user has not answered yet). `done` gets
/// the answer, on some other thread.
pub fn request_permission(done: impl FnOnce(bool) + Send + 'static) {
    let done = Mutex::new(Some(done));
    let finish = move |granted: bool| {
        if let Some(f) = done.lock().unwrap_or_else(|e| e.into_inner()).take() {
            f(granted);
        }
    };
    request_os(finish);
}

/// Asks AVFoundation directly. nokhwa 0.10's `nokhwa_initialize` passes a media type that current
/// macOS ignores, so no prompt ever appeared and only status checks reached the system.
#[cfg(target_os = "macos")]
fn request_os(finish: impl Fn(bool) + Send + Sync + 'static) {
    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_av_foundation::{AVCaptureDevice, AVMediaTypeVideo};

    let Some(media) = (unsafe { AVMediaTypeVideo }) else {
        log::warn!("camera: AVMediaTypeVideo is not available on this system");
        finish(false);
        return;
    };
    let block = RcBlock::new(move |granted: Bool| finish(granted.as_bool()));
    unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(media, &block) };
}

#[cfg(not(target_os = "macos"))]
fn request_os(finish: impl Fn(bool) + Send + Sync + 'static) {
    finish(true);
}

/// Opens the system page where camera access is turned on or off.
pub fn open_privacy_settings() -> Result<(), String> {
    let spawn = |program: &str, args: &[&str]| {
        std::process::Command::new(program)
            .args(args)
            .spawn()
            .map(drop)
            .map_err(|e| format!("could not open the system settings: {e}"))
    };
    if cfg!(target_os = "macos") {
        spawn("open", &["x-apple.systempreferences:com.apple.preference.security?Privacy_Camera"])
    } else if cfg!(windows) {
        spawn("cmd", &["/C", "start", "ms-settings:privacy-webcam"])
    } else {
        Err("camera access is controlled by your desktop's settings (check that you can open /dev/video*)".into())
    }
}
