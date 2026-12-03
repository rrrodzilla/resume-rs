//! `resumec check`

use super::{plural, pretty};
use crate::args::{CheckArgs, Format, NAME};
use crate::console::Console;
use crate::failure::Failure;
use crate::source::{Source, is_standard, only_resume_here, quoted};
use resume_rs::{Code, Diagnostic, Outcome, SourceRange, ValidatedResume, check_source};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The version of the JSON report. Fields may be added within a version.
const REPORT_VERSION: u32 = 1;

/// A file that was checked, or could not be.
struct Checked {
    path: PathBuf,
    result: Result<(Source, Outcome<SourceRange>), Failure>,
}

impl Checked {
    fn new(path: &Path, console: &Console) -> Self {
        let result = Source::read(path, console).map(|source| {
            let outcome = check_source(&source.text);
            (source, outcome)
        });
        Self {
            path: path.to_owned(),
            result,
        }
    }

    fn compiles(&self) -> bool {
        matches!(&self.result, Ok((_, outcome)) if outcome.resume.is_some())
    }

    fn passes(&self, deny_warnings: bool) -> bool {
        match &self.result {
            Ok((_, outcome)) => {
                outcome.resume.is_some() && !(deny_warnings && !outcome.diagnostics.is_empty())
            }
            Err(_) => false,
        }
    }
}

/// Checks every file, even after one fails.
pub fn run(args: &CheckArgs, console: &Console) -> Result<(), Failure> {
    let paths = if args.files.is_empty() {
        vec![only_resume_here(console)?]
    } else {
        args.files.clone()
    };
    let mut checked = Vec::new();
    for path in &paths {
        let file = Checked::new(path, console);
        if !args.json {
            report(&file, args.deny_warnings, console);
        }
        checked.push(file);
    }
    if args.json {
        console.result(&pretty(&json_report(&checked, args.deny_warnings)))?;
    } else {
        summarize(&checked, args.deny_warnings, console);
    }
    if checked.iter().all(|file| file.passes(args.deny_warnings)) {
        return Ok(());
    }
    // What could not be read outranks what does not compile.
    match checked.into_iter().find_map(|file| file.result.err()) {
        Some(unreadable) if paths.len() == 1 || args.json => Err(unreadable),
        Some(_) => Err(Failure::Unread),
        None => Err(Failure::Rejected),
    }
}

// ---- for people ----

fn report(file: &Checked, deny_warnings: bool, console: &Console) {
    let Ok((source, outcome)) = &file.result else {
        return;
    };
    let name = source.name();
    diagnostics(
        &name,
        &source.text,
        &outcome.diagnostics,
        deny_warnings,
        console,
    );
    let warnings = outcome
        .diagnostics
        .iter()
        .filter(|finding| !finding.is_error())
        .count();
    match &outcome.resume {
        None => rejected(&name, &outcome.diagnostics, console),
        Some(_) if deny_warnings && warnings > 0 => console.error(&format!(
            "`{name}` compiles, but --deny-warnings does not allow its {}",
            plural(warnings, "warning")
        )),
        Some(resume) => console.status("Finished", &verdict(&name, warnings, resume)),
    }
}

/// Reports every finding. Quiet leaves out warnings, unless they are denied.
pub fn diagnostics(
    name: &str,
    source: &str,
    findings: &[Diagnostic<SourceRange>],
    deny_warnings: bool,
    console: &Console,
) {
    for finding in findings {
        let matters = deny_warnings || finding.is_error();
        console.diagnostic(name, source, finding, matters);
    }
}

