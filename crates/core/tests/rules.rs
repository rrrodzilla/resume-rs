//! The rules of spec sections 2 to 7, beyond the one-code cases.

use resume_rs_core::{Outcome, SourceRange, check_source};

fn codes(outcome: &Outcome<SourceRange>) -> Vec<String> {
    outcome
        .diagnostics
        .iter()
        .map(|finding| finding.code.to_string())
        .collect()
}

/// The worked example in spec section 3.
fn worked_example(claim: &str) -> Outcome<SourceRange> {
    check_source(&format!(
        "resume r {{ name: \"N\"; as_of: 2026-12; skill rust {{ claim: {claim}; }}
         #[expect(gap, reason = \"R\")] gap 2020-09..2021-08;
         role acme: &mut FullTime {{ org: \"A\"; title: \"T\"; period: 2021-08..present;
             win \"W\" proves [rust] {{ metric: 1; }} }}
         role initech: &Advisory {{ org: \"I\"; title: \"T\"; period: 2022-01..=2023-06;
             win \"W\" proves [rust] {{ metric: 1; }} }}
         role hooli: &mut FullTime {{ org: \"H\"; title: \"T\"; period: 2018-03..2020-09;
             win \"W\" proves [rust] {{ metric: 1; }} }} }}"
    ))
}

#[test]
fn concurrent_roles_count_once() {
    let honest = worked_example("7 years");
    assert_eq!(codes(&honest), [""; 0]);
    let evidence = honest
        .resume
        .map(|r| r.view().resume().skills[0].evidence.months());
    assert_eq!(evidence, Some(94));
    assert_eq!(codes(&worked_example("94 months")), [""; 0]);
    assert_eq!(codes(&worked_example("95 months")), ["R0308"]);
    assert_eq!(codes(&worked_example("8 years")), ["R0308"]);
}

#[test]
fn since_clips_evidence() {
    let source = |claim: u32| {
        format!(
            "resume r {{ name: \"N\"; skill s {{ since: 2020-07; claim: {claim} months; }}
             role a: &mut FullTime {{ org: \"O\"; title: \"T\"; period: 2020-01..2021-01;
                 win \"W\" proves [s] {{ metric: 1; }} }} }}"
        )
    };
    assert_eq!(codes(&check_source(&source(6))), [""; 0]);
    assert_eq!(codes(&check_source(&source(7))), ["R0308"]);
}

#[test]
fn unsafe_wins_prove_nothing() {
    let outcome = check_source(
        "resume r { name: \"N\"; skill s { claim: 1 month; }
         role a: &mut FullTime { org: \"O\"; title: \"T\"; period: 2020-01..2021-01;
             unsafe win \"W\" proves [s]; } }",
    );
    assert_eq!(codes(&outcome), ["dead_code", "R0308"]);
}

#[test]
fn present_follows_the_range_operator() {
    let last = |period: &str| {
        let source = format!(
            "resume r {{ name: \"N\"; as_of: 2020-06;
             role a: &mut FullTime {{ org: \"O\"; title: \"T\"; period: {period}; }} }}"
        );
        check_source(&source)
            .resume
            .map(|r| r.view().resume().roles[0].period.interval.tenure().months())
    };
    assert_eq!(last("2020-01..present"), Some(5));
    assert_eq!(last("2020-01..=present"), Some(6));
    assert_eq!(last("2020-06..=present"), Some(1));
    assert_eq!(last("2020-06..present"), None);
}

#[test]
fn different_kinds_are_disjoint_borrows() {
    let outcome = check_source(
        "resume r { name: \"N\";
         role a: &mut FullTime { org: \"O\"; title: \"T\"; period: 2020-01..2021-01; }
         role b: &Advisory { org: \"O\"; title: \"T\"; period: 2020-01..2021-01; }
         role c: &Advisory { org: \"O\"; title: \"T\"; period: 2020-01..2021-01; } }",
    );
    assert_eq!(codes(&outcome), [""; 0]);
}

#[test]
fn changing_jobs_within_a_month_is_not_an_overlap() {
    let outcome = check_source(
        "resume r { name: \"N\";
         role a: &mut FullTime { org: \"O\"; title: \"T\"; period: 2020-01..2021-08; }
         role b: &mut FullTime { org: \"O\"; title: \"T\"; period: 2021-08..2022-01; } }",
    );
    assert_eq!(codes(&outcome), [""; 0]);
}

#[test]
fn a_tailored_view_is_checked_on_its_own() {
    // The default view lacks the win that proves `s`, so only it overclaims.
    let outcome = check_source(
        "resume r { name: \"N\"; skill s { claim: 1 year; }
         role a: &mut FullTime { org: \"O\"; title: \"T\"; period: 2020-01..2021-01;
             #[cfg(audience = \"public\")] win \"W\" proves [s] { metric: 1; } } }",
    );
    assert_eq!(codes(&outcome), ["R0308"]);
    assert!(
        outcome.diagnostics[0]
            .notes
            .iter()
            .any(|note| note.contains("no win proves"))
    );

    let outcome = check_source(
        "resume r { name: \"N\"; skill a;
         role x: &mut FullTime { org: \"O\"; title: \"T\"; period: 2020-01..2021-01;
             win \"W\" proves [a] { metric: 1; } }
         #[cfg(audience = \"b\")]
         role y: &mut FullTime { org: \"O\"; title: \"T\"; period: 2020-06..2021-06; } }",
    );
    assert_eq!(codes(&outcome), ["R0499"]);
    assert!(
        outcome.diagnostics[0]
            .notes
            .iter()
            .any(|note| note.contains("audience `b`"))
    );
}

#[test]
fn audiences_see_only_what_is_for_them() {
    let resume = check_source(
        "resume r { name: \"N\"; pub(recruiter) phone: \"1\";
         #[cfg(audience = \"federal\")] clearance: \"C\"; }",
    )
    .resume
    .expect("it compiles");
    let recruiter = resume.view_for("recruiter").expect("it is mentioned");
    let federal = resume.view_for("federal").expect("it is mentioned");
    assert_eq!(resume.view().resume().phone, None);
    assert_eq!(recruiter.resume().phone.as_deref(), Some("1"));
    assert_eq!(recruiter.resume().clearance, None);
    assert_eq!(federal.resume().clearance.as_deref(), Some("C"));
    assert_eq!(
        resume.view_for("nobody").map(|_| ()).map_err(|e| e.known),
        Err(vec!["recruiter".to_owned(), "federal".to_owned()])
    );
}

#[test]
fn lint_levels_apply_and_the_specific_one_wins() {
    let source = |levels: &str| format!("{levels} resume r {{ name: \"N\"; skill s; }}");
    assert_eq!(
        codes(&check_source(&source("#![allow(dead_code)]"))),
        [""; 0]
    );
    let denied = check_source(&source("#![deny(warnings)]"));
    assert!(denied.resume.is_none());
    assert!(denied.diagnostics[0].is_error());
    let mixed = source("#![allow(dead_code)] #![deny(warnings)]");
    assert!(check_source(&mixed).resume.is_some());
}

#[test]
fn an_expected_gap_is_silent_only_if_it_covers_the_gap() {
    let source = |gap: &str| {
        format!(
            "resume r {{ name: \"N\";
             role a: &mut FullTime {{ org: \"O\"; title: \"T\"; period: 2019-01..2020-01; }}
             #[expect(gap, reason = \"R\")] gap {gap};
             role b: &mut FullTime {{ org: \"O\"; title: \"T\"; period: 2020-07..2021-01; }} }}"
        )
    };
    assert_eq!(codes(&check_source(&source("2020-01..2020-07"))), [""; 0]);
    assert_eq!(
        codes(&check_source(&source("2020-01..2020-05"))),
        ["gap", "unfulfilled_lint_expectations"]
    );
    assert_eq!(
        codes(&check_source(&source("2019-12..2020-07"))),
        ["unfulfilled_lint_expectations"]
    );
}
