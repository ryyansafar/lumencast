//! [`PeopleTracker`]: the per-frame pipeline and the buffers it reuses.

use std::time::Instant;

use glam::Vec2;

use crate::background::{Background, BINS};
use crate::blobs::{Blob, Labeler, Limits};
use crate::downscale::Downscaler;
use crate::morph::Morph;
use crate::motion::{changed_fraction, Motion};
use crate::tracker::Tracker;
use crate::{zones, DetectMode, Mask, People, TrackConfig, TrackError};

/// Largest accepted frame side (keeps the integer box sums far from overflowing).
const MAX_SIDE: u32 = 16_384;
/// Time step used for the first frame and when timestamps do not advance (30 fps).
const DEFAULT_DT: f32 = 1.0 / 30.0;
/// Longest time step trusted for prediction; a longer pause is treated as this.
const MAX_DT: f32 = 0.5;

/// Finds and tracks people in a stream of frames. Allocates its buffers up front and reuses
/// them: after the first frame (and while the frame size and grid stay the same) processing a
/// frame allocates nothing.
pub struct PeopleTracker {
    config: TrackConfig,
    grid: (usize, usize),
    down: Downscaler,
    cur: Vec<f32>,
    prev: Vec<f32>,
    have_prev: bool,
    ignore: Vec<u8>,
    background: Background,
    motion: Motion,
    mask: Vec<u8>,
    prev_mask: Vec<u8>,
    morph: Morph,
    labeler: Labeler,
    blobs: Vec<Blob>,
    tracker: Tracker,
    hist: Vec<u32>,
    frame_size: Option<(u32, u32)>,
    last_time: Option<Instant>,
    out: People,
}

impl PeopleTracker {
    /// A tracker that starts by learning the empty scene from its first
    /// [`TrackConfig::learn_frames`] frames.
    pub fn new(config: TrackConfig) -> Result<Self, TrackError> {
        config.validate()?;
        let (w, h) = (config.grid_width as usize, config.grid_height as usize);
        let n = w * h;
        let mut ignore = vec![0; n];
        zones::rasterize(&config.ignore_zones, w, h, &mut ignore);
        let max_people = config.max_people as usize;
        Ok(Self {
            grid: (w, h),
            down: Downscaler::new(w, h),
            cur: vec![0.0; n],
            prev: vec![0.0; n],
            have_prev: false,
            ignore,
            background: Background::new(n, config.learn_frames),
            motion: Motion::new(n, config.motion_window as usize),
            mask: vec![0; n],
            prev_mask: vec![0; n],
            morph: Morph::new(w, h),
            labeler: Labeler::default(),
            blobs: Vec::with_capacity(max_people * 4),
            tracker: Tracker::default(),
            hist: vec![0; BINS],
            frame_size: None,
            last_time: None,
            out: People {
                people: Vec::with_capacity(max_people),
                mask: Mask { width: w as u32, height: h as u32, binary: vec![0; n], soft: vec![0; n] },
                ..Default::default()
            },
            config,
        })
    }

    pub fn config(&self) -> &TrackConfig {
        &self.config
    }

    /// Applies new settings. Keeps the learned background and the people being tracked unless
    /// the grid size or motion window changed (then everything starts over); switching to
    /// background mode re-learns the empty scene.
    pub fn set_config(&mut self, config: TrackConfig) -> Result<(), TrackError> {
        config.validate()?;
        let old = &self.config;
        if (config.grid_width, config.grid_height, config.motion_window)
            != (old.grid_width, old.grid_height, old.motion_window)
        {
            *self = Self::new(config)?;
            return Ok(());
        }
        let relearn = config.mode != old.mode && config.mode == DetectMode::Background;
        zones::rasterize(&config.ignore_zones, self.grid.0, self.grid.1, &mut self.ignore);
        self.config = config;
        if relearn {
            self.learn_background_now();
        }
        Ok(())
    }

    /// Takes the next [`TrackConfig::learn_frames`] frames as the empty scene (the room
    /// should be empty meanwhile) and forgets everyone being tracked.
    pub fn learn_background_now(&mut self) {
        self.background.learn_now(self.config.learn_frames);
        self.motion.reset();
        self.tracker.clear();
        self.prev_mask.fill(0);
    }

    /// The result of the last processed frame.
    pub fn people(&self) -> &People {
        &self.out
    }

