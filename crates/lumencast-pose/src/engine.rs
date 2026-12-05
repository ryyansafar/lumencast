//! Runs a pose model with ONNX Runtime.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use ort::environment::Environment;
use ort::session::builder::{AutoDevicePolicy, GraphOptimizationLevel, SessionBuilder};
use ort::session::{Session, SessionOutputs};
use ort::value::{DynValue, TensorRef};

use crate::config::{find_model, CoreMlFormat, CoreMlSettings, CoreMlUnits};
use crate::decode::{self, Limits};
use crate::letterbox::{Letterbox, Resampler, TensorLayout};
use crate::split::{patch_nms, split_after_convs};
use crate::{PersonPose, PoseConfig, PoseError, PoseModel, Provider};

/// The process-wide ONNX Runtime environment (ONNX Runtime allows only one per process, and
/// `ort` cannot build a second one after the first is dropped, so it is kept for good). Other
/// crates that run ONNX models in the same process (`lumencast-seg`) must use this one too.
pub fn environment() -> Result<&'static Environment, PoseError> {
    static ENV: OnceLock<Result<Environment, String>> = OnceLock::new();
    ENV.get_or_init(|| {
        let builder = init_runtime()?;
        builder
            .with_name("lumencast-pose")
            .with_telemetry(false)
            .with_logger(Arc::new(|level, category, _id, _location, message| {
                use ort::logging::LogLevel;
                let level = match level {
                    LogLevel::Verbose => log::Level::Trace,
                    LogLevel::Info => log::Level::Debug,
                    LogLevel::Warning => log::Level::Warn,
                    LogLevel::Error | LogLevel::Fatal => log::Level::Error,
                };
                log::log!(target: "onnxruntime", level, "[{category}] {message}");
            }))
            .build()
            .map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|e| PoseError::Runtime(e.clone()))
}

#[cfg(not(feature = "load-dynamic"))]
fn init_runtime() -> Result<ort::environment::EnvironmentBuilder, String> {
    Ok(ort::init())
}

/// With `load-dynamic`, ONNX Runtime is the library named by `ORT_DYLIB_PATH`, else the one in
/// the app bundle's `Frameworks` folder or next to the executable.
#[cfg(feature = "load-dynamic")]
fn init_runtime() -> Result<ort::environment::EnvironmentBuilder, String> {
    let name = if cfg!(target_os = "macos") {
        "libonnxruntime.dylib"
    } else if cfg!(windows) {
        "onnxruntime.dll"
    } else {
        "libonnxruntime.so"
    };
    let mut candidates: Vec<PathBuf> = std::env::var_os("ORT_DYLIB_PATH").map(PathBuf::from).into_iter().collect();
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        candidates.push(dir.join("../Frameworks").join(name));
        candidates.push(dir.join(name));
    }
    let path = candidates.iter().find(|p| p.is_file()).ok_or_else(|| {
        let list: Vec<String> = candidates.iter().map(|p| p.display().to_string()).collect();
        format!("{name} not found (set ORT_DYLIB_PATH; looked at {})", list.join(", "))
    })?;
    ort::init_from(path).map_err(|e| e.to_string())
}

/// Where a model ended up running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveProvider {
    Cpu,
    /// CoreML runs the network (CoreML may still leave some layers to the CPU).
    CoreMl,
    DirectMl,
    Cuda,
}

/// One model file, or an RTMO model cut after its head convolutions: `net` (static shapes) on
/// the accelerator, `post` (non-maximum suppression, keypoint decoding) on the CPU.
enum Runner {
    Single(Session),
    Split { net: Session, post: Session, cut: Vec<String> },
}

/// Where the time of the last [`PoseEngine::detect`] went, in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Timings {
    /// Letterboxing the picture into the model input (CPU).
    pub preprocess_ms: f32,
    /// The network (on the accelerator when there is one).
    pub network_ms: f32,
    /// Non-maximum suppression and keypoint decoding (CPU), then turning the outputs into
    /// [`PersonPose`]s.
    pub postprocess_ms: f32,
}

