//! The player the host holds, and the state it shares with its decoder thread (`worker`).
//!
//! The thread decodes a few frames ahead of the playback clock into a small queue;
//! [`VideoPlayer::latest_frame`] picks the frame that is due at the moment it is called, so
//! frames change exactly on the host's render ticks and a slow decode never delays a frame that
//! is already decoded.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use crate::backend::{self, Opener};
use crate::timeline::place;
use crate::worker::Worker;
use crate::{check_exists, LoopMode, Status, VideoError, VideoFrame, VideoInfo, VideoOptions, MAX_SPEED, MIN_SPEED};

/// Spare picture buffers kept for reuse.
const SPARES: usize = 8;
pub(crate) const EPS: f64 = 1e-6;

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Counters for health displays and benchmarks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// Frames the decoder produced.
    pub decoded: u64,
    /// Frames copied out as RGBA.
    pub converted: u64,
    /// Frames that became the current frame.
    pub shown: u64,
    /// Frames decoded but too late to show (the decoder fell behind, a fast speed, or the host
    /// draws less often than the clip's frame rate).
    pub dropped: u64,
    /// Times the decoder fell more than a second behind (an overloaded machine) and jumped to
    /// the clock's place.
    pub jumps: u64,
    /// Average wall time per decoded frame / per RGBA copy, over roughly the last 100 frames.
    pub decode_ms: f32,
    pub convert_ms: f32,
}

/// Playback clock: play time `t0` at `at`, moving at `speed` unless paused.
#[derive(Clone, Copy)]
pub(crate) struct Clock {
    t0: f64,
    pub(crate) at: Instant,
    pub(crate) speed: f64,
    pub(crate) paused: bool,
}

impl Clock {
    pub(crate) fn now(&self) -> f64 {
        if self.paused {
            self.t0
        } else {
            self.t0 + self.at.elapsed().as_secs_f64() * self.speed
        }
    }

    fn set(&mut self, t: f64) {
        self.t0 = t;
        self.at = Instant::now();
    }
}

pub(crate) struct Control {
    pub(crate) clock: Clock,
    pub(crate) mode: LoopMode,
    /// Bumped when the decoder must start over (seek, loop mode change).
    pub(crate) generation: u64,
    /// Bumped on every change, to wake the thread.
    pub(crate) version: u64,
    pub(crate) stop: bool,
}

#[derive(Clone, Default)]
pub(crate) enum Health {
    #[default]
    Opening,
    Ready,
    Failed(String),
}

/// A decoded frame waiting for its turn: on screen from play time `start`.
pub(crate) struct Queued {
    pub(crate) generation: u64,
    pub(crate) start: f64,
    pub(crate) pts: f64,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Vec<u8>,
}

/// The decoded frames, shared by the decoder thread and the host.
#[derive(Default)]
pub(crate) struct Slot {
    /// In play order.
    pub(crate) queue: VecDeque<Queued>,
    pub(crate) current: Option<Arc<VideoFrame>>,
    pub(crate) counter: u64,
    pub(crate) last_shown: Option<Instant>,
    pub(crate) shown_at: VecDeque<Instant>,
    pub(crate) spare: Vec<Vec<u8>>,
    pub(crate) shown: u64,
    pub(crate) dropped: u64,
}

impl Slot {
    /// Makes the latest frame due at play time `now` current. Returns whether it changed.
    pub(crate) fn advance(&mut self, now: f64, generation: u64) -> bool {
        let due = self.queue.iter().rposition(|q| q.generation == generation && q.start <= now + EPS);
        let first = self.current.is_none() && self.queue.front().is_some_and(|q| q.generation == generation);
        let Some(i) = due.or(if first { Some(0) } else { None }) else { return false };
        for q in self.queue.drain(..i).collect::<Vec<_>>() {
            self.dropped += 1;
            self.recycle(q.rgba);
        }
        let Some(q) = self.queue.pop_front() else { return false };
        self.counter += 1;
        let frame = VideoFrame {
            width: q.width,
            height: q.height,
            rgba: Arc::new(q.rgba),
            pts: Duration::from_secs_f64(q.pts.max(0.0)),
            counter: self.counter,
        };
        if let Some(old) = self.current.replace(Arc::new(frame)) {
            if let Some(buf) = Arc::try_unwrap(old).ok().and_then(|f| Arc::try_unwrap(f.rgba).ok()) {
                self.recycle(buf);
            }
        }
        let shown = Instant::now();
        self.last_shown = Some(shown);
        self.shown += 1;
        self.shown_at.push_back(shown);
        while self.shown_at.len() > 512 {
            self.shown_at.pop_front();
        }
        true
    }

