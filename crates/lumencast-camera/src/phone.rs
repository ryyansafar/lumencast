//! Phone cameras: a phone opens Lumencast's phone camera page in its browser and sends JPEG
//! pictures to it (the web server is in the editor). Each phone sends under a name it chose;
//! the pictures wait here in a feed per name, and a [`Camera`](crate::Camera) opened for
//! `phone:<name>` decodes the newest one, with the same API, statuses and newest-picture-only
//! delivery as any other camera. A phone that sends nothing for [`PHONE_STALE`] counts as
//! stopped (its last picture stays).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::capture::{lock, Shared};
use crate::mjpeg::is_jpeg;
use crate::network::{decode_jpeg, Slot};
use crate::Status;

/// Camera names starting with this are phones sending to the phone camera page.
pub const PHONE_CAMERA: &str = "phone:";
/// A phone that sent nothing for this long has stopped sending.
pub const PHONE_STALE: Duration = Duration::from_secs(2);
/// Largest picture a phone may send, in bytes (a 720p JPEG is about 100 KB).
pub const MAX_PHONE_JPEG: usize = 4 * 1024 * 1024;
/// Longest phone name, in characters.
pub const MAX_PHONE_NAME: usize = 32;
/// Most phones at once (each name is a feed).
const MAX_FEEDS: usize = 16;
/// How often the decoder looks at the stop flag and the clock.
const POLL: Duration = Duration::from_millis(100);

/// The pictures one phone sends.
#[derive(Default)]
struct Feed {
    slot: Slot,
    last: Mutex<Option<Instant>>,
    frames: AtomicU64,
}

type Feeds = Mutex<HashMap<String, Arc<Feed>>>;

fn feeds() -> &'static Feeds {
    static FEEDS: OnceLock<Feeds> = OnceLock::new();
    FEEDS.get_or_init(Feeds::default)
}

fn feed(name: &str) -> Option<Arc<Feed>> {
    let mut all = lock(feeds());
    if let Some(f) = all.get(name) {
        return Some(f.clone());
    }
    if all.len() >= MAX_FEEDS {
        return None;
    }
    Some(all.entry(name.to_string()).or_default().clone())
}

/// The camera name a project stores for the phone called `name`: `phone:Stage left`.
pub fn phone_key(name: &str) -> String {
    format!("{PHONE_CAMERA}{name}")
}

/// The phone's own name in a camera name (`phone:Stage left` → `Stage left`).
pub fn phone_name(key: &str) -> Option<&str> {
    key.strip_prefix(PHONE_CAMERA)
}

/// A phone's name made safe: trimmed, no control characters, at most [`MAX_PHONE_NAME`]
/// characters; empty becomes `Phone`.
pub fn clean_phone_name(raw: &str) -> String {
    let name: String = raw.chars().filter(|c| !c.is_control()).take(MAX_PHONE_NAME).collect();
    let name = name.trim();
    if name.is_empty() {
        "Phone".into()
    } else {
        name.to_string()
    }
}

/// Hands a JPEG the phone called `name` sent to its camera. Refuses anything that is not a
/// JPEG or is too large, and new names past the limit of phones at once.
pub fn push_phone_frame(name: &str, jpeg: Vec<u8>) -> Result<(), String> {
    if jpeg.len() > MAX_PHONE_JPEG {
        return Err(format!("the picture is larger than {} MB", MAX_PHONE_JPEG / (1024 * 1024)));
    }
    if !is_jpeg(&jpeg) {
        return Err("that is not a JPEG picture".into());
    }
    let feed = feed(name).ok_or_else(|| format!("too many phones at once (at most {MAX_FEEDS})"))?;
    let now = Instant::now();
    *lock(&feed.last) = Some(now);
    feed.frames.fetch_add(1, Ordering::Relaxed);
    feed.slot.put(jpeg, now);
    Ok(())
}

/// A phone that has sent pictures since Lumencast started.
#[derive(Clone, Debug, PartialEq)]
pub struct PhoneSender {
    pub name: String,
    /// How long ago its last picture arrived.
    pub since_last: Duration,
    pub frames: u64,
}