/// Says that a resume does not compile and where to read more. The verdict goes
/// last, where people look.
pub fn rejected(name: &str, findings: &[Diagnostic<SourceRange>], console: &Console) {
    let errors: Vec<Code> = findings
        .iter()
        .filter(|finding| finding.is_error())
        .map(|finding| finding.code)
        .collect();
    if let Some(first) = errors.first() {
        console.note(&format!(
            "For more information about an error, try `{NAME} explain {first}`."
        ));
    }
    let warnings = findings.len() - errors.len();
    let warned = if warnings == 0 {
        String::new()
    } else {
        format!("; {}", plural(warnings, "warning"))
    };
    console.error(&format!(
        "could not compile `{name}` due to {}{warned}",
        plural(errors.len(), "previous error")
    ));
}

fn verdict(name: &str, warnings: usize, resume: &ValidatedResume) -> String {
    let counts = [(warnings, "warning"), (unsafe_wins(resume), "unsafe win")];
    let counts: String = counts
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, noun)| format!("; {}", plural(count, noun)))
        .collect();
    let audiences: Vec<&str> = resume.audiences().collect();
    let audiences = if audiences.is_empty() {
        String::new()
    } else {
        format!("; audiences: {}", audiences.join(", "))
    };
    format!("`{name}`: no contradictions{counts}{audiences}")
}

fn summarize(checked: &[Checked], deny_warnings: bool, console: &Console) {
    if let [only] = checked {
        if only.passes(deny_warnings) && !is_standard(&only.path) {
            console.next_step(&build_command(&only.path));
        }
        return;
    }
    for file in checked {
        if let Err(failure) = &file.result {
            console.failure(failure);
        }
    }
    let compiling = checked.iter().filter(|file| file.compiles()).count();
    console.note(&format!(
        "{compiling} of {} compile",
        plural(checked.len(), "resume")
    ));
}

/// The command that renders a resume in the richest format there is.
fn build_command(path: &Path) -> String {
    let extension = Format::available()
        .next_back()
        .map_or("md", Format::extension);
    let output = path.with_extension(extension);
    let output = output.file_name().map(Path::new).unwrap_or(&output);
    format!("{NAME} build {} -o {}", quoted(path), quoted(output))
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

// ---- for programs ----

fn json_report(checked: &[Checked], deny_warnings: bool) -> Value {
    let passes = |file: &Checked| file.passes(deny_warnings);
    let files = checked.iter().map(|file| json_file(file, passes(file)));
    json!({
        "version": REPORT_VERSION,
        "passes": checked.iter().all(passes),
        "compiles": checked.iter().all(Checked::compiles),
        "files": files.collect::<Vec<_>>(),
    })
}

fn json_file(file: &Checked, passes: bool) -> Value {
    let name = file.path.display().to_string();
    match &file.result {
        Ok((_, outcome)) => json!({
            "file": name,
            "passes": passes,
            "compiles": outcome.resume.is_some(),
            "error": null,
            "audiences": outcome
                .resume
                .as_ref()
                .map(|resume| resume.audiences().collect::<Vec<_>>()),
            "unsafe_wins": outcome.resume.as_ref().map(unsafe_wins),
            "diagnostics": outcome.diagnostics.iter().map(json_diagnostic).collect::<Vec<_>>(),
        }),
        Err(failure) => json!({
            "file": name,
            "passes": passes,
            "compiles": false,
            "error": failure.to_string(),
            "audiences": null,
            "unsafe_wins": null,
            "diagnostics": [],
        }),
    }
}

fn json_diagnostic(finding: &Diagnostic<SourceRange>) -> Value {
    json!({
        "code": finding.code.to_string(),
        "severity": finding.severity.to_string(),
        "message": finding.message,
        "span": json_range(finding.span),
        "label": finding.label,
        "related": finding
            .related
            .iter()
            .map(|label| json!({ "span": json_range(label.span), "message": label.message }))
            .collect::<Vec<_>>(),
        "notes": finding.notes,
        "help": finding.help,
    })
}

fn json_range(span: SourceRange) -> Value {
    json!({
        "line": span.line,
        "column": span.column,
        "end_line": span.end_line,
        "end_column": span.end_column,
    })
}
