//! A pose engine and tracker on a thread of their own, one per camera.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use crate::{PersonPose, PoseConfig, PoseEngine, PoseTracker, TrackedPose, TrackerConfig};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A picture handed to a [`PoseWorker`]. The pixels are shared, not copied (a camera frame's
/// `Arc` can be passed straight on).
#[derive(Clone, Debug)]
pub struct PoseFrame {
    pub width: u32,
    pub height: u32,
    /// Tightly packed RGBA8, top row first.
    pub rgba: Arc<Vec<u8>>,
    /// The camera's picture number.
    pub counter: u64,
    /// When the picture was taken (or handed over by the camera).
    pub timestamp: Instant,
}

/// What a worker is doing.
#[derive(Clone, Debug, PartialEq)]
pub enum WorkerStatus {
    /// Loading the model (CoreML compiles it on first use: up to several seconds).
    Loading,
    /// Running; `ms` is the recent average time per picture (preprocessing, inference and
    /// decoding).
    Ready { ms: f32 },
    /// The model could not be loaded (the worker has stopped), or the last picture failed
    /// (the worker keeps going with the next one).
    Error(String),
}

/// The result for one picture.
#[derive(Clone, Debug)]
pub struct PoseResult {
    /// The [`PoseFrame::counter`] of the picture.
    pub frame: u64,
    /// The [`PoseFrame::timestamp`] of the picture.
    pub timestamp: Instant,
    /// The same moment on the wall clock (for the sensor protocol).
    pub wall_time: SystemTime,
    pub width: u32,
    pub height: u32,
    /// Time spent on this picture: preprocessing, inference and decoding.
    pub inference_ms: f32,
    /// Tracked people, with stable ids, oldest id first.
    pub people: Vec<TrackedPose>,
    /// This picture's raw detections, best first.
    pub detections: Vec<PersonPose>,
    /// Pictures that were replaced by a newer one before the worker got to them, so far.
    pub dropped: u64,
}

#[derive(Default)]
struct Shared {
    pending: Mutex<Option<PoseFrame>>,
    wake: Condvar,
    status: Mutex<Option<WorkerStatus>>,
    latest: Mutex<Option<Arc<PoseResult>>>,
    dropped: Mutex<u64>,
}

impl Shared {
    fn set_status(&self, s: WorkerStatus) {
        *lock(&self.status) = Some(s);
    }
}

/// Runs a [`PoseEngine`] and a [`PoseTracker`] on a thread of its own. Hand it pictures with
/// [`PoseWorker::submit`] and read the newest result with [`PoseWorker::latest`]; neither ever
/// waits for the model. Pictures that arrive while one is being processed replace each other,
/// so only the newest is processed next. Dropping the worker stops the thread without waiting.
pub struct PoseWorker {
    name: String,
    shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
}

impl PoseWorker {
    /// Starts loading the model on a new thread and returns at once. `name` names the thread
    /// and the log lines (e.g. the camera name).
    pub fn start(name: impl Into<String>, pose: PoseConfig, tracker: TrackerConfig) -> Self {
        let name = name.into();
        let shared = Arc::new(Shared::default());
        shared.set_status(WorkerStatus::Loading);
        let stop = Arc::new(AtomicBool::new(false));
        let (s, st, n) = (shared.clone(), stop.clone(), name.clone());
        let spawned =
            thread::Builder::new().name(format!("pose {name}")).spawn(move || run(&n, &s, &st, pose, tracker));
        if let Err(e) = spawned {
            shared.set_status(WorkerStatus::Error(format!("could not start the pose thread: {e}")));
        }
        Self { name, shared, stop }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Queues a picture, replacing any picture still waiting.
    pub fn submit(&self, frame: PoseFrame) {
        let replaced = lock(&self.shared.pending).replace(frame).is_some();
        if replaced {
            *lock(&self.shared.dropped) += 1;
        }
        self.shared.wake.notify_one();
    }

    pub fn status(&self) -> WorkerStatus {
        lock(&self.shared.status).clone().unwrap_or(WorkerStatus::Loading)
    }

    /// The result for the newest picture processed so far.
    pub fn latest(&self) -> Option<Arc<PoseResult>> {
        lock(&self.shared.latest).clone()
    }
}

impl Drop for PoseWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.shared.wake.notify_all();
    }
}

/// Weight of a new timing in the average shown by [`WorkerStatus::Ready`].
const TIMING_GAIN: f32 = 0.1;
/// Longest the thread sleeps before checking whether it should stop.
const IDLE: Duration = Duration::from_millis(200);

fn run(name: &str, shared: &Shared, stop: &AtomicBool, pose: PoseConfig, tracker: TrackerConfig) {
    let loaded = Instant::now();
    let mut tracker = match PoseTracker::new(tracker) {
        Ok(t) => t,
        Err(e) => return shared.set_status(WorkerStatus::Error(e.to_string())),
    };
    let mut engine = match PoseEngine::new(pose) {
        Ok(e) => e,
        Err(e) => {
            log::warn!("pose '{name}': {e}");
            return shared.set_status(WorkerStatus::Error(e.to_string()));
        }
    };
    log::info!("pose '{name}' ready in {:.1} s on {:?}", loaded.elapsed().as_secs_f32(), engine.provider());
    shared.set_status(WorkerStatus::Ready { ms: 0.0 });
    let (mut average, mut last_ts, mut detections) = (None::<f32>, None::<Instant>, Vec::new());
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
        let t0 = Instant::now();
        if let Err(e) = engine.detect_into(&frame.rgba, frame.width, frame.height, &mut detections) {
            log::warn!("pose '{name}': {e}");
            shared.set_status(WorkerStatus::Error(e.to_string()));
            continue;
        }
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        let dt = last_ts.map_or(1.0 / 30.0, |t| frame.timestamp.saturating_duration_since(t).as_secs_f32());
        last_ts = Some(frame.timestamp);
        let aspect = frame.width as f32 / frame.height.max(1) as f32;
        let people = tracker.update(&detections, aspect, dt).to_vec();
        let wall_time = SystemTime::now().checked_sub(frame.timestamp.elapsed()).unwrap_or_else(SystemTime::now);
        let result = PoseResult {
            frame: frame.counter,
            timestamp: frame.timestamp,
            wall_time,
            width: frame.width,
            height: frame.height,
            inference_ms: ms,
            people,
            detections: detections.clone(),
            dropped: *lock(&shared.dropped),
        };
        *lock(&shared.latest) = Some(Arc::new(result));
        let avg = average.map_or(ms, |a| a + (ms - a) * TIMING_GAIN);
        average = Some(avg);
        shared.set_status(WorkerStatus::Ready { ms: avg });
    }
}
