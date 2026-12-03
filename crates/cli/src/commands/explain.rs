//! `resumec explain`

use super::pretty;
use crate::args::{ExplainArgs, NAME};
use crate::console::Console;
use crate::failure::Failure;
use resume_rs::{Code, Severity};
use serde_json::{Value, json};

/// Explains one code, or lists them all.
pub fn run(args: &ExplainArgs, console: &Console) -> Result<(), Failure> {
    let Some(name) = &args.code else {
        if args.json {
            return console.result(&pretty(&json!(Code::ALL.map(json_code))));
        }
        console.result(list().as_bytes())?;
        console.next_step(&format!("{NAME} explain {}", Code::R0499));
        return Ok(());
    };
    let code = Code::from_name(name).ok_or_else(|| Failure::UnknownCode(name.clone()))?;
    if args.json {
        return console.result(&pretty(&json_code(code)));
    }
    let severity = severity(code);
    console.result(format!("{severity}[{code}]: {}", code.explanation()).as_bytes())
}

/// One line per code, easy to `grep`.
fn list() -> String {
    let width = Code::ALL
        .iter()
        .map(|code| code.to_string().len())
        .max()
        .unwrap_or(0);
    Code::ALL
        .iter()
        .map(|code| format!("{:width$}  {}\n", code.to_string(), code.summary()))
        .collect()
}

const fn severity(code: Code) -> Severity {
    match code {
        Code::Lint(_) => Severity::Warning,
        _ => Severity::Error,
    }
}

fn json_code(code: Code) -> Value {
    json!({
        "code": code.to_string(),
        "severity": severity(code).to_string(),
        "summary": code.summary(),
        "explanation": code.explanation(),
    })
}
