//! Why a command did not succeed, in words, and what to do about it.

use crate::args::{Format, NAME};
use crate::source::{is_resume, quoted};
use resume_rs::{Code, UnknownAudience, closest};
use std::fmt;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// Why a command did not succeed.
#[derive(Debug)]
pub enum Failure {
    /// A resume does not compile. Already reported.
    Rejected,
    /// Some of several files could not be read. Already reported.
    Unread,
    /// No file was given and there is none here.
    NoSource,
    /// No file was given and there are several here.
    ManySources(Vec<PathBuf>),
    /// A file could not be read.
    Read {
        /// The file.
        path: PathBuf,
        /// The reason.
        error: io::Error,
    },
    /// A file could not be written.
    Write {
        /// The file.
        path: PathBuf,
        /// The reason.
        error: io::Error,
    },
    /// Standard output could not be written.
    Output(io::Error),
    /// `new` would replace a file.
    Exists(PathBuf),
    /// `build` would replace its own source.
    ReplacesSource(PathBuf),
    /// The output's name does not say what format it has.
    UnknownFormat(PathBuf),
    /// PDF was asked for and this build cannot make it.
    NoPdf,
    /// A PDF was about to be printed to a terminal.
    PdfToTerminal {
        /// The source.
        source: PathBuf,
    },
    /// The PDF could not be set.
    #[cfg(feature = "pdf")]
    Pdf(resume_rs::render::PdfError),
    /// There is no such audience.
    Audience(UnknownAudience),
    /// There is no such code.
    UnknownCode(String),
    /// There is no such subcommand to have a manual page.
    UnknownPage {
        /// What was asked for.
        name: String,
        /// What there is.
        known: Vec<String>,
    },
    /// `new --name` is blank.
    BlankName,
}

impl Failure {
    /// The exit code: 1 if a resume does not compile, 2 for anything else.
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::Rejected => 1,
            _ => 2,
        }
    }

    /// What to do about it.
    pub fn help(&self) -> Option<String> {
        match self {
            Self::NoSource => Some(format!("start one with `{NAME} new`, or name a file")),
            Self::ManySources(found) => Some(format!(
                "name one of them: {}",
                listed(found.iter().map(|path| quoted(path)))
            )),
            Self::Read { path, error } => read_help(path, error),
            Self::Write { path, error } => write_help(path, error),
            Self::Exists(_) => Some("choose another name, or use --force".to_owned()),
            Self::ReplacesSource(_) => Some("choose another name for --output".to_owned()),
            Self::UnknownFormat(_) => {
                let names = Format::available().map(|format| format.name().to_owned());
                Some(format!("add --to with one of: {}", listed(names)))
            }
            Self::NoPdf => Some("reinstall it without `--no-default-features`".to_owned()),
            Self::PdfToTerminal { source } => {
                let output = source.with_extension("pdf");
                let output = output
                    .file_name()
                    .map_or(Path::new("resume.pdf"), Path::new);
                Some(format!("write it to a file: -o {}", quoted(output)))
            }
            #[cfg(feature = "pdf")]
            Self::Pdf(_) => Some(
                "the fonts cover Latin, Greek and Cyrillic; other formats have no such limit"
                    .to_owned(),
            ),
            Self::Audience(unknown) if unknown.known.is_empty() => Some(format!(
                "limit a field to it with `pub({0})`, or an item with `#[cfg(audience = \"{0}\")]`",
                unknown.requested
            )),
            Self::Audience(unknown) => {
                let known = unknown.known.iter().map(String::as_str);
                closest(&unknown.requested, known).map(|near| format!("did you mean `{near}`?"))
            }
            Self::UnknownCode(name) => {
                let codes: Vec<String> = Code::ALL.iter().map(ToString::to_string).collect();
                Some(match closest(name, codes.iter().map(String::as_str)) {
                    Some(near) if !name.starts_with(|c: char| c.is_ascii_digit()) => {
                        format!("did you mean `{near}`? `{NAME} explain` lists them all")
                    }
                    _ => format!("`{NAME} explain` lists them all"),
                })
            }
            Self::UnknownPage { known, .. } => {
                Some(format!("the pages are: {}", listed(known.iter().cloned())))
            }
            Self::BlankName => Some("write --name \"Ferris Crabsworth\"".to_owned()),
            Self::Rejected | Self::Unread | Self::Output(_) => None,
        }
    }
}

