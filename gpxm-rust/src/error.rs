use std::fmt;

#[derive(Debug)]
pub enum GpxmError {
    InvalidFormat(String),
    Compression(String),
    Io(String),
}

impl fmt::Display for GpxmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GpxmError::InvalidFormat(msg) => write!(f, "{}", msg),
            GpxmError::Compression(msg) => write!(f, "{}", msg),
            GpxmError::Io(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for GpxmError {}

pub type Result<T> = std::result::Result<T, GpxmError>;