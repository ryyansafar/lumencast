//! Loading a segmentation model into ONNX Runtime: which file, which provider, and the static
//! shapes CoreML needs.

use std::path::{Path, PathBuf};

use lumencast_pose::{ActiveProvider, CoreMlFormat, CoreMlUnits, Provider};
use ort::environment::Environment;
use ort::session::builder::{AutoDevicePolicy, GraphOptimizationLevel, SessionBuilder};
use ort::session::Session;

use crate::onnx::{self, Patch, FLOAT, FLOAT16};
use crate::{find_model, SegConfig, SegError, SegModel};

/// What the engine needs to know about a loaded model.
#[derive(Clone, Debug)]
pub(crate) struct Io {
    pub output: String,
    /// The model takes and returns fp16.
    pub half: bool,
    /// `[1, 3, h, w]`.
    pub src_shape: [usize; 4],
    /// RVM: the shapes of the recurrent states `r1i`..`r4i` (`r1o`..`r4o`).
    pub rec_shapes: Option<[[usize; 4]; 4]>,
    /// The input tensor is `pixel * scale + bias` with pixels in 0..1.
    pub scale: f32,
    pub bias: f32,
}

pub(crate) const REC_IN: [&str; 4] = ["r1i", "r2i", "r3i", "r4i"];
pub(crate) const REC_OUT: [&str; 4] = ["r1o", "r2o", "r3o", "r4o"];

/// RVM's recurrent state sizes: the network runs at `floor(size * ratio)` (ONNX Runtime's
/// `Resize` rounding, in f32) and each state is half the size of the previous one, rounded up
/// (stride-2 convolutions).
pub(crate) fn rvm_state_shapes((w, h): (u32, u32), ratio: f32) -> [[usize; 4]; 4] {
    let (mut sw, mut sh) = ((ratio * w as f32) as usize, (ratio * h as f32) as usize);
    let channels = [16, 20, 40, 64];
    let mut out = [[0; 4]; 4];
    for (k, c) in channels.into_iter().enumerate() {
        sw = sw.div_ceil(2);
        sh = sh.div_ceil(2);
        out[k] = [1, c, sh, sw];
    }
    out
}

impl Io {
    fn new(cfg: &SegConfig, inputs: &[onnx::Input]) -> Result<(Self, Patch), SegError> {
        let (w, h) = cfg.input();
        let src_shape = [1, 3, h as usize, w as usize];
        let dims = |s: &[usize; 4]| s.iter().map(|&d| d as i64).collect::<Vec<_>>();
        let bad = |m: String| SegError::UnexpectedOutput(m);
        let first = inputs.first().ok_or_else(|| bad("the model has no inputs".into()))?;
        let half = first.elem_type == FLOAT16;
        if first.elem_type != FLOAT && !(half && cfg.model == SegModel::Rvm) {
            return Err(bad(format!("input '{}' has element type {}, expected float", first.name, first.elem_type)));
        }
        let (scale, bias) = if cfg.model == SegModel::Modnet { (2.0, -1.0) } else { (1.0, 0.0) };
        if cfg.model == SegModel::Rvm {
            let names: Vec<&str> = inputs.iter().map(|i| i.name.as_str()).collect();
            for want in ["src", "downsample_ratio"].iter().chain(&REC_IN) {
                if !names.contains(want) {
                    return Err(bad(format!("not an RVM model: no '{want}' input (inputs {names:?})")));
                }
            }
            let rec = rvm_state_shapes(cfg.input(), cfg.ratio());
            let mut shapes = vec![("src".to_string(), dims(&src_shape))];
            shapes.extend(REC_IN.iter().zip(&rec).map(|(n, s)| (n.to_string(), dims(s))));
            let patch = Patch {
                shapes,
                constants: vec![("downsample_ratio".into(), vec![cfg.ratio()])],
                drop_outputs: vec!["fgr".into()],
            };
            let io = Io { output: "pha".into(), half, src_shape, rec_shapes: Some(rec), scale, bias };
            return Ok((io, patch));
        }
        if inputs.len() != 1 || first.dims.len() != 4 {
            return Err(bad(format!("expected one [N, 3, H, W] input, got {inputs:?}")));
        }
        let patch = Patch { shapes: vec![(first.name.clone(), dims(&src_shape))], ..Patch::default() };
        let io = Io { output: String::new(), half, src_shape, rec_shapes: None, scale, bias };
        Ok((io, patch))
    }
}

