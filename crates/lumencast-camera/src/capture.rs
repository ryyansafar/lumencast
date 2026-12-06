//! One camera on background threads. Only the newest picture is kept; the renderer takes it
//! whenever it likes and never waits for the camera.
//!
//! A supervisor thread starts a capture worker, watches it, and starts a fresh one [`RETRY`]
//! after it fails or goes quiet (the camera was unplugged). On macOS the capture backend waits
//! forever for a picture from a camera that has gone, so a quiet worker is abandoned (it exits
//! by itself if a picture ever arrives) instead of being joined.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use nokhwa::utils::{CameraFormat, FrameFormat, RequestedFormat, RequestedFormatType};

use crate::convert::{self, SUPPORTED};
use crate::motion::{thumbnail, MotionMeter};
use crate::network::{self, CameraSpec, NetOptions};
use crate::permission::{permission, Permission};
use crate::phone;
use crate::{list_devices, DeviceInfo, Frame, Status};

/// Wait between attempts to open (or reopen) a camera.
pub const RETRY: Duration = Duration::from_secs(2);
/// A streaming camera that sends nothing for this long counts as disconnected.
const STALL: Duration = Duration::from_millis(1500);
/// How long a camera may take to send its first picture, and to open at all.
const FIRST_FRAME: Duration = Duration::from_secs(4);
const OPEN_TIMEOUT: Duration = Duration::from_secs(15);
/// Picture size and rate asked for: plenty for projection, light on USB and the CPU.
pub const WANTED: (u32, u32, u32) = (1280, 720, 30);
/// Frame times kept for the fps figure.
const FPS_WINDOW: usize = 30;

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Runs `f` in an Objective-C autorelease pool on macOS. The capture backend autoreleases a few
/// objects on every picture; our threads have no pool of their own, so without this they would
/// pile up for as long as the show runs.
#[cfg(target_os = "macos")]
pub(crate) fn with_pool<T>(f: impl FnOnce() -> T) -> T {
    objc2::rc::autoreleasepool(|_| f())
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn with_pool<T>(f: impl FnOnce() -> T) -> T {
    f()
}

/// What a camera's threads share with its [`Camera`] handle (local and network cameras alike).
#[derive(Default)]
pub(crate) struct Shared {
    pub(crate) status: Mutex<Status>,
    frame: Mutex<Option<Arc<Frame>>>,
    meter: Mutex<MotionMeter>,
    pub(crate) name: Mutex<String>,
    clock: Mutex<Clock>,
}

/// Timing of the current capture worker.
#[derive(Default)]
struct Clock {
    opened: Option<Instant>,
    last_frame: Option<Instant>,
    recent: VecDeque<Instant>,
}

impl Shared {
    pub(crate) fn set_status(&self, status: Status) {
        *lock(&self.status) = status;
    }

    pub(crate) fn has_frame(&self) -> bool {
        lock(&self.frame).is_some()
    }

    /// The worker went quiet or failed after streaming: keep the last picture, report it.
    pub(crate) fn lost(&self) {
        self.set_status(Status::Missing);
        lock(&self.meter).reset();
    }

    fn stalled(&self) -> bool {
        let c = lock(&self.clock);
        match (c.opened, c.last_frame) {
            (Some(_), Some(last)) => last.elapsed() > STALL,
            (Some(opened), None) => opened.elapsed() > FIRST_FRAME,
            _ => false,
        }
    }

    /// Stores a new picture and returns a buffer to convert the next one into (the previous
    /// picture's, when nobody else holds it any more).
    pub(crate) fn publish(&self, width: u32, height: u32, rgba: Vec<u8>, capture_age: Option<Duration>) -> Vec<u8> {
        let now = Instant::now();
        lock(&self.meter).push(&thumbnail(&rgba, width, height), now);
        let fps = {
            let mut c = lock(&self.clock);
            c.last_frame = Some(now);
            c.recent.push_back(now);
            while c.recent.len() > FPS_WINDOW {
                c.recent.pop_front();
            }
            match (c.recent.front(), c.recent.len()) {
                (Some(first), n) if n > 1 => (n - 1) as f32 / now.duration_since(*first).as_secs_f32().max(1e-3),
                _ => 0.0,
            }
        };
        let old = {
            let mut slot = lock(&self.frame);
            let counter = slot.as_ref().map_or(0, |f| f.counter) + 1;
            let frame = Frame { width, height, rgba: Arc::new(rgba), counter, timestamp: now, capture_age };
            slot.replace(Arc::new(frame))
        };
        self.set_status(Status::Live { fps });
        old.and_then(|f| Arc::try_unwrap(f).ok()).and_then(|f| Arc::try_unwrap(f.rgba).ok()).unwrap_or_default()
    }
}

/// A camera that keeps itself running: it opens in the background, reconnects every
/// [`RETRY`] after the device disappears, and holds the last picture meanwhile. Dropping it
/// stops the capture without waiting.
pub struct Camera {
    device: Option<String>,
    shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
}

impl Camera {
    /// Starts capturing from the camera called `device` (`None` = the first camera found).
    /// Returns at once; nothing is opened until camera access has been granted. An `http://`
    /// address instead of a name opens a network camera ([`Camera::open`]).
    pub fn start(device: Option<String>) -> Camera {
        Camera::open(CameraSpec::from_wanted(device.as_deref()))
    }

    /// Starts a local, network or phone camera. Returns at once. Network and phone cameras
    /// need no camera permission.
    pub fn open(spec: CameraSpec) -> Camera {
        match spec {
            CameraSpec::Local(device) => {
                Camera::spawn(device.clone(), device.unwrap_or_else(|| "camera".into()), |s, st, d| {
                    supervise(s, st, d.as_deref())
                })
            }
            CameraSpec::Url(url) => Camera::open_url(&url, NetOptions::default()),
            CameraSpec::Phone(name) => Camera::spawn(Some(phone::phone_key(&name)), format!("Phone: {name}"), {
                move |s, st, _| phone::supervise(s, st, &name)
            }),
        }
    }

    /// Starts a network camera (MJPEG stream or still-picture address) with these timeouts.
    /// Needs no camera permission.
    pub fn open_url(url: &str, options: NetOptions) -> Camera {
        Camera::spawn(Some(url.to_string()), url.to_string(), move |s, st, d| {
            network::supervise(s, st, d.as_deref().unwrap_or_default(), &options)
        })
    }

    fn spawn(
        device: Option<String>,
        name: String,
        run: impl FnOnce(&Arc<Shared>, &Arc<AtomicBool>, Option<String>) + Send + 'static,
    ) -> Camera {
        let shared = Arc::new(Shared::default());
        *lock(&shared.name) = name;
        let stop = Arc::new(AtomicBool::new(false));
        let (s, st, d) = (shared.clone(), stop.clone(), device.clone());
        let spawned = thread::Builder::new().name("camera".into()).spawn(move || run(&s, &st, d));
        if let Err(e) = spawned {
            shared.set_status(Status::Error(format!("could not start the camera thread: {e}")));
        }
        Camera { device, shared, stop }
    }

    /// The camera that was asked for (`None` = the first camera found; the address for a
    /// network camera).
    pub fn device(&self) -> Option<&str> {
        self.device.as_deref()
    }

    /// The name of the device in use (or the requested name before it was found).
    pub fn name(&self) -> String {
        lock(&self.shared.name).clone()
    }

    pub fn status(&self) -> Status {
        lock(&self.shared.status).clone()
    }

    /// The newest picture, also while the camera is disconnected (the last one it sent).
    pub fn latest_frame(&self) -> Option<Arc<Frame>> {
        lock(&self.shared.frame).clone()
    }

    /// Smoothed mean difference between consecutive pictures, 0..1 (0 unless live).
    pub fn movement(&self) -> f32 {
        if self.is_live() {
            lock(&self.shared.meter).energy()
        } else {
            0.0
        }
    }

    /// Movement level 0..1 for a surface with this sensitivity (0 unless live).
    pub fn level(&self, sensitivity: f32) -> f32 {
        if self.is_live() {
            lock(&self.shared.meter).level(sensitivity)
        } else {
            0.0
        }
    }

    fn is_live(&self) -> bool {
        matches!(self.status(), Status::Live { .. })
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Sleeps for `d`, waking early when `stop` is set.
pub(crate) fn nap(stop: &AtomicBool, d: Duration) {
    let until = Instant::now() + d;
    while !stop.load(Ordering::Relaxed) && Instant::now() < until {
        thread::sleep(until.saturating_duration_since(Instant::now()).min(Duration::from_millis(50)));
    }
}

fn supervise(shared: &Arc<Shared>, stop: &AtomicBool, device: Option<&str>) {
    while !stop.load(Ordering::Relaxed) {
        // Opening a camera before the user answered would show the OS prompt right now.
        if permission() != Permission::Granted {
            shared.set_status(Status::NoPermission);
            nap(stop, RETRY);
            continue;
        }
        if matches!(*lock(&shared.status), Status::NoPermission) {
            shared.set_status(Status::Starting);
        }
        *lock(&shared.clock) = Clock::default();
        let abandon = Arc::new(AtomicBool::new(false));
        let spawned = {
            let (shared, abandon, device) = (shared.clone(), abandon.clone(), device.map(str::to_string));
            thread::Builder::new()
                .name("camera-capture".into())
                .spawn(move || capture(&shared, &abandon, device.as_deref()))
        };
        let worker = match spawned {
            Ok(w) => w,
            Err(e) => {
                shared.set_status(Status::Error(format!("could not start the capture thread: {e}")));
                nap(stop, RETRY);
                continue;
            }
        };
        let began = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(50));
            if stop.load(Ordering::Relaxed) {
                abandon.store(true, Ordering::Relaxed);
                return;
            }
            if worker.is_finished() {
                break;
            }
            let opening = lock(&shared.clock).opened.is_none();
            if shared.stalled() || (opening && began.elapsed() > OPEN_TIMEOUT) {
                abandon.store(true, Ordering::Relaxed);
                quiet(shared, opening);
                break;
            }
        }
        nap(stop, RETRY);
    }
}

/// The worker went quiet. A camera that sent pictures before was unplugged (keep its last
/// picture); one that never sent any is not missing, it failed to start: say how, instead of
/// "not found".
fn quiet(shared: &Shared, opening: bool) {
    let name = lock(&shared.name).clone();
    if shared.has_frame() {
        log::warn!("camera '{name}' stopped sending pictures; reconnecting");
        shared.lost();
        return;
    }
    let why = if opening {
        format!("the camera did not open within {} s", OPEN_TIMEOUT.as_secs())
    } else {
        format!("the camera opened but sent no picture within {} s", FIRST_FRAME.as_secs())
    };
    log::warn!("camera '{name}': {why}; trying again");
    shared.set_status(Status::Error(why));
}

fn capture(shared: &Shared, abandon: &AtomicBool, wanted: Option<&str>) {
    if let Err(status) = stream(shared, abandon, wanted) {
        if !abandon.load(Ordering::Relaxed) {
            log::info!("camera '{}': {status:?}", lock(&shared.name));
            if matches!(status, Status::Missing) && shared.has_frame() {
                shared.lost();
            } else {
                shared.set_status(status);
            }
        }
    }
}

/// Opens the camera and hands over pictures until it fails or the worker is abandoned.
fn stream(shared: &Shared, abandon: &AtomicBool, wanted: Option<&str>) -> Result<(), Status> {
    let devices = list_devices().map_err(Status::Error)?;
    let device = pick_device(&devices, wanted).ok_or(Status::Missing)?;
    *lock(&shared.name) = device.name.clone();
    let mut camera = with_pool(|| open(device))?;
    if abandon.load(Ordering::Relaxed) {
        return Ok(());
    }
    lock(&shared.clock).opened = Some(Instant::now());
    let (mut rgba, mut errors, mut last_error) = (Vec::new(), 0, String::new());
    while !abandon.load(Ordering::Relaxed) {
        let converted = with_pool(|| {
            camera.frame().map_err(|e| e.to_string()).and_then(|buf| {
                let res = buf.resolution();
                let format = buf.source_frame_format();
                let size = convert::to_rgba(format, buf.buffer(), res.width(), res.height(), &mut rgba)?;
                Ok((size, age(buf.capture_timestamp())))
            })
        });
        match converted {
            Ok(((w, h), age)) if !abandon.load(Ordering::Relaxed) => {
                errors = 0;
                rgba = shared.publish(w, h, std::mem::take(&mut rgba), age);
            }
            Ok(_) => break,
            Err(e) => {
                errors += 1;
                last_error = e;
                thread::sleep(Duration::from_millis(20));
            }
        }
        if errors >= 30 {
            let still_there = list_devices().is_ok_and(|d| d.iter().any(|d| d.name == device.name));
            return Err(if still_there { classify(&last_error) } else { Status::Missing });
        }
    }
    Ok(())
}

/// How old a picture is, from the backend's wall-clock capture time.
fn age(captured: Option<Duration>) -> Option<Duration> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    now.checked_sub(captured?)
}

