//! What to run, at what size, and how to clean up its masks.

use std::path::{Path, PathBuf};

use lumencast_pose::{model_search_dirs, CoreMlSettings, Provider};
use serde::{Deserialize, Serialize};

use crate::SegError;

/// The person segmentation models this crate knows how to run (see `models/LICENSES.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SegModel {
    /// Robust Video Matting, MobileNetV3 (GPL-3.0): the default. A soft alpha matte with hair
    /// detail, temporally stable through its recurrent state; any input size (640x360 by
    /// default). fp16 on CoreML, fp32 on the CPU.
    #[default]
    Rvm,
    /// MediaPipe Selfie Segmentation, general model, 256x256 (Apache-2.0): tiny and fast on the
    /// CPU, blurrier edges, made for people within a few metres.
    MediaPipeSelfie,
    /// MediaPipe Selfie Segmentation, landscape model, 256x144 (Apache-2.0): the same for 16:9
    /// pictures, faster still, a coarser mask.
    MediaPipeLandscape,
    /// MODNet photographic portrait matting (Apache-2.0), 512x288 by default: the fallback. Made
    /// for portraits; slow (tens of ms on an M2) and misses parts of full bodies.
    Modnet,
}

impl SegModel {
    pub const ALL: [SegModel; 4] =
        [SegModel::Rvm, SegModel::MediaPipeSelfie, SegModel::MediaPipeLandscape, SegModel::Modnet];

    /// File name in the models folder (as written by `scripts/fetch-models.sh`). `half`: the
    /// fp16 variant, for accelerators (only RVM has one).
    pub const fn file_name(self, half: bool) -> &'static str {
        match self {
            SegModel::Rvm if half => "rvm-mobilenetv3-fp16.onnx",
            SegModel::Rvm => "rvm-mobilenetv3-fp32.onnx",
            SegModel::MediaPipeSelfie => "mediapipe-selfie-256.onnx",
            SegModel::MediaPipeLandscape => "mediapipe-selfie-landscape-144x256.onnx",
            SegModel::Modnet => "modnet-portrait.onnx",
        }
    }

    /// Model input (width, height) used when [`SegConfig::input_size`] is `None`.
    pub const fn native_input(self) -> (u32, u32) {
        match self {
            SegModel::Rvm => (640, 360),
            SegModel::MediaPipeSelfie => (256, 256),
            SegModel::MediaPipeLandscape => (256, 144),
            SegModel::Modnet => (512, 288),
        }
    }

    /// The model file has a fixed input size.
    pub const fn fixed_input(self) -> bool {
        matches!(self, SegModel::MediaPipeSelfie | SegModel::MediaPipeLandscape)
    }

    /// Input sizes must be multiples of this.
    pub const fn size_step(self) -> u32 {
        match self {
            SegModel::Modnet => 32,
            _ => 1,
        }
    }

    /// How pictures are fitted to the input when [`SegConfig::fit`] is `None`: MediaPipe
    /// stretches (as MediaPipe itself does; the models were trained that way), the others keep
    /// the aspect ratio.
    pub const fn default_fit(self) -> Fit {
        match self {
            SegModel::MediaPipeSelfie | SegModel::MediaPipeLandscape => Fit::Stretch,
            SegModel::Rvm | SegModel::Modnet => Fit::Letterbox,
        }
    }

    /// The model carries state from one frame to the next (reset it with
    /// [`crate::SegEngine::reset`] when the scene cuts).
    pub const fn is_recurrent(self) -> bool {
        matches!(self, SegModel::Rvm)
    }

    pub const fn name(self) -> &'static str {
        match self {
            SegModel::Rvm => "Robust Video Matting (MobileNetV3)",
            SegModel::MediaPipeSelfie => "MediaPipe Selfie Segmentation",
            SegModel::MediaPipeLandscape => "MediaPipe Selfie Segmentation (landscape)",
            SegModel::Modnet => "MODNet",
        }
    }

    /// Short name for command lines and logs.
    pub const fn id(self) -> &'static str {
        match self {
            SegModel::Rvm => "rvm",
            SegModel::MediaPipeSelfie => "selfie",
            SegModel::MediaPipeLandscape => "selfie-landscape",
            SegModel::Modnet => "modnet",
        }
    }

    pub fn from_id(id: &str) -> Option<SegModel> {
        SegModel::ALL.into_iter().find(|m| m.id() == id)
    }

    /// [`lumencast_pose::Provider::Auto`] runs the model on CoreML (macOS). The MediaPipe models
    /// are faster on the CPU (about 3 to 5 ms for a 720p picture on an M2) than through CoreML.
    pub const fn prefers_accelerator(self) -> bool {
        matches!(self, SegModel::Rvm | SegModel::Modnet)
    }

    /// Temporal smoothing that suits the model: RVM is already stable from frame to frame,
    /// the others flicker at the edges.
    pub const fn default_smoothing(self) -> f32 {
        match self {
            SegModel::Rvm => 0.3,
            _ => 0.6,
        }
    }
}

