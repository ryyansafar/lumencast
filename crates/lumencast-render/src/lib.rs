//! lumencast renderer: wgpu passes shared by the editor and the CLI player. No UI code here.

pub mod blit;
pub mod bvh;
pub mod compositor;
pub mod crossfade;
pub mod displays;
mod edge_fade;
pub mod engine;
pub mod geometry;
pub mod gpu;
mod guide_pass;
mod guide_shapes;
pub mod guides;
pub mod mask_edge;
pub mod media;
pub mod people_draw;
pub mod people_fx;
pub mod people_mask;
pub mod playground;
mod ply;
pub mod projector_model;
pub mod raycast;
pub mod scan;
pub mod scan_fixture;
mod scan_gpu;
pub mod scene;
pub mod shadow_outline;
pub mod snapshot;
pub mod soft_edge;
pub mod trompe;
pub mod video;

pub use crossfade::{crossfades, Crossfade, Crossfades};
pub use engine::Engine;
pub use gpu::{RenderTarget, COLOR_FORMAT};
pub use media::{ImageStatus, LiveInputs, VideoFrame};
pub use video::VideoStatus;
pub use wgpu;
