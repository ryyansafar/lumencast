//! lumencast renderer: wgpu passes shared by the editor and the CLI player. No UI code here.

pub mod blit;
pub mod bvh;
pub mod compositor;
pub mod displays;
pub mod engine;
pub mod geometry;
pub mod gpu;
mod guide_pass;
mod guide_shapes;
pub mod guides;
pub mod media;
pub mod playground;
mod ply;
pub mod projector_model;
pub mod raycast;
pub mod scan;
pub mod scan_fixture;
mod scan_gpu;
pub mod scene;
pub mod snapshot;
pub mod trompe;

pub use engine::Engine;
pub use gpu::{RenderTarget, COLOR_FORMAT};
pub use media::{ImageStatus, LiveInputs, VideoFrame};
pub use wgpu;
