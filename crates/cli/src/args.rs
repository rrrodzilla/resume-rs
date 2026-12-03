//! The command line: every name, default and word of help.

use crate::console::ColorWhen;
use clap::builder::PossibleValue;
use clap::{Args, Parser, Subcommand, ValueEnum, ValueHint};
use clap_complete::Shell;
use std::path::PathBuf;

/// The command's name, as users type it.
pub const NAME: &str = env!("CARGO_BIN_NAME");

const TEMPLATE: &str = "\
{about-with-newline}
{usage-heading} {usage}

{before-help}{all-args}{after-help}";

#[cfg(feature = "pdf")]
const EXAMPLES: &str = "\u{1b}[1m\u{1b}[4mExamples:\u{1b}[0m
  resumec new --name \"Ferris Crabsworth\"
  resumec check
  resumec build -o ferris.pdf
  resumec explain R0499";
#[cfg(not(feature = "pdf"))]
const EXAMPLES: &str = "\u{1b}[1m\u{1b}[4mExamples:\u{1b}[0m
  resumec new --name \"Ferris Crabsworth\"
  resumec check
  resumec build -o ferris.md
  resumec explain R0499";

const CLOSING: &str = "Run 'resumec help <COMMAND>' for examples of each command.";

const LONG_CLOSING: &str = concat!(
    "\u{1b}[1m\u{1b}[4mExit codes:\u{1b}[0m
  0  it worked
  1  a resume does not compile
  2  anything else, such as a missing file or a misspelled option

\u{1b}[1m\u{1b}[4mEnvironment:\u{1b}[0m
  NO_COLOR     turn color off
  FORCE_COLOR  turn color on, even when output is not a terminal
  TERM=dumb    turn color off

\u{1b}[1m\u{1b}[4mLearn more:\u{1b}[0m
  Run 'resumec help <COMMAND>' for examples of each command.
  Language, code and issues: ",
    env!("CARGO_PKG_REPOSITORY")
);

const LONG_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    "\n",
    env!("CARGO_PKG_REPOSITORY"),
    "\nLicense: ",
    env!("CARGO_PKG_LICENSE")
);

/// The whole command line.
#[derive(Parser)]
#[command(
    name = NAME,
    about = "Compiler-enforced resumes. If yours contradicts itself, it does not compile.",
    version,
    long_version = LONG_VERSION,
    help_template = TEMPLATE,
    before_help = EXAMPLES,
    after_help = CLOSING,
    after_long_help = LONG_CLOSING,
    arg_required_else_help = true,
    max_term_width = 100
)]
pub struct Cli {
    /// What to do.
    #[command(subcommand)]
    pub command: Command,

    /// Print errors only
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// When to use color
    #[arg(long, global = true, value_name = "WHEN", value_enum, default_value_t = ColorWhen::Auto)]
    color: ColorWhen,

    /// Same as --color never
    #[arg(long, global = true, conflicts_with = "color")]
    no_color: bool,
}

impl Cli {
    /// When to use color, whichever way it was asked for.
    pub fn color(&self) -> ColorWhen {
        if self.no_color {
            ColorWhen::Never
        } else {
            self.color
        }
    }
}

/// The subcommands, in the order a newcomer needs them.
#[derive(Subcommand)]
pub enum Command {
    /// Start a resume from a template that compiles
    #[command(help_template = TEMPLATE, before_help = NEW_EXAMPLES)]
    New(NewArgs),
    /// Report every contradiction in a resume
    #[command(help_template = TEMPLATE, before_help = CHECK_EXAMPLES)]
    Check(CheckArgs),
    /// Render a resume, if it compiles
    #[command(help_template = TEMPLATE, before_help = BUILD_EXAMPLES)]
    Build(BuildArgs),
    /// Explain an error code or a lint
    #[command(help_template = TEMPLATE, before_help = EXPLAIN_EXAMPLES)]
    Explain(ExplainArgs),
    /// Print a completion script for your shell
    #[command(help_template = TEMPLATE, before_help = COMPLETIONS_EXAMPLES)]
    Completions(CompletionsArgs),
    /// Print a manual page
    #[command(help_template = TEMPLATE, before_help = MAN_EXAMPLES)]
    Man(ManArgs),
}

const NEW_EXAMPLES: &str = "\u{1b}[1m\u{1b}[4mExamples:\u{1b}[0m
  resumec new
  resumec new --name \"Ferris Crabsworth\"
  resumec new work.resume --name \"Ferris Crabsworth\"";

const CHECK_EXAMPLES: &str = "\u{1b}[1m\u{1b}[4mExamples:\u{1b}[0m
  resumec check
  resumec check ferris.resume --deny-warnings
  resumec check *.resume --json
  resumec check - < ferris.resume";

#[cfg(feature = "pdf")]
const BUILD_EXAMPLES: &str = "\u{1b}[1m\u{1b}[4mExamples:\u{1b}[0m
  resumec build
  resumec build -o ferris.pdf
  resumec build ferris.resume --to text --audience recruiter
  resumec build ferris.resume --to json-resume | jq .basics";
#[cfg(not(feature = "pdf"))]
const BUILD_EXAMPLES: &str = "\u{1b}[1m\u{1b}[4mExamples:\u{1b}[0m
  resumec build
  resumec build -o ferris.md
  resumec build ferris.resume --to text --audience recruiter
  resumec build ferris.resume --to json-resume | jq .basics";

const EXPLAIN_EXAMPLES: &str = "\u{1b}[1m\u{1b}[4mExamples:\u{1b}[0m
  resumec explain
  resumec explain R0499
  resumec explain dead_code";

const COMPLETIONS_EXAMPLES: &str = "\u{1b}[1m\u{1b}[4mExamples:\u{1b}[0m
  resumec completions bash > ~/.local/share/bash-completion/completions/resumec
  resumec completions fish > ~/.config/fish/completions/resumec.fish
  resumec completions zsh > ~/.zfunc/_resumec";

const MAN_EXAMPLES: &str = "\u{1b}[1m\u{1b}[4mExamples:\u{1b}[0m
  resumec man | man -l -
  resumec man build > ~/.local/share/man/man1/resumec-build.1";

/// Arguments of `new`.
#[derive(Args)]
pub struct NewArgs {
    /// The file to create, or '-' for standard output
    #[arg(default_value = "me.resume", value_hint = ValueHint::FilePath)]
    pub file: PathBuf,

    /// Whose resume it is
    #[arg(long, default_value = "Your Name")]
    pub name: String,

    /// Replace the file if it exists
    #[arg(short, long)]
    pub force: bool,
}

/// Arguments of `check`.
#[derive(Args)]
pub struct CheckArgs {
    /// Files to check, or '-' for standard input [default: the only .resume file here]
    #[arg(value_name = "FILE", value_hint = ValueHint::FilePath)]
    pub files: Vec<PathBuf>,

    /// Report as JSON on standard output
    #[arg(long)]
    pub json: bool,

    /// Fail on warnings too
    #[arg(long)]
    pub deny_warnings: bool,
}

/// Arguments of `build`.
#[derive(Args)]
pub struct BuildArgs {
    /// The file to render, or '-' for standard input [default: the only .resume file here]
    #[arg(value_hint = ValueHint::FilePath)]
    pub file: Option<PathBuf>,

    /// Output format [default: from the name of --output, or markdown]
    #[arg(short, long, value_name = "FORMAT", value_enum)]
    pub to: Option<Format>,

    /// Where to write, or '-' for standard output [default: -]
    #[arg(short, long, value_name = "FILE", value_hint = ValueHint::FilePath)]
    pub output: Option<PathBuf>,

    /// Whose version to render [default: only what is for everyone]
    #[arg(short, long)]
    pub audience: Option<String>,
}

/// Arguments of `explain`.
#[derive(Args)]
pub struct ExplainArgs {
    /// A code or a lint, such as R0499 or dead_code [default: list them all]
    pub code: Option<String>,

    /// Print JSON
    #[arg(long)]
    pub json: bool,
}

/// Arguments of `completions`.
#[derive(Args)]
pub struct CompletionsArgs {
    /// The shell
    pub shell: Shell,
}

/// Arguments of `man`.
#[derive(Args)]
pub struct ManArgs {
    /// A subcommand [default: the overview]
    pub command: Option<String>,
}

/// What a resume is rendered to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Markdown.
    Markdown,
    /// Plain text.
    Text,
    /// JSON Resume.
    JsonResume,
    /// PDF.
    Pdf,
}

impl Format {
    /// Every format, richest last.
    pub const ALL: &[Self] = &[Self::Markdown, Self::Text, Self::JsonResume, Self::Pdf];

    /// The formats that this build can make.
    pub fn available() -> impl DoubleEndedIterator<Item = Self> {
        Self::ALL
            .iter()
            .copied()
            .filter(|format| format.is_available())
    }

    /// Whether this build can make it.
    pub const fn is_available(self) -> bool {
        cfg!(feature = "pdf") || !matches!(self, Self::Pdf)
    }

    /// The name on the command line.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Markdown => "markdown",
            Self::Text => "text",
            Self::JsonResume => "json-resume",
            Self::Pdf => "pdf",
        }
    }

    /// The name in messages.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Markdown => "Markdown",
            Self::Text => "plain text",
            Self::JsonResume => "JSON Resume",
            Self::Pdf => "PDF",
        }
    }

    /// The usual file extension.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Text => "txt",
            Self::JsonResume => "json",
            Self::Pdf => "pdf",
        }
    }

    /// The format that files with this extension have.
    pub fn from_extension(extension: &str) -> Option<Self> {
        let lowercase = extension.to_ascii_lowercase();
        Self::ALL
            .iter()
            .copied()
            .find(|format| format.extension() == lowercase || format.name() == lowercase)
    }
}

impl ValueEnum for Format {
    fn value_variants<'a>() -> &'a [Self] {
        Self::ALL
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        let value = PossibleValue::new(self.name())
            .alias(self.extension())
            .hide(!self.is_available());
        Some(match self {
            Self::Markdown => value.help("Markdown"),
            Self::Text => value.help("plain text, for applicant tracking systems"),
            Self::JsonResume => value.help("JSON Resume, see https://jsonresume.org"),
            Self::Pdf => value.help("accessible PDF (PDF/UA-1)"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory as _;

    #[test]
    fn the_command_line_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn formats_come_from_extensions_in_any_case() {
        assert_eq!(Format::from_extension("MD"), Some(Format::Markdown));
        assert_eq!(Format::from_extension("markdown"), Some(Format::Markdown));
        assert_eq!(Format::from_extension("json"), Some(Format::JsonResume));
        assert_eq!(Format::from_extension("docx"), None);
        assert_eq!(Format::from_extension("pdf"), Some(Format::Pdf));
    }
}