fn read_help(path: &Path, error: &io::Error) -> Option<String> {
    match error.kind() {
        ErrorKind::NotFound => {
            let folder = path
                .parent()
                .filter(|folder| !folder.as_os_str().is_empty());
            let found = resumes_in(folder.unwrap_or(Path::new(".")));
            let wanted = path.to_string_lossy();
            let names: Vec<String> = found.iter().map(|path| quoted(path)).collect();
            Some(match closest(&wanted, names.iter().map(String::as_str)) {
                Some(near) => format!("did you mean {near}?"),
                None if names.is_empty() => format!("start one with `{NAME} new`"),
                None => format!("there is {}", listed(names.iter().cloned())),
            })
        }
        ErrorKind::IsADirectory => {
            let found = resumes_in(path);
            Some(match found.first() {
                Some(first) => format!("name a file in it, such as {}", quoted(first)),
                None => "name a file".to_owned(),
            })
        }
        ErrorKind::InvalidData => Some("a resume is UTF-8 text".to_owned()),
        _ => None,
    }
}

fn write_help(path: &Path, error: &io::Error) -> Option<String> {
    match error.kind() {
        ErrorKind::NotFound => path
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())
            .map(|folder| format!("create the folder first: mkdir -p {}", quoted(folder))),
        ErrorKind::IsADirectory => Some("add a file name to it".to_owned()),
        _ => None,
    }
}

/// The resumes in a folder, or none if it cannot be read.
fn resumes_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| is_resume(path))
        .map(|path| path.strip_prefix(".").map_or(path.clone(), Path::to_owned))
        .collect();
    found.sort();
    found
}

fn listed(items: impl Iterator<Item = String>) -> String {
    items.collect::<Vec<_>>().join(", ")
}

/// The reason, without the number that only a programmer wants.
fn reason(error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::NotFound => "it does not exist".to_owned(),
        ErrorKind::PermissionDenied => "you do not have permission".to_owned(),
        ErrorKind::IsADirectory => "it is a folder".to_owned(),
        ErrorKind::InvalidData => "it is not text".to_owned(),
        _ => {
            let text = error.to_string();
            text.split(" (os error")
                .next()
                .unwrap_or_default()
                .to_lowercase()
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
            Self::Unread => f.write_str("some files could not be read"),
            Self::NoSource => f.write_str("there is no .resume file here"),
            Self::ManySources(found) => write!(f, "there are {} .resume files here", found.len()),
            Self::Read { path, error } => {
                write!(f, "cannot read {}: {}", quoted(path), reason(error))
            }
            Self::Write { path, error } if error.kind() == ErrorKind::NotFound => {
                write!(
                    f,
                    "cannot write {}: its folder does not exist",
                    quoted(path)
                )
            }
            Self::Write { path, error } => {
                write!(f, "cannot write {}: {}", quoted(path), reason(error))
            }
            Self::Output(error) => write!(f, "cannot write the output: {}", reason(error)),
            Self::Exists(path) => write!(f, "{} already exists", quoted(path)),
            Self::ReplacesSource(path) => {
                write!(
                    f,
                    "{} is the resume itself, so it will not be replaced",
                    quoted(path)
                )
            }
            Self::UnknownFormat(path) => {
                write!(f, "cannot tell what format {} should have", quoted(path))
            }
            Self::NoPdf => write!(f, "this build of {NAME} cannot make PDFs"),
            Self::PdfToTerminal { .. } => f.write_str("a PDF cannot be shown in a terminal"),
            #[cfg(feature = "pdf")]
            Self::Pdf(error) => error.fmt(f),
            Self::Audience(error) => error.fmt(f),
            Self::UnknownCode(name) => write!(f, "there is no code or lint `{name}`"),
            Self::UnknownPage { name, .. } => write!(f, "there is no manual page for `{name}`"),
            Self::BlankName => f.write_str("the name is blank"),
        }
    }
}

impl std::error::Error for Failure {}
