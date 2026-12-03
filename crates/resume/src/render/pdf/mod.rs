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
    let document = document(view)?;
    let standards = PdfStandards::new(&[PdfStandard::Ua_1])
        .map_err(|error| PdfError::new(error.message().clone()))?;
    let options = PdfOptions {
        standards,
        ..PdfOptions::default()
    };
    typst_pdf::pdf(&document, &options).map_err(PdfError::from_diagnostics)
}

/// How many documents ago a cached layout may last have been used. Without
/// eviction, a program that renders many resumes would keep them all in memory.
const CACHE_AGE: usize = 10;

fn document(view: View<'_>) -> Result<PagedDocument, PdfError> {
    let world = ResumeWorld::new(&data::data(view).to_string())?;
    let Warned { output, warnings } = typst::compile::<PagedDocument>(&world);
    typst::comemo::evict(CACHE_AGE);
    let document = output.map_err(PdfError::from_diagnostics)?;
    if warnings.is_empty() {
        Ok(document)
    } else {
        Err(PdfError::from_diagnostics(warnings))
    }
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
                .map(|diagnostic| diagnostic.message.to_string())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check_source;
    use typst::layout::{Frame, FrameItem};

    /// The words of a frame in reading order, without spaces.
    fn words(frame: &Frame) -> String {
        frame
            .items()
            .map(|(_, item)| match item {
                FrameItem::Group(group) => words(&group.frame),
                FrameItem::Text(text) => str::replace(&text.text, char::is_whitespace, ""),
                _ => String::new(),
            })
            .collect()
    }

    #[test]
    fn the_page_says_everything_in_order() {
        let source = include_str!("../../../../../examples/ferris.resume");
        let resume = check_source(source).resume.expect("the example compiles");
        let view = resume.view_for("federal").expect("the example mentions it");
        let document = document(view).expect("Typst accepts it");
        let page: String = document
            .pages()
            .iter()
            .map(|page| words(&page.frame))
            .collect();
        let mut rest = page.as_str();
        for expected in [
            "Ferris Crabsworth",
            "Systems engineer, sideways thinker",
            "Tide Pool, CA",
            "ferris@example.com",
            "GitHub",
            "Clearance: Public Trust",
            "I make fast things correct",
            "Skills",
            "Rust (8 years), Tokio (5 years), C++ (4 years)",
            "Experience",
            "Staff Engineer, Acme",
            "Aug 2021 to Present, Remote",
            "Ingest and storage for the events platform.",
            "Cut p99 latency by 40%. Rewrote the ingest pipeline.",
            "Transformed engineering culture",
            "Technical Advisor, Initech",
            "Jan 2022 to Jun 2023, advisory",
            "Sep 2020 to Aug 2021: Parental leave",
            "Software Engineer, Hooli",
            "Education",
            "Reef State University",
            "B.S., Computer Science, Sep 2012 to Jun 2016",
            "Certifications",
            "Certified Kubernetes Administrator, CNCF, Apr 2023",
        ] {
            let found = rest.split_once(&expected.replace(' ', ""));
            assert!(found.is_some(), "{expected:?} is not in {rest:?}");
            rest = found.map_or("", |(_, after)| after);
        }
        assert!(!page.contains("555"), "the phone is for recruiters");
    }
}
