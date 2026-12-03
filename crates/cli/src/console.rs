//! Standard output is for results. Everything said to the person goes to
//! standard error, with color only where it helps and only where it works.

use crate::failure::Failure;
use anstream::{AutoStream, ColorChoice};
use anstyle::{AnsiColor, Style};
use clap::ValueEnum;
use resume_rs::{Diagnostic, Part, Severity, SourceRange, diagnostic_parts};
use std::ffi::OsString;
use std::io::{self, ErrorKind, IsTerminal as _, Write as _};

/// When to use color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ColorWhen {
    /// On a terminal that has it
    Auto,
    /// Always
    Always,
    /// Never
    Never,
}

/// What the environment says about color.
#[derive(Debug, Clone, Copy, Default)]
struct ColorHints {
    no_color: bool,
    force_color: bool,
    dumb: bool,
    terminal: bool,
}

impl ColorHints {
    fn from_environment(terminal: bool) -> Self {
        let value = |name| std::env::var_os(name).filter(|value| !value.is_empty());
        let forced = |name| value(name).is_some_and(|value| value != "0");
        Self {
            no_color: value("NO_COLOR").is_some(),
            force_color: forced("FORCE_COLOR") || forced("CLICOLOR_FORCE"),
            dumb: value("TERM").is_some_and(|term| term == "dumb"),
            terminal,
        }
    }
}

/// The color of help and of usage errors, which are printed before the command
/// line is understood, so this looks for the flags itself.
pub fn help_color(args: impl Iterator<Item = OsString>) -> clap::ColorChoice {
    let hints = ColorHints::from_environment(false);
    match asked_color(args) {
        ColorWhen::Always => clap::ColorChoice::Always,
        ColorWhen::Never => clap::ColorChoice::Never,
        ColorWhen::Auto if hints.no_color => clap::ColorChoice::Never,
        ColorWhen::Auto if hints.force_color => clap::ColorChoice::Always,
        ColorWhen::Auto => clap::ColorChoice::Auto,
    }
}

fn asked_color(args: impl Iterator<Item = OsString>) -> ColorWhen {
    let words: Vec<String> = args
        .map(|word| word.to_string_lossy().into_owned())
        .take_while(|word| word != "--")
        .collect();
    let next = words.iter().skip(1).map(String::as_str).chain([""]);
    words
        .iter()
        .zip(next)
        .find_map(|(word, next)| match word.as_str() {
            "--no-color" => Some(ColorWhen::Never),
            "--color" => ColorWhen::from_str(next, false).ok(),
            word => ColorWhen::from_str(word.strip_prefix("--color=")?, false).ok(),
        })
        .unwrap_or(ColorWhen::Auto)
}

/// Flags outrank the environment, and turning off outranks turning on.
fn uses_color(when: ColorWhen, hints: ColorHints) -> bool {
    match when {
        ColorWhen::Always => true,
        ColorWhen::Never => false,
        ColorWhen::Auto if hints.no_color => false,
        ColorWhen::Auto if hints.force_color => true,
        ColorWhen::Auto => hints.terminal && !hints.dumb,
    }
}

const BOLD: Style = Style::new().bold();
const BLUE: Style = AnsiColor::BrightBlue.on_default().bold();
const GREEN: Style = AnsiColor::Green.on_default().bold();
const RED: Style = AnsiColor::Red.on_default().bold();
const YELLOW: Style = AnsiColor::Yellow.on_default().bold();

/// Where output goes and how much of it there is.
pub struct Console {
    color: ColorChoice,
    quiet: bool,
    interactive: bool,
}

impl Console {
    /// A console for this process.
    pub fn from_environment(when: ColorWhen, quiet: bool) -> Self {
        let interactive = io::stderr().is_terminal();
        let hints = ColorHints::from_environment(interactive);
        let color = if uses_color(when, hints) {
            ColorChoice::AlwaysAnsi
        } else {
            ColorChoice::Never
        };
        Self {
            color,
            quiet,
            interactive,
        }
    }

