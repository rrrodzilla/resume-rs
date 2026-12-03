//! Every diagnostic in the spec, triggered by the smallest resume that does it.

use resume_rs_core::{Code, Outcome, SourceRange, check_source};

fn resume(body: &str) -> Outcome<SourceRange> {
    check_source(&format!("resume r {{ name: \"N\"; {body} }}"))
}

fn codes(outcome: &Outcome<SourceRange>) -> Vec<String> {
    outcome
        .diagnostics
        .iter()
        .map(|finding| finding.code.to_string())
        .collect()
}

fn role(name: &str, kind: &str, period: &str, wins: &str) -> String {
    format!("role {name}: {kind} {{ org: \"O\"; title: \"T\"; period: {period}; {wins} }}")
}

fn win(skill: &str) -> String {
    format!("win \"W\" proves [{skill}] {{ metric: 1; }}")
}

/// A body, and exactly the codes it must produce.
fn cases() -> Vec<(String, Vec<&'static str>)> {
    let full = "&mut FullTime";
    vec![
        (role("a", full, "2020-05..=2020-04", ""), vec!["R0030"]),
        (
            "role a: &mut FullTime { org: \"O\"; title: \"T\"; }".into(),
            vec!["R0063"],
        ),
        ("name: \"M\";".into(), vec!["R0124"]),
        (
            "skill s { label: \"A\"; label: \"B\"; }".into(),
            vec!["R0124"],
        ),
        (
            role("a", full, "2020-01..2021-01", "win \"W\";"),
            vec!["R0133"],
        ),
        (role("a", full, "2020-01..present", ""), vec!["R0282"]),
        ("email: 5;".into(), vec!["R0308"]),
        ("as_of: \"soon\";".into(), vec!["R0308"]),
        (
            format!(
                "skill s {{ claim: 2 years; }} {}",
                role("a", full, "2020-01..2021-12", &win("s"))
            ),
            vec!["R0308"],
        ),
        (
            format!(
                "as_of: 2020-06; {}",
                role("a", full, "2020-01..2021-01", "")
            ),
            vec!["R0381"],
        ),
        (
            format!(
                "as_of: 2020-06; {}",
                role("a", full, "2020-07..2021-01", "")
            ),
            vec!["R0381"],
        ),
        (
            "as_of: 2020-06; cert c { title: \"T\"; issuer: \"I\"; issued: 2020-07; }".into(),
            vec!["R0381"],
        ),
        (role("a", "&mut Job", "2020-01..2021-01", ""), vec!["R0412"]),
        (
            role("a", full, "2020-01..2021-01", &win("s")),
            vec!["R0425"],
        ),
        ("link x: \"A\"; link x: \"B\";".into(), vec!["R0428"]),
        (
            role("a", full, "2020-01..2021-01", "") + &role("b", full, "2020-12..2022-01", ""),
            vec!["R0499"],
        ),
        (
            role("a", "&Contract", "2020-01..2021-01", "")
                + &role("b", "&mut Contract", "2020-12..2022-01", ""),
            vec!["R0502"],
        ),
        (
            "cert c { title: \"T\"; issuer: \"I\"; grade: \"A\"; }".into(),
            vec!["R0560"],
        ),
        (role("a", full, "2020-01..2020-01", ""), vec!["R0579"]),
        (
            role("a", "&FullTime", "2020-01..2021-01", ""),
            vec!["R0596"],
        ),
        (
            format!(
                "skill s {{ since: 2021-01; }} {}",
                role("a", full, "2020-01..2021-01", &win("s"))
            ),
            vec!["R0597"],
        ),
        ("email \"a\";".into(), vec!["R1002"]),
        ("email: \"a\" phone: \"b\";".into(), vec!["R1001"]),
        ("hobby \"crabs\";".into(), vec!["R1002"]),
        ("#[derive(Debug)] email: \"a\";".into(), vec!["R1003"]),
        ("/// Doc.\nemail: \"a\";".into(), vec!["R1003"]),
        (
            "#[expect(gap, reason = \"R\")] email: \"a\";".into(),
            vec!["R1003"],
        ),
        ("#![allow(gap)]".into(), vec!["R1003", "R1001"]),
        ("as_of: 2020-13;".into(), vec!["R1004"]),
        ("as_of: 2020;".into(), vec!["R1004"]),
        ("skill s { claim: 8years; }".into(), vec!["R1005"]),
        ("email: \" \";".into(), vec!["R1007"]),
        ("gap 2020-01..2021-01;".into(), vec!["R1010"]),
        ("skill s;".into(), vec!["dead_code"]),
        (
            role("a", full, "2020-01..2020-03", "") + &role("b", full, "2020-06..2021-01", ""),
            vec!["gap"],
        ),
        (
            format!(
                "skill s {{ claim: 1 year; }} {}",
                role("a", full, "2020-01..2022-01", &win("s"))
            ),
            vec!["underclaim"],
        ),
        (
            "#[expect(gap, reason = \"R\")] gap 2020-01..2021-01;".into(),
            vec!["unfulfilled_lint_expectations"],
        ),
        (
            role(
                "a",
                full,
                "2020-01..2021-01",
                "unsafe win \"W\" { metric: 1; }",
            ),
            vec!["unused_unsafe"],
        ),
    ]
}

