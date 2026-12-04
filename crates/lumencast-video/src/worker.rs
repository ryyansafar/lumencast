//! The decoder thread of a [`crate::VideoPlayer`]: keeps the shared queue a few frames ahead
//! of the playback clock.
//!
//! Forward passes read the file with one decoder. The next pass (the loop restart, or the way
//! back in ping-pong mode) starts decoding half a second before the current one ends, so loops
//! have no gap. Backward passes decode short chunks forwards and show them in reverse.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::backend::{self, Media, Opener, Reader};
use crate::player::{lock, Health, Queued, Shared, EPS};
use crate::timeline::{place, Segment};
use crate::{LoopMode, VideoError, VideoFrame, VideoInfo};

/// Wait before reopening a file whose decoding failed.
const RETRY: Duration = Duration::from_secs(2);
/// Clip seconds before the end of a pass at which the next pass starts decoding.
const PREROLL: f64 = 0.5;
/// Memory for one chunk of a backward pass (each chunk is decoded whole, then shown in reverse).
const CHUNK_BYTES: usize = 48 << 20;
/// A decoder running behind the clock skips converting late frames, but still shows one this
/// often so the picture never freezes.
const FORCE_AFTER: Duration = Duration::from_millis(100);
/// A forward decoder this far behind the clock (the machine was overloaded) jumps to the
/// clock's place instead of decoding its way there, so the picture stays in time.
const CATCH_UP: f64 = 1.0;
/// At most one such jump this often (a decoder too slow to ever catch up keeps showing frames).
const JUMP_EVERY: Duration = Duration::from_secs(2);

/// What the clock said when the thread last looked.
#[derive(Clone, Copy)]
struct Now {
    t: f64,
    paused: bool,
    speed: f64,
    generation: u64,
}

/// A backward pass's clip range `[lo, hi)` being decoded.
type Chunk = (f64, f64);

/// The pass after the current one, decoding early so it is ready in time.
struct Preroll {
    seg: Segment,
    reader: Box<dyn Reader>,
    chunk: (f64, f64),
    frames: Vec<Queued>,
    finished: bool,
}

pub(crate) struct Worker {
    shared: Arc<Shared>,
    info: VideoInfo,
    opener: Arc<Opener>,
    media: Option<Box<dyn Media>>,
    /// Clip length and frame duration in seconds.
    d: f64,
    frame: f64,
    mode: LoopMode,
    generation: u64,
    /// The pass being decoded and its decoder (`None` when a Once clip has been read).
    seg: Option<Segment>,
    reader: Option<Box<dyn Reader>>,
    /// Backward passes: the clip range `[lo, hi)` being decoded, and its frames so far.
    chunk: (f64, f64),
    pending: Vec<Queued>,
    chunk_frames: usize,
    preroll: Option<Preroll>,
    retry_at: Option<Instant>,
    jumped_at: Option<Instant>,
    decode_ms: (f64, u32),
    convert_ms: (f64, u32),
}

impl Worker {
    pub(crate) fn new(shared: Arc<Shared>, info: VideoInfo, opener: Arc<Opener>, mode: LoopMode) -> Worker {
        let d = info.duration.as_secs_f64();
        let fps = if info.fps > 0.5 { f64::from(info.fps) } else { 30.0 };
        let bytes = (info.width as usize * info.height as usize * 4).max(1);
        Worker {
            shared,
            info,
            opener,
            media: None,
            d,
            frame: 1.0 / fps,
            mode,
            generation: u64::MAX,
            seg: None,
            reader: None,
            chunk: (0.0, 0.0),
            pending: Vec::new(),
            chunk_frames: (CHUNK_BYTES / bytes).clamp(4, 15),
            preroll: None,
            retry_at: None,
            jumped_at: None,
            decode_ms: (0.0, 0),
            convert_ms: (0.0, 0),
        }
    }

    pub(crate) fn run(mut self) {
        loop {
            let Some((now, mode, version)) = self.look() else { return };
            let wait = backend::with_pool(|| self.tick(now, mode));
            if !wait.is_zero() {
                let c = lock(&self.shared.ctl);
                if c.version == version && !c.stop {
                    drop(self.shared.wake.wait_timeout(c, wait));
                }
            }
        }
    }

