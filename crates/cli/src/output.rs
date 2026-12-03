//! Reports as text and as JSON.

use resume_rs::{Diagnostic, Outcome, SourceRange, ValidatedResume, render_diagnostic};
use serde_json::{Value, json};

/// Every diagnostic, then a one-line verdict.
pub fn human_report(
    path: &str,
    source: &str,
    diagnostics: &[Diagnostic<SourceRange>],
    resume: Option<&ValidatedResume>,
) -> String {
    let findings: String = diagnostics
        .iter()
        .map(|finding| render_diagnostic(path, source, finding) + "\n")
        .collect();
    format!("{findings}{}\n", verdict(path, diagnostics, resume))
}

fn verdict(
    path: &str,
    diagnostics: &[Diagnostic<SourceRange>],
    resume: Option<&ValidatedResume>,
) -> String {
    let errors = diagnostics
        .iter()
        .filter(|finding| finding.is_error())
        .count();
    let warnings = diagnostics.len() - errors;
    let warned = if warnings == 0 {
        String::new()
    } else {
        format!("; {}", plural(warnings, "warning"))
    };
    match resume {
        None => format!(
            "error: could not compile `{path}` due to {}{warned}",
            plural(errors, "previous error")
        ),
        Some(resume) => {
            let unsafe_wins = match unsafe_wins(resume) {
                0 => String::new(),
                count => format!("; {}", plural(count, "unsafe win")),
            };
            format!("Finished `{path}`: no contradictions{warned}{unsafe_wins}")
        }
    }
}

/// The most unsafe wins that any one reader sees.
fn unsafe_wins(resume: &ValidatedResume) -> usize {
    let tailored = resume
        .audiences()
        .filter_map(|audience| resume.view_for(audience).ok());
    std::iter::once(resume.view())
        .chain(tailored)
        .map(|view| {
            let wins = view.resume().roles.iter().flat_map(|role| &role.wins);
            wins.filter(|win| win.is_unsafe).count()
        })
        .max()
        .unwrap_or(0)
}

fn plural(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

/// A report for tools. Diagnostics have the same content as the human report.
pub fn json_report(path: &str, outcome: &Outcome<SourceRange>) -> Value {
    json!({
        "file": path,
        "compiles": outcome.resume.is_some(),
        "unsafe_wins": outcome.resume.as_ref().map(unsafe_wins),
        "diagnostics": outcome.diagnostics.iter().map(diagnostic).collect::<Vec<_>>(),
    })
}

fn diagnostic(finding: &Diagnostic<SourceRange>) -> Value {
    json!({
        "code": finding.code.to_string(),
        "severity": finding.severity.to_string(),
        "message": finding.message,
        "span": range(finding.span),
        "label": finding.label,
        "related": finding
            .related
            .iter()
            .map(|label| json!({ "span": range(label.span), "message": label.message }))
            .collect::<Vec<_>>(),
        "notes": finding.notes,
        "help": finding.help,
    })
}

fn range(span: SourceRange) -> Value {
    json!({
        "line": span.line,
        "column": span.column,
        "end_line": span.end_line,
        "end_column": span.end_column,
    })
}

/// Indented JSON with a final newline.
pub fn pretty(value: &Value) -> String {
    format!("{value:#}\n")
}