    /// Writes a result to standard output. A reader that has seen enough, such
    /// as `head`, is not a failure.
    pub fn result(&self, bytes: &[u8]) -> Result<(), Failure> {
        let mut stdout = io::stdout().lock();
        match stdout.write_all(bytes).and_then(|()| stdout.flush()) {
            Err(error) if error.kind() != ErrorKind::BrokenPipe => Err(Failure::Output(error)),
            _ => Ok(()),
        }
    }

    /// Says what happened, unless quiet.
    pub fn status(&self, verb: &str, rest: &str) {
        if !self.quiet {
            self.say(&[(GREEN, verb), (Style::new(), " "), (Style::new(), rest)]);
        }
    }

    /// Says something worth knowing, unless quiet.
    pub fn note(&self, text: &str) {
        if !self.quiet {
            self.say(&[(Style::new(), text)]);
        }
    }

    /// Suggests what to do next, if someone is watching.
    pub fn next_step(&self, command: &str) {
        if self.interactive && !self.quiet {
            self.say(&[
                (BLUE, "Next:"),
                (Style::new(), " "),
                (Style::new(), command),
            ]);
        }
    }

    /// Says that something is wrong.
    pub fn error(&self, text: &str) {
        self.say(&[(RED, "error"), (BOLD, ": "), (BOLD, text)]);
    }

    /// Reports why the command did not succeed.
    pub fn failure(&self, failure: &Failure) {
        if matches!(failure, Failure::Rejected | Failure::Unread) {
            return;
        }
        self.error(&failure.to_string());
        if let Some(help) = failure.help() {
            self.say(&[
                (BLUE, "  help"),
                (Style::new(), ": "),
                (Style::new(), &help),
            ]);
        }
    }

    /// Reports a finding. Quiet leaves out the ones that do not matter.
    pub fn diagnostic(
        &self,
        path: &str,
        source: &str,
        finding: &Diagnostic<SourceRange>,
        matters: bool,
    ) {
        if self.quiet && !matters {
            return;
        }
        let severe = match finding.severity {
            Severity::Error => RED,
            Severity::Warning => YELLOW,
        };
        let parts = diagnostic_parts(path, source, finding);
        let styled: Vec<(Style, &str)> = parts
            .iter()
            .map(|(part, text)| {
                let style = match part {
                    Part::Severity | Part::Primary => severe,
                    Part::Message => BOLD,
                    Part::Gutter | Part::Secondary => BLUE,
                    Part::Plain => Style::new(),
                };
                (style, text.as_str())
            })
            .collect();
        self.say(&styled);
    }

    /// Writes one message. There is nowhere to report a failure to write to
    /// standard error, and the exit code still tells the story.
    fn say(&self, pieces: &[(Style, &str)]) {
        let mut line: String = pieces
            .iter()
            .map(|(style, text)| format!("{style}{text}{style:#}"))
            .collect();
        line.push('\n');
        let mut stderr = AutoStream::new(io::stderr().lock(), self.color);
        let _ = stderr.write_all(line.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_outrank_the_environment_and_off_outranks_on() {
        let terminal = ColorHints {
            terminal: true,
            ..ColorHints::default()
        };
        let piped = ColorHints::default();
        let off = ColorHints {
            no_color: true,
            force_color: true,
            ..terminal
        };
        let dumb = ColorHints {
            dumb: true,
            ..terminal
        };
        let forced = ColorHints {
            force_color: true,
            ..piped
        };
        assert!(uses_color(ColorWhen::Auto, terminal));
        assert!(!uses_color(ColorWhen::Auto, piped));
        assert!(!uses_color(ColorWhen::Auto, dumb));
        assert!(!uses_color(ColorWhen::Auto, off));
        assert!(uses_color(ColorWhen::Auto, forced));
        assert!(uses_color(ColorWhen::Always, off));
        assert!(!uses_color(ColorWhen::Never, forced));
    }

    #[test]
    fn color_flags_are_found_before_the_command_line_is_parsed() {
        let asked = |line: &str| asked_color(line.split(' ').map(OsString::from));
        assert_eq!(asked("check --no-color"), ColorWhen::Never);
        assert_eq!(asked("--color always check"), ColorWhen::Always);
        assert_eq!(asked("check --color=never"), ColorWhen::Never);
        assert_eq!(asked("check --color"), ColorWhen::Auto);
        assert_eq!(asked("check -- --no-color"), ColorWhen::Auto);
    }
}
