//! The people masks' processing (`lumencast_core::people_mask_fx::MaskProcessor`: hysteresis,
//! lead, hold, grow and feather) on a thread of its own, so the editor's frame never waits for
//! it: the jobs are handed over early in the frame (`feed_engine`) and the results picked up
//! just before the outputs are drawn, while the editor builds its window in between. The work
//! is exactly what the processor did on the editor's thread ([`MaskBank::run`] is the same
//! code either way).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use glam::DMat3;
use lumencast_core::people::Mask;
use lumencast_core::people_mask_fx::{MaskFrame, MaskParams, MaskProcessor};

use crate::job_thread::JobThread;

/// One projector's mask this frame.
#[derive(Clone, Debug)]
pub struct MaskJob {
    pub projector: u32,
    /// The camera's newest person mask (`None`: no camera or paused).
    pub mask: Option<Mask>,
    pub params: MaskParams,
    /// Camera picture → projector image, with a key that changes with it (for the coverage
    /// cap's "on the image" cells).
    pub mapping: Option<(u64, DMat3)>,
}

/// Every projector's mask this frame.
#[derive(Clone, Debug, Default)]
pub struct MaskBatch {
    pub now: f64,
    pub jobs: Vec<MaskJob>,
}

/// One projector's result.
#[derive(Clone, Debug, Default)]
pub struct MaskResult {
    pub frame: MaskFrame,
    pub grid: Option<(u32, u32)>,
    /// CPU time when a new mask was processed, milliseconds.
    pub cost_ms: Option<f32>,
}

/// The processors themselves, one per projector.
#[derive(Default)]
pub struct MaskBank {
    processors: HashMap<u32, MaskProcessor>,
}

impl MaskBank {
    /// Runs one frame's jobs (projectors without a job are forgotten).
    pub fn run(&mut self, batch: &MaskBatch) -> HashMap<u32, MaskResult> {
        self.processors.retain(|id, _| batch.jobs.iter().any(|j| j.projector == *id));
        batch.jobs.iter().map(|job| (job.projector, self.run_one(batch.now, job))).collect()
    }

    fn run_one(&mut self, now: f64, job: &MaskJob) -> MaskResult {
        let p = self.processors.entry(job.projector).or_default();
        let started = Instant::now();
        if let (Some(_), Some((key, m))) = (p.grid(), job.mapping) {
            p.set_inside(key, |uv| {
                lumencast_core::people_mask::apply(&m, uv.as_dvec2())
                    .is_some_and(|q| (0.0..=1.0).contains(&q.x) && (0.0..=1.0).contains(&q.y))
            });
        }
        let before = p.frame().mask.counter;
        let frame = p.update(now, job.mask.as_ref(), job.params).clone();
        let cost_ms = (frame.mask.counter != before).then(|| started.elapsed().as_secs_f32() * 1000.0);
        MaskResult { frame, grid: p.grid(), cost_ms }
    }
}

/// The [`MaskBank`] on its own thread.
pub struct MaskWorker {
    thread: JobThread<MaskBatch, HashMap<u32, MaskResult>>,
}

/// How long the editor waits at most for a frame's masks before using the last ones.
pub const WAIT: Duration = Duration::from_millis(200);

impl Default for MaskWorker {
    fn default() -> Self {
        Self::start()
    }
}

impl MaskWorker {
    pub fn start() -> Self {
        let mut bank = MaskBank::default();
        Self { thread: JobThread::start("people masks", move |batch: MaskBatch| bank.run(&batch)) }
    }

    /// Hands a frame's jobs over; returns its number for [`Self::wait`].
    pub fn submit(&mut self, batch: MaskBatch) -> u64 {
        self.thread.submit(batch)
    }

    /// The results of job `id` (or a later one), waiting up to `timeout`; `None` if they are
    /// not ready by then.
    pub fn wait(&self, id: u64, timeout: Duration) -> Option<HashMap<u32, MaskResult>> {
        self.thread.wait(id, timeout)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn walking(k: u32) -> Mask {
        let (w, h) = (256u32, 144u32);
        let x = 40 + (k * 3) % 160;
        let alpha = (0..w * h).map(|i| if (x..x + 24).contains(&(i % w)) && i / w > 30 { 255 } else { 0 }).collect();
        Mask { width: w, height: h, alpha: Arc::new(alpha), counter: u64::from(k / 2) + 1 }
    }

    fn batch(k: u32) -> MaskBatch {
        let params = MaskParams { grow_cells: 10.0, feather_cells: 5.0 };
        let mapping = Some((7, DMat3::from_scale(glam::DVec2::new(1.2, 1.1))));
        let mask = (k % 17 != 5).then(|| walking(k));
        let jobs = vec![
            MaskJob { projector: 1, mask: mask.clone(), params, mapping },
            MaskJob { projector: 2, mask, params: MaskParams { grow_cells: 0.0, feather_cells: 0.0 }, mapping: None },
        ];
        MaskBatch { now: f64::from(k) / 60.0, jobs }
    }

    fn same(a: &MaskFrame, b: &MaskFrame) -> bool {
        a.mask == b.mask
            && a.field == b.field
            && a.envelope == b.envelope
            && a.health == b.health
            && a.coverage == b.coverage
            && a.lead_cells == b.lead_cells
            && a.motion == b.motion
    }

    #[test]
    fn the_thread_gives_exactly_what_the_editor_thread_did() {
        let mut direct = MaskBank::default();
        let mut worker = MaskWorker::start();
        for k in 0..120 {
            let b = batch(k);
            let want = direct.run(&b);
            let id = worker.submit(b);
            let got = worker.wait(id, Duration::from_secs(5)).expect("the worker answers");
            for p in [1, 2] {
                assert!(same(&want[&p].frame, &got[&p].frame), "frame {k}, P{p}");
                assert_eq!(want[&p].grid, got[&p].grid);
            }
        }
    }

    #[test]
    fn a_projector_left_out_is_forgotten() {
        let mut bank = MaskBank::default();
        bank.run(&batch(0));
        let only_one = MaskBatch { jobs: batch(1).jobs.into_iter().take(1).collect(), ..batch(1) };
        let out = bank.run(&only_one);
        assert_eq!(out.len(), 1);
        assert_eq!(bank.processors.len(), 1);
    }
}
