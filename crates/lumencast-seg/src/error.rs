use std::fmt;
use std::path::PathBuf;

/// Everything that can go wrong in this crate. Nothing here panics on bad input or a missing
/// model; it returns one of these.
#[derive(Clone, Debug, PartialEq)]
pub enum SegError {
    /// The model file is not in any of the places searched.
    ModelNotFound { file: String, searched: Vec<PathBuf> },
    /// A [`crate::SegConfig`] value is out of range.
    InvalidConfig(String),
    /// The picture handed to [`crate::SegEngine::segment`] does not match its size.
    InvalidFrame(String),
    /// ONNX Runtime failed to load, to load the model, or to run it.
    Runtime(String),
    /// The model ran (or was read) but is not what this crate expects for the model kind.
    UnexpectedOutput(String),
}

impl fmt::Display for SegError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SegError::ModelNotFound { file, searched } => {
                write!(f, "segmentation model '{file}' not found (looked in ")?;
                for (i, dir) in searched.iter().enumerate() {
                    write!(f, "{}{}", if i > 0 { ", " } else { "" }, dir.display())?;
                }
                write!(f, "); run scripts/fetch-models.sh seg or set {}", lumencast_pose::MODELS_DIR_ENV)
            }
            SegError::InvalidConfig(m) => write!(f, "invalid segmentation setting: {m}"),
            SegError::InvalidFrame(m) => write!(f, "invalid picture: {m}"),
            SegError::Runtime(m) => write!(f, "ONNX Runtime: {m}"),
            SegError::UnexpectedOutput(m) => write!(f, "unexpected segmentation model: {m}"),
        }
    }
}

impl std::error::Error for SegError {}

impl<R> From<ort::Error<R>> for SegError {
    fn from(e: ort::Error<R>) -> Self {
        SegError::Runtime(e.to_string())
    }
}

impl From<lumencast_pose::PoseError> for SegError {
    fn from(e: lumencast_pose::PoseError) -> Self {
        SegError::Runtime(e.to_string())
    }
}
