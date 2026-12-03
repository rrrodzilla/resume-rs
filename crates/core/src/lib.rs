//! Parser, checker and data model for the resume language.
//!
//! The language is specified in `docs/spec.md`. The entry points are
//! [`check_tokens`], used by the `resume!` macro, and [`check_source`], used for
//! text. Both are pure.

mod check;
pub mod diagnostic;
mod evidence;
pub mod lint;
pub mod model;
mod parse;
mod report;
mod suggest;
pub mod syntax;
pub mod time;

pub use check::{Outcome, check_source, check_tokens};
pub use diagnostic::{Code, Diagnostic, Label, Severity, SourceRange, TokenSpan};
pub use lint::Lint;
pub use model::{UnknownAudience, ValidatedResume, View};
pub use report::{Part, diagnostic_parts, render_diagnostic};
pub use suggest::closest;
