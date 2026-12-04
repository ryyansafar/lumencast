use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum CoreError {
    /// The project or a command argument is not valid.
    Invalid(String),
    /// The file could not be parsed.
    Format(String),
    /// Reading or writing a file failed: (path, reason).
    Io(String, String),
    /// A command referred to a surface that does not exist.
    NoSurface(u32),
    /// A command referred to a projector that does not exist.
    NoProjector(u32),
    /// A text command could not be understood.
    Parse(String),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::Invalid(m) => write!(f, "invalid: {m}"),
            CoreError::Format(m) => write!(f, "could not read project: {m}"),
            CoreError::Io(path, m) => write!(f, "{path}: {m}"),
            CoreError::NoSurface(id) => write!(f, "there is no surface {id}"),
            CoreError::NoProjector(id) => write!(f, "there is no projector {id}"),
            CoreError::Parse(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for CoreError {}
