//! Output formats. Each takes a [`View`](crate::View), so nothing unchecked can
//! be rendered.

mod json_resume;
mod markdown;
#[cfg(feature = "pdf")]
mod pdf;
mod text;

pub use json_resume::json_resume;
pub use markdown::markdown;
#[cfg(feature = "pdf")]
pub use pdf::{PdfError, pdf};
pub use text::text;

use crate::model::{Education, Role, Skill, Win};

/// "Rust (7 years)", or "Rust" if nothing is claimed.
fn skill_line(skill: &Skill) -> String {
    match skill.claim {
        Some(claim) => format!("{} ({claim})", skill.label),
        None => skill.label.clone(),
    }
}

/// The win, with its metric unless the text already says it.
fn win_line(win: &Win) -> String {
    let headline = match &win.metric {
        Some(metric) if !win.text.contains(metric.as_str()) => {
            format!("{} ({metric})", win.text)
        }
        _ => win.text.clone(),
    };
    match &win.detail {
        Some(detail) => format!("{}. {detail}", headline.trim_end_matches('.')),
        None => headline,
    }
}

/// "Aug 2021 to Present, Remote, contract"
fn role_facts(role: &Role) -> String {
    let facts = [
        Some(role.period.to_string()),
        role.location.clone(),
        role.kind.label().map(str::to_owned),
    ];
    facts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// "B.S., Computer Science", or nothing.
fn course(education: &Education) -> Option<String> {
    let parts: Vec<&str> = [&education.degree, &education.area]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// Roles and gaps, most recent first.
enum Chapter<'a> {
    Role(&'a Role),
    Gap(&'a crate::model::Gap),
}

fn chapters(resume: &crate::model::Resume) -> Vec<Chapter<'_>> {
    let mut chapters: Vec<(crate::time::Period, Chapter<'_>)> = resume
        .roles
        .iter()
        .map(|role| (role.period, Chapter::Role(role)))
        .chain(
            resume
                .gaps
                .iter()
                .map(|gap| (gap.period, Chapter::Gap(gap))),
        )
        .collect();
    chapters
        .sort_by_key(|(period, _)| std::cmp::Reverse((period.interval.end, period.interval.start)));
    chapters.into_iter().map(|(_, chapter)| chapter).collect()
}