fn open(device: &DeviceInfo) -> Result<nokhwa::Camera, Status> {
    let mut camera = open_any(device)?;
    let formats = camera.compatible_camera_formats().unwrap_or_default();
    if let Some(best) = choose_format(&formats, &SUPPORTED) {
        let exact = RequestedFormat::with_formats(RequestedFormatType::Exact(best), &SUPPORTED);
        if let Err(e) = camera.set_camera_requset(exact) {
            log::warn!("camera '{}': could not select {best}: {e}", device.name);
        }
    }
    camera.open_stream().map_err(|e| classify(&e.to_string()))?;
    log::info!("camera '{}' streaming {}", device.name, camera.camera_format());
    Ok(camera)
}

/// Opens the camera in any mode it accepts. nokhwa's default request (`None`) asks for the first
/// listed mode, which some cameras reject (the MacBook FaceTime HD camera refuses 1920x1080 at
/// 15 fps), so the fastest mode is tried first.
fn open_any(device: &DeviceInfo) -> Result<nokhwa::Camera, Status> {
    let mut last = String::new();
    for kind in [RequestedFormatType::AbsoluteHighestFrameRate, RequestedFormatType::None] {
        let request = RequestedFormat::with_formats(kind, &SUPPORTED);
        match nokhwa::Camera::new(device.index.clone(), request) {
            Ok(camera) => return Ok(camera),
            Err(e) => {
                log::debug!("camera '{}': {kind:?} refused: {e}", device.name);
                last = e.to_string();
            }
        }
    }
    Err(classify(&last))
}

