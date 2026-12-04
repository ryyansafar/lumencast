//! What to run, where to find it, and on what hardware.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::PoseError;

/// Environment variable naming a folder that holds the model files; searched first.
pub const MODELS_DIR_ENV: &str = "LUMENCAST_MODELS_DIR";

/// The pose models this crate knows how to run. All are multi-person, one pass per picture,
/// with COCO-17 keypoints, and Apache-2.0 licensed (see `models/LICENSES.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PoseModel {
    /// RTMO-s (OpenMMLab), 640x640: the default; best accuracy of the three, people from far away.
    #[default]
    RtmoS,
    /// RTMO-t (OpenMMLab), 416x416: faster and less accurate than RTMO-s.
    RtmoT,
    /// MoveNet MultiPose Lightning (Google), 256x256 by default (any multiple of 32): the
    /// fallback; up to 6 people, weak for small or distant people.
    MoveNetMultiPose,
}

impl PoseModel {
    pub const ALL: [PoseModel; 3] = [PoseModel::RtmoS, PoseModel::RtmoT, PoseModel::MoveNetMultiPose];

    /// File name in the models folder (as written by `scripts/fetch-models.sh`).
    pub const fn file_name(self) -> &'static str {
        match self {
            PoseModel::RtmoS => "rtmo-s-640.onnx",
            PoseModel::RtmoT => "rtmo-t-416.onnx",
            PoseModel::MoveNetMultiPose => "movenet-multipose-lightning.onnx",
        }
    }

    /// Input size (width, height) the model is meant to run at.
    pub const fn native_input(self) -> (u32, u32) {
        match self {
            PoseModel::RtmoS => (640, 640),
            PoseModel::RtmoT => (416, 416),
            PoseModel::MoveNetMultiPose => (256, 256),
        }
    }

    /// The model file has a fixed input size (only [`PoseModel::native_input`] works).
    pub const fn fixed_input(self) -> bool {
        !matches!(self, PoseModel::MoveNetMultiPose)
    }

    pub const fn name(self) -> &'static str {
        match self {
            PoseModel::RtmoS => "RTMO-s",
            PoseModel::RtmoT => "RTMO-t",
            PoseModel::MoveNetMultiPose => "MoveNet MultiPose Lightning",
        }
    }

    /// Person score below which detections are dropped by default: RTMO scores street lamps
    /// and the like around 0.4 and real people far higher; MoveNet scores everything lower.
    pub const fn default_score_threshold(self) -> f32 {
        match self {
            PoseModel::RtmoS | PoseModel::RtmoT => 0.5,
            PoseModel::MoveNetMultiPose => 0.3,
        }
    }

    pub(crate) const fn is_rtmo(self) -> bool {
        matches!(self, PoseModel::RtmoS | PoseModel::RtmoT)
    }
}

/// Where the model runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Provider {
    /// The fastest available: CoreML on macOS (falling back to the CPU if CoreML cannot load
    /// the model), DirectML / CUDA when built with those features, else the CPU.
    #[default]
    Auto,
    /// The CPU only.
    Cpu,
    /// CoreML (macOS). Fails instead of falling back to the CPU, so measurements are honest.
    CoreMl,
    /// DirectML (Windows, `directml` feature). Fails instead of falling back.
    DirectMl,
    /// CUDA (`cuda` feature). Fails instead of falling back.
    Cuda,
}

/// What CoreML may use (CoreML decides per layer within this).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CoreMlUnits {
    /// CPU, GPU and Neural Engine.
    #[default]
    All,
    CpuAndGpu,
    CpuAndNeuralEngine,
}

/// The model format CoreML compiles to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CoreMlFormat {
    /// What works best for the model: ML Program for RTMO, NeuralNetwork for MoveNet (whose
    /// separable convolutions CoreML's ML Program compiler rejects).
    #[default]
    Auto,
    /// The newer ML Program format (macOS 12+): more operators, usually faster.
    MlProgram,
    /// The older NeuralNetwork format.
    NeuralNetwork,
}

/// CoreML settings, used when CoreML runs the model.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreMlSettings {
    pub units: CoreMlUnits,
    pub format: CoreMlFormat,
    /// Folder to keep the compiled CoreML model in, so later starts skip compiling. `None` =
    /// compile on every start.
    pub cache_dir: Option<PathBuf>,
}

/// Settings for a [`crate::PoseEngine`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PoseConfig {
    pub model: PoseModel,
    /// Use this model file instead of looking for [`PoseModel::file_name`].
    pub model_path: Option<PathBuf>,
    /// Model input (width, height); `None` = [`PoseModel::native_input`]. Only MoveNet accepts
    /// other sizes (multiples of 32).
    pub input_size: Option<(u32, u32)>,
    /// People scoring below this (0..1) are dropped ([`PoseModel::default_score_threshold`]).
    pub score_threshold: f32,
    /// Keypoints scoring below this (0..1) are reported with score 0 ("not seen").
    pub keypoint_threshold: f32,
    /// Overlapping detections with a box IoU above this are one person (the best one is kept).
    pub nms_iou: f32,
    /// At most this many people, best first.
    pub max_people: usize,
    pub provider: Provider,
    pub coreml: CoreMlSettings,
    /// Threads ONNX Runtime may use inside one inference; 0 = its default (all cores). With
    /// several cameras give each engine a share of the cores.
    pub threads: usize,
    /// Run one inference on a blank picture while loading, so the first real picture does not
    /// pay for first-run setup.
    pub warm_up: bool,
}

