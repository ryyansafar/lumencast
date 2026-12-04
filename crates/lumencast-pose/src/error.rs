use std::fmt;
use std::path::PathBuf;

/// Everything that can go wrong in this crate. Nothing here panics on bad input or a missing
/// model; it returns one of these.
#[derive(Clone, Debug, PartialEq)]
pub enum PoseError {
    /// The model file is not in any of the places searched.
    ModelNotFound { file: String, searched: Vec<PathBuf> },
    /// A [`crate::PoseConfig`] or [`crate::TrackerConfig`] value is out of range.
    InvalidConfig(String),
    /// The picture handed to [`crate::PoseEngine::detect`] does not match its size.
    InvalidFrame(String),
    /// ONNX Runtime failed to load, to load the model, or to run it.
    Runtime(String),
    /// The model ran but its outputs are not what this crate expects for the model kind.
    UnexpectedOutput(String),
}

impl fmt::Display for PoseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PoseError::ModelNotFound { file, searched } => {
                write!(f, "pose model '{file}' not found (looked in ")?;
                for (i, dir) in searched.iter().enumerate() {
                    write!(f, "{}{}", if i > 0 { ", " } else { "" }, dir.display())?;
                }
                write!(f, "); run scripts/fetch-models.sh or set {}", crate::MODELS_DIR_ENV)
            }
            PoseError::InvalidConfig(m) => write!(f, "invalid pose setting: {m}"),
            PoseError::InvalidFrame(m) => write!(f, "invalid picture: {m}"),
            PoseError::Runtime(m) => write!(f, "ONNX Runtime: {m}"),
            PoseError::UnexpectedOutput(m) => write!(f, "unexpected model output: {m}"),
        }
    }
}

impl std::error::Error for PoseError {}

impl<R> From<ort::Error<R>> for PoseError {
    fn from(e: ort::Error<R>) -> Self {
        PoseError::Runtime(e.to_string())
    }
}
