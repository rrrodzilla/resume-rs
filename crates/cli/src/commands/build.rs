//! `resumec build`

use super::{check, pretty};
use crate::args::{BuildArgs, Format};
use crate::console::Console;
use crate::failure::Failure;
use crate::file;
use crate::source::{Source, is_standard, only_resume_here, quoted};
use resume_rs::{View, check_source, render};
use std::path::Path;

/// Renders a resume. Everything that can go wrong is found before writing.
pub fn run(args: &BuildArgs, console: &Console) -> Result<(), Failure> {
    let output = args.output.as_deref().filter(|path| !is_standard(path));
    let format = format(args.to, output)?;
    if !format.is_available() {
        return Err(Failure::NoPdf);
    }
    let path = match &args.file {
        Some(path) => path.clone(),
        None => only_resume_here(console)?,
    };
    if let Some(output) = output
        && !is_standard(&path)
        && file::same(output, &path)
    {
        return Err(Failure::ReplacesSource(output.to_owned()));
    }
    if format == Format::Pdf
        && output.is_none()
        && std::io::IsTerminal::is_terminal(&std::io::stdout())
    {
        return Err(Failure::PdfToTerminal { source: path });
    }

    let source = Source::read(&path, console)?;
    let outcome = check_source(&source.text);
    let name = source.name();
    check::diagnostics(&name, &source.text, &outcome.diagnostics, false, console);
    let Some(resume) = outcome.resume else {
        check::rejected(&name, &outcome.diagnostics, console);
        return Err(Failure::Rejected);
    };
    let view = match &args.audience {
        Some(audience) => resume.view_for(audience)?,
        None => resume.view(),
    };
    let rendered = rendered(view, format)?;
    let Some(output) = output else {
        return console.result(&rendered);
    };
    file::replace(output, &rendered)?;
    let size = file::size(rendered.len());
    console.status(
        "Wrote",
        &format!("{} ({}, {size})", quoted(output), format.title()),
    );
    Ok(())
}

/// What was asked for, or else what the output's name says, or else Markdown.
fn format(asked: Option<Format>, output: Option<&Path>) -> Result<Format, Failure> {
    let (None, Some(output)) = (asked, output) else {
        return Ok(asked.unwrap_or(Format::Markdown));
    };
    let extension = output.extension().unwrap_or_default().to_string_lossy();
    match Format::from_extension(&extension) {
        Some(format) => Ok(format),
        None => Err(Failure::UnknownFormat(output.to_owned())),
    }
}

fn rendered(view: View<'_>, format: Format) -> Result<Vec<u8>, Failure> {
    Ok(match format {
        Format::Markdown => render::markdown(view).into_bytes(),
        Format::Text => render::text(view).into_bytes(),
        Format::JsonResume => pretty(&render::json_resume(view)),
        #[cfg(feature = "pdf")]
        Format::Pdf => render::pdf(view)?,
        #[cfg(not(feature = "pdf"))]
        Format::Pdf => return Err(Failure::NoPdf),
    })
}