/// How a picture is fitted into the model input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Fit {
    /// Scaled to fill the input, aspect ratio not kept.
    Stretch,
    /// Scaled to fit keeping the aspect ratio, centred, black around it.
    #[default]
    Letterbox,
}

/// The size of [`crate::Mask`]s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OutputSize {
    /// The picture's area of the model input (letterbox padding cut off): the cheapest; let
    /// the GPU scale it.
    #[default]
    Model,
    /// The camera picture's size.
    Camera,
    /// A fixed size (width, height).
    Fixed(u32, u32),
}

/// How a mask is enlarged to [`OutputSize::Camera`] or [`OutputSize::Fixed`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Upsample {
    /// Bilinear: smooth edges, as sharp as the model's mask.
    #[default]
    Bilinear,
    /// A fast guided filter steered by the camera picture's brightness (only for
    /// [`OutputSize::Camera`]; others fall back to bilinear): edges snap to the picture's edges
    /// (hair, fingers). `radius` in model pixels (1..8), `eps` the edge sensitivity (smaller =
    /// follows the picture more; about 1e-4..1e-2). `radius: 1, eps: 0.01` works best on the
    /// test photo; larger radii blur the edge and carry background texture into it. Projected
    /// patterns on people are picture edges too, so keep it off when the projector lights the
    /// audience.
    Guided { radius: u32, eps: f32 },
}

/// Cleanup applied to each mask, cheap enough to change every frame
/// ([`crate::SegEngine::set_post`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PostConfig {
    /// Temporal smoothing 0..1 (0 = off). Each pixel moves towards the new alpha by
    /// `1 - smoothing` per frame when it barely changes, and at once when it changes by
    /// [`PostConfig::motion_threshold`] or more, so still edges stop flickering and moving
    /// limbs do not trail.
    pub smoothing: f32,
    /// Alpha change (0..1) at which smoothing stops.
    pub motion_threshold: f32,
    /// Background islands enclosed by a person and smaller than this fraction of the mask are
    /// filled (0 = off).
    pub fill_holes: f32,
    /// Person islands smaller than this fraction of the mask are removed (0 = off).
    pub min_area: f32,
    /// Flip the mask (and the motion field) left to right, as in a mirror.
    pub mirror: bool,
    pub output: OutputSize,
    pub upsample: Upsample,
    /// Feather the mask edge: a blur of this radius in output pixels (0 = off).
    pub feather: u32,
    /// Size of [`crate::MotionField`] (width, height).
    pub motion_size: (u32, u32),
}

impl Default for PostConfig {
    fn default() -> Self {
        Self {
            smoothing: SegModel::default().default_smoothing(),
            motion_threshold: 0.25,
            fill_holes: 0.002,
            min_area: 0.002,
            mirror: false,
            output: OutputSize::Model,
            upsample: Upsample::Bilinear,
            feather: 0,
            motion_size: (64, 36),
        }
    }
}