/// Maps a backend error message to a status.
fn classify(message: &str) -> Status {
    log::warn!("camera backend error: {message}");
    let m = message.to_ascii_lowercase();
    // A refused picture mode is not a missing camera (nokhwa says "Not Found/Rejected").
    if m.contains("cameraformat") || m.contains("rejected/unsupported") {
        return Status::Error(format!("the camera refused the picture mode: {message}"));
    }
    if ["permission", "denied", "not authorized", "unauthorized", "0x80070005"].iter().any(|k| m.contains(k)) {
        Status::NoPermission
    } else if ["not found", "no such", "device is null", "disconnected"].iter().any(|k| m.contains(k)) {
        Status::Missing
    } else {
        Status::Error(message.to_string())
    }
}

/// The camera called `wanted` (exact name, then ignoring case, then a partial match), or the
/// first camera for `None`.
pub fn pick_device<'a>(devices: &'a [DeviceInfo], wanted: Option<&str>) -> Option<&'a DeviceInfo> {
    let Some(name) = wanted else { return devices.first() };
    let lower = name.to_lowercase();
    devices
        .iter()
        .find(|d| d.name == name)
        .or_else(|| devices.iter().find(|d| d.name.to_lowercase() == lower))
        .or_else(|| devices.iter().find(|d| d.name.to_lowercase().contains(&lower)))
}

