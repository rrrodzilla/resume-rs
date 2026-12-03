use resume_rs::UnknownAudience;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

/// Why the command did not succeed.
#[derive(Debug)]
pub enum Failure {
    /// The resume does not compile. Already reported.
    Rejected,
    /// The source could not be read.
    Read {
        /// What was being read.
        path: PathBuf,
        /// What went wrong.
        error: io::Error,
    },
    /// The result could not be written.
    Output(io::Error),
    /// There is no such audience.
    Audience(UnknownAudience),
}

impl Failure {
    /// A failure to read `path`.
    pub fn read(path: &Path, error: io::Error) -> Self {
        Self::Read {
            path: path.to_owned(),
            error,
        }
    }
}

impl From<UnknownAudience> for Failure {
    fn from(error: UnknownAudience) -> Self {
        Self::Audience(error)
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rejected => f.write_str("the resume does not compile"),
            Self::Read { path, error } => write!(f, "cannot read {}: {error}", path.display()),
            Self::Output(error) => write!(f, "cannot write the output: {error}"),
            Self::Audience(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Failure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Rejected => None,
            Self::Read { error, .. } | Self::Output(error) => Some(error),
            Self::Audience(error) => Some(error),
        }
    }
}