impl Timings {
    pub fn total_ms(&self) -> f32 {
        self.preprocess_ms + self.network_ms + self.postprocess_ms
    }
}

fn ms(since: Instant) -> f32 {
    since.elapsed().as_secs_f32() * 1000.0
}

impl Runner {
    fn primary(&self) -> &Session {
        match self {
            Runner::Single(s) | Runner::Split { net: s, .. } => s,
        }
    }

    fn outputs(&self) -> &Session {
        match self {
            Runner::Single(s) | Runner::Split { post: s, .. } => s,
        }
    }

    /// Runs the model; returns its outputs and the time the network part took (ms).
    fn run<T>(&mut self, input: TensorRef<'_, T>) -> Result<(SessionOutputs<'_>, f32), PoseError>
    where
        T: ort::value::PrimitiveTensorElementType + std::fmt::Debug,
    {
        let t0 = Instant::now();
        match self {
            Runner::Single(s) => {
                let out = s.run(ort::inputs![input])?;
                Ok((out, ms(t0)))
            }
            Runner::Split { net, post, cut } => {
                let mid = net.run(ort::inputs![input])?;
                let network = ms(t0);
                let mut feed: Vec<(&str, &DynValue)> = Vec::with_capacity(cut.len());
                for name in cut.iter() {
                    let v = mid.get(name).ok_or_else(|| PoseError::UnexpectedOutput(format!("no '{name}' output")))?;
                    feed.push((name.as_str(), v));
                }
                Ok((post.run(feed)?, network))
            }
        }
    }
}

/// The pose model, loaded and ready. One engine per camera: [`PoseEngine::detect`] takes
/// `&mut self`, and the buffers it reuses are sized for one picture size at a time.
pub struct PoseEngine {
    runner: Runner,
    cfg: PoseConfig,
    input: (u32, u32),
    provider: ActiveProvider,
    resampler: Resampler,
    /// MoveNet's int32 input.
    ints: Vec<i32>,
    path: PathBuf,
    timings: Timings,
}

impl std::fmt::Debug for PoseEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PoseEngine")
            .field("model", &self.cfg.model)
            .field("path", &self.path)
            .field("input", &self.input)
            .field("provider", &self.provider)
            .field("split", &matches!(self.runner, Runner::Split { .. }))
            .finish_non_exhaustive()
    }
}

impl PoseEngine {
    /// Loads the model. This takes from a fraction of a second (CPU) to several seconds (CoreML
    /// compiles the model on first use); run it off the UI thread ([`crate::PoseWorker`] does).
    pub fn new(cfg: PoseConfig) -> Result<Self, PoseError> {
        cfg.validate()?;
        let path = match &cfg.model_path {
            Some(p) if p.is_file() => p.clone(),
            Some(p) => {
                return Err(PoseError::ModelNotFound {
                    file: p.display().to_string(),
                    searched: p.parent().map(Path::to_path_buf).into_iter().collect(),
                })
            }
            None => find_model(cfg.model.file_name())?,
        };
        let env = environment()?;
        let input = cfg.input();
        let (runner, provider) = open(env, &cfg, &path, input)?;
        let (layout, pad) =
            if cfg.model.is_rtmo() { (TensorLayout::NchwBgr, 114.0) } else { (TensorLayout::NhwcRgb, 0.0) };
        let ints = if cfg.model.is_rtmo() { Vec::new() } else { vec![0; input.0 as usize * input.1 as usize * 3] };
        let resampler = Resampler::new(layout, input, pad);
        let mut engine = Self { runner, cfg, input, provider, resampler, ints, path, timings: Timings::default() };
        engine.check_io()?;
        if engine.cfg.warm_up {
            engine.resampler.clear();
            let mut scratch = Vec::new();
            engine.run(Letterbox::fit(input, input), &mut scratch)?;
        }
        log::info!(
            "pose model {} ({}) loaded on {:?}{}, input {}x{}",
            engine.cfg.model.name(),
            engine.path.display(),
            engine.provider,
            if engine.is_split() { " (post-processing on the CPU)" } else { "" },
            input.0,
            input.1
        );
        Ok(engine)
    }

