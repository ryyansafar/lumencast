//! Windows and Linux: no decoder yet (an FFmpeg backend behind the `ffmpeg` feature is planned).

use std::path::Path;

use super::Media;
use crate::VideoError;

pub(crate) fn with_pool<T>(f: impl FnOnce() -> T) -> T {
    f()
}

pub(crate) fn open(_path: &Path) -> Result<Box<dyn Media>, VideoError> {
    Err(VideoError::Unsupported(format!(
        "video decoding is only implemented for macOS so far (this is {})",
        std::env::consts::OS
    )))
}