    pub(crate) fn recycle(&mut self, buf: Vec<u8>) {
        if self.spare.len() < SPARES {
            self.spare.push(buf);
        }
    }

    pub(crate) fn clear(&mut self) {
        for q in self.queue.drain(..).collect::<Vec<_>>() {
            self.recycle(q.rgba);
        }
    }
}

pub(crate) struct Shared {
    pub(crate) ctl: Mutex<Control>,
    pub(crate) wake: Condvar,
    pub(crate) slot: Mutex<Slot>,
    pub(crate) health: Mutex<Health>,
    pub(crate) stats: Mutex<Stats>,
}

/// A video file playing on a background thread. Dropping it stops the thread without waiting.
pub struct VideoPlayer {
    info: VideoInfo,
    shared: Arc<Shared>,
}

impl VideoPlayer {
    /// Opens `path` and starts playing (or shows the first frame if `start_paused`). Reads the
    /// file's header on the calling thread (a few milliseconds for a local file) so a missing,
    /// unreadable or undecodable file is reported here; decoding happens in the background.
    pub fn open(path: impl AsRef<Path>, options: VideoOptions) -> Result<VideoPlayer, VideoError> {
        let path = path.as_ref();
        check_exists(path)?;
        let info = backend::with_pool(|| backend::open(path).map(|m| m.info().clone()))?;
        Ok(Self::start(info, Arc::new(backend::open), options))
    }

    pub(crate) fn start(info: VideoInfo, opener: Arc<Opener>, options: VideoOptions) -> VideoPlayer {
        let clock =
            Clock { t0: 0.0, at: Instant::now(), speed: clamp_speed(options.speed), paused: options.start_paused };
        let shared = Arc::new(Shared {
            ctl: Mutex::new(Control { clock, mode: options.loop_mode, generation: 0, version: 0, stop: false }),
            wake: Condvar::new(),
            slot: Mutex::new(Slot::default()),
            health: Mutex::new(Health::Opening),
            stats: Mutex::new(Stats::default()),
        });
        let (s, i, mode) = (shared.clone(), info.clone(), options.loop_mode);
        let spawned = thread::Builder::new().name("video".into()).spawn(move || Worker::new(s, i, opener, mode).run());
        if let Err(e) = spawned {
            *lock(&shared.health) = Health::Failed(format!("could not start the video thread: {e}"));
        }
        VideoPlayer { info, shared }
    }

    pub fn info(&self) -> &VideoInfo {
        &self.info
    }

    pub fn duration(&self) -> Duration {
        self.info.duration
    }

    /// Picture size as shown.
    pub fn size(&self) -> (u32, u32) {
        (self.info.width, self.info.height)
    }

    /// The file's nominal frame rate.
    pub fn fps(&self) -> f32 {
        self.info.fps
    }

    /// The frame due now: call it every render frame and upload when `counter` changed. Never
    /// waits for the decoder (holds the previous frame until the decoder catches up, e.g. right
    /// after a seek); `None` only before the first frame is decoded.
    pub fn latest_frame(&self) -> Option<Arc<VideoFrame>> {
        let (now, generation) = self.control(|c| (c.clock.now(), c.generation));
        let mut slot = lock(&self.shared.slot);
        if slot.advance(now, generation) {
            self.shared.wake.notify_all();
        }
        slot.current.clone()
    }