impl PostConfig {
    pub fn validate(&self) -> Result<(), SegError> {
        let bad = |m: String| Err(SegError::InvalidConfig(m));
        for (name, v) in [
            ("smoothing", self.smoothing),
            ("motion_threshold", self.motion_threshold),
            ("fill_holes", self.fill_holes),
            ("min_area", self.min_area),
        ] {
            if !(0.0..=1.0).contains(&v) {
                return bad(format!("{name} must be within 0..1, got {v}"));
            }
        }
        if self.motion_threshold <= 0.0 {
            return bad("motion_threshold must be above 0".into());
        }
        if let OutputSize::Fixed(w, h) = self.output {
            if w == 0 || h == 0 || w > 8192 || h > 8192 {
                return bad(format!("output size must be within 1..8192, got {w}x{h}"));
            }
        }
        if let Upsample::Guided { radius, eps } = self.upsample {
            if !(1..=8).contains(&radius) || !(eps > 0.0 && eps <= 1.0) {
                return bad(format!("guided upsampling needs radius 1..8 and eps 0..1, got {radius}, {eps}"));
            }
        }
        if self.feather > 64 {
            return bad(format!("feather must be at most 64, got {}", self.feather));
        }
        let (mw, mh) = self.motion_size;
        if mw == 0 || mh == 0 || mw > 1024 || mh > 1024 {
            return bad(format!("motion_size must be within 1..1024, got {mw}x{mh}"));
        }
        Ok(())
    }
}

/// Settings for a [`crate::SegEngine`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SegConfig {
    pub model: SegModel,
    /// Use this model file instead of looking for [`SegModel::file_name`].
    pub model_path: Option<PathBuf>,
    /// Model input (width, height); `None` = [`SegModel::native_input`]. RVM and MODNet take
    /// any size (MODNet: multiples of 32); match the camera's aspect ratio to avoid padding.
    pub input_size: Option<(u32, u32)>,
    /// Alpha (0..1) from which a pixel counts as person: for [`crate::Mask::coverage`], hole
    /// filling and small-island removal.
    pub threshold: f32,
    /// `None` = [`SegModel::default_fit`].
    pub fit: Option<Fit>,
    /// RVM only: the network runs at the input size times this and its refiner brings the
    /// matte back to the input size. `None` = so the longer side is about 320 pixels.
    pub downsample_ratio: Option<f32>,
    pub provider: Provider,
    pub coreml: CoreMlSettings,
    /// Threads ONNX Runtime may use inside one inference; 0 = its default (all cores).
    pub threads: usize,
    /// Run the model once on a blank picture while loading.
    pub warm_up: bool,
    pub post: PostConfig,
}

impl Default for SegConfig {
    fn default() -> Self {
        Self {
            model: SegModel::default(),
            model_path: None,
            input_size: None,
            threshold: 0.5,
            fit: None,
            downsample_ratio: None,
            provider: Provider::Auto,
            coreml: CoreMlSettings::default(),
            threads: 0,
            warm_up: true,
            post: PostConfig::default(),
        }
    }
}

impl SegConfig {
    /// The defaults for `model`.
    pub fn with_model(model: SegModel) -> Self {
        Self {
            model,
            post: PostConfig { smoothing: model.default_smoothing(), ..PostConfig::default() },
            ..Self::default()
        }
    }

    /// The model input size in use (width, height).
    pub fn input(&self) -> (u32, u32) {
        self.input_size.unwrap_or(self.model.native_input())
    }

    pub fn fit(&self) -> Fit {
        self.fit.unwrap_or(self.model.default_fit())
    }

    /// RVM's downsample ratio in use.
    pub fn ratio(&self) -> f32 {
        let (w, h) = self.input();
        self.downsample_ratio.unwrap_or_else(|| (320.0 / w.max(h) as f32).min(1.0))
    }