/// The format closest in size to [`WANTED`] among those that run at 25 fps or more (any rate
/// if none do), preferring earlier entries of `order` when sizes tie.
pub fn choose_format(formats: &[CameraFormat], order: &[FrameFormat]) -> Option<CameraFormat> {
    let (w, h, fps) = WANTED;
    let target = i64::from(w * h);
    let usable: Vec<&CameraFormat> = formats.iter().filter(|f| order.contains(&f.format())).collect();
    let fast = usable.iter().any(|f| f.frame_rate() >= 25);
    usable
        .into_iter()
        .filter(|f| !fast || f.frame_rate() >= 25)
        .min_by_key(|f| {
            let pixels = i64::from(f.resolution().width()) * i64::from(f.resolution().height());
            let rank = order.iter().position(|o| *o == f.format()).unwrap_or(usize::MAX);
            ((pixels - target).abs(), rank, (i64::from(f.frame_rate()) - i64::from(fps)).abs())
        })
        .copied()
}

#[cfg(test)]
mod tests {
    use nokhwa::utils::{CameraIndex, Resolution};

    use super::*;

    fn fmt(w: u32, h: u32, f: FrameFormat, fps: u32) -> CameraFormat {
        CameraFormat::new(Resolution::new(w, h), f, fps)
    }

