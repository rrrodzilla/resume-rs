//! Diagnostics: what they say, and where.

use crate::lint::Lint;
use proc_macro2::{Span, TokenStream, TokenTree};
use std::fmt;

/// A permanent diagnostic code. The catalog is section 8 of the spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Code {
    /// Inclusive period is empty.
    R0030,
    /// Required field is missing.
    R0063,
    /// Field given twice.
    R0124,
    /// Win has no metric and is not `unsafe`.
    R0133,
    /// `present` without `as_of`.
    R0282,
    /// Wrong type, or a claim exceeds its evidence.
    R0308,
    /// Month is after `as_of`.
    R0381,
    /// Unknown role kind.
    R0412,
    /// Skill is not declared.
    R0425,
    /// Name defined twice.
    R0428,
    /// Two `&mut` roles of one kind overlap.
    R0499,
    /// `&mut` and `&` roles of one kind overlap.
    R0502,
    /// Block has no such field.
    R0560,
    /// Exclusive period is empty.
    R0579,
    /// `FullTime` borrowed as `&`.
    R0596,
    /// Skill proved before it existed.
    R0597,
    /// Text is not Rust tokens.
    R1000,
    /// Unexpected token.
    R1001,
    /// Unknown item.
    R1002,
    /// Unknown or misplaced attribute.
    R1003,
    /// Not a month.
    R1004,
    /// Literal has a suffix or is out of range.
    R1005,
    /// Unknown lint.
    R1006,
    /// String is empty.
    R1007,
    /// `gap` without its `expect` attribute.
    R1010,
    /// A lint, identified by name.
    Lint(Lint),
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lint(lint) => f.write_str(lint.name()),
            numbered => write!(f, "{numbered:?}"),
        }
    }
}

/// How bad a diagnostic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// The resume compiles.
    Warning,
    /// The resume does not compile.
    Error,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Warning => "warning",
            Self::Error => "error",
        })
    }
}

/// The first and last tokens of a piece of source.
///
/// Two ends are kept because stable Rust cannot join spans inside a proc macro,
/// but it does underline from one token's span to another's.
#[derive(Debug, Clone, Copy)]
pub struct TokenSpan {
    /// Span of the first token.
    pub start: Span,
    /// Span of the last token.
    pub end: Span,
}

impl TokenSpan {
    /// The span of a single token.
    #[must_use]
    pub const fn at(span: Span) -> Self {
        Self {
            start: span,
            end: span,
        }
    }

    /// From the start of `self` to the end of `other`.
    #[must_use]
    pub const fn to(self, other: Self) -> Self {
        Self {
            start: self.start,
            end: other.end,
        }
    }

    /// The span covering `tokens`, or `fallback` if there are none.
    #[must_use]
    pub fn of(tokens: TokenStream, fallback: Span) -> Self {
        let spans: Vec<Span> = tokens
            .into_iter()
            .map(|token: TokenTree| token.span())
            .collect();
        match (spans.first(), spans.last()) {
            (Some(start), Some(end)) => Self {
                start: *start,
                end: *end,
            },
            _ => Self::at(fallback),
        }
    }

    /// Lines and columns.
    #[must_use]
    pub fn range(self) -> SourceRange {
        let (start, end) = (self.start.start(), self.end.end());
        SourceRange {
            line: start.line,
            column: start.column + 1,
            end_line: end.line,
            end_column: end.column + 1,
        }
    }
}

/// Where a piece of source is. Lines and columns count from 1, columns count
/// characters, and the end is exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceRange {
    /// First line.
    pub line: usize,
    /// First column.
    pub column: usize,
    /// Last line.
    pub end_line: usize,
    /// Column after the last character.
    pub end_column: usize,
}

/// A secondary location and what it has to do with the problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label<S> {
    /// Where.
    pub span: S,
    /// What.
    pub message: String,
}

/// One finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic<S> {
    /// The permanent code.
    pub code: Code,
    /// How bad it is.
    pub severity: Severity,
    /// Where it is.
    pub span: S,
    /// What is wrong, in one line.
    pub message: String,
    /// Short text for the underline.
    pub label: Option<String>,
    /// Other places involved.
    pub related: Vec<Label<S>>,
    /// Background.
    pub notes: Vec<String>,
    /// What to do about it.
    pub help: Option<String>,
}

impl<S> Diagnostic<S> {
    /// An error.
    #[must_use]
    pub fn error(code: Code, span: S, message: impl Into<String>) -> Self {
        Self {
            code,
            severity: Severity::Error,
            span,
            message: message.into(),
            label: None,
            related: Vec::new(),
            notes: Vec::new(),
            help: None,
        }
    }

    /// A lint warning.
    #[must_use]
    pub fn lint(lint: Lint, span: S, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            ..Self::error(Code::Lint(lint), span, message)
        }
    }

    /// Adds text for the underline.
    #[must_use]
    pub fn with_label(self, label: impl Into<String>) -> Self {
        Self {
            label: Some(label.into()),
            ..self
        }
    }

    /// Adds another place.
    #[must_use]
    pub fn with_related(mut self, span: S, message: impl Into<String>) -> Self {
        self.related.push(Label {
            span,
            message: message.into(),
        });
        self
    }

    /// Adds background.
    #[must_use]
    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    /// Adds advice.
    #[must_use]
    pub fn with_help(self, help: impl Into<String>) -> Self {
        Self {
            help: Some(help.into()),
            ..self
        }
    }

    /// Converts every span.
    #[must_use]
    pub fn map_span<T>(self, convert: impl Fn(S) -> T) -> Diagnostic<T> {
        Diagnostic {
            code: self.code,
            severity: self.severity,
            span: convert(self.span),
            message: self.message,
            label: self.label,
            related: self
                .related
                .into_iter()
                .map(|label| Label {
                    span: convert(label.span),
                    message: label.message,
                })
                .collect(),
            notes: self.notes,
            help: self.help,
        }
    }

    /// Whether this stops the resume from compiling.
    #[must_use]
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}
