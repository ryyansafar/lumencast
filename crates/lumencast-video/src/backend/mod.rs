//! Platform decoders behind two small traits, so the scheduling in `player` is the same
//! everywhere (and testable with a synthetic decoder).

use std::path::Path;

use crate::{VideoError, VideoInfo};

#[cfg(target_os = "macos")]
pub(crate) mod macos;
#[cfg(not(target_os = "macos"))]
mod stub;

#[cfg(target_os = "macos")]
pub(crate) use macos::{open, with_pool};
#[cfg(not(target_os = "macos"))]
pub(crate) use stub::{open, with_pool};

/// An opened file. Lives on the thread that opened it.
pub(crate) trait Media {
    fn info(&self) -> &VideoInfo;
    /// Starts decoding the frames on screen during clip time `[from, to)` (`None` = to the end),
    /// in presentation order. A frame that starts just before `from` may come first.
    fn read(&self, from: f64, to: Option<f64>) -> Result<Box<dyn Reader>, VideoError>;
}

pub(crate) trait Reader {
    /// Decodes the next frame and returns its start and duration in clip seconds (`None` at the
    /// end of the range).
    fn advance(&mut self) -> Result<Option<(f64, f64)>, VideoError>;
    /// Copies the frame `advance` just returned into `out` as tightly packed RGBA, turned the way
    /// it is shown; returns its size.
    fn pixels(&mut self, out: &mut Vec<u8>) -> Result<(u32, u32), VideoError>;
}

/// Opens `path` (cheap; used by players to reopen a file on their own thread).
pub(crate) type Opener = dyn Fn(&Path) -> Result<Box<dyn Media>, VideoError> + Send + Sync;
