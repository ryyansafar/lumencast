//! The people workers of one camera: the blob tracker (`lumencast-track`), the pose model
//! (`lumencast-pose`) and the person segmentation model (`lumencast-seg`), each on a thread of its
//! own that only ever works on the newest picture, so the editor never waits for them.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use lumencast_core::people_setup::{CameraSetup, TrackMode};
use lumencast_pose::{PoseConfig, PoseFrame, PoseResult, PoseWorker, TrackerConfig, WorkerStatus};
use lumencast_seg::{SegConfig, SegResult, SegWorker};
use lumencast_track::{DetectMode, People, PeopleTracker, TrackConfig};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Default)]
struct TrackShared {
    pending: Mutex<Option<PoseFrame>>,
    wake: Condvar,
    latest: Mutex<Option<Arc<People>>>,
    config: Mutex<Option<TrackConfig>>,
    learn: AtomicBool,
    stop: AtomicBool,
    error: Mutex<Option<String>>,
}

/// The blob tracker on a thread of its own.
pub struct TrackWorker {
    shared: Arc<TrackShared>,
}

impl TrackWorker {
    pub fn start(name: &str, config: TrackConfig) -> Self {
        let shared = Arc::new(TrackShared::default());
        let s = shared.clone();
        let spawned = thread::Builder::new().name(format!("track {name}")).spawn(move || {
            let mut tracker = match PeopleTracker::new(config) {
                Ok(t) => t,
                Err(e) => {
                    *lock(&s.error) = Some(e.to_string());
                    return;
                }
            };
            loop {
                let frame = {
                    let mut pending = lock(&s.pending);
                    loop {
                        if s.stop.load(Ordering::Relaxed) {
                            return;
                        }
                        if let Some(f) = pending.take() {
                            break f;
                        }
                        pending = s
                            .wake
                            .wait_timeout(pending, Duration::from_millis(200))
                            .map(|r| r.0)
                            .unwrap_or_else(|e| e.into_inner().0);
                    }
                };
                if let Some(cfg) = lock(&s.config).take() {
                    if let Err(e) = tracker.set_config(cfg) {
                        *lock(&s.error) = Some(e.to_string());
                    }
                }
                if s.learn.swap(false, Ordering::Relaxed) {
                    tracker.learn_background_now();
                }
                match tracker.process(&frame.rgba, frame.width, frame.height, frame.timestamp) {
                    Ok(people) => *lock(&s.latest) = Some(Arc::new(people.clone())),
                    Err(e) => *lock(&s.error) = Some(e.to_string()),
                }
            }
        });
        if let Err(e) = spawned {
            *lock(&shared.error) = Some(format!("could not start the tracker: {e}"));
        }
        Self { shared }
    }

    pub fn submit(&self, frame: PoseFrame) {
        *lock(&self.shared.pending) = Some(frame);
        self.shared.wake.notify_one();
    }

    pub fn latest(&self) -> Option<Arc<People>> {
        lock(&self.shared.latest).clone()
    }

    pub fn set_config(&self, cfg: TrackConfig) {
        *lock(&self.shared.config) = Some(cfg);
    }

    pub fn learn_background(&self) {
        self.shared.learn.store(true, Ordering::Relaxed);
    }

    pub fn error(&self) -> Option<String> {
        lock(&self.shared.error).clone()
    }
}

impl Drop for TrackWorker {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.shared.wake.notify_one();
    }
}

/// The tracker settings for a camera's setup.
pub fn track_config(setup: &CameraSetup) -> TrackConfig {
    TrackConfig {
        mode: match setup.mode {
            TrackMode::Background => DetectMode::Background,
            TrackMode::Motion => DetectMode::Motion,
        },
        mirror: false,
        ..TrackConfig::default()
    }
}

