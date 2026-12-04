//! lumencast video: video files as projection content.
//!
//! [`VideoPlayer`] decodes one file on a background thread and keeps only the frame that is due
//! at its playback clock, so the renderer takes [`VideoPlayer::latest_frame`] whenever it draws
//! and never waits for the decoder (the same contract as `lumencast_camera::Camera`). Clips loop
//! without a gap, play once, or play back and forth ([`LoopMode`]), at 0.1x to 4x speed.
//! [`frame_at`] decodes one exact frame for offline renders and snapshots.
//!
//! macOS decodes with AVFoundation (VideoToolbox hardware decoding for H.264, HEVC and ProRes).
//! Other platforms build a stub whose [`VideoPlayer::open`] returns [`VideoError::Unsupported`]
//! (the `ffmpeg` feature is reserved for a later backend). Audio tracks are ignored. No GPU or UI
//! code here.

mod backend;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod convert;
pub mod encode;
mod player;
#[cfg(test)]
mod synthetic_tests;
mod timeline;
mod worker;

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub use player::{Stats, VideoPlayer};

/// What happens at the end of the clip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoopMode {
    /// Start again from the first frame, without a gap.
    #[default]
    Loop,
    /// Stop on the last frame ([`Status::Ended`]).
    Once,
    /// Play backwards to the start, then forwards again.
    PingPong,
}

/// Slowest and fastest playback speed.
pub const MIN_SPEED: f32 = 0.1;
pub const MAX_SPEED: f32 = 4.0;

/// How a file is played.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoOptions {
    pub loop_mode: LoopMode,
    /// Playback speed, clamped to [`MIN_SPEED`]..=[`MAX_SPEED`].
    pub speed: f32,
    /// Open on the first frame without playing.
    pub start_paused: bool,
    /// Audio is not played (out of scope); kept so projects can store the choice.
    pub muted: bool,
}

impl Default for VideoOptions {
    fn default() -> Self {
        VideoOptions { loop_mode: LoopMode::Loop, speed: 1.0, start_paused: false, muted: true }
    }
}

/// What a player is doing, for the editor and health checks.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    /// Decoding the first frame.
    #[default]
    Opening,
    /// New frames are being shown at this rate (frames per second of wall time; 0 while the
    /// picture does not change, e.g. a still clip).
    Playing {
        fps: f32,
    },
    Paused,
    /// A [`LoopMode::Once`] clip reached its end; the last frame stays.
    Ended,
    /// Decoding failed (the last frame stays); the player retries every couple of seconds.
    Error(String),
}

/// One decoded picture.
#[derive(Debug)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    /// Tightly packed RGBA8 (sRGB), top row first, already rotated to how the clip should be
    /// shown (phone videos filmed upright are stored sideways).
    pub rgba: Arc<Vec<u8>>,
    /// Where the frame sits in the clip.
    pub pts: Duration,
    /// Frames shown by one player are numbered 1, 2, ... (a changed number means a new picture).
    pub counter: u64,
}

/// What [`probe`] finds out about a file.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoInfo {
    pub path: PathBuf,
    /// Picture size as shown (after rotation).
    pub width: u32,
    pub height: u32,
    /// Nominal frame rate.
    pub fps: f32,
    pub duration: Duration,
    /// The codec's four-character code, e.g. "avc1" (H.264), "hvc1" (HEVC), "apcn" (ProRes 422).
    pub codec: String,
    /// Clockwise rotation applied to the stored picture: 0, 90, 180 or 270.
    pub rotation: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum VideoError {
    /// There is no file at this path.
    NotFound(PathBuf),
    /// The file exists but is not a movie this system can read.
    Unreadable(String),
    /// The file has no video track (e.g. an audio file).
    NoVideoTrack,
    /// The video track uses a codec this system cannot decode.
    UnsupportedCodec(String),
    /// Video playback is not available on this platform (yet).
    Unsupported(String),
    /// Decoding (or encoding) failed.
    Decode(String),
}

impl fmt::Display for VideoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VideoError::NotFound(p) => write!(f, "video file not found: {}", p.display()),
            VideoError::Unreadable(why) => write!(f, "not a video file this system can read: {why}"),
            VideoError::NoVideoTrack => write!(f, "the file has no video track"),
            VideoError::UnsupportedCodec(c) => write!(f, "this system cannot decode the video codec '{c}'"),
            VideoError::Unsupported(why) => write!(f, "video playback is not supported here: {why}"),
            VideoError::Decode(why) => write!(f, "video decoding failed: {why}"),
        }
    }
}

impl std::error::Error for VideoError {}

/// Reads a file's size, frame rate, length and codec without decoding it. Takes a few
/// milliseconds for a local file.
pub fn probe(path: impl AsRef<Path>) -> Result<VideoInfo, VideoError> {
    let path = path.as_ref();
    check_exists(path)?;
    backend::with_pool(|| backend::open(path).map(|m| m.info().clone()))
}

/// Decodes the frame shown at `t` (clamped to the clip), for offline renders and snapshots.
/// Blocks for one seek and decode (tens of milliseconds); the same `t` always gives the same
/// bytes.
pub fn frame_at(path: impl AsRef<Path>, t: Duration) -> Result<VideoFrame, VideoError> {
    let path = path.as_ref();
    check_exists(path)?;
    backend::with_pool(|| worker::decode_one(&*backend::open(path)?, t))
}

/// The place in a clip of length `duration` that a player shows `play_time` after it started
/// (play time = wall time x speed), for each loop mode. Offline renders use it with
/// [`frame_at`] to show exactly what a live player would.
pub fn clip_time(play_time: Duration, duration: Duration, mode: LoopMode) -> Duration {
    let t = timeline::place(play_time.as_secs_f64(), duration.as_secs_f64(), mode).1;
    Duration::from_secs_f64(t)
}

fn check_exists(path: &Path) -> Result<(), VideoError> {
    match std::fs::metadata(path) {
        Ok(m) if m.is_file() => Ok(()),
        Ok(_) => Err(VideoError::Unreadable(format!("{} is a folder", path.display()))),
        Err(_) => Err(VideoError::NotFound(path.to_path_buf())),
    }
}
