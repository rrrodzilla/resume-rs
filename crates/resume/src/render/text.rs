use super::{Chapter, chapters, course, role_facts, skill_line, win_line};
use crate::View;

/// Renders plain text for applicant tracking systems: one column, standard
/// headings, no decoration.
#[must_use]
pub fn text(view: View<'_>) -> String {
    let resume = view.resume();
    let mut sections: Vec<String> = Vec::new();

    let top: Vec<String> = std::iter::once(&resume.name)
        .chain(
            [&resume.headline, &resume.location, &resume.email]
                .into_iter()
                .flatten(),
        )
        .chain([&resume.phone, &resume.website].into_iter().flatten())
        .cloned()
        .chain(
            resume
                .links
                .iter()
                .map(|link| format!("{}: {}", link.site, link.url)),
        )
        .chain(
            resume
                .clearance
                .iter()
                .map(|level| format!("Clearance: {level}")),
        )
        .collect();
    sections.push(top.join("\n"));

    if let Some(summary) = &resume.summary {
        sections.push(format!("SUMMARY\n{summary}"));
    }
    if !resume.skills.is_empty() {
        let skills: Vec<String> = resume.skills.iter().map(skill_line).collect();
        sections.push(format!("SKILLS\n{}", skills.join("\n")));
    }
    let experience: Vec<String> = chapters(resume)
        .into_iter()
        .map(|chapter| match chapter {
            Chapter::Role(role) => {
                let mut lines = vec![format!("{}, {}", role.title, role.org), role_facts(role)];
                lines.extend(role.summary.clone());
                lines.extend(role.wins.iter().map(|win| format!("- {}", win_line(win))));
                lines.join("\n")
            }
            Chapter::Gap(gap) => format!("{}\n{}", gap.reason, gap.period),
        })
        .collect();
    if !experience.is_empty() {
        sections.push(format!("EXPERIENCE\n{}", experience.join("\n\n")));
    }
    if !resume.education.is_empty() {
        let studies: Vec<String> = resume
            .education
            .iter()
            .map(|study| {
                let course = course(study)
                    .map(|course| format!("{course}\n"))
                    .unwrap_or_default();
                format!("{}\n{course}{}", study.school, study.period)
            })
            .collect();
        sections.push(format!("EDUCATION\n{}", studies.join("\n\n")));
    }
    if !resume.certs.is_empty() {
        let certs: Vec<String> = resume
            .certs
            .iter()
            .map(|cert| {
                let issued = cert
                    .issued
                    .map(|month| format!(", {month}"))
                    .unwrap_or_default();
                format!("{}, {}{issued}", cert.title, cert.issuer)
            })
            .collect();
        sections.push(format!("CERTIFICATIONS\n{}", certs.join("\n")));
    }
    sections.join("\n\n") + "\n"
}