/// Everything that watches one camera's pictures.
pub struct CameraWorkers {
    pub name: String,
    pub track: Option<TrackWorker>,
    pub pose: Option<PoseWorker>,
    pub seg: Option<SegWorker>,
    setup: CameraSetup,
    last_counter: u64,
    /// Pictures per second reaching the workers.
    pub fps: f32,
    last_frame: Option<Instant>,
}

impl CameraWorkers {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            track: None,
            pose: None,
            seg: None,
            setup: CameraSetup { tracking: false, pose: false, segmentation: false, ..CameraSetup::default() },
            last_counter: 0,
            fps: 0.0,
            last_frame: None,
        }
    }

    /// Starts and stops workers to match `setup` (`wants_mask`: a Silhouette or the Cameras
    /// panel needs this camera's mask).
    pub fn sync(&mut self, setup: &CameraSetup, wants_mask: bool) {
        let tracking = setup.tracking;
        if tracking != self.track.is_some() {
            self.track = tracking.then(|| TrackWorker::start(&self.name, track_config(setup)));
        } else if let Some(t) = &self.track {
            if setup.mode != self.setup.mode {
                t.set_config(track_config(setup));
            }
        }
        let pose = tracking && setup.pose;
        if pose != self.pose.is_some() {
            self.pose =
                pose.then(|| PoseWorker::start(self.name.clone(), PoseConfig::default(), TrackerConfig::default()));
        }
        let seg = setup.segmentation && wants_mask;
        if seg != self.seg.is_some() {
            self.seg = seg.then(|| SegWorker::start(self.name.clone(), SegConfig::default()));
        }
        self.setup = setup.clone();
    }

    /// Hands a new picture to every worker (pictures already handed over are skipped).
    pub fn feed(&mut self, width: u32, height: u32, rgba: &Arc<Vec<u8>>, counter: u64, timestamp: Instant) {
        if counter == self.last_counter {
            return;
        }
        self.last_counter = counter;
        let now = Instant::now();
        if let Some(prev) = self.last_frame {
            let dt = now.duration_since(prev).as_secs_f32().max(1e-3);
            self.fps = self.fps * 0.9 + (1.0 / dt) * 0.1;
        }
        self.last_frame = Some(now);
        let frame = PoseFrame { width, height, rgba: rgba.clone(), counter, timestamp };
        if let Some(t) = &self.track {
            t.submit(frame.clone());
        }
        if let Some(p) = &self.pose {
            p.submit(frame.clone());
        }
        if let Some(s) = &self.seg {
            s.submit(frame);
        }
    }

    pub fn people(&self) -> Option<Arc<People>> {
        self.track.as_ref()?.latest()
    }

    /// The newest pose result, if the pose model is running.
    pub fn poses(&self) -> Option<Arc<PoseResult>> {
        let p = self.pose.as_ref()?;
        matches!(p.status(), WorkerStatus::Ready { .. }).then(|| p.latest()).flatten()
    }

    pub fn segmentation(&self) -> Option<Arc<SegResult>> {
        let s = self.seg.as_ref()?;
        matches!(s.status(), WorkerStatus::Ready { .. }).then(|| s.latest()).flatten()
    }

    /// A short line about the models: loading, running at x ms, or what went wrong.
    pub fn status(&self) -> String {
        let model = |name: &str, s: Option<WorkerStatus>| match s {
            None => None,
            Some(WorkerStatus::Loading) => Some(format!("{name} loading…")),
            Some(WorkerStatus::Ready { ms }) => Some(format!("{name} {ms:.0} ms")),
            Some(WorkerStatus::Error(e)) => Some(format!("{name}: {e}")),
        };
        let parts: Vec<String> = [
            self.track.as_ref().map(|t| t.error().map_or("tracker".to_string(), |e| format!("tracker: {e}"))),
            model("pose", self.pose.as_ref().map(PoseWorker::status)),
            model("silhouette", self.seg.as_ref().map(SegWorker::status)),
        ]
        .into_iter()
        .flatten()
        .collect();
        parts.join(" · ")
    }
}