    #[test]
    fn picks_720p_at_full_rate_and_avoids_slow_usb_modes() {
        use FrameFormat::{MJPEG, YUYV};
        let mac = [fmt(640, 480, YUYV, 30), fmt(1280, 720, YUYV, 30), fmt(1920, 1080, YUYV, 30)];
        assert_eq!(choose_format(&mac, &SUPPORTED), Some(fmt(1280, 720, YUYV, 30)));
        // A USB 2 webcam: uncompressed 720p only runs at 10 fps, MJPEG at 30.
        let usb = [fmt(640, 480, YUYV, 30), fmt(1280, 720, YUYV, 10), fmt(1280, 720, MJPEG, 30)];
        assert_eq!(choose_format(&usb, &SUPPORTED), Some(fmt(1280, 720, MJPEG, 30)));
        let both = [fmt(1280, 720, MJPEG, 30), fmt(1280, 720, YUYV, 30)];
        assert_eq!(choose_format(&both, &SUPPORTED), Some(fmt(1280, 720, YUYV, 30)), "cheaper to convert");
        let slow = [fmt(320, 240, YUYV, 15), fmt(1280, 720, YUYV, 10)];
        assert_eq!(choose_format(&slow, &SUPPORTED), Some(fmt(1280, 720, YUYV, 10)), "nothing is fast: closest size");
        assert_eq!(choose_format(&[], &SUPPORTED), None);
    }

    #[test]
    fn finds_cameras_by_name() {
        let dev =
            |name: &str| DeviceInfo { name: name.into(), description: String::new(), index: CameraIndex::Index(0) };
        let list = [dev("FaceTime HD Camera"), dev("USB Camera (046d:0825)")];
        assert_eq!(pick_device(&list, None).unwrap().name, "FaceTime HD Camera");
        assert_eq!(pick_device(&list, Some("facetime hd camera")).unwrap().name, "FaceTime HD Camera");
        assert_eq!(pick_device(&list, Some("USB Camera")).unwrap().name, "USB Camera (046d:0825)");
        assert!(pick_device(&list, Some("Elgato")).is_none());
        assert!(pick_device(&[], None).is_none());
    }

    #[test]
    fn backend_errors_become_statuses() {
        assert_eq!(classify("Could not open device: Permission Denied"), Status::NoPermission);
        assert_eq!(classify("HRESULT 0x80070005"), Status::NoPermission);
        assert_eq!(classify("OpenDeviceError: 0 Not Found"), Status::Missing);
        assert!(matches!(
            classify("Could not set device property CameraFormat with value 1920x1080@15FPS, YUYV Format: Not Found/Rejected/Unsupported"),
            Status::Error(_)
        ));
        assert_eq!(classify("busy"), Status::Error("busy".into()));
    }

    #[test]
    fn a_camera_that_never_sent_a_picture_is_not_reported_missing() {
        let s = Shared::default();
        quiet(&s, true);
        assert!(matches!(&*lock(&s.status), Status::Error(e) if e.contains("did not open")));
        quiet(&s, false);
        assert!(matches!(&*lock(&s.status), Status::Error(e) if e.contains("sent no picture")));
        s.publish(2, 2, vec![0; 16], None);
        quiet(&s, false);
        assert_eq!(*lock(&s.status), Status::Missing, "unplugged: keeps the last picture");
    }
}
