//! A segmentation engine on a thread of its own, one per camera.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

pub use lumencast_pose::WorkerStatus;

use crate::{Mask, MotionField, PostConfig, SegConfig, SegEngine};

/// A picture handed to a [`SegWorker`]: the same type a `lumencast_pose::PoseWorker` takes, so
/// one camera frame can be cloned to both (only the `Arc` is copied, never the pixels).
pub type SegFrame = lumencast_pose::PoseFrame;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The result for one picture.
#[derive(Clone, Debug)]
pub struct SegResult {
    /// The [`SegFrame::counter`] of the picture.
    pub frame: u64,
    /// The [`SegFrame::timestamp`] of the picture.
    pub timestamp: Instant,
    /// The camera picture's size (the mask may be smaller, see [`crate::OutputSize`]).
    pub width: u32,
    pub height: u32,
    /// Time spent on this picture: preprocessing, inference and post-processing.
    pub inference_ms: f32,
    pub mask: Mask,
    pub motion: MotionField,
    /// [`Mask::coverage`] at the configured threshold.
    pub coverage: f32,
    /// Pictures that were replaced by a newer one before the worker got to them, so far.
    pub dropped: u64,
}

#[derive(Default)]
struct Shared {
    pending: Mutex<Option<SegFrame>>,
    wake: Condvar,
    status: Mutex<Option<WorkerStatus>>,
    latest: Mutex<Option<Arc<SegResult>>>,
    dropped: Mutex<u64>,
    post: Mutex<Option<PostConfig>>,
    reset: AtomicBool,
}

impl Shared {
    fn set_status(&self, s: WorkerStatus) {
        *lock(&self.status) = Some(s);
    }
}

/// Runs a [`SegEngine`] on a thread of its own. Hand it pictures with [`SegWorker::submit`]
/// and read the newest result with [`SegWorker::latest`]; neither ever waits for the model.
/// Pictures that arrive while one is being processed replace each other, so only the newest is
/// processed next. Dropping the worker stops the thread without waiting.
pub struct SegWorker {
    name: String,
    shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
}

impl SegWorker {
    /// Starts loading the model on a new thread and returns at once. `name` names the thread
    /// and the log lines (e.g. the camera name).
    pub fn start(name: impl Into<String>, cfg: SegConfig) -> Self {
        let name = name.into();
        let shared = Arc::new(Shared::default());
        shared.set_status(WorkerStatus::Loading);
        let stop = Arc::new(AtomicBool::new(false));
        let (s, st, n) = (shared.clone(), stop.clone(), name.clone());
        let spawned = thread::Builder::new().name(format!("seg {name}")).spawn(move || run(&n, &s, &st, cfg));
        if let Err(e) = spawned {
            shared.set_status(WorkerStatus::Error(format!("could not start the segmentation thread: {e}")));
        }
        Self { name, shared, stop }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Queues a picture, replacing any picture still waiting.
    pub fn submit(&self, frame: SegFrame) {
        if lock(&self.shared.pending).replace(frame).is_some() {
            *lock(&self.shared.dropped) += 1;
        }
        self.shared.wake.notify_one();
    }

    pub fn status(&self) -> WorkerStatus {
        lock(&self.shared.status).clone().unwrap_or(WorkerStatus::Loading)
    }

    /// The result for the newest picture processed so far.
    pub fn latest(&self) -> Option<Arc<SegResult>> {
        lock(&self.shared.latest).clone()
    }

    /// Changes the post-processing from the next picture on (invalid settings are logged and
    /// ignored).
    pub fn set_post(&self, post: PostConfig) {
        *lock(&self.shared.post) = Some(post);
    }

    /// Forgets the state carried between pictures before the next one ([`SegEngine::reset`]).
    pub fn reset(&self) {
        self.shared.reset.store(true, Ordering::Relaxed);
    }
}

impl Drop for SegWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.shared.wake.notify_all();
    }
}

/// Weight of a new timing in the average shown by [`WorkerStatus::Ready`].
const TIMING_GAIN: f32 = 0.1;
/// Longest the thread sleeps before checking whether it should stop.
const IDLE: Duration = Duration::from_millis(200);

fn run(name: &str, shared: &Shared, stop: &AtomicBool, cfg: SegConfig) {
    let loaded = Instant::now();
    let threshold = cfg.threshold;
    let mut engine = match SegEngine::new(cfg) {
        Ok(e) => e,
        Err(e) => {
            log::warn!("segmentation '{name}': {e}");
            return shared.set_status(WorkerStatus::Error(e.to_string()));
        }
    };
    log::info!("segmentation '{name}' ready in {:.1} s on {:?}", loaded.elapsed().as_secs_f32(), engine.provider());
    shared.set_status(WorkerStatus::Ready { ms: 0.0 });
    let mut average = None::<f32>;
    while !stop.load(Ordering::Relaxed) {
        let frame = {
            let mut pending = lock(&shared.pending);
            if pending.is_none() {
                pending = shared.wake.wait_timeout(pending, IDLE).map(|(g, _)| g).unwrap_or_else(|e| e.into_inner().0);
            }
            pending.take()
        };
        let Some(frame) = frame else { continue };
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if let Some(post) = lock(&shared.post).take() {
            if let Err(e) = engine.set_post(post) {
                log::warn!("segmentation '{name}': {e}");
            }
        }
        if shared.reset.swap(false, Ordering::Relaxed) {
            engine.reset();
        }
        let t0 = Instant::now();
        let mut mask = Mask::default();
        if let Err(e) = engine.segment_into(&frame.rgba, frame.width, frame.height, &mut mask) {
            log::warn!("segmentation '{name}': {e}");
            shared.set_status(WorkerStatus::Error(e.to_string()));
            continue;
        }
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        let result = SegResult {
            frame: frame.counter,
            timestamp: frame.timestamp,
            width: frame.width,
            height: frame.height,
            inference_ms: ms,
            coverage: mask.coverage(threshold),
            mask,
            motion: engine.motion().clone(),
            dropped: *lock(&shared.dropped),
        };
        *lock(&shared.latest) = Some(Arc::new(result));
        let avg = average.map_or(ms, |a| a + (ms - a) * TIMING_GAIN);
        average = Some(avg);
        shared.set_status(WorkerStatus::Ready { ms: avg });
    }
}