impl PhoneSender {
    /// It sent a picture within [`PHONE_STALE`].
    pub fn sending(&self) -> bool {
        self.since_last < PHONE_STALE
    }
}

/// Every phone that has sent pictures, by name.
pub fn phone_senders() -> Vec<PhoneSender> {
    let all = lock(feeds());
    let mut out: Vec<PhoneSender> = all
        .iter()
        .filter_map(|(name, f)| {
            let last = (*lock(&f.last))?;
            Some(PhoneSender {
                name: name.clone(),
                since_last: last.elapsed(),
                frames: f.frames.load(Ordering::Relaxed),
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Runs the camera for the phone called `name` until `stop` is set.
pub(crate) fn supervise(shared: &Arc<Shared>, stop: &Arc<AtomicBool>, name: &str) {
    *lock(&shared.name) = format!("Phone: {name}");
    let Some(feed) = feed(name) else {
        shared.set_status(Status::Error(format!("too many phones at once (at most {MAX_FEEDS})")));
        return;
    };
    let (mut rgba, mut failures) = (Vec::new(), 0u32);
    while !stop.load(Ordering::Relaxed) {
        if let Some((jpeg, at)) = feed.slot.wait(POLL) {
            match decode_jpeg(&jpeg, &mut rgba) {
                Ok((w, h)) => {
                    failures = 0;
                    rgba = shared.publish(w, h, std::mem::take(&mut rgba), Some(at.elapsed()));
                }
                Err(e) => {
                    failures += 1;
                    log::debug!("phone camera {name}: could not decode a picture: {e}");
                    if failures == 10 {
                        shared.set_status(Status::Error(format!("could not decode the phone's pictures: {e}")));
                    }
                }
            }
            continue;
        }
        let quiet = lock(&feed.last).is_none_or(|t| t.elapsed() > PHONE_STALE);
        if quiet && shared.has_frame() && matches!(*lock(&shared.status), Status::Live { .. }) {
            log::info!("phone camera {name} stopped sending");
            shared.lost();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, CameraSpec};

    fn jpeg(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([x as u8, y as u8, 90]));
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80).encode_image(&img).unwrap();
        out
    }

    fn wait_for(camera: &Camera, what: impl Fn(&Camera) -> bool) -> bool {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if what(camera) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn names_are_cleaned_and_keys_round_trip() {
        assert_eq!(clean_phone_name("  "), "Phone");
        assert_eq!(clean_phone_name(" Stage\u{7}left "), "Stageleft");
        assert_eq!(clean_phone_name(&"x".repeat(80)).chars().count(), MAX_PHONE_NAME);
        assert_eq!(phone_name(&phone_key("Door")), Some("Door"));
        assert_eq!(CameraSpec::from_wanted(Some("phone:Door")), CameraSpec::Phone("Door".into()));
        assert_eq!(CameraSpec::Phone("Door".into()).wanted().as_deref(), Some("phone:Door"));
    }

    #[test]
    fn a_phone_frame_becomes_a_camera_picture_then_goes_stale() {
        let camera = Camera::open(CameraSpec::Phone("test-stale".into()));
        assert_eq!(camera.status(), Status::Starting, "waiting for the phone");
        assert!(push_phone_frame("test-stale", b"not a jpeg".to_vec()).is_err());
        push_phone_frame("test-stale", jpeg(64, 48)).unwrap();
        assert!(wait_for(&camera, |c| c.latest_frame().is_some()));
        let f = camera.latest_frame().unwrap();
        assert_eq!((f.width, f.height, f.rgba.len()), (64, 48, 64 * 48 * 4));
        assert!(matches!(camera.status(), Status::Live { .. }));
        assert_eq!(camera.name(), "Phone: test-stale");
        let sender = phone_senders().into_iter().find(|s| s.name == "test-stale").unwrap();
        assert!(sender.sending() && sender.frames == 1);
        assert!(wait_for(&camera, |c| c.status() == Status::Missing), "stale after {PHONE_STALE:?}");
        assert!(camera.latest_frame().is_some(), "the last picture stays");
        push_phone_frame("test-stale", jpeg(48, 64)).unwrap();
        assert!(wait_for(&camera, |c| c.latest_frame().is_some_and(|f| f.width == 48)), "and comes back");
    }
}
