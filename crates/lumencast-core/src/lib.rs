//! lumencast core: the project model, geometry maths and the text command language.
//!
//! This crate has no GPU or UI dependencies, so the editor, the CLI player and tests can all
//! share it.

pub mod command;
mod command_people;
mod command_scene;
mod command_source;
pub mod effects;
pub mod error;
pub mod homography;
pub mod people;
pub mod people_setup;
pub mod project;
pub mod sample;
pub mod scene;
pub mod source;
pub mod space;
pub mod surface;

pub use command::Command;
pub use error::CoreError;
pub use homography::Homography;
pub use project::{OutputTarget, Placement, Project, Projector, RoomConfig};
pub use scene::{QuickPlacement, SceneParam, ScenePreset, Viewer};
pub use people::PeopleFrame;
pub use source::{React, ReactInput, ReactTarget, Source, SourceKind};
pub use surface::{clamp_point, Pattern, Role, Shape, Surface};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_people;
#[cfg(test)]
mod tests_scene;
#[cfg(test)]
mod tests_sources;
