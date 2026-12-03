//! Diagnostics as text, in the style of rustc.

use crate::diagnostic::{Diagnostic, SourceRange};

/// What a piece of a formatted diagnostic is, for a host that has colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// `error[R0499]`
    Severity,
    /// The message.
    Message,
    /// Line numbers, bars and arrows.
    Gutter,
    /// The main underline and its text.
    Primary,
    /// Another underline and its text.
    Secondary,
    /// Everything else.
    Plain,
}

/// Formats a diagnostic with the source lines it points at.
#[must_use]
pub fn render_diagnostic(path: &str, source: &str, finding: &Diagnostic<SourceRange>) -> String {
    diagnostic_parts(path, source, finding)
        .into_iter()
        .map(|(_, text)| text)
        .collect()
}

/// The pieces of [`render_diagnostic`], which is all of them joined.
#[must_use]
pub fn diagnostic_parts(
    path: &str,
    source: &str,
    finding: &Diagnostic<SourceRange>,
) -> Vec<(Part, String)> {
    let lines: Vec<&str> = source.lines().collect();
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
    let widest = marks.iter().map(|(span, ..)| span.line).max().unwrap_or(1);
    let width = widest.to_string().len();
    let gutter = " ".repeat(width);

    let mut out = vec![
        (
            Part::Severity,
            format!("{}[{}]", finding.severity, finding.code),
        ),
        (Part::Message, format!(": {}\n", finding.message)),
        (Part::Gutter, format!("{gutter}-->")),
        (
            Part::Plain,
            format!(" {path}:{}:{}\n", finding.span.line, finding.span.column),
        ),
        (Part::Gutter, format!("{gutter} |\n")),
    ];
    let mut previous: Option<usize> = None;
    for (span, mark, text) in marks {
        if previous != Some(span.line) {
            if previous.is_some_and(|line| line + 1 < span.line) {
                out.push((Part::Gutter, "...\n".to_owned()));
            }
            let line = line_at(&lines, span);
            out.push((Part::Gutter, format!("{:>width$} |", span.line)));
            out.push((Part::Plain, format!(" {line}\n")));
        }
        previous = Some(span.line);
        let (indent, marks) = underline(&lines, span, mark);
        let part = if mark == '^' {
            Part::Primary
        } else {
            Part::Secondary
        };
        out.push((Part::Gutter, format!("{gutter} |")));
        out.push((Part::Plain, format!(" {indent}")));
        out.push((part, format!("{marks} {text}").trim_end().to_owned()));
        out.push((Part::Plain, "\n".to_owned()));
    }
    let notes = finding.notes.iter().map(|note| ("note", note));
    let help = finding.help.iter().map(|help| ("help", help));
    for (kind, text) in notes.chain(help) {
        out.push((Part::Gutter, format!("{gutter} =")));
        out.push((Part::Message, format!(" {kind}")));
        out.push((Part::Plain, format!(": {text}\n")));
    }
    out
}

fn line_at<'a>(lines: &[&'a str], span: SourceRange) -> &'a str {
    lines
        .get(span.line.saturating_sub(1))
        .copied()
        .unwrap_or_default()
}

/// The blank space before an underline, and the underline.
fn underline(lines: &[&str], span: SourceRange, mark: char) -> (String, String) {
    let line = line_at(lines, span);
    let start = span.column.saturating_sub(1);
    let end = if span.end_line == span.line {
        span.end_column.saturating_sub(1)
    } else {
        line.chars().count()
    };
    let indent = line
        .chars()
        .take(start)
        .map(|c| if c == '\t' { '\t' } else { ' ' })
        .collect();
    (
        indent,
        mark.to_string().repeat(end.saturating_sub(start).max(1)),
    )
}