    pub fn model(&self) -> PoseModel {
        self.cfg.model
    }

    pub fn config(&self) -> &PoseConfig {
        &self.cfg
    }

    /// Model input size (width, height).
    pub fn input_size(&self) -> (u32, u32) {
        self.input
    }

    pub fn provider(&self) -> ActiveProvider {
        self.provider
    }

    /// The network runs on the accelerator and its dynamic post-processing on the CPU.
    pub fn is_split(&self) -> bool {
        matches!(self.runner, Runner::Split { .. })
    }

    /// The model file in use.
    pub fn model_path(&self) -> &Path {
        &self.path
    }

    /// Finds the people in a tightly packed RGBA8 picture (top row first, any size), best first.
    pub fn detect(&mut self, rgba: &[u8], width: u32, height: u32) -> Result<Vec<PersonPose>, PoseError> {
        let mut out = Vec::with_capacity(self.cfg.max_people);
        self.detect_into(rgba, width, height, &mut out)?;
        Ok(out)
    }

    /// [`PoseEngine::detect`] into a reused vector (cleared first).
    pub fn detect_into(
        &mut self,
        rgba: &[u8],
        width: u32,
        height: u32,
        out: &mut Vec<PersonPose>,
    ) -> Result<(), PoseError> {
        out.clear();
        let expected = width as usize * height as usize * 4;
        if width == 0 || height == 0 || rgba.len() != expected {
            return Err(PoseError::InvalidFrame(format!(
                "{width}x{height} RGBA needs {expected} bytes, got {}",
                rgba.len()
            )));
        }
        let t0 = Instant::now();
        let lb = self.resampler.fill(rgba, width, height);
        let preprocess_ms = ms(t0);
        let t1 = Instant::now();
        let network_ms = self.run(lb, out)?;
        self.timings = Timings { preprocess_ms, network_ms, postprocess_ms: (ms(t1) - network_ms).max(0.0) };
        Ok(())
    }

    /// Where the time of the last successful [`PoseEngine::detect`] went.
    pub fn timings(&self) -> Timings {
        self.timings
    }

    /// Runs the model on the prepared input and decodes it; returns the network time (ms).
    fn run(&mut self, lb: Letterbox, out: &mut Vec<PersonPose>) -> Result<f32, PoseError> {
        let (w, h) = (self.input.0 as usize, self.input.1 as usize);
        let limits = Limits {
            score: self.cfg.score_threshold,
            keypoint: self.cfg.keypoint_threshold,
            nms_iou: self.cfg.nms_iou,
            max_people: self.cfg.max_people,
        };
        let missing = |name: &str| PoseError::UnexpectedOutput(format!("no '{name}' output"));
        if self.cfg.model.is_rtmo() {
            let tensor = TensorRef::from_array_view(([1usize, 3, h, w], self.resampler.tensor.as_slice()))?;
            let (outputs, network) = self.runner.run(tensor)?;
            let (ds, d) = outputs.get("dets").ok_or_else(|| missing("dets"))?.try_extract_tensor::<f32>()?;
            let (ks, k) = outputs.get("keypoints").ok_or_else(|| missing("keypoints"))?.try_extract_tensor::<f32>()?;
            decode::rtmo((ds, d), (ks, k), &lb, limits, out)?;
            Ok(network)
        } else {
            for (i, f) in self.ints.iter_mut().zip(&self.resampler.tensor) {
                *i = f.round() as i32;
            }
            let tensor = TensorRef::from_array_view(([1usize, h, w, 3], self.ints.as_slice()))?;
            let (outputs, network) = self.runner.run(tensor)?;
            let first = outputs.values().next().ok_or_else(|| missing("output_0"))?;
            let (shape, data) = first.try_extract_tensor::<f32>()?;
            decode::movenet((shape, data), &lb, limits, out)?;
            Ok(network)
        }
    }