/// The model file for `cfg` when running on `provider`: RVM's fp16 file on accelerators (fp32
/// if that is all there is), fp32 on the CPU.
fn model_file(cfg: &SegConfig, provider: ActiveProvider) -> Result<PathBuf, SegError> {
    if let Some(p) = &cfg.model_path {
        if p.is_file() {
            return Ok(p.clone());
        }
        return Err(SegError::ModelNotFound {
            file: p.display().to_string(),
            searched: p.parent().map(Path::to_path_buf).into_iter().collect(),
        });
    }
    let half = provider != ActiveProvider::Cpu;
    find_model(cfg.model.file_name(half)).or_else(|e| match cfg.model {
        SegModel::Rvm => find_model(cfg.model.file_name(!half)).map_err(|_| e),
        _ => Err(e),
    })
}

fn builder(env: &Environment, cfg: &SegConfig) -> Result<SessionBuilder, SegError> {
    // Only the providers registered here are used (see lumencast-pose: `ort` would otherwise
    // put CoreML with default options under a "CPU" session on macOS).
    let mut b = Session::builder(env)?
        .with_auto_device(AutoDevicePolicy::PreferCPU)?
        .with_optimization_level(GraphOptimizationLevel::Level3)?;
    if cfg.threads > 0 {
        b = b.with_intra_threads(cfg.threads)?;
    }
    Ok(b)
}

/// Loads the model on `provider` (no fallback).
pub(crate) fn open(
    env: &Environment,
    cfg: &SegConfig,
    provider: ActiveProvider,
) -> Result<(Session, Io, PathBuf), SegError> {
    let path = model_file(cfg, provider)?;
    let bytes = std::fs::read(&path).map_err(|e| SegError::Runtime(format!("{}: {e}", path.display())))?;
    let inputs = onnx::inputs(&bytes).map_err(|e| SegError::UnexpectedOutput(format!("{}: {e}", path.display())))?;
    let (mut io, patch) = Io::new(cfg, &inputs)?;
    let model =
        onnx::apply(&bytes, &patch).map_err(|e| SegError::UnexpectedOutput(format!("{}: {e}", path.display())))?;
    let model = onnx::with_cache_key(model);
    let mut b = builder(env, cfg)?;
    if provider != ActiveProvider::Cpu {
        b = b.with_execution_providers([execution_provider(provider, cfg)?.error_on_failure()])?;
    }
    let session = b.commit_from_memory(&model)?;
    let outputs: Vec<&str> = session.outputs().iter().map(|o| o.name()).collect();
    if io.output.is_empty() {
        io.output = outputs.first().map(|s| s.to_string()).unwrap_or_default();
    }
    let missing = std::iter::once(io.output.as_str())
        .chain(io.rec_shapes.map_or(&[][..], |_| &REC_OUT[..]).iter().copied())
        .find(|n| !outputs.contains(n));
    if let Some(m) = missing {
        return Err(SegError::UnexpectedOutput(format!("{}: no '{m}' output (outputs {outputs:?})", path.display())));
    }
    Ok((session, io, path))
}

/// Resolves [`Provider`] to what is tried first, and whether a failure falls back to the CPU.
pub(crate) fn plan(provider: Provider, model: SegModel) -> Result<(ActiveProvider, bool), SegError> {
    Ok(match provider {
        Provider::Cpu => (ActiveProvider::Cpu, false),
        Provider::Auto if cfg!(target_os = "macos") && model.prefers_accelerator() => (ActiveProvider::CoreMl, true),
        Provider::Auto => (ActiveProvider::Cpu, false),
        Provider::CoreMl => (ActiveProvider::CoreMl, false),
        Provider::DirectMl | Provider::Cuda => {
            return Err(SegError::InvalidConfig(format!("{provider:?} is not available for segmentation")))
        }
    })
}

