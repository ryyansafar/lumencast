//! Network cameras: MJPEG over HTTP (`multipart/x-mixed-replace`, as served by the ESP32-CAM
//! firmware and phone camera apps) or a still-picture URL fetched over and over. Same
//! [`Camera`](crate::Camera) API, statuses and newest-picture-only delivery as a local camera.
//!
//! A reader thread keeps the socket drained and hands each complete JPEG to a decoder thread
//! that only ever decodes the newest one, so a slow decode drops pictures instead of building
//! up delay. The connection is retried every [`RETRY`] after it fails or the camera goes
//! quiet for [`NetOptions::stall`]. Plain `http://` only (cameras on a local network). The
//! HTTP and multipart parsing is in `mjpeg.rs`.

use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use image::{DynamicImage, ImageFormat, ImageReader, Limits};

use crate::capture::{lock, nap, Shared, RETRY};
use crate::mjpeg::{boundary, get, is_jpeg, read_body, read_stream, Failure, Url, BAD_PARTS};
use crate::phone::{phone_key, phone_name};
use crate::Status;

/// How often the decoder looks at the stop flag.
const POLL: Duration = Duration::from_millis(100);
/// Pictures larger than this on either side are refused before decoding.
const MAX_SIDE: u32 = 8192;

/// What camera to use: one plugged into this computer or one on the network.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CameraSpec {
    /// A local camera by name (`None` = the first camera found).
    Local(Option<String>),
    /// An `http://` MJPEG stream or still-picture address.
    Url(String),
    /// A phone sending to the phone camera page, by the name it sends under.
    Phone(String),
}

impl CameraSpec {
    /// `http://` and `https://` addresses are network cameras, `phone:<name>` a phone; anything
    /// else names a local camera. This is how a camera name stored in a project becomes a spec.
    pub fn from_wanted(wanted: Option<&str>) -> CameraSpec {
        match wanted {
            Some(w) if is_url(w) => CameraSpec::Url(w.trim().to_string()),
            Some(w) if phone_name(w).is_some() => CameraSpec::Phone(phone_name(w).unwrap_or_default().to_string()),
            w => CameraSpec::Local(w.map(str::to_string)),
        }
    }

    /// Back to the name a project stores.
    pub fn wanted(&self) -> Option<String> {
        match self {
            CameraSpec::Local(name) => name.clone(),
            CameraSpec::Url(url) => Some(url.clone()),
            CameraSpec::Phone(name) => Some(phone_key(name)),
        }
    }
}

/// True for `http://` and `https://` addresses.
pub fn is_url(s: &str) -> bool {
    let s = s.trim_start().to_ascii_lowercase();
    s.starts_with("http://") || s.starts_with("https://")
}

/// Timeouts and limits for a network camera.
#[derive(Clone, Debug, PartialEq)]
pub struct NetOptions {
    /// How long connecting may take.
    pub connect_timeout: Duration,
    /// A camera that sends nothing for this long is reconnected.
    pub stall: Duration,
    /// Wait between fetches of a still-picture address.
    pub poll_interval: Duration,
    /// Largest JPEG accepted, in bytes.
    pub max_frame_bytes: usize,
}

impl Default for NetOptions {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(3),
            stall: Duration::from_secs(3),
            poll_interval: Duration::from_millis(100),
            max_frame_bytes: 8 * 1024 * 1024,
        }
    }
}

/// The newest JPEG waiting for the decoder; a newer one replaces it.
#[derive(Default)]
pub(crate) struct Slot {
    jpeg: Mutex<Option<(Vec<u8>, Instant)>>,
    ready: Condvar,
}

impl Slot {
    pub(crate) fn put(&self, bytes: Vec<u8>, at: Instant) {
        *lock(&self.jpeg) = Some((bytes, at));
        self.ready.notify_one();
    }

    pub(crate) fn wait(&self, timeout: Duration) -> Option<(Vec<u8>, Instant)> {
        let mut slot = lock(&self.jpeg);
        if slot.is_none() {
            slot = self.ready.wait_timeout(slot, timeout).map(|(g, _)| g).unwrap_or_else(|e| e.into_inner().0);
        }
        slot.take()
    }
}

/// Decodes a JPEG into tightly packed RGBA, reusing `rgba`.
pub(crate) fn decode_jpeg(bytes: &[u8], rgba: &mut Vec<u8>) -> Result<(u32, u32), String> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Jpeg);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    reader.limits(limits);
    let picture = reader.decode().map_err(|e| e.to_string())?;
    let (w, h) = (picture.width(), picture.height());
    rgba.clear();
    match picture {
        DynamicImage::ImageRgb8(rgb) => {
            rgba.reserve(w as usize * h as usize * 4);
            for p in rgb.as_raw().as_chunks::<3>().0 {
                rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
        }
        other => rgba.extend_from_slice(other.to_rgba8().as_raw()),
    }
    Ok((w, h))
}

fn decode_loop(shared: &Shared, slot: &Slot, stop: &AtomicBool) {
    let (mut rgba, mut failures) = (Vec::new(), 0u32);
    while !stop.load(Ordering::Relaxed) {
        let Some((jpeg, at)) = slot.wait(POLL) else { continue };
        match decode_jpeg(&jpeg, &mut rgba) {
            Ok((w, h)) if !stop.load(Ordering::Relaxed) => {
                failures = 0;
                rgba = shared.publish(w, h, std::mem::take(&mut rgba), Some(at.elapsed()));
            }
            Ok(_) => return,
            Err(e) => {
                failures += 1;
                log::debug!("network camera: could not decode a picture: {e}");
                if failures == BAD_PARTS {
                    shared.set_status(Status::Error(format!("could not decode the camera's pictures: {e}")));
                }
            }
        }
    }
}

