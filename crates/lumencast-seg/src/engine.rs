//! Runs a segmentation model with ONNX Runtime and cleans up its masks.

use std::path::{Path, PathBuf};
use std::time::Instant;

use half::f16;
use half::slice::HalfFloatSliceExt;
use lumencast_pose::ActiveProvider;
use ort::session::{Session, SessionInputValue};
use ort::value::{PrimitiveTensorElementType, TensorRef};

use crate::post::{self, Scratch, Temporal};
use crate::resize::{crop, resize, Placement, Resampler};
use crate::session::{self, Io, REC_IN, REC_OUT};
use crate::{Mask, MotionField, OutputSize, PostConfig, SegConfig, SegError, SegModel, Upsample};

/// Where the time of the last [`SegEngine::segment`] went, in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SegTimings {
    /// Fitting the picture into the model input (CPU).
    pub preprocess_ms: f32,
    /// The network (on the accelerator when there is one).
    pub network_ms: f32,
    /// Cleanup, smoothing, resizing and the motion field (CPU).
    pub postprocess_ms: f32,
}

impl SegTimings {
    pub fn total_ms(&self) -> f32 {
        self.preprocess_ms + self.network_ms + self.postprocess_ms
    }
}

fn ms(since: Instant) -> f32 {
    since.elapsed().as_secs_f32() * 1000.0
}

/// RVM's recurrent state, in the model's precision.
enum Rec {
    None,
    F32([Vec<f32>; 4]),
    F16([Vec<f16>; 4]),
}

/// A segmentation model, loaded and ready. One engine per camera: [`SegEngine::segment`] takes
/// `&mut self` and keeps per-camera state (RVM's recurrent state, the temporal smoothing).
pub struct SegEngine {
    cfg: SegConfig,
    session: Session,
    io: Io,
    provider: ActiveProvider,
    path: PathBuf,
    resampler: Resampler,
    rec: Rec,
    /// Model input in the model's precision and value range, when it is not the planes as they are.
    src32: Vec<f32>,
    src16: Vec<f16>,
    /// Model output, then the picture area of it.
    raw: Vec<f32>,
    area: Vec<f32>,
    delta: Vec<f32>,
    luma: Vec<f32>,
    grid: Vec<f32>,
    temporal: Temporal,
    scratch: Scratch,
    motion: MotionField,
    picture: Option<(u32, u32)>,
    timings: SegTimings,
}

impl std::fmt::Debug for SegEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SegEngine")
            .field("model", &self.cfg.model)
            .field("path", &self.path)
            .field("input", &self.cfg.input())
            .field("provider", &self.provider)
            .field("half", &self.io.half)
            .finish_non_exhaustive()
    }
}

impl SegEngine {
    /// Loads the model. This takes from a fraction of a second (CPU) to several seconds (CoreML
    /// compiles the model on first use); run it off the UI thread ([`crate::SegWorker`] does).
    pub fn new(cfg: SegConfig) -> Result<Self, SegError> {
        cfg.validate()?;
        let env = lumencast_pose::ort_environment()?;
        let (first, fallback) = session::plan(cfg.provider, cfg.model)?;
        let (session, io, path, provider) = match session::open(env, &cfg, first) {
            Ok((s, io, p)) => (s, io, p, first),
            Err(e) if fallback && !matches!(e, SegError::ModelNotFound { .. }) => {
                log::warn!("segmentation model on {first:?} failed ({e}); using the CPU");
                let (s, io, p) = session::open(env, &cfg, ActiveProvider::Cpu)?;
                (s, io, p, ActiveProvider::Cpu)
            }
            Err(e) => return Err(e),
        };
        let rec = match io.rec_shapes {
            None => Rec::None,
            Some(shapes) => {
                let zeros = |k: usize| shapes[k].iter().product::<usize>();
                if io.half {
                    Rec::F16(std::array::from_fn(|k| vec![f16::ZERO; zeros(k)]))
                } else {
                    Rec::F32(std::array::from_fn(|k| vec![0.0; zeros(k)]))
                }
            }
        };
        let resampler = Resampler::new(cfg.input(), cfg.fit());
        let motion = MotionField::new(cfg.post.motion_size.0, cfg.post.motion_size.1);
        let mut engine = Self {
            cfg,
            session,
            io,
            provider,
            path,
            resampler,
            rec,
            src32: Vec::new(),
            src16: Vec::new(),
            raw: Vec::new(),
            area: Vec::new(),
            delta: Vec::new(),
            luma: Vec::new(),
            grid: Vec::new(),
            temporal: Temporal::default(),
            scratch: Scratch::default(),
            motion,
            picture: None,
            timings: SegTimings::default(),
        };
        if engine.cfg.warm_up {
            engine.resampler.clear();
            engine.infer()?;
            engine.reset();
        }
        log::info!(
            "segmentation model {} ({}) loaded on {:?}, input {:?}{}",
            engine.cfg.model.name(),
            engine.path.display(),
            engine.provider,
            engine.cfg.input(),
            if engine.io.half { ", fp16" } else { "" }
        );
        Ok(engine)
    }