    /// The clock, loop mode and change counter (`None` once the player was dropped).
    fn look(&self) -> Option<(Now, LoopMode, u64)> {
        let c = lock(&self.shared.ctl);
        let now = Now { t: c.clock.now(), paused: c.clock.paused, speed: c.clock.speed, generation: c.generation };
        (!c.stop).then_some((now, c.mode, c.version))
    }

    fn now(&self) -> Now {
        self.look().map_or(Now { t: 0.0, paused: true, speed: 1.0, generation: self.generation }, |l| l.0)
    }

    /// Decodes one frame if one is needed; returns how long to sleep otherwise.
    fn tick(&mut self, now: Now, mode: LoopMode) -> Duration {
        if now.generation != self.generation || mode != self.mode {
            self.generation = now.generation;
            self.mode = mode;
            self.retry_at = None;
            self.restart(now);
        }
        if let Some(at) = self.retry_at {
            if Instant::now() < at {
                return Duration::from_millis(50);
            }
            self.retry_at = None;
            self.restart(now);
        }
        // Keep the current frame moving even when the host is not asking for frames.
        let queued = {
            let mut slot = lock(&self.shared.slot);
            slot.advance(now.t, self.generation);
            slot.queue.len()
        };
        let work = if self.wants_more(queued, now.speed) {
            self.step(now)
        } else if self.preroll_wants_more(now.speed) {
            self.step_preroll()
        } else {
            return Duration::from_millis(if now.paused { 50 } else { 10 });
        };
        if let Err(e) = work {
            self.fail(e);
        }
        Duration::ZERO
    }

    /// Starts decoding again from the clock's place.
    fn restart(&mut self, now: Now) {
        self.clear();
        if self.media.is_none() {
            match (self.opener)(&self.info.path) {
                Ok(m) => self.media = Some(m),
                Err(e) => return self.fail(e),
            }
        }
        let (seg, mut m) = place(now.t, self.d, self.mode);
        if self.mode == LoopMode::Once && now.t >= self.d - EPS {
            m = (self.d - 0.5 * self.frame).max(0.0); // ended: decode just the last frame
        }
        if let Err(e) = self.begin(seg, m) {
            self.fail(e);
        }
    }

    fn clear(&mut self) {
        let mut slot = lock(&self.shared.slot);
        slot.clear();
        let old = self.pending.drain(..).chain(self.preroll.take().into_iter().flat_map(|p| p.frames));
        for q in old {
            slot.recycle(q.rgba);
        }
        self.seg = None;
        self.reader = None;
    }

    fn fail(&mut self, e: VideoError) {
        log::warn!("video '{}': {e}", self.info.path.display());
        *lock(&self.shared.health) = Health::Failed(e.to_string());
        self.clear();
        self.media = None;
        self.retry_at = Some(Instant::now() + RETRY);
    }

    fn media(&self) -> Result<&dyn Media, VideoError> {
        self.media.as_deref().ok_or_else(|| VideoError::Decode("the file is not open".into()))
    }

    /// Opens the decoder for pass `seg` from clip time `m`.
    fn open_pass(&self, seg: Segment, m: f64) -> Result<(Box<dyn Reader>, Chunk), VideoError> {
        if seg.reverse {
            let hi = m + 0.5 * self.frame;
            let lo = self.chunk_start(hi);
            Ok((self.read_chunk(lo, hi)?, (lo, hi)))
        } else {
            Ok((self.media()?.read((m - 0.5 * self.frame).max(0.0), None)?, (0.0, 0.0)))
        }
    }

    /// Decodes the frames starting in `[lo, hi)` (chunk limits sit between frames; the decoder
    /// reads a little more on both sides so time rounding cannot lose a frame).
    fn read_chunk(&self, lo: f64, hi: f64) -> Result<Box<dyn Reader>, VideoError> {
        self.media()?.read((lo - 0.5 * self.frame).max(0.0), Some(hi + 0.5 * self.frame))
    }

    fn chunk_start(&self, hi: f64) -> f64 {
        let lo = hi - self.chunk_frames as f64 * self.frame;
        if lo < self.frame * 0.5 {
            0.0
        } else {
            lo
        }
    }

    fn begin(&mut self, seg: Segment, m: f64) -> Result<(), VideoError> {
        let (reader, chunk) = self.open_pass(seg, m)?;
        self.seg = Some(seg);
        self.reader = Some(reader);
        self.chunk = chunk;
        Ok(())
    }