impl Default for PoseConfig {
    fn default() -> Self {
        Self {
            model: PoseModel::default(),
            model_path: None,
            input_size: None,
            score_threshold: PoseModel::RtmoS.default_score_threshold(),
            keypoint_threshold: 0.3,
            nms_iou: 0.65,
            max_people: 8,
            provider: Provider::Auto,
            coreml: CoreMlSettings::default(),
            threads: 0,
            warm_up: true,
        }
    }
}

impl PoseConfig {
    /// The defaults for `model`.
    pub fn with_model(model: PoseModel) -> Self {
        Self { model, score_threshold: model.default_score_threshold(), ..Self::default() }
    }

    /// The model input size in use (width, height).
    pub fn input(&self) -> (u32, u32) {
        self.input_size.unwrap_or(self.model.native_input())
    }

    pub fn validate(&self) -> Result<(), PoseError> {
        let bad = |m: String| Err(PoseError::InvalidConfig(m));
        for (name, v) in [
            ("score_threshold", self.score_threshold),
            ("keypoint_threshold", self.keypoint_threshold),
            ("nms_iou", self.nms_iou),
        ] {
            if !(0.0..=1.0).contains(&v) {
                return bad(format!("{name} must be within 0..1, got {v}"));
            }
        }
        if self.max_people == 0 || self.max_people > 64 {
            return bad(format!("max_people must be within 1..64, got {}", self.max_people));
        }
        let (w, h) = self.input();
        if self.model.fixed_input() && (w, h) != self.model.native_input() {
            let (nw, nh) = self.model.native_input();
            return bad(format!("{} only runs at {nw}x{nh}, not {w}x{h}", self.model.name()));
        }
        if w == 0 || h == 0 || w % 32 != 0 || h % 32 != 0 || w > 2048 || h > 2048 {
            return bad(format!("input size must be multiples of 32 up to 2048, got {w}x{h}"));
        }
        if self.threads > 256 {
            return bad(format!("threads must be at most 256, got {}", self.threads));
        }
        Ok(())
    }
}

/// The folders searched for model files, in order:
/// 1. `$LUMENCAST_MODELS_DIR`;
/// 2. `<executable>/../Resources/models` (inside a macOS app bundle);
/// 3. `<repository>/models` (where `scripts/fetch-models.sh` puts them).
pub fn model_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::var_os(MODELS_DIR_ENV).filter(|d| !d.is_empty()) {
        dirs.push(PathBuf::from(dir));
    }
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        dirs.push(exe_dir.join("../Resources/models"));
    }
    dirs.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models"));
    dirs
}

/// The path of a model file, from the folders in [`model_search_dirs`].
pub fn find_model(file: &str) -> Result<PathBuf, PoseError> {
    let searched = model_search_dirs();
    searched.iter().map(|d| d.join(file)).find(|p| p.is_file()).map(|p| p.canonicalize().unwrap_or(p)).ok_or_else(
        || PoseError::ModelNotFound {
            file: file.to_string(),
            searched: searched.iter().map(|d| normalize(d)).collect(),
        },
    )
}

/// `a/b/../c` → `a/c`, for readable error messages (the folder may not exist).
fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir if out.file_name().is_some() => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid_and_bad_values_are_refused() {
        assert_eq!(PoseConfig::default().validate(), Ok(()));
        for m in PoseModel::ALL {
            assert_eq!(PoseConfig::with_model(m).validate(), Ok(()), "{m:?}");
        }
        let bad = [
            PoseConfig { score_threshold: 1.5, ..Default::default() },
            PoseConfig { max_people: 0, ..Default::default() },
            PoseConfig { input_size: Some((320, 320)), ..Default::default() },
            PoseConfig { model: PoseModel::MoveNetMultiPose, input_size: Some((250, 256)), ..Default::default() },
        ];
        for c in bad {
            assert!(matches!(c.validate(), Err(PoseError::InvalidConfig(_))), "{c:?}");
        }
        let movenet =
            PoseConfig { model: PoseModel::MoveNetMultiPose, input_size: Some((320, 192)), ..Default::default() };
        assert_eq!(movenet.validate(), Ok(()));
        assert_eq!(movenet.input(), (320, 192));
    }

    #[test]
    fn missing_model_is_an_error_naming_the_folders() {
        let err = find_model("no-such-model.onnx").unwrap_err();
        let PoseError::ModelNotFound { file, searched } = &err else { panic!("{err:?}") };
        assert_eq!(file, "no-such-model.onnx");
        assert!(searched.iter().any(|d| d.ends_with("models")));
        let text = err.to_string();
        assert!(text.contains("fetch-models.sh") && text.contains(MODELS_DIR_ENV), "{text}");
    }

    #[test]
    fn normalizes_parent_components() {
        assert_eq!(normalize(Path::new("/a/b/../c")), PathBuf::from("/a/c"));
        assert_eq!(normalize(Path::new("../x")), PathBuf::from("../x"));
    }
}
