//! Output formats, against golden files and the published JSON Resume schema.

use resume_rs::{ValidatedResume, check_source, render};
use serde_json::Value;

const EXAMPLE: &str = include_str!("../../../examples/ferris.resume");
const SCHEMA: &str = include_str!("schema/json-resume-1.2.1.json");

fn example() -> Option<ValidatedResume> {
    check_source(EXAMPLE).resume
}

#[test]
fn the_example_has_no_findings() {
    assert_eq!(check_source(EXAMPLE).diagnostics, []);
}

#[test]
fn the_fraudulent_example_does_not_compile() {
    let outcome = check_source(include_str!("../../../examples/fraud.resume"));
    assert!(outcome.resume.is_none());
}

#[test]
fn markdown_matches_the_golden_file() {
    let resume = example().expect("the example compiles");
    assert_eq!(
        render::markdown(resume.view()),
        include_str!("golden/ferris.md")
    );
}

#[test]
fn text_matches_the_golden_file() {
    let resume = example().expect("the example compiles");
    assert_eq!(
        render::text(resume.view()),
        include_str!("golden/ferris.txt")
    );
}

#[test]
fn markdown_escapes_formatting() {
    let resume = check_source("resume r { name: \"*a* _b_ [c](d) <e>\"; }")
        .resume
        .expect("it compiles");
    assert_eq!(
        render::markdown(resume.view()),
        "# \\*a\\* \\_b\\_ \\[c\\](d) \\<e\\>\n"
    );
}

#[test]
fn private_fields_stay_private_in_every_format() {
    let resume = example().expect("the example compiles");
    let recruiter = resume
        .view_for("recruiter")
        .expect("the example mentions it");
    for (render, name) in [
        (render::markdown as fn(_) -> String, "markdown"),
        (render::text, "text"),
        (|view| render::json_resume(view).to_string(), "json"),
    ] {
        assert!(!render(resume.view()).contains("555 0100"), "{name}");
        assert!(render(recruiter).contains("555 0100"), "{name}");
    }
}

/// The published schema allows any extra property, so a misspelled field would
/// pass. This forbids them.
fn forbid_unknown_properties(schema: &mut Value) {
    match schema {
        Value::Object(map) => {
            if map.contains_key("additionalProperties") {
                map.insert("additionalProperties".to_owned(), Value::Bool(false));
            }
            map.values_mut().for_each(forbid_unknown_properties);
        }
        Value::Array(items) => items.iter_mut().for_each(forbid_unknown_properties),
        _ => {}
    }
}

#[test]
fn json_resume_matches_the_published_schema() {
    let mut schema: Value = serde_json::from_str(SCHEMA).expect("the schema is JSON");
    forbid_unknown_properties(&mut schema);
    let validator = jsonschema::validator_for(&schema).expect("the schema is valid");
    let wrong = serde_json::json!({ "basics": { "nmae": "N" } });
    assert!(
        !validator.is_valid(&wrong),
        "the stricter schema catches typos"
    );

    let everything = format!(
        "{} {}",
        EXAMPLE.trim_end().trim_end_matches('}'),
        "role v: &Volunteer { org: \"O\"; title: \"T\"; period: 2019-01..2019-06; }
         role o: &OpenSource { org: \"O\"; title: \"T\"; period: 2019-01..2019-06; } }"
    );
    let resume = check_source(&everything).resume.expect("it compiles");
    let views = [Some(resume.view()), resume.view_for("federal").ok()];
    for view in views.into_iter().flatten() {
        let document = render::json_resume(view);
        let errors: Vec<String> = validator
            .iter_errors(&document)
            .map(|error| error.to_string())
            .collect();
        assert_eq!(errors, [""; 0]);
        assert!(document["volunteer"].is_array() && document["projects"].is_array());
    }
}

#[test]
fn json_resume_gives_the_end_date_as_written_and_only_to_what_has_ended() {
    let resume = example().expect("the example compiles");
    let work = &render::json_resume(resume.view())["work"];
    assert!(work[0].get("endDate").is_none());
    assert_eq!(work[1]["endDate"], "2023-06");
    assert_eq!(work[2]["endDate"], "2020-09");
}