    pub fn model(&self) -> SegModel {
        self.cfg.model
    }

    pub fn config(&self) -> &SegConfig {
        &self.cfg
    }

    /// Model input size (width, height).
    pub fn input_size(&self) -> (u32, u32) {
        self.cfg.input()
    }

    pub fn provider(&self) -> ActiveProvider {
        self.provider
    }

    /// The model runs in fp16.
    pub fn is_half(&self) -> bool {
        self.io.half
    }

    pub fn model_path(&self) -> &Path {
        &self.path
    }

    /// Where the time of the last successful [`SegEngine::segment`] went.
    pub fn timings(&self) -> SegTimings {
        self.timings
    }

    /// How the mask changed between the last two frames.
    pub fn motion(&self) -> &MotionField {
        &self.motion
    }

    /// Changes the post-processing from the next frame on (no reload).
    pub fn set_post(&mut self, post: PostConfig) -> Result<(), SegError> {
        post.validate()?;
        self.cfg.post = post;
        Ok(())
    }

    /// Forgets everything carried between frames: RVM's recurrent state, the temporal
    /// smoothing and the motion field. Call it when the scene cuts (another camera, the lights
    /// change at once). A new picture size resets by itself.
    pub fn reset(&mut self) {
        match &mut self.rec {
            Rec::None => {}
            Rec::F32(r) => r.iter_mut().for_each(|v| v.fill(0.0)),
            Rec::F16(r) => r.iter_mut().for_each(|v| v.fill(f16::ZERO)),
        }
        self.temporal.reset();
        self.motion.delta.fill(0.0);
        self.motion.energy = 0.0;
    }

    /// The person mask of a tightly packed RGBA8 picture (top row first, any size).
    pub fn segment(&mut self, rgba: &[u8], width: u32, height: u32) -> Result<Mask, SegError> {
        let mut mask = Mask::default();
        self.segment_into(rgba, width, height, &mut mask)?;
        Ok(mask)
    }

    /// [`SegEngine::segment`] into a reused mask.
    pub fn segment_into(&mut self, rgba: &[u8], width: u32, height: u32, out: &mut Mask) -> Result<(), SegError> {
        let expected = width as usize * height as usize * 4;
        if width == 0 || height == 0 || rgba.len() != expected {
            return Err(SegError::InvalidFrame(format!(
                "{width}x{height} RGBA needs {expected} bytes, got {}",
                rgba.len()
            )));
        }
        if self.picture != Some((width, height)) {
            self.reset();
            self.picture = Some((width, height));
        }
        let t0 = Instant::now();
        let place = self.resampler.fill(rgba, width, height);
        let preprocess_ms = ms(t0);
        let network_ms = self.infer()?;
        let t2 = Instant::now();
        self.post(rgba, place, out);
        self.timings = SegTimings { preprocess_ms, network_ms, postprocess_ms: ms(t2) };
        Ok(())
    }

    /// Runs the network on the prepared planes into `self.raw`; returns its time (ms).
    fn infer(&mut self) -> Result<f32, SegError> {
        let planes = &self.resampler.planes;
        let (scale, bias) = (self.io.scale, self.io.bias);
        let src: &[f32] = if (scale, bias) == (1.0, 0.0) {
            planes
        } else {
            self.src32.clear();
            self.src32.extend(planes.iter().map(|v| v * scale + bias));
            &self.src32
        };
        let t0 = Instant::now();
        match &mut self.rec {
            Rec::F32(rec) => {
                run_rvm(&mut self.session, &self.io, src, rec, &mut self.raw, |s, o| o.extend_from_slice(s))
            }
            Rec::F16(rec) => {
                self.src16.resize(src.len(), f16::ZERO);
                self.src16.convert_from_f32_slice(src);
                run_rvm(&mut self.session, &self.io, &self.src16, rec, &mut self.raw, |s, o| {
                    o.resize(s.len(), 0.0);
                    s.convert_to_f32_slice(o);
                })
            }
            Rec::None => {
                let tensor = TensorRef::from_array_view((self.io.src_shape, src))?;
                let outputs = self.session.run(ort::inputs![tensor])?;
                let (_, data) = output::<f32>(&outputs, &self.io.output)?;
                self.raw.clear();
                self.raw.extend_from_slice(data);
                Ok(())
            }
        }?;
        let (w, h) = self.cfg.input();
        if self.raw.len() != w as usize * h as usize {
            return Err(SegError::UnexpectedOutput(format!(
                "'{}' has {} values, expected {w}x{h}",
                self.io.output,
                self.raw.len()
            )));
        }
        Ok(ms(t0))
    }

