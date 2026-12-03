//! PDF, through an embedded Typst compiler.

mod data;
mod world;

use crate::View;
use std::fmt;
use typst::diag::{EcoString, SourceDiagnostic, Warned};
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards};
use world::ResumeWorld;

/// Renders a tagged PDF that conforms to PDF/UA-1, the accessibility standard.
///
/// The same view always gives the same bytes. Only the fonts that ship with
/// Typst are used, and neither the clock nor the file system is read.
///
/// # Errors
///
/// [`PdfError`] if Typst cannot set the resume, for example because a name has
/// a character that none of its fonts has. The alternative is a blank where the
/// name should be.
pub fn pdf(view: View<'_>) -> Result<Vec<u8>, PdfError> {
    let world = ResumeWorld::new(&data::data(view).to_string())?;
    let Warned { output, warnings } = typst::compile::<PagedDocument>(&world);
    let document = output.map_err(PdfError::from_diagnostics)?;
    if !warnings.is_empty() {
        return Err(PdfError::from_diagnostics(warnings));
    }
    let standards = PdfStandards::new(&[PdfStandard::Ua_1])
        .map_err(|error| PdfError::new(error.message().clone()))?;
    let options = PdfOptions {
        standards,
        ..PdfOptions::default()
    };
    typst_pdf::pdf(&document, &options).map_err(PdfError::from_diagnostics)
}

/// Why a resume could not be set as a PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfError {
    messages: Vec<String>,
}

impl PdfError {
    fn new(message: impl Into<EcoString>) -> Self {
        Self {
            messages: vec![message.into().to_string()],
        }
    }

    fn from_diagnostics(diagnostics: impl IntoIterator<Item = SourceDiagnostic>) -> Self {
        Self {
            messages: diagnostics
                .into_iter()
                .map(|diagnostic| {
                    let hints = diagnostic.hints.iter().map(|hint| format!(" ({})", hint.v));
                    diagnostic.message.to_string() + &hints.collect::<String>()
                })
                .collect(),
        }
    }

    /// What Typst said.
    #[must_use]
    pub fn messages(&self) -> &[String] {
        &self.messages
    }
}

impl fmt::Display for PdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot make a PDF: {}", self.messages.join("; "))
    }
}

impl std::error::Error for PdfError {}
