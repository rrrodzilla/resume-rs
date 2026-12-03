//! The command as a user runs it.

use std::process::{Command, Output};

const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");

fn resume(args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_resume"))
        .args(args)
        .current_dir(EXAMPLES)
        .output()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn check_accepts_a_consistent_resume() {
    let output = resume(&["check", "ferris.resume", "--deny-warnings"]).expect("it runs");
    assert_eq!(output.status.code(), Some(0));
    assert!(text(&output.stderr).contains("no contradictions; 1 unsafe win"));
}

#[test]
fn check_rejects_a_contradictory_one() {
    let output = resume(&["check", "fraud.resume"]).expect("it runs");
    let report = text(&output.stderr);
    assert_eq!(output.status.code(), Some(1));
    for code in ["R0133", "R0308", "R0425", "R0499", "R0597"] {
        assert!(report.contains(&format!("error[{code}]")), "{report}");
    }
    assert!(report.contains("5 previous errors"));
}

#[test]
fn json_diagnostics_are_machine_readable() {
    let output = resume(&["check", "fraud.resume", "--format", "json"]).expect("it runs");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("it is JSON");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(report["compiles"], false);
    assert_eq!(report["diagnostics"][0]["code"], "R0308");
    assert_eq!(report["diagnostics"][0]["span"]["line"], 6);
}

#[test]
fn build_refuses_to_render_what_does_not_compile() {
    let output = resume(&["build", "fraud.resume"]).expect("it runs");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(text(&output.stdout), "");
}

#[test]
fn build_tailors_to_an_audience() {
    let args = [
        "build",
        "ferris.resume",
        "--to",
        "text",
        "--audience",
        "federal",
    ];
    let output = resume(&args).expect("it runs");
    assert!(text(&output.stdout).contains("Clearance: Public Trust"));
}

#[test]
fn usage_problems_exit_with_2() {
    for args in [
        ["build", "missing.resume"].as_slice(),
        &["build", "ferris.resume", "--audience", "nobody"],
    ] {
        let output = resume(args).expect("it runs");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(text(&output.stderr).starts_with("error: "), "{args:?}");
    }
}

#[test]
fn build_warns_on_standard_error_and_still_renders() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_resume"))
        .args(["build", "-", "--to", "text"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("it runs");
    let mut input = child.stdin.take().expect("it is piped");
    std::io::Write::write_all(&mut input, b"resume r { name: \"N\"; skill cobol; }")
        .expect("it reads");
    drop(input);
    let output = child.wait_with_output().expect("it finishes");
    assert!(output.status.success());
    assert!(text(&output.stderr).contains("warning[dead_code]"));
    assert_eq!(text(&output.stdout), "N\n\nSKILLS\ncobol\n");
}

#[cfg(feature = "pdf")]
#[test]
fn build_writes_a_pdf() {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("ferris.pdf");
    let file = path.to_string_lossy();
    let output = resume(&["build", "ferris.resume", "--to", "pdf", "-o", &file]).expect("it runs");
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(
        std::fs::read(&path)
            .expect("it was written")
            .starts_with(b"%PDF-")
    );
}