    /// Frames to keep decoded ahead on a forward pass: about 150 ms of playback.
    fn ahead(&self, speed: f64) -> usize {
        (0.15 * speed / self.frame).ceil().clamp(3.0, 8.0) as usize
    }

    fn wants_more(&self, queued: usize, speed: f64) -> bool {
        match (self.seg, &self.reader) {
            (Some(seg), Some(_)) if seg.reverse => queued + self.pending.len() < 2 * self.chunk_frames,
            (Some(_), Some(_)) => queued < self.ahead(speed),
            _ => false,
        }
    }

    fn preroll_wants_more(&self, speed: f64) -> bool {
        match &self.preroll {
            Some(p) if !p.finished => p.seg.reverse || p.frames.len() < self.ahead(speed),
            _ => false,
        }
    }

    /// Whether a frame belongs to the chunk being decoded (backward passes decode overlapping
    /// ranges; each frame is shown from exactly one chunk).
    fn in_chunk(seg: Segment, (lo, hi): (f64, f64), pts: f64) -> bool {
        !seg.reverse || ((pts >= lo || lo == 0.0) && pts < hi)
    }

    /// Decodes one frame of the current pass.
    fn step(&mut self, now: Now) -> Result<(), VideoError> {
        let (Some(seg), Some(reader)) = (self.seg, self.reader.as_mut()) else { return Ok(()) };
        let began = Instant::now();
        let next = reader.advance()?;
        let Some((pts, dur)) = next else { return self.pass_done(seg) };
        self.decode_ms = average(self.decode_ms, began.elapsed());
        if !Self::in_chunk(seg, self.chunk, pts) {
            return Ok(());
        }
        let end = self.frame_end(pts, dur);
        if !seg.reverse && end >= self.d - PREROLL {
            self.start_preroll(seg);
        }
        let (start, stop) = seg.span(pts, end, self.d);
        let clock = self.now();
        let mut now = clock.t.max(now.t);
        if self.mode == LoopMode::Once {
            now = now.min(self.d); // the clock runs on after the end; no frame is later than that
        }
        let may_jump = self.jumped_at.is_none_or(|t| t.elapsed() > JUMP_EVERY);
        if !seg.reverse && !clock.paused && stop < now - CATCH_UP && may_jump {
            self.jumped_at = Some(Instant::now());
            log::debug!("video '{}': {:.2} s behind; jumping to the clock", self.info.path.display(), now - stop);
            lock(&self.shared.stats).jumps += 1;
            self.restart(clock);
            return Ok(());
        }
        // The last frame of a clip that plays once is always shown: it is what stays on screen.
        let last = self.mode == LoopMode::Once && end >= self.d - EPS;
        let late = stop <= now + EPS && !last;
        let stalled = !clock.paused && lock(&self.shared.slot).last_shown.is_none_or(|t| t.elapsed() > FORCE_AFTER);
        {
            let mut stats = lock(&self.shared.stats);
            stats.decoded += 1;
            stats.decode_ms = self.decode_ms.0 as f32;
            if late && !stalled {
                stats.dropped += 1;
                return Ok(());
            }
        }
        let q = self.convert(start, pts, false)?;
        if seg.reverse {
            self.pending.push(q);
        } else {
            lock(&self.shared.slot).queue.push_back(q);
        }
        Ok(())
    }

    /// Decodes one frame of the pre-rolled next pass.
    fn step_preroll(&mut self) -> Result<(), VideoError> {
        let Some(p) = self.preroll.as_mut() else { return Ok(()) };
        let began = Instant::now();
        let Some((pts, dur)) = p.reader.advance()? else {
            p.finished = true;
            return Ok(());
        };
        self.decode_ms = average(self.decode_ms, began.elapsed());
        let (seg, chunk) = (p.seg, p.chunk);
        if !Self::in_chunk(seg, chunk, pts) {
            return Ok(());
        }
        let end = self.frame_end(pts, dur);
        let start = seg.span(pts, end, self.d).0;
        lock(&self.shared.stats).decoded += 1;
        let q = self.convert(start, pts, true)?;
        if let Some(p) = self.preroll.as_mut() {
            p.frames.push(q);
        }
        Ok(())
    }

    fn frame_end(&self, pts: f64, dur: f64) -> f64 {
        (pts + if dur > EPS { dur } else { self.frame }).min(self.d).max(pts + EPS)
    }