fn execution_provider(want: ActiveProvider, cfg: &SegConfig) -> Result<ort::ep::ExecutionProviderDispatch, SegError> {
    match want {
        #[cfg(target_os = "macos")]
        ActiveProvider::CoreMl => {
            use ort::ep::coreml::{ComputeUnits, ModelFormat, SpecializationStrategy};
            let units = match cfg.coreml.units {
                CoreMlUnits::All => ComputeUnits::All,
                CoreMlUnits::CpuAndGpu => ComputeUnits::CPUAndGPU,
                CoreMlUnits::CpuAndNeuralEngine => ComputeUnits::CPUAndNeuralEngine,
            };
            let format = match cfg.coreml.format {
                CoreMlFormat::Auto | CoreMlFormat::MlProgram => ModelFormat::MLProgram,
                CoreMlFormat::NeuralNetwork => ModelFormat::NeuralNetwork,
            };
            let mut ep = ort::ep::CoreML::default()
                .with_compute_units(units)
                .with_model_format(format)
                .with_static_input_shapes(true)
                .with_specialization_strategy(SpecializationStrategy::FastPrediction);
            // Only RVM, which CoreML takes whole: ONNX Runtime 1.31 mixes up the cached pieces of a
            // model that CoreML splits into several partitions (the MediaPipe models) once the
            // model carries a cache key ("Feature pixel_values is required but not specified").
            if let Some(dir) = cfg.coreml.cache_dir.as_ref().filter(|_| cfg.model == SegModel::Rvm) {
                std::fs::create_dir_all(dir)
                    .map_err(|e| SegError::InvalidConfig(format!("CoreML cache folder {}: {e}", dir.display())))?;
                ep = ep.with_model_cache_dir(dir.display());
            }
            Ok(ep.build())
        }
        ActiveProvider::Cpu => Ok(ort::ep::CPU::default().build()),
        other => {
            let _ = (cfg, CoreMlUnits::All, CoreMlFormat::Auto);
            Err(SegError::InvalidConfig(format!("{other:?} is not available in this build")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rvm_state_shapes_match_the_network() {
        // Measured with ONNX Runtime on the official export.
        assert_eq!(
            rvm_state_shapes((640, 360), 0.5),
            [[1, 16, 90, 160], [1, 20, 45, 80], [1, 40, 23, 40], [1, 64, 12, 20]]
        );
        assert_eq!(
            rvm_state_shapes((1280, 720), 0.375),
            [[1, 16, 135, 240], [1, 20, 68, 120], [1, 40, 34, 60], [1, 64, 17, 30]]
        );
        assert_eq!(rvm_state_shapes((640, 368), 0.75)[0], [1, 16, 138, 240]);
    }

    #[test]
    fn providers_resolve_and_unknown_ones_are_refused() {
        let rvm = SegModel::Rvm;
        assert_eq!(plan(Provider::Cpu, rvm).unwrap(), (ActiveProvider::Cpu, false));
        assert_eq!(plan(Provider::CoreMl, rvm).unwrap(), (ActiveProvider::CoreMl, false));
        assert!(plan(Provider::Auto, rvm).unwrap().1 == cfg!(target_os = "macos"));
        assert_eq!(plan(Provider::Auto, SegModel::MediaPipeSelfie).unwrap(), (ActiveProvider::Cpu, false));
        assert!(matches!(plan(Provider::Cuda, rvm), Err(SegError::InvalidConfig(_))));
    }

    #[test]
    fn a_missing_model_path_is_not_found() {
        let cfg = SegConfig { model_path: Some("/no/such/model.onnx".into()), ..Default::default() };
        assert!(matches!(model_file(&cfg, ActiveProvider::Cpu), Err(SegError::ModelNotFound { .. })));
    }
}