#[test]
fn each_mistake_gets_its_code_and_nothing_else() {
    for (body, expected) in cases() {
        let outcome = resume(&body);
        let mut actual = codes(&outcome);
        let mut expected: Vec<String> = expected.into_iter().map(str::to_owned).collect();
        actual.sort();
        expected.sort();
        assert_eq!(actual, expected, "{body}");
        let compiles = !outcome.diagnostics.iter().any(|finding| finding.is_error());
        assert_eq!(outcome.resume.is_some(), compiles, "{body}");
    }
}

#[test]
fn the_spec_and_the_cases_list_the_same_codes() {
    let spec = include_str!("../../../docs/spec.md");
    let mut listed: Vec<String> = spec
        .lines()
        .filter_map(|line| line.strip_prefix("| "))
        .filter_map(|line| line.split(" |").next())
        .map(|cell| cell.trim_matches('`').to_owned())
        .filter(|cell| {
            let number = cell.strip_prefix('R').unwrap_or_default();
            (number.len() == 4 && number.chars().all(|c| c.is_ascii_digit()))
                || resume_rs_core::Lint::ALL
                    .iter()
                    .any(|lint| lint.name() == cell)
        })
        .collect();
    let mut covered: Vec<String> = cases()
        .into_iter()
        .flat_map(|(_, codes)| codes)
        .map(str::to_owned)
        .collect();
    covered.extend(["R1000".to_owned(), "R1006".to_owned()]);
    for list in [&mut listed, &mut covered] {
        list.sort();
        list.dedup();
    }
    assert_eq!(listed, covered);
}

#[test]
fn text_that_is_not_tokens_is_one_error() {
    for source in ["resume r {", "resume r { name: \"N }", "resume r ) {}"] {
        let outcome = check_source(source);
        assert_eq!(codes(&outcome), ["R1000"], "{source}");
        assert!(outcome.resume.is_none());
    }
}

#[test]
fn unknown_lints_are_rejected() {
    let outcome = check_source("#![deny(dead_cod)] resume r { name: \"N\"; }");
    assert_eq!(codes(&outcome), ["R1006"]);
    assert_eq!(
        outcome.diagnostics[0].help.as_deref(),
        Some("did you mean `dead_code`?")
    );
}

#[test]
fn one_error_does_not_hide_another() {
    let outcome = resume("email: 5; skill s { clam: 1 year; } phone: 6; hobby x;");
    assert_eq!(codes(&outcome), ["R0308", "R0560", "R0308", "R1002"]);
}

#[test]
fn name_is_required() {
    assert_eq!(codes(&check_source("resume r { }")), ["R0063"]);
}

#[test]
fn positions_count_from_one() {
    let outcome = check_source("resume r {\n  name: \"N\";\n  email: 5;\n}");
    let span = outcome.diagnostics[0].span;
    assert_eq!((span.line, span.column, span.end_column), (3, 10, 11));
    assert_eq!(outcome.diagnostics[0].code, Code::R0308);
}