    /// Copies the frame the current (or pre-roll) decoder just produced.
    fn convert(&mut self, start: f64, pts: f64, preroll: bool) -> Result<Queued, VideoError> {
        let mut rgba = lock(&self.shared.slot).spare.pop().unwrap_or_default();
        let began = Instant::now();
        let reader = if preroll { self.preroll.as_mut().map(|p| &mut p.reader) } else { self.reader.as_mut() };
        let Some(reader) = reader else { return Err(VideoError::Decode("no decoder".into())) };
        let (width, height) = reader.pixels(&mut rgba)?;
        self.convert_ms = average(self.convert_ms, began.elapsed());
        let mut stats = lock(&self.shared.stats);
        stats.converted += 1;
        stats.convert_ms = self.convert_ms.0 as f32;
        drop(stats);
        let mut health = lock(&self.shared.health);
        if !matches!(*health, Health::Ready) {
            *health = Health::Ready;
        }
        Ok(Queued { generation: self.generation, start, pts, width, height, rgba })
    }

    /// Starts decoding the pass after `seg` early, so it is ready when `seg` ends.
    fn start_preroll(&mut self, seg: Segment) {
        if self.preroll.is_some() {
            return;
        }
        let Some(next) = seg.next(self.d, self.mode) else { return };
        let from = if next.reverse { self.d } else { 0.0 };
        match self.open_pass(next, from) {
            Ok((reader, chunk)) => {
                self.preroll = Some(Preroll { seg: next, reader, chunk, frames: Vec::new(), finished: false })
            }
            Err(e) => log::debug!("video: could not pre-roll the next pass: {e}"),
        }
    }

    /// The decoder reached the end of its range: next chunk, or next pass.
    fn pass_done(&mut self, seg: Segment) -> Result<(), VideoError> {
        if seg.reverse {
            let mut chunk = std::mem::take(&mut self.pending);
            chunk.reverse();
            lock(&self.shared.slot).queue.extend(chunk);
            let lo = self.chunk.0;
            if lo > 0.0 {
                let lo2 = self.chunk_start(lo);
                self.reader = Some(self.read_chunk(lo2, lo)?);
                self.chunk = (lo2, lo);
                if lo2 == 0.0 {
                    self.start_preroll(seg);
                }
                return Ok(());
            }
        }
        self.reader = None;
        self.seg = None;
        let Some(next) = seg.next(self.d, self.mode) else { return Ok(()) };
        match self.preroll.take() {
            Some(p) if p.seg == next => {
                self.seg = Some(next);
                self.reader = Some(p.reader);
                self.chunk = p.chunk;
                if next.reverse {
                    self.pending = p.frames;
                } else {
                    lock(&self.shared.slot).queue.extend(p.frames);
                }
                // A decoder that already reached its end is not asked again.
                if p.finished {
                    return self.pass_done(next);
                }
                Ok(())
            }
            _ => self.begin(next, if next.reverse { self.d } else { 0.0 }),
        }
    }
}

/// Running mean of milliseconds that settles on roughly the last 100 samples.
fn average((avg, n): (f64, u32), sample: Duration) -> (f64, u32) {
    let n = n.saturating_add(1);
    let ms = sample.as_secs_f64() * 1000.0;
    (avg + (ms - avg) / f64::from(n.min(100)), n)
}

/// The frame on screen at `t`: the last one starting at or before it.
pub(crate) fn decode_one(media: &dyn Media, t: Duration) -> Result<VideoFrame, VideoError> {
    let info = media.info();
    let d = info.duration.as_secs_f64();
    let frame = 1.0 / if info.fps > 0.5 { f64::from(info.fps) } else { 30.0 };
    let t = t.as_secs_f64().clamp(0.0, (d - 0.5 * frame).max(0.0));
    let mut reader = media.read((t - 2.0 * frame).max(0.0), Some(t + frame))?;
    let mut rgba = Vec::new();
    let mut found = None;
    while let Some((pts, _)) = reader.advance()? {
        if pts <= t + EPS || found.is_none() {
            found = Some((pts, reader.pixels(&mut rgba)?));
        }
        if pts > t + EPS {
            break;
        }
    }
    let (pts, (width, height)) =
        found.ok_or_else(|| VideoError::Decode(format!("no frame at {t:.3} s in {}", info.path.display())))?;
    Ok(VideoFrame { width, height, rgba: Arc::new(rgba), pts: Duration::from_secs_f64(pts.max(0.0)), counter: 1 })
}