    pub fn status(&self) -> Status {
        let health = lock(&self.shared.health).clone();
        match health {
            Health::Failed(why) => Status::Error(why),
            Health::Opening => Status::Opening,
            Health::Ready => {
                let (ended, paused) = self.control(|c| (self.ended(c), c.clock.paused));
                if ended {
                    Status::Ended
                } else if paused {
                    Status::Paused
                } else {
                    let slot = lock(&self.shared.slot);
                    let recent = slot.shown_at.iter().rev().take_while(|t| t.elapsed() <= Duration::from_secs(1));
                    Status::Playing { fps: recent.count() as f32 }
                }
            }
        }
    }

    /// Plays from where it is (from the start after a [`LoopMode::Once`] clip ended).
    pub fn play(&self) {
        self.change(|c, d| {
            if c.mode == LoopMode::Once && c.clock.now() >= d - EPS {
                c.clock.set(0.0);
                c.generation += 1;
            }
            let t = c.clock.now();
            c.clock.paused = false;
            c.clock.set(t);
        });
    }

    pub fn pause(&self) {
        self.change(|c, _| {
            let t = c.clock.now();
            c.clock.paused = true;
            c.clock.set(t);
        });
    }

    pub fn is_paused(&self) -> bool {
        self.control(|c| c.clock.paused)
    }

    /// Jumps to `to` (clamped to the clip) and plays forwards from there.
    pub fn seek(&self, to: Duration) {
        self.change(|c, d| {
            c.clock.set(to.as_secs_f64().clamp(0.0, d));
            c.generation += 1;
        });
    }

    /// Back to the first frame and playing (for "restart on show start").
    pub fn restart(&self) {
        self.seek(Duration::ZERO);
        self.play();
    }

    /// Playback speed, clamped to [`MIN_SPEED`]..=[`MAX_SPEED`].
    pub fn set_speed(&self, speed: f32) {
        self.change(|c, _| {
            let t = c.clock.now();
            c.clock.speed = clamp_speed(speed);
            c.clock.set(t);
        });
    }

    pub fn speed(&self) -> f32 {
        self.control(|c| c.clock.speed as f32)
    }

    /// Changes what happens at the end, keeping the current picture.
    pub fn set_loop_mode(&self, mode: LoopMode) {
        self.change(|c, d| {
            if c.mode != mode {
                let m = place(c.clock.now(), d, c.mode).1;
                c.mode = mode;
                c.clock.set(m);
                c.generation += 1;
            }
        });
    }

    pub fn loop_mode(&self) -> LoopMode {
        self.control(|c| c.mode)
    }

    /// Where playback is in the clip (moves backwards during the second half of ping-pong).
    pub fn position(&self) -> Duration {
        let d = self.info.duration.as_secs_f64();
        Duration::from_secs_f64(self.control(|c| place(c.clock.now(), d, c.mode).1))
    }

    /// The frame shown at `t`, decoded on the calling thread (see [`crate::frame_at`]); does not
    /// disturb playback.
    pub fn frame_at(&self, t: Duration) -> Result<VideoFrame, VideoError> {
        crate::frame_at(&self.info.path, t)
    }

    pub fn stats(&self) -> Stats {
        let mut stats = *lock(&self.shared.stats);
        let slot = lock(&self.shared.slot);
        stats.shown = slot.shown;
        stats.dropped += slot.dropped;
        stats
    }

    fn ended(&self, c: &Control) -> bool {
        c.mode == LoopMode::Once && c.clock.now() >= self.info.duration.as_secs_f64() - EPS
    }

    fn control<T>(&self, f: impl FnOnce(&Control) -> T) -> T {
        f(&lock(&self.shared.ctl))
    }

    fn change(&self, f: impl FnOnce(&mut Control, f64)) {
        let mut c = lock(&self.shared.ctl);
        f(&mut c, self.info.duration.as_secs_f64());
        c.version += 1;
        self.shared.wake.notify_all();
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        lock(&self.shared.ctl).stop = true;
        self.shared.wake.notify_all();
    }
}

fn clamp_speed(speed: f32) -> f64 {
    let s = if speed.is_finite() { speed } else { 1.0 };
    f64::from(s.clamp(MIN_SPEED, MAX_SPEED))
}
