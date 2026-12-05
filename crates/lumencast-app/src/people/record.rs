//! "Record test clip": a few seconds of a camera written to an MP4 (hardware encoded), so the
//! clip can be played as a camera all day instead of walking in front of the webcam.
//!
//! The encoder pulls pictures on a thread of its own; the editor pushes each new camera picture
//! into a small channel and never waits. A picture of another size than the first is skipped,
//! and when no new picture comes in time the last one is repeated, so the clip keeps real time.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumencast_video::encode::{write_clip, ClipSpec, Codec};

use super::Picture;

/// Frames per second of recorded clips.
pub const RECORD_FPS: u32 = 30;
/// Default length of a test clip.
pub const DEFAULT_SECONDS: u32 = 20;

/// Where a recording is.
#[derive(Clone, Debug, PartialEq)]
pub enum RecordState {
    Recording { done: u32, of: u32 },
    Finished(PathBuf),
    Failed(String),
}

/// A recording in progress (or just finished).
pub struct Recorder {
    /// The camera being recorded.
    pub camera: Option<String>,
    pub path: PathBuf,
    tx: Option<SyncSender<Picture>>,
    size: Option<(u32, u32)>,
    seconds: u32,
    state: Arc<Mutex<RecordState>>,
    last_counter: u64,
}

impl Recorder {
    /// Starts recording `seconds` of `camera` into `path` once its first picture arrives.
    pub fn start(camera: Option<String>, path: PathBuf, seconds: u32) -> Self {
        let state = Arc::new(Mutex::new(RecordState::Recording { done: 0, of: seconds * RECORD_FPS }));
        Self { camera, path, tx: None, size: None, seconds, state, last_counter: 0 }
    }

    pub fn state(&self) -> RecordState {
        self.state.lock().map(|s| s.clone()).unwrap_or_else(|e| e.into_inner().clone())
    }

    /// Hands over the camera's newest picture (repeats and other sizes are ignored).
    pub fn push(&mut self, p: &Picture) {
        if p.counter == self.last_counter {
            return;
        }
        self.last_counter = p.counter;
        if self.size.is_none() {
            self.begin(p.width & !1, p.height & !1);
        }
        if self.size != Some((p.width & !1, p.height & !1)) {
            return;
        }
        if let Some(tx) = &self.tx {
            let _ = tx.try_send(p.clone());
        }
    }

    fn begin(&mut self, width: u32, height: u32) {
        let (tx, rx) = mpsc::sync_channel::<Picture>(4);
        self.tx = Some(tx);
        self.size = Some((width, height));
        let spec = ClipSpec {
            width,
            height,
            fps: RECORD_FPS,
            frames: self.seconds * RECORD_FPS,
            codec: Codec::H264,
            bitrate: Some(6_000_000),
            keyframe_interval: 15,
            rotation: 0,
        };
        let (path, state) = (self.path.clone(), self.state.clone());
        let spawned = std::thread::Builder::new().name("record test clip".into()).spawn(move || {
            let result = encode(&path, &spec, rx, &state);
            let end = match result {
                Ok(()) => RecordState::Finished(path),
                Err(e) => RecordState::Failed(e),
            };
            *state.lock().unwrap_or_else(|e| e.into_inner()) = end;
        });
        if let Err(e) = spawned {
            *self.state.lock().unwrap_or_else(|e| e.into_inner()) = RecordState::Failed(e.to_string());
        }
    }
}

fn encode(
    path: &std::path::Path,
    spec: &ClipSpec,
    rx: Receiver<Picture>,
    state: &Mutex<RecordState>,
) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("could not make {}: {e}", dir.display()))?;
    }
    let frame_time = Duration::from_secs_f64(1.0 / f64::from(spec.fps));
    let mut last: Option<Arc<Vec<u8>>> = None;
    let row = spec.width as usize * 4;
    write_clip(path, spec, |i, out| {
        match rx.recv_timeout(frame_time * 2) {
            Ok(p) => last = Some(p.rgba),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {}
        }
        if let Some(src) = &last {
            // The source may be one pixel wider or taller (odd sizes are cut to even ones).
            let src_row = src.len() / (spec.height as usize).max(1);
            for (y, dst) in out.chunks_mut(row).enumerate() {
                let start = y * src_row;
                if let Some(line) = src.get(start..start + row) {
                    dst.copy_from_slice(line);
                }
            }
        }
        if let Ok(mut s) = state.lock() {
            *s = RecordState::Recording { done: i + 1, of: spec.frames };
        }
    })
    .map_err(|e| e.to_string())
}

/// A file name for a new test clip in `dir`: `test-clip-2026-12-05-2104.mp4`.
pub fn clip_path(dir: &std::path::Path) -> PathBuf {
    let stamp = jiff::ZonedDateTime::now().strftime("%Y-%m-%d-%H%M%S").to_string();
    dir.join(format!("test-clip-{stamp}.mp4"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_writes_a_playable_clip() {
        if !cfg!(target_os = "macos") {
            return;
        }
        let dir = std::env::temp_dir().join(format!("lumencast-record-{}", std::process::id()));
        let path = dir.join("clip.mp4");
        let mut rec = Recorder::start(None, path.clone(), 1);
        for i in 0..40u64 {
            let v = (i * 6) as u8;
            let p = Picture { width: 64, height: 48, rgba: Arc::new(vec![v; 64 * 48 * 4]), counter: i + 1 };
            rec.push(&p);
            std::thread::sleep(Duration::from_millis(30));
        }
        for _ in 0..100 {
            if !matches!(rec.state(), RecordState::Recording { .. }) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(rec.state(), RecordState::Finished(path.clone()));
        let info = lumencast_video::probe(&path).unwrap();
        assert_eq!((info.width, info.height), (64, 48));
        std::fs::remove_dir_all(dir).ok();
    }
}
