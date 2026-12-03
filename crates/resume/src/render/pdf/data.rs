//! What the template is given. It only does layout, so every word is decided
//! here, and user text arrives as JSON strings that Typst never parses.

use crate::View;
use crate::model::{Cert, Education, Role};
use crate::render::{Chapter, chapters, course, skill_line, win_line};
use serde_json::{Value, json};

pub(super) fn data(view: View<'_>) -> Value {
    let resume = view.resume();
    json!({
        "name": resume.name,
        "headline": resume.headline,
        "contact": contact(view),
        "clearance": resume.clearance,
        "summary": resume.summary,
        "skills": resume.skills.iter().map(skill_line).collect::<Vec<_>>(),
        "experience": chapters(resume).iter().map(chapter).collect::<Vec<_>>(),
        "education": resume.education.iter().map(education).collect::<Vec<_>>(),
        "certs": resume.certs.iter().map(cert).collect::<Vec<_>>(),
    })
}

/// Ways to reach the person. An entry without `url` is plain text.
fn contact(view: View<'_>) -> Vec<Value> {
    let resume = view.resume();
    let plain = |text: &String| json!({ "text": text, "url": null });
    let mail = |address: &String| json!({ "text": address, "url": format!("mailto:{address}") });
    let site = |url: &String| json!({ "text": bare(url), "url": url });
    (resume.location.iter().map(plain))
        .chain(resume.email.iter().map(mail))
        .chain(resume.phone.iter().map(plain))
        .chain(resume.website.iter().map(site))
        .chain(
            resume
                .links
                .iter()
                .map(|link| json!({ "text": link.site, "url": link.url })),
        )
        .collect()
}

/// An address without its scheme and final slash.
fn bare(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.trim_end_matches('/')
}

fn chapter(chapter: &Chapter<'_>) -> Value {
    match chapter {
        Chapter::Role(role) => json!({
            "title": format!("{}, {}", role.title, role.org),
            "when": role.period.to_string(),
            "where": place(role),
            "summary": role.summary,
            "wins": role.wins.iter().map(win_line).collect::<Vec<_>>(),
        }),
        Chapter::Gap(gap) => json!({
            "gap": gap.reason,
            "when": gap.period.to_string(),
        }),
    }
}

fn place(role: &Role) -> Option<String> {
    let parts: Vec<&str> = [role.location.as_deref(), role.kind.label()]
        .into_iter()
        .flatten()
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

fn education(education: &Education) -> Value {
    json!({
        "title": education.school,
        "when": education.period.to_string(),
        "detail": course(education),
    })
}

fn cert(cert: &Cert) -> Value {
    json!({
        "title": format!("{}, {}", cert.title, cert.issuer),
        "when": cert.issued.map(|month| month.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check_source;

    const EXAMPLE: &str = include_str!("../../../../../examples/ferris.resume");

    #[test]
    fn an_audience_is_given_only_what_is_for_it() {
        let resume = check_source(EXAMPLE).resume.expect("the example compiles");
        let data = |audience| match audience {
            Some(name) => resume.view_for(name).map(|view| data(view).to_string()),
            None => Ok(data(resume.view()).to_string()),
        };
        assert!(!data(None).expect("it exists").contains("555 0100"));
        assert!(
            data(Some("recruiter"))
                .expect("it exists")
                .contains("555 0100")
        );
        assert!(
            !data(Some("recruiter"))
                .expect("it exists")
                .contains("Public Trust")
        );
        assert!(
            data(Some("federal"))
                .expect("it exists")
                .contains("Public Trust")
        );
    }

    #[test]
    fn the_words_are_the_same_as_in_the_other_formats() {
        let resume = check_source(EXAMPLE).resume.expect("the example compiles");
        let data = data(resume.view());
        assert_eq!(data["skills"][0], "Rust (8 years)");
        assert_eq!(data["experience"][0]["title"], "Staff Engineer, Acme");
        assert_eq!(data["experience"][0]["when"], "Aug 2021 to Present");
        assert_eq!(data["experience"][1]["where"], "advisory");
        assert_eq!(data["experience"][2]["gap"], "Parental leave");
        assert_eq!(data["education"][0]["detail"], "B.S., Computer Science");
        assert_eq!(data["contact"][2]["text"], "ferris.example.com");
    }
}