    /// Processes one frame: `rgba` is tightly packed RGBA8, `width * height * 4` bytes, top row
    /// first, as the camera sees it. `timestamp` is when it was captured (used for velocities
    /// and smoothing, so dropped frames do not distort them).
    pub fn process(&mut self, rgba: &[u8], width: u32, height: u32, timestamp: Instant) -> Result<&People, TrackError> {
        check_frame(rgba, width, height)?;
        if self.frame_size != Some((width, height)) {
            if self.frame_size.is_some() {
                self.learn_background_now();
            }
            self.frame_size = Some((width, height));
            self.have_prev = false;
        }
        let dt = self.last_time.map_or(DEFAULT_DT, |t| timestamp.saturating_duration_since(t).as_secs_f32());
        let dt = if dt > 0.0 { dt.clamp(1e-3, MAX_DT) } else { DEFAULT_DT };
        self.last_time = Some(timestamp);

        let (gw, gh) = self.grid;
        self.down.run(rgba, width as usize, height as usize, &mut self.cur);
        let cfg = &self.config;
        self.out.motion_amount = if self.have_prev {
            changed_fraction(&self.cur, &self.prev, &self.ignore, cfg.threshold, &mut self.hist)
        } else {
            0.0
        };
        match cfg.mode {
            DetectMode::Background => {
                self.background.detect(&self.cur, &self.ignore, &self.prev_mask, cfg, &mut self.mask)
            }
            DetectMode::Motion => self.motion.detect(&self.cur, &self.ignore, cfg.threshold, &mut self.mask),
        }
        self.clean();
        let cfg = &self.config;
        let cells = (gw * gh) as f32;
        let limits = Limits {
            min_cells: (cfg.min_area * cells).ceil() as u32,
            max_hole: (cfg.max_hole_area * cells) as u32,
            max_blobs: cfg.max_people as usize * 4,
        };
        self.labeler.blobs(&mut self.mask, &self.ignore, gw, gh, limits, &mut self.blobs);
        self.prev_mask.copy_from_slice(&self.mask);
        let (w, h) = (width as f32, height as f32);
        let cell = Vec2::new(1.0 / gw as f32, 1.0 / gh as f32);
        self.tracker.update(&self.blobs, dt, w / h, cell, cfg, &mut self.out.people);

        self.out.learning = cfg.mode == DetectMode::Background && self.background.is_learning();
        self.out.frame += 1;
        self.write_masks();
        std::mem::swap(&mut self.cur, &mut self.prev);
        self.have_prev = true;
        Ok(&self.out)
    }

    /// Majority filter, motion dilation, closing, then the ignore zones again (dilation must
    /// not grow blobs into them). Small holes are filled while finding blobs.
    fn clean(&mut self) {
        let cfg = &self.config;
        self.morph.majority3(&mut self.mask);
        if cfg.mode == DetectMode::Motion {
            self.morph.dilate(&mut self.mask, cfg.motion_dilate as usize);
        }
        self.morph.dilate(&mut self.mask, cfg.close_radius as usize);
        self.morph.erode(&mut self.mask, cfg.close_radius as usize);
        for (m, &ign) in self.mask.iter_mut().zip(&self.ignore) {
            if ign != 0 {
                *m = 0;
            }
        }
    }

    /// Copies the mask out (mirrored if asked), blurs the soft one and mirrors the people.
    fn write_masks(&mut self) {
        let gw = self.grid.0;
        let out = &mut self.out;
        if self.config.mirror {
            for (dst, src) in out.mask.binary.chunks_exact_mut(gw).zip(self.mask.chunks_exact(gw)) {
                dst.iter_mut().zip(src.iter().rev()).for_each(|(d, &s)| *d = s);
            }
            for p in &mut out.people {
                p.centroid.x = 1.0 - p.centroid.x;
                p.feet.x = 1.0 - p.feet.x;
                p.velocity.x = -p.velocity.x;
                (p.bbox.min.x, p.bbox.max.x) = (1.0 - p.bbox.max.x, 1.0 - p.bbox.min.x);
            }
        } else {
            out.mask.binary.copy_from_slice(&self.mask);
        }
        self.morph.blur(&out.mask.binary, &mut out.mask.soft, self.config.glow_radius as usize);
    }
}

fn check_frame(rgba: &[u8], width: u32, height: u32) -> Result<(), TrackError> {
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(TrackError::InvalidFrame(format!("{width} x {height} pixels (each side must be 1 to {MAX_SIDE})")));
    }
    let expected = width as usize * height as usize * 4;
    if rgba.len() != expected {
        return Err(TrackError::InvalidFrame(format!(
            "{width} x {height} RGBA needs {expected} bytes, got {}",
            rgba.len()
        )));
    }
    Ok(())
}
