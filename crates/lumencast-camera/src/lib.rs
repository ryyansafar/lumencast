//! lumencast camera: live webcam pictures and a movement meter for interactive projection.
//!
//! [`Camera`] captures one device on background threads and keeps only the newest picture, so
//! the renderer never waits for it; it reconnects by itself when the device comes back and holds
//! the last picture meanwhile. [`CameraHub`] runs the cameras a project needs. [`motion`] turns
//! consecutive pictures into a 0..1 movement level. Capture uses `nokhwa` (AVFoundation on macOS,
//! Media Foundation on Windows, V4L2 on Linux). Network cameras (MJPEG over HTTP from an
//! ESP32-CAM or a phone app, or a still-picture address) work the same way: pass an
//! `http://` address instead of a camera name, or a [`CameraSpec`]. Phones sending pictures to
//! the editor's phone camera page are cameras called `phone:<name>` ([`phone`]). No GPU or UI
//! code here.

mod capture;
mod convert;
pub mod detect;
mod hub;
mod mjpeg;
pub mod motion;
mod network;
mod permission;
pub mod phone;
pub mod tags;

use std::sync::Arc;
use std::time::{Duration, Instant};

pub use capture::{choose_format, pick_device, Camera, RETRY, WANTED};
pub use hub::{describe, CameraHub};
pub use network::{is_url, CameraSpec, NetOptions};
pub use permission::{open_privacy_settings, permission, request_permission, Permission};
pub use phone::{phone_key, phone_name, phone_senders, push_phone_frame, PhoneSender, PHONE_CAMERA, PHONE_STALE};

/// What a camera is doing, for the editor and health checks.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    /// Opening the device (or waiting for its first picture).
    #[default]
    Starting,
    /// Pictures are arriving at this rate.
    Live {
        fps: f32,
    },
    /// Camera access has not been granted (or was turned off).
    NoPermission,
    /// The device is not connected. If it was unplugged while running, the last picture is
    /// still available from [`Camera::latest_frame`].
    Missing,
    Error(String),
}

/// One camera picture.
#[derive(Debug)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Tightly packed RGBA8 (sRGB), top row first, exactly as the camera sees it (not mirrored).
    pub rgba: Arc<Vec<u8>>,
    /// Pictures from this camera are numbered 1, 2, ... (the number keeps growing across
    /// reconnects, so a changed number always means a new picture).
    pub counter: u64,
    /// When the picture was handed over by the capture thread.
    pub timestamp: Instant,
    /// How long before `timestamp` the sensor captured it, when the backend reports that. For a
    /// network camera: how long before `timestamp` the picture started arriving (network
    /// transfer of the rest of it plus decoding; the camera's own delay is unknown).
    pub capture_age: Option<Duration>,
}

/// A connected camera.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceInfo {
    /// The name people see, e.g. "FaceTime HD Camera"; used to pick the camera again later.
    pub name: String,
    pub description: String,
    pub(crate) index: nokhwa::utils::CameraIndex,
}

/// The cameras connected right now. Never opens a camera (no permission prompt).
pub fn list_devices() -> Result<Vec<DeviceInfo>, String> {
    let found = capture::with_pool(|| nokhwa::query(nokhwa::utils::ApiBackend::Auto))
        .map_err(|e| format!("could not list cameras: {e}"))?;
    Ok(found
        .into_iter()
        .map(|c| DeviceInfo {
            name: c.human_name(),
            description: c.description().to_string(),
            index: c.index().clone(),
        })
        .collect())
}
