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
    /// A PDF was about to be printed to a terminal.
    #[cfg(feature = "pdf")]
    BinaryToTerminal,
    /// The PDF could not be set.
    #[cfg(feature = "pdf")]
    Pdf(resume_rs::render::PdfError),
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

#[cfg(feature = "pdf")]
impl From<resume_rs::render::PdfError> for Failure {
    fn from(error: resume_rs::render::PdfError) -> Self {
        Self::Pdf(error)
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rejected => f.write_str("the resume does not compile"),
            Self::Read { path, error } => write!(f, "cannot read {}: {error}", path.display()),
            Self::Output(error) => write!(f, "cannot write the output: {error}"),
            #[cfg(feature = "pdf")]
            Self::BinaryToTerminal => {
                f.write_str("a PDF cannot be shown in a terminal; give a file with `-o`")
            }
            #[cfg(feature = "pdf")]
            Self::Pdf(error) => error.fmt(f),
            Self::Audience(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Failure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Rejected => None,
            #[cfg(feature = "pdf")]
            Self::BinaryToTerminal => None,
            #[cfg(feature = "pdf")]
            Self::Pdf(error) => Some(error),
            Self::Read { error, .. } | Self::Output(error) => Some(error),
            Self::Audience(error) => Some(error),
        }
    }
}
