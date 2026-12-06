//! lumencast core: the project model, geometry maths and the text command language.
//!
//! This crate has no GPU or UI dependencies, so the editor, the CLI player and tests can all
//! share it.

pub mod align;
pub mod calib;
pub mod command;
mod command_cue;
pub mod command_events;
mod command_mask;
mod command_outline;
pub mod command_people;
mod command_scene;
mod command_soft;
mod command_source;
mod command_space;
pub mod cue;
pub mod cue_player;
pub mod draw_setup;
pub mod drawing;
pub mod effects;
pub mod error;
pub mod hand_tip;
pub mod homography;
pub mod light_model;
pub mod people;
pub mod people_events;
pub mod people_fusion;
pub mod people_hold;
pub mod people_mask;
pub mod people_mask_fx;
pub mod people_setup;
pub mod people_sim;
pub mod project;
pub mod projection_subtract;
#[cfg(test)]
pub(crate) mod projection_testkit;
pub mod sample;
pub mod scene;
pub mod shadow_outline;
pub mod shadow_outline_fx;
pub mod soft_edge;
pub mod source;
pub mod space;
pub mod surface;
pub mod tap;
pub mod touch_align;

pub use command::Command;
pub use command_cue::NEEDS_PLAYER;
pub use command_mask::mapping_note;
pub use cue::{Cue, CueList, Look};
pub use cue_player::{CuePlayer, Fired, Layer};
pub use error::CoreError;
pub use homography::Homography;
pub use people::PeopleFrame;
pub use project::{OutputTarget, Placement, Project, Projector, RoomConfig};
pub use scene::{QuickPlacement, SceneParam, ScenePreset, Viewer};
pub use soft_edge::{EdgeFade, FadeShape, FadeSides, SoftEdges};
pub use source::{React, ReactInput, ReactTarget, Source, SourceKind};
pub use surface::{clamp_point, MaskEdge, Pattern, Role, Shape, ShapeProblem, Surface};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_cue;
#[cfg(test)]
mod tests_people;
#[cfg(test)]
mod tests_scene;
#[cfg(test)]
mod tests_sources;
