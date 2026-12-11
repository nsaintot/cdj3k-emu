//! The error type for reading firmware images: kernels, FIT images and
//! initramfs archives.

use std::io;

#[derive(Debug)]
pub enum ExtractError {
    Io(io::Error),
    /// The image does not parse.
    Malformed(&'static str),
    Missing(String),
}

impl From<io::Error> for ExtractError {
    fn from(e: io::Error) -> Self {
        ExtractError::Io(e)
    }
}

impl std::fmt::Display for ExtractError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExtractError::Io(e) => write!(f, "I/O error: {e}"),
            ExtractError::Malformed(s) => write!(f, "{s}"),
            ExtractError::Missing(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for ExtractError {}
