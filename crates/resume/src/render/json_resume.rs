use super::win_line;
use crate::View;
use crate::model::{Cert, Education, Kind, Role, Skill};
use crate::time::Period;
use serde_json::{Map, Value, json};

/// Renders [JSON Resume](https://jsonresume.org/schema) 1.x.
///
/// Volunteer roles become `volunteer` and open source roles become `projects`.
/// Gaps have no counterpart in the format and are left out.
#[must_use]
pub fn json_resume(view: View<'_>) -> Value {
    let resume = view.resume();
    let profiles: Vec<Value> = resume
        .links
        .iter()
        .map(|link| json!({ "network": link.site, "url": link.url }))
        .collect();
    let basics = object([
        ("name", Some(json!(resume.name))),
        ("label", text(resume.headline.as_ref())),
        ("email", text(resume.email.as_ref())),
        ("phone", text(resume.phone.as_ref())),
        ("url", text(resume.website.as_ref())),
        ("summary", text(resume.summary.as_ref())),
        (
            "location",
            resume
                .location
                .as_ref()
                .map(|place| json!({ "address": place })),
        ),
        ("profiles", non_empty(profiles)),
    ]);
    let mut certificates: Vec<Value> = resume.certs.iter().map(cert).collect();
    certificates.extend(
        resume
            .clearance
            .as_ref()
            .map(|level| json!({ "name": format!("Clearance: {level}") })),
    );
    let roles = |wanted: fn(Kind) -> bool, emit: fn(&Role) -> Value| {
        let mut roles: Vec<&Role> = resume
            .roles
            .iter()
            .filter(|role| wanted(role.kind))
            .collect();
        roles.sort_by_key(|role| {
            std::cmp::Reverse((role.period.interval.end, role.period.interval.start))
        });
        non_empty(roles.into_iter().map(emit).collect())
    };
    object([
        (
            "$schema",
            Some(json!(
                "https://raw.githubusercontent.com/jsonresume/resume-schema/master/schema.json"
            )),
        ),
        ("basics", Some(basics)),
        (
            "work",
            roles(
                |kind| !matches!(kind, Kind::Volunteer | Kind::OpenSource),
                work,
            ),
        ),
        (
            "volunteer",
            roles(|kind| kind == Kind::Volunteer, volunteer),
        ),
        ("projects", roles(|kind| kind == Kind::OpenSource, project)),
        (
            "education",
            non_empty(resume.education.iter().map(education).collect()),
        ),
        ("certificates", non_empty(certificates)),
        (
            "skills",
            non_empty(resume.skills.iter().map(skill).collect()),
        ),
        (
            "meta",
            resume
                .as_of
                .map(|month| json!({ "lastModified": format!("{}-01T00:00:00", month.iso()) })),
        ),
    ])
}

fn work(role: &Role) -> Value {
    let [start, end] = dates(role.period);
    object([
        ("name", Some(json!(role.org))),
        ("position", Some(json!(role.title))),
        ("location", text(role.location.as_ref())),
        start,
        end,
        ("summary", text(role.summary.as_ref())),
        ("highlights", highlights(role)),
    ])
}

fn volunteer(role: &Role) -> Value {
    let [start, end] = dates(role.period);
    object([
        ("organization", Some(json!(role.org))),
        ("position", Some(json!(role.title))),
        start,
        end,
        ("summary", text(role.summary.as_ref())),
        ("highlights", highlights(role)),
    ])
}

fn project(role: &Role) -> Value {
    let [start, end] = dates(role.period);
    object([
        ("name", Some(json!(role.org))),
        ("description", text(role.summary.as_ref())),
        ("roles", Some(json!([role.title]))),
        start,
        end,
        ("highlights", highlights(role)),
    ])
}

fn education(education: &Education) -> Value {
    let [start, end] = dates(education.period);
    object([
        ("institution", Some(json!(education.school))),
        ("area", text(education.area.as_ref())),
        ("studyType", text(education.degree.as_ref())),
        start,
        end,
    ])
}

fn cert(cert: &Cert) -> Value {
    object([
        ("name", Some(json!(cert.title))),
        ("issuer", Some(json!(cert.issuer))),
        ("date", cert.issued.map(|month| json!(month.iso()))),
    ])
}

fn skill(skill: &Skill) -> Value {
    object([
        ("name", Some(json!(skill.label))),
        ("level", skill.claim.map(|claim| json!(claim.to_string()))),
    ])
}

fn highlights(role: &Role) -> Option<Value> {
    non_empty(role.wins.iter().map(|win| json!(win_line(win))).collect())
}

/// `startDate` and `endDate`. An ongoing period has no end.
fn dates(period: Period) -> [(&'static str, Option<Value>); 2] {
    [
        ("startDate", Some(json!(period.interval.start.iso()))),
        (
            "endDate",
            (!period.ongoing).then(|| json!(period.until.iso())),
        ),
    ]
}

fn text(text: Option<&String>) -> Option<Value> {
    text.map(|text| json!(text))
}

fn non_empty(values: Vec<Value>) -> Option<Value> {
    (!values.is_empty()).then_some(Value::Array(values))
}

/// An object without the fields that have no value.
fn object<const N: usize>(fields: [(&str, Option<Value>); N]) -> Value {
    let present: Map<String, Value> = fields
        .into_iter()
        .filter_map(|(key, value)| value.map(|value| (key.to_owned(), value)))
        .collect();
    Value::Object(present)
}