enum Mode {
    Stream,
    Still,
}

fn session(url: &Url, opts: &NetOptions, stop: &AtomicBool, slot: &Slot) -> Result<Mode, Failure> {
    let (head, mut body) = get(url, opts.connect_timeout, opts.stall, stop)?;
    match head.status {
        200 => {}
        401 | 403 => {
            return Err(Failure::Broken(format!(
                "the camera wants a password (HTTP {}): put it in the address, http://user:password@host/...",
                head.status
            )))
        }
        301 | 302 | 303 | 307 | 308 => {
            let to = head.header("location").unwrap_or("somewhere else");
            return Err(Failure::Broken(format!("the camera moved to {to} (HTTP {}): use that address", head.status)));
        }
        s => return Err(Failure::Broken(format!("the camera answered HTTP {s} {}", head.reason))),
    }
    let content_type = head.header("content-type").unwrap_or("").to_string();
    let lower = content_type.to_ascii_lowercase();
    if lower.starts_with("multipart/") {
        let b = boundary(&content_type)
            .ok_or_else(|| Failure::Broken("the stream does not say where pictures start".into()))?;
        read_stream(&mut body, &b, opts.max_frame_bytes, stop, |jpeg, at| slot.put(jpeg, at))?;
        return Ok(Mode::Stream);
    }
    if lower.is_empty() || lower.starts_with("image/jpeg") || lower.starts_with("image/jpg") {
        let started = Instant::now();
        let jpeg = read_body(&mut body, head.length(), opts.max_frame_bytes)?;
        if !is_jpeg(&jpeg) {
            return Err(Failure::Broken("the address did not send a JPEG picture".into()));
        }
        slot.put(jpeg, started);
        return Ok(Mode::Still);
    }
    Err(Failure::Broken(format!("the address sends {content_type}, not an MJPEG stream or a JPEG picture")))
}

fn report(shared: &Shared, label: &str, failure: Failure) {
    match failure {
        Failure::Unreachable(why) => {
            log::info!("network camera {label}: {why}; trying again");
            if shared.has_frame() {
                shared.lost();
            } else {
                shared.set_status(Status::Missing);
            }
        }
        Failure::Lost(why) => {
            log::info!("network camera {label}: {why}; reconnecting");
            if shared.has_frame() {
                shared.lost();
            } else {
                shared.set_status(Status::Error(why));
            }
        }
        Failure::Broken(why) => {
            log::warn!("network camera {label}: {why}");
            shared.set_status(Status::Error(why));
        }
    }
}

/// Runs a network camera until `stop` is set.
pub(crate) fn supervise(shared: &Arc<Shared>, stop: &Arc<AtomicBool>, address: &str, opts: &NetOptions) {
    let url = match Url::parse(address) {
        Ok(u) => u,
        Err(e) => {
            shared.set_status(Status::Error(e));
            return;
        }
    };
    let label = url.label();
    *lock(&shared.name) = label.clone();
    let slot = Arc::new(Slot::default());
    let spawned = {
        let (shared, slot, stop) = (shared.clone(), slot.clone(), stop.clone());
        thread::Builder::new().name("camera-decode".into()).spawn(move || decode_loop(&shared, &slot, &stop))
    };
    if let Err(e) = spawned {
        shared.set_status(Status::Error(format!("could not start the decoder thread: {e}")));
        return;
    }
    while !stop.load(Ordering::Relaxed) {
        let result = session(&url, opts, stop, &slot);
        if stop.load(Ordering::Relaxed) {
            return;
        }
        match result {
            Ok(Mode::Still) => {
                nap(stop, opts.poll_interval);
                continue;
            }
            Ok(Mode::Stream) => {}
            Err(f) => report(shared, &label, f),
        }
        nap(stop, RETRY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_tell_urls_from_camera_names() {
        assert_eq!(CameraSpec::from_wanted(None), CameraSpec::Local(None));
        assert_eq!(
            CameraSpec::from_wanted(Some("FaceTime HD Camera")),
            CameraSpec::Local(Some("FaceTime HD Camera".into()))
        );
        assert_eq!(
            CameraSpec::from_wanted(Some("http://10.0.0.5/stream")),
            CameraSpec::Url("http://10.0.0.5/stream".into())
        );
        assert_eq!(CameraSpec::from_wanted(Some(" HTTP://cam.local ")), CameraSpec::Url("HTTP://cam.local".into()));
        assert_eq!(CameraSpec::Url("http://x".into()).wanted().as_deref(), Some("http://x"));
    }

    #[test]
    fn decodes_jpegs_and_refuses_garbage() {
        let img = image::RgbImage::from_fn(16, 8, |x, _| image::Rgb([x as u8 * 16, 100, 200]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95).encode_image(&img).unwrap();
        let mut rgba = vec![1, 2, 3];
        assert_eq!(decode_jpeg(&jpeg, &mut rgba), Ok((16, 8)));
        assert_eq!(rgba.len(), 16 * 8 * 4);
        assert_eq!(rgba[3], 255);
        assert!((i32::from(rgba[5]) - 100).abs() < 8, "green {}", rgba[5]);
        assert!(decode_jpeg(&[0xFF, 0xD8, 0, 1, 2, 3], &mut rgba).is_err());
        let mut truncated = jpeg.clone();
        truncated.truncate(jpeg.len() / 3);
        let _ = decode_jpeg(&truncated, &mut rgba);
    }
}