    /// The model file must have the inputs and outputs this crate decodes.
    fn check_io(&self) -> Result<(), PoseError> {
        let inputs: Vec<&str> = self.runner.primary().inputs().iter().map(|i| i.name()).collect();
        let outputs: Vec<&str> = self.runner.outputs().outputs().iter().map(|o| o.name()).collect();
        let ok = if self.cfg.model.is_rtmo() {
            inputs.len() == 1 && outputs.contains(&"dets") && outputs.contains(&"keypoints")
        } else {
            inputs.len() == 1 && outputs.len() == 1
        };
        if ok {
            Ok(())
        } else {
            Err(PoseError::UnexpectedOutput(format!(
                "{} is not a {} model (inputs {inputs:?}, outputs {outputs:?})",
                self.path.display(),
                self.cfg.model.name()
            )))
        }
    }
}

/// The model's symbolic input dimensions, fixed so every layer has static shapes (CoreML
/// leaves layers with dynamic shapes to the CPU). Names as in the files `fetch-models.sh` pins.
fn fix_dimensions(mut b: SessionBuilder, model: PoseModel, input: (u32, u32)) -> Result<SessionBuilder, PoseError> {
    if model.is_rtmo() {
        b = b.with_dimension_override("batch", 1)?;
    } else {
        b = b.with_dimension_override("unk__1502", i64::from(input.1))?;
        b = b.with_dimension_override("unk__1503", i64::from(input.0))?;
    }
    Ok(b)
}

fn builder(env: &Environment, cfg: &PoseConfig, input: (u32, u32)) -> Result<SessionBuilder, PoseError> {
    // `ort` asks ONNX Runtime to pick an accelerator by itself unless told otherwise, which on
    // macOS quietly puts CoreML (with default options) under a "CPU" session. Only the
    // providers registered below are used.
    let mut b = Session::builder(env)?
        .with_auto_device(AutoDevicePolicy::PreferCPU)?
        .with_optimization_level(GraphOptimizationLevel::Level3)?;
    if cfg.threads > 0 {
        b = b.with_intra_threads(cfg.threads)?;
    }
    fix_dimensions(b, cfg.model, input)
}

fn open(
    env: &Environment,
    cfg: &PoseConfig,
    path: &Path,
    input: (u32, u32),
) -> Result<(Runner, ActiveProvider), PoseError> {
    let bytes = std::fs::read(path).map_err(|e| PoseError::Runtime(format!("{}: {e}", path.display())))?;
    // RTMO: the exported NMS thresholds become the configured ones (see `patch_nms`).
    let model = if cfg.model.is_rtmo() {
        patch_nms(&bytes, cfg.nms_iou, cfg.score_threshold).unwrap_or_else(|e| {
            log::warn!("could not set the NMS thresholds of {} ({e}); using the exported ones", path.display());
            bytes
        })
    } else {
        bytes
    };
    let cpu = || -> Result<(Runner, ActiveProvider), PoseError> {
        Ok((Runner::Single(builder(env, cfg, input)?.commit_from_memory(&model)?), ActiveProvider::Cpu))
    };
    let accelerated = match cfg.provider {
        Provider::Cpu => return cpu(),
        Provider::Auto => default_accelerator(),
        Provider::CoreMl => Some(ActiveProvider::CoreMl),
        Provider::DirectMl => Some(ActiveProvider::DirectMl),
        Provider::Cuda => Some(ActiveProvider::Cuda),
    };
    let Some(want) = accelerated else { return cpu() };
    let result = (|| -> Result<Runner, PoseError> {
        let accelerated_builder = || -> Result<SessionBuilder, PoseError> {
            let ep = execution_provider(want, &cfg.coreml, cfg.model)?;
            Ok(builder(env, cfg, input)?.with_execution_providers([ep.error_on_failure()])?)
        };
        if cfg.model.is_rtmo() {
            match split_after_convs(&model, "head.head_module.out_") {
                Ok(split) => {
                    let net = accelerated_builder()?.commit_from_memory(&split.head)?;
                    let post = builder(env, cfg, input)?.commit_from_memory(&split.tail)?;
                    return Ok(Runner::Split { net, post, cut: split.cut });
                }
                Err(e) => log::warn!("could not split {} ({e}); running it whole", path.display()),
            }
        }
        Ok(Runner::Single(accelerated_builder()?.commit_from_memory(&model)?))
    })();
    match result {
        Ok(runner) => Ok((runner, want)),
        Err(e) if cfg.provider == Provider::Auto => {
            log::warn!("pose model on {want:?} failed ({e}); using the CPU");
            cpu()
        }
        Err(e) => Err(e),
    }
}

