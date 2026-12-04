//! lumencast seg: per-pixel person masks (body, hair, hands) from camera pictures, for
//! silhouette effects.
//!
//! - [`SegEngine`] runs a person segmentation / matting model with ONNX Runtime (Robust Video
//!   Matting by default, see [`SegModel`]): CoreML on macOS, the CPU elsewhere. Feed it tightly
//!   packed RGBA8 pictures of any size; it returns a soft [`Mask`] (alpha 0..255) that covers the
//!   whole picture, at the model's resolution or the camera's ([`OutputSize`]).
//! - Post-processing ([`PostConfig`]): small islands removed, enclosed holes filled, motion-aware
//!   temporal smoothing, optional guided or bilinear upsampling, feathering and mirroring.
//! - [`SegEngine::motion`] gives a coarse [`MotionField`] of how the mask changed since the last
//!   frame, for effects that react to movement.
//! - [`SegWorker`] runs an engine on a thread of its own per camera and never blocks the caller.
//!   It takes the same frames as `lumencast_pose::PoseWorker` ([`SegFrame`]), so one camera can
//!   feed both.
//!
//! The models are not in git: `scripts/fetch-models.sh seg` downloads them into `models/`. They
//! are found like the pose models (`$LUMENCAST_MODELS_DIR`, the app bundle, `<repository>/models`).
//! A missing model is a [`SegError::ModelNotFound`], never a panic. Both crates share one ONNX
//! Runtime environment (`lumencast_pose::ort_environment`), as ONNX Runtime allows only one per
//! process.
//!
//! Masks are as the camera sees the scene (x right, y down) unless [`PostConfig::mirror`] is set.

mod config;
mod engine;
mod error;
mod mask;
mod onnx;
mod post;
mod resize;
mod session;
mod worker;

pub use config::{find_model, Fit, OutputSize, PostConfig, SegConfig, SegModel, Upsample};
pub use engine::{SegEngine, SegTimings};
pub use error::SegError;
pub use lumencast_pose::{ActiveProvider, CoreMlFormat, CoreMlSettings, CoreMlUnits, Provider};
pub use mask::{Mask, MotionField};
pub use resize::Placement;
pub use worker::{SegFrame, SegResult, SegWorker, WorkerStatus};
