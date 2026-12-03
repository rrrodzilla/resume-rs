//! Finding and reading resumes.

use crate::console::Console;
use crate::failure::Failure;
use std::io::{self, IsTerminal as _, Read as _};
use std::path::{Path, PathBuf};

/// A resume's text and what to call it.
pub struct Source {
    /// Where it came from. `-` is standard input.
    pub path: PathBuf,
    /// What it says.
    pub text: String,
}

impl Source {
    /// Reads a resume.
    pub fn read(path: &Path, console: &Console) -> Result<Self, Failure> {
        let text = if is_standard(path) {
            if io::stdin().is_terminal() {
                console.note("Reading from the terminal. Press Ctrl-D to finish, Ctrl-C to stop.");
            }
            let mut text = String::new();
            io::stdin().read_to_string(&mut text).map(|_| text)
        } else {
            std::fs::read_to_string(path)
        };
        match text {
            Ok(text) => Ok(Self {
                path: path.to_owned(),
                text,
            }),
            Err(error) => Err(Failure::Read {
                path: path.to_owned(),
                error,
            }),
        }
    }

    /// Its name in messages.
    pub fn name(&self) -> String {
        self.path.display().to_string()
    }
}

/// Whether a path means standard input or output.
pub fn is_standard(path: &Path) -> bool {
    path == Path::new("-")
}

/// Whether a file is a resume, going by its name.
pub fn is_resume(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "resume")
}

/// The file to use when none was named. Says which it chose.
pub fn only_resume_here(console: &Console) -> Result<PathBuf, Failure> {
    let entries = std::fs::read_dir(".").map_err(|error| Failure::Read {
        path: PathBuf::from("."),
        error,
    })?;
    let files = entries
        .filter_map(Result::ok)
        .map(|entry| PathBuf::from(entry.file_name()))
        .filter(|path| is_resume(path));
    let chosen = only(files.collect())?;
    console.status("Using", &quoted(&chosen));
    Ok(chosen)
}

fn only(mut files: Vec<PathBuf>) -> Result<PathBuf, Failure> {
    files.sort();
    match files.len() {
        0 => Err(Failure::NoSource),
        1 => files.pop().ok_or(Failure::NoSource),
        _ => Err(Failure::ManySources(files)),
    }
}

/// A path that can be pasted into a shell.
pub fn quoted(path: &Path) -> String {
    let text = path.display().to_string();
    let plain = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '/' | '~' | '+');
    if !text.is_empty() && text.chars().all(plain) {
        text
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_candidate_is_a_choice() {
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect();
        assert!(matches!(only(paths(&["a.resume"])), Ok(path) if path == Path::new("a.resume")));
        assert!(matches!(only(paths(&[])), Err(Failure::NoSource)));
        let many = only(paths(&["b.resume", "a.resume"]));
        assert!(
            matches!(many, Err(Failure::ManySources(found)) if found == paths(&["a.resume", "b.resume"]))
        );
    }

    #[test]
    fn paths_are_quoted_only_if_a_shell_needs_it() {
        assert_eq!(quoted(Path::new("a/b-c.resume")), "a/b-c.resume");
        assert_eq!(quoted(Path::new("my file")), "'my file'");
        assert_eq!(quoted(Path::new("it's")), "'it'\\''s'");
        assert_eq!(quoted(Path::new("")), "''");
    }
}