fn default_accelerator() -> Option<ActiveProvider> {
    if cfg!(target_os = "macos") {
        Some(ActiveProvider::CoreMl)
    } else if cfg!(feature = "directml") {
        Some(ActiveProvider::DirectMl)
    } else if cfg!(feature = "cuda") {
        Some(ActiveProvider::Cuda)
    } else {
        None
    }
}

fn execution_provider(
    want: ActiveProvider,
    coreml: &CoreMlSettings,
    model: PoseModel,
) -> Result<ort::ep::ExecutionProviderDispatch, PoseError> {
    let missing = |what: &str| Err(PoseError::InvalidConfig(format!("{what} is not available in this build")));
    match want {
        ActiveProvider::Cpu => Ok(ort::ep::CPU::default().build()),
        #[cfg(target_os = "macos")]
        ActiveProvider::CoreMl => {
            use ort::ep::coreml::{ComputeUnits, ModelFormat, SpecializationStrategy};
            let units = match coreml.units {
                CoreMlUnits::All => ComputeUnits::All,
                CoreMlUnits::CpuAndGpu => ComputeUnits::CPUAndGPU,
                CoreMlUnits::CpuAndNeuralEngine => ComputeUnits::CPUAndNeuralEngine,
            };
            let format = match (coreml.format, model.is_rtmo()) {
                (CoreMlFormat::MlProgram, _) | (CoreMlFormat::Auto, true) => ModelFormat::MLProgram,
                (CoreMlFormat::NeuralNetwork, _) | (CoreMlFormat::Auto, false) => ModelFormat::NeuralNetwork,
            };
            let mut ep = ort::ep::CoreML::default()
                .with_compute_units(units)
                .with_model_format(format)
                .with_static_input_shapes(true)
                .with_specialization_strategy(SpecializationStrategy::FastPrediction);
            if let Some(dir) = &coreml.cache_dir {
                std::fs::create_dir_all(dir)
                    .map_err(|e| PoseError::InvalidConfig(format!("CoreML cache folder {}: {e}", dir.display())))?;
                ep = ep.with_model_cache_dir(dir.display());
            }
            Ok(ep.build())
        }
        #[cfg(not(target_os = "macos"))]
        ActiveProvider::CoreMl => {
            let _ = (coreml, model, CoreMlUnits::All, CoreMlFormat::Auto);
            missing("CoreML")
        }
        #[cfg(feature = "directml")]
        ActiveProvider::DirectMl => Ok(ort::ep::DirectML::default().build()),
        #[cfg(not(feature = "directml"))]
        ActiveProvider::DirectMl => missing("DirectML (build with the `directml` feature)"),
        #[cfg(feature = "cuda")]
        ActiveProvider::Cuda => Ok(ort::ep::CUDA::default().build()),
        #[cfg(not(feature = "cuda"))]
        ActiveProvider::Cuda => missing("CUDA (build with the `cuda` feature)"),
    }
}