    pub fn validate(&self) -> Result<(), SegError> {
        let bad = |m: String| Err(SegError::InvalidConfig(m));
        if !(0.0..=1.0).contains(&self.threshold) || self.threshold == 0.0 {
            return bad(format!("threshold must be within 0..1 (above 0), got {}", self.threshold));
        }
        let (w, h) = self.input();
        if self.model.fixed_input() && (w, h) != self.model.native_input() {
            let (nw, nh) = self.model.native_input();
            return bad(format!("{} only runs at {nw}x{nh}, not {w}x{h}", self.model.name()));
        }
        let step = self.model.size_step();
        if w < 32 || h < 32 || w > 2048 || h > 2048 || w % step != 0 || h % step != 0 {
            return bad(format!("input size must be 32..2048 (multiples of {step}), got {w}x{h}"));
        }
        let r = self.ratio();
        if !(0.05..=1.0).contains(&r) || (w as f32 * r) < 32.0 || (h as f32 * r) < 32.0 {
            return bad(format!("downsample_ratio {r} is out of range for a {w}x{h} input"));
        }
        if self.threads > 256 {
            return bad(format!("threads must be at most 256, got {}", self.threads));
        }
        self.post.validate()
    }
}

/// The path of a model file, from the folders in [`lumencast_pose::model_search_dirs`].
pub fn find_model(file: &str) -> Result<PathBuf, SegError> {
    let searched = model_search_dirs();
    searched.iter().map(|d| d.join(file)).find(|p| p.is_file()).map(|p| p.canonicalize().unwrap_or(p)).ok_or_else(
        || SegError::ModelNotFound {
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
    fn defaults_are_valid_and_bad_values_are_refused() {
        assert_eq!(SegConfig::default().validate(), Ok(()));
        for m in SegModel::ALL {
            assert_eq!(SegConfig::with_model(m).validate(), Ok(()), "{m:?}");
            assert_eq!(SegModel::from_id(m.id()), Some(m));
        }
        let post = |p: PostConfig| SegConfig { post: p, ..Default::default() };
        let bad = [
            SegConfig { threshold: 0.0, ..Default::default() },
            SegConfig { model: SegModel::MediaPipeSelfie, input_size: Some((320, 320)), ..Default::default() },
            SegConfig { model: SegModel::Modnet, input_size: Some((500, 288)), ..Default::default() },
            SegConfig { input_size: Some((16, 16)), ..Default::default() },
            SegConfig { downsample_ratio: Some(0.01), ..Default::default() },
            post(PostConfig { smoothing: 1.5, ..Default::default() }),
            post(PostConfig { output: OutputSize::Fixed(0, 10), ..Default::default() }),
            post(PostConfig { upsample: Upsample::Guided { radius: 0, eps: 0.01 }, ..Default::default() }),
            post(PostConfig { motion_size: (0, 4), ..Default::default() }),
        ];
        for c in bad {
            assert!(matches!(c.validate(), Err(SegError::InvalidConfig(_))), "{c:?}");
        }
    }

    #[test]
    fn rvm_ratio_targets_about_320_pixels() {
        assert_eq!(SegConfig::default().ratio(), 0.5);
        let big = SegConfig { input_size: Some((1280, 720)), ..Default::default() };
        assert_eq!(big.ratio(), 0.25);
        let small = SegConfig { input_size: Some((256, 144)), ..Default::default() };
        assert_eq!(small.ratio(), 1.0);
        assert_eq!(SegModel::MediaPipeSelfie.default_fit(), Fit::Stretch);
    }

    #[test]
    fn missing_model_names_the_folders_and_the_script() {
        let err = find_model("no-such-model.onnx").unwrap_err();
        let SegError::ModelNotFound { file, searched } = &err else { panic!("{err:?}") };
        assert_eq!(file, "no-such-model.onnx");
        assert!(searched.iter().any(|d| d.ends_with("models")));
        assert!(err.to_string().contains("fetch-models.sh"), "{err}");
    }
}
