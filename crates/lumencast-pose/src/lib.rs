//! lumencast pose: people as 2D body keypoints in camera pictures, with stable ids per camera.
//!
//! - [`PoseEngine`] runs a multi-person pose model (RTMO-s by default, see [`PoseModel`]) with
//!   ONNX Runtime: CoreML on macOS, the CPU elsewhere (DirectML / CUDA behind features). Feed it
//!   tightly packed RGBA8 pictures of any size; it letterboxes them to the model input, and
//!   returns [`PersonPose`]s with COCO-17 [`Keypoint`]s normalized 0..1 in the picture.
//! - [`PoseTracker`] gives the people stable ids across frames and smooths their keypoints.
//! - [`PoseWorker`] runs both on a thread of its own per camera and never blocks the caller.
//! - [`PersonPose::head_point`], [`PersonPose::feet_point`] and [`PersonPose::hands`] give the
//!   points the room model triangulates.
//! - [`PoseResult::to_protocol_json`] writes the sensor protocol's `pose` message.
//!
//! The models are not in git: `scripts/fetch-models.sh` downloads them into `models/`. They are
//! found through `$LUMENCAST_MODELS_DIR`, then `<exe>/../Resources/models` (macOS app bundle),
//! then `<repository>/models` (see [`model_search_dirs`]). A missing model is a
//! [`PoseError::ModelNotFound`], never a panic.
//!
//! Coordinates are normalized 0..1 in the picture as the camera sees it: x right, y down, not
//! mirrored.

mod config;
mod decode;
mod engine;
mod error;
mod filter;
mod letterbox;
mod pose;
mod protocol;
mod split;
mod tracker;
mod worker;

pub use config::{
    find_model, model_search_dirs, CoreMlFormat, CoreMlSettings, CoreMlUnits, PoseConfig, PoseModel, Provider,
    MODELS_DIR_ENV,
};
pub use engine::{environment as ort_environment, ActiveProvider, PoseEngine, Timings};
pub use error::PoseError;
pub use filter::OneEuro;
pub use glam::Vec2;
pub use letterbox::Letterbox;
pub use pose::{Joint, Keypoint, PersonPose, Rect, Side, COCO17_NAMES, COCO17_SKELETON, KEYPOINTS};
pub use protocol::{pose_message, LAYOUT_COCO17};
pub use tracker::{PoseTracker, TrackedPose, TrackerConfig};
pub use worker::{PoseFrame, PoseResult, PoseWorker, WorkerStatus};
