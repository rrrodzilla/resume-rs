//! Every explanation is true: its first example triggers its code and nothing
//! else, and its second triggers nothing.

use resume_rs_core::{Code, check_source};

fn examples(explanation: &str) -> Vec<&str> {
    explanation
        .split("```resume\n")
        .skip(1)
        .filter_map(|rest| rest.split("\n```").next())
        .collect()
}

#[test]
fn the_examples_do_what_the_explanation_says() {
    for code in Code::ALL {
        let examples = examples(code.explanation());
        assert_eq!(examples.len(), 2, "{code}");
        let found: Vec<Code> = check_source(examples[0])
            .diagnostics
            .into_iter()
            .map(|f| f.code)
            .collect();
        assert_eq!(found, [code], "the first example of {code}");
        assert_eq!(
            check_source(examples[1]).diagnostics,
            [],
            "the second example of {code}"
        );
    }
}

#[test]
fn every_code_in_the_spec_has_an_explanation() {
    let spec = include_str!("../../../docs/spec.md");
    for code in Code::ALL {
        assert!(
            spec.contains(&format!("| {code} |")) || spec.contains(&format!("| `{code}` |")),
            "{code} is in the spec"
        );
        assert!(code.summary().ends_with('.'), "{code}");
    }
    let listed = spec.lines().filter(|line| line.starts_with("| R")).count();
    let numbered = Code::ALL
        .iter()
        .filter(|code| !matches!(code, Code::Lint(_)))
        .count();
    assert_eq!(listed, numbered + 1, "one more row is a table heading");
}

#[test]
fn people_can_spell_codes_their_own_way() {
    for name in ["R0499", "r0499", "R499", "499", "E0499"] {
        assert_eq!(Code::from_name(name), Some(Code::R0499), "{name}");
    }
    assert_eq!(
        Code::from_name("dead-code")
            .map(|c| c.to_string())
            .as_deref(),
        Some("dead_code")
    );
    assert_eq!(Code::from_name("R9999"), None);
    assert_eq!(Code::from_name(""), None);
}
