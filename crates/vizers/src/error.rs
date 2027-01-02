use std::fmt;

/// What can go wrong: a wrong argument, something that vizers lacks, or a file that can't be written.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// An argument that makes no sense, in words for the user.
    Value(String),
    /// Something that matplotlib has and vizers does not.
    Lacking(String),
    /// A font that is not on this computer.
    NoFont(String),
    Io(std::io::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    pub(crate) fn value(message: impl Into<String>) -> Self {
        Self::Value(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(message) | Self::Lacking(message) | Self::NoFont(message) => {
                f.write_str(message)
            }
            Self::Io(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
