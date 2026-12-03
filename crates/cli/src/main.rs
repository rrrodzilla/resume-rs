//! The `resume` command: check `.resume` files and render them.

mod failure;
mod output;

use clap::{Args, Parser, Subcommand, ValueEnum};
use failure::Failure;
use resume_rs::{Diagnostic, SourceRange, ValidatedResume, check_source};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Compiler-enforced resumes.
#[derive(Parser)]
#[command(name = "resume", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Report every contradiction in a resume.
    Check(CheckArgs),
    /// Render a resume, if it compiles.
    Build(BuildArgs),
}

#[derive(Args)]
struct CheckArgs {
    /// The `.resume` file, or `-` for standard input.
    file: PathBuf,
    /// How to report diagnostics.
    #[arg(long, value_enum, default_value_t = Report::Human)]
    format: Report,
    /// Fail on warnings too.
    #[arg(long)]
    deny_warnings: bool,
}

#[derive(Args)]
struct BuildArgs {
    /// The `.resume` file, or `-` for standard input.
    file: PathBuf,
    /// The output format.
    #[arg(long, value_enum, default_value_t = Format::Markdown)]
    to: Format,
    /// Whose version to render. Without this, only what is for everyone.
    #[arg(long)]
    audience: Option<String>,
    /// Where to write. Without this, standard output.
    #[arg(short, long)]
    output: Option<PathBuf>,
}

/// How diagnostics are reported.
#[derive(Clone, Copy, ValueEnum)]
enum Report {
    /// In the style of rustc, on standard error.
    Human,
    /// One JSON document, on standard output.
    Json,
}

/// What a resume is rendered to.
#[derive(Clone, Copy, ValueEnum)]
enum Format {
    /// Markdown.
    Markdown,
    /// Plain text for applicant tracking systems.
    Text,
    /// JSON Resume.
    Json,
    /// Accessible PDF (PDF/UA-1).
    #[cfg(feature = "pdf")]
    Pdf,
}

fn main() -> ExitCode {
    let outcome = match Cli::parse().command {
        Command::Check(args) => check(&args),
        Command::Build(args) => build(&args),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Rejected) => ExitCode::from(1),
        Err(failure) => {
            eprintln!("error: {failure}");
            ExitCode::from(2)
        }
    }
}

fn check(args: &CheckArgs) -> Result<(), Failure> {
    let source = read(&args.file)?;
    let outcome = check_source(&source);
    let path = args.file.display().to_string();
    match args.format {
        Report::Human => report(
            &path,
            &source,
            &outcome.diagnostics,
            outcome.resume.as_ref(),
        )?,
        Report::Json => {
            let document = output::json_report(&path, &outcome);
            write(None, output::pretty(&document).as_bytes())?;
        }
    }
    let warned = args.deny_warnings && !outcome.diagnostics.is_empty();
    if outcome.resume.is_none() || warned {
        Err(Failure::Rejected)
    } else {
        Ok(())
    }
}

fn build(args: &BuildArgs) -> Result<(), Failure> {
    let source = read(&args.file)?;
    let outcome = check_source(&source);
    let path = args.file.display().to_string();
    if !outcome.diagnostics.is_empty() {
        report(
            &path,
            &source,
            &outcome.diagnostics,
            outcome.resume.as_ref(),
        )?;
    }
    let Some(resume) = outcome.resume else {
        return Err(Failure::Rejected);
    };
    let view = match &args.audience {
        Some(audience) => resume.view_for(audience)?,
        None => resume.view(),
    };
    let rendered = match args.to {
        Format::Markdown => resume_rs::render::markdown(view).into_bytes(),
        Format::Text => resume_rs::render::text(view).into_bytes(),
        Format::Json => output::pretty(&resume_rs::render::json_resume(view)).into_bytes(),
        #[cfg(feature = "pdf")]
        Format::Pdf => {
            if args.output.is_none() && std::io::IsTerminal::is_terminal(&std::io::stdout()) {
                return Err(Failure::BinaryToTerminal);
            }
            resume_rs::render::pdf(view)?
        }
    };
    write(args.output.as_deref(), &rendered)
}

fn report(
    path: &str,
    source: &str,
    diagnostics: &[Diagnostic<SourceRange>],
    resume: Option<&ValidatedResume>,
) -> Result<(), Failure> {
    let text = output::human_report(path, source, diagnostics, resume);
    std::io::stderr()
        .write_all(text.as_bytes())
        .map_err(Failure::Output)
}

fn read(path: &Path) -> Result<String, Failure> {
    if path == Path::new("-") {
        let mut source = String::new();
        return match std::io::stdin().read_to_string(&mut source) {
            Ok(_) => Ok(source),
            Err(error) => Err(Failure::read(path, error)),
        };
    }
    std::fs::read_to_string(path).map_err(|error| Failure::read(path, error))
}

fn write(path: Option<&Path>, bytes: &[u8]) -> Result<(), Failure> {
    match path {
        Some(path) => std::fs::write(path, bytes),
        None => std::io::stdout().write_all(bytes),
    }
    .map_err(Failure::Output)
}
