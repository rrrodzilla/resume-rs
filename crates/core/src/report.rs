//! Diagnostics as text, in the style of rustc.

use crate::diagnostic::{Diagnostic, SourceRange};
use std::fmt::Write as _;

/// Formats a diagnostic with the source lines it points at.
#[must_use]
pub fn render_diagnostic(path: &str, source: &str, finding: &Diagnostic<SourceRange>) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let widest = finding
        .related
        .iter()
        .map(|label| label.span.line)
        .chain([finding.span.line])
        .max()
        .unwrap_or(1);
    let gutter = " ".repeat(widest.to_string().len());
    let mut out = format!(
        "{}[{}]: {}\n",
        finding.severity, finding.code, finding.message
    );
    // Writing to a `String` cannot fail.
    let _ = writeln!(
        out,
        "{gutter}--> {path}:{}:{}",
        finding.span.line, finding.span.column
    );
    let _ = writeln!(out, "{gutter} |");

    let mut marks: Vec<(SourceRange, char, &str)> = finding
        .related
        .iter()
        .map(|label| (label.span, '-', label.message.as_str()))
        .collect();
    marks.push((
        finding.span,
        '^',
        finding.label.as_deref().unwrap_or_default(),
    ));
    marks.sort_by_key(|(span, ..)| *span);
    let mut previous: Option<usize> = None;
    for (span, mark, text) in marks {
        if previous != Some(span.line) {
            if previous.is_some_and(|line| line + 1 < span.line) {
                out.push_str("...\n");
            }
            let line = lines
                .get(span.line.saturating_sub(1))
                .copied()
                .unwrap_or_default();
            let _ = writeln!(out, "{:>width$} | {line}", span.line, width = gutter.len());
        }
        previous = Some(span.line);
        out.push_str(&underline(&gutter, &lines, span, mark, text));
    }

    for note in &finding.notes {
        let _ = writeln!(out, "{gutter} = note: {note}");
    }
    if let Some(help) = &finding.help {
        let _ = writeln!(out, "{gutter} = help: {help}");
    }
    out
}

fn underline(gutter: &str, lines: &[&str], span: SourceRange, mark: char, text: &str) -> String {
    let line = lines
        .get(span.line.saturating_sub(1))
        .copied()
        .unwrap_or_default();
    let start = span.column.saturating_sub(1);
    let end = if span.end_line == span.line {
        span.end_column.saturating_sub(1)
    } else {
        line.chars().count()
    };
    let indent: String = line
        .chars()
        .take(start)
        .map(|c| if c == '\t' { '\t' } else { ' ' })
        .collect();
    let marks = mark.to_string().repeat(end.saturating_sub(start).max(1));
    format!("{gutter} | {indent}{marks} {text}")
        .trim_end()
        .to_owned()
        + "\n"
}