    /// `self.raw` → cleaned, smoothed, resized, mirrored mask; updates the motion field.
    fn post(&mut self, rgba: &[u8], place: Placement, out: &mut Mask) {
        let p = self.cfg.post;
        let (mw, _) = self.cfg.input();
        let (rw, rh) = (place.rect.2, place.rect.3);
        crop(&self.raw, mw, place.rect, &mut self.area);
        self.area.iter_mut().for_each(|a| *a = a.clamp(0.0, 1.0));
        post::cleanup(&mut self.area, rw, rh, self.cfg.threshold, p.min_area, p.fill_holes, &mut self.scratch);
        let energy = self.temporal.apply(&mut self.area, p.smoothing, p.motion_threshold, &mut self.delta);

        let (fw, fh) = p.motion_size;
        self.motion.width = fw;
        self.motion.height = fh;
        resize(&self.delta, rw, rh, fw, fh, &mut self.grid, &mut self.motion.delta);
        self.motion.energy = energy;

        let size = match p.output {
            OutputSize::Model => (rw, rh),
            OutputSize::Camera => place.src,
            OutputSize::Fixed(w, h) => (w, h),
        };
        if p.feather > 0 {
            // At the model's resolution: the radius is in output pixels.
            let r = (p.feather as f32 * rw as f32 / size.0.max(1) as f32).round().max(1.0) as u32;
            post::feather(&mut self.area, rw, rh, r, &mut self.scratch);
        }
        let s = &mut self.scratch;
        if size == (rw, rh) {
            post::quantize(&self.area, &mut out.alpha);
        } else if size.0 >= rw && size.1 >= rh {
            match (p.output, p.upsample) {
                (OutputSize::Camera, Upsample::Guided { radius, eps }) => {
                    self.resampler.luma(&place, &mut self.luma);
                    post::guided_enlarge(&self.area, &self.luma, (rw, rh), rgba, size, radius, eps, s, &mut out.alpha);
                }
                _ => post::enlarge(&self.area, None, (rw, rh), size, s, &mut out.alpha),
            }
        } else {
            post::shrink(&self.area, (rw, rh), size, s, &mut out.alpha);
        }
        if p.mirror {
            post::mirror(&mut out.alpha, size.0 as usize);
            post::mirror(&mut self.motion.delta, fw as usize);
        }
        out.width = size.0;
        out.height = size.1;
    }
}

fn output<'a, T: PrimitiveTensorElementType>(
    outputs: &'a ort::session::SessionOutputs<'_>,
    name: &str,
) -> Result<(&'a ort::value::Shape, &'a [T]), SegError> {
    let v = outputs.get(name).ok_or_else(|| SegError::UnexpectedOutput(format!("no '{name}' output")))?;
    Ok(v.try_extract_tensor::<T>()?)
}

/// One RVM step: `src` and the recurrent state in, the alpha matte out (as f32 into `alpha`)
/// and the new state written back into `rec`.
fn run_rvm<T>(
    session: &mut Session,
    io: &Io,
    src: &[T],
    rec: &mut [Vec<T>; 4],
    alpha: &mut Vec<f32>,
    to_f32: impl Fn(&[T], &mut Vec<f32>),
) -> Result<(), SegError>
where
    T: PrimitiveTensorElementType + std::fmt::Debug + Copy + 'static,
{
    let shapes = io.rec_shapes.ok_or_else(|| SegError::UnexpectedOutput("RVM without state shapes".into()))?;
    let mut feed: Vec<(&str, SessionInputValue<'_>)> = Vec::with_capacity(5);
    feed.push(("src", TensorRef::from_array_view((io.src_shape, src))?.into()));
    for k in 0..4 {
        feed.push((REC_IN[k], TensorRef::from_array_view((shapes[k], rec[k].as_slice()))?.into()));
    }
    let outputs = session.run(feed)?;
    let (_, pha) = output::<T>(&outputs, &io.output)?;
    alpha.clear();
    to_f32(pha, alpha);
    for k in 0..4 {
        let (_, state) = output::<T>(&outputs, REC_OUT[k])?;
        if state.len() != rec[k].len() {
            return Err(SegError::UnexpectedOutput(format!(
                "'{}' has {} values, expected {:?} (choose an input size divisible by 32 / ratio)",
                REC_OUT[k],
                state.len(),
                shapes[k]
            )));
        }
        rec[k].copy_from_slice(state);
    }
    Ok(())
}
