use super::{Chapter, chapters, course, role_facts, skill_line, win_line};
use crate::View;

/// Renders Markdown.
#[must_use]
pub fn markdown(view: View<'_>) -> String {
    let resume = view.resume();
    let mut blocks = vec![format!("# {}", escape(&resume.name))];
    blocks.extend(
        resume
            .headline
            .as_ref()
            .map(|line| format!("**{}**", escape(line))),
    );

    let contact: Vec<String> = [&resume.location, &resume.email, &resume.phone]
        .into_iter()
        .flatten()
        .map(|value| escape(value))
        .chain(resume.website.as_ref().map(|url| format!("<{url}>")))
        .chain(
            resume
                .links
                .iter()
                .map(|link| format!("[{}](<{}>)", escape(&link.site), link.url)),
        )
        .collect();
    if !contact.is_empty() {
        blocks.push(contact.join(" | "));
    }
    blocks.extend(resume.summary.as_ref().map(|summary| escape(summary)));
    blocks.extend(
        resume
            .clearance
            .as_ref()
            .map(|level| format!("**Clearance:** {}", escape(level))),
    );

    if !resume.skills.is_empty() {
        blocks.push("## Skills".to_owned());
        blocks.push(bullets(resume.skills.iter().map(skill_line)));
    }
    let chapters = chapters(resume);
    if !chapters.is_empty() {
        blocks.push("## Experience".to_owned());
    }
    for chapter in chapters {
        match chapter {
            Chapter::Role(role) => {
                blocks.push(format!(
                    "### {}, {}",
                    escape(&role.title),
                    escape(&role.org)
                ));
                blocks.push(format!("*{}*", escape(&role_facts(role))));
                blocks.extend(role.summary.as_ref().map(|summary| escape(summary)));
                if !role.wins.is_empty() {
                    blocks.push(bullets(role.wins.iter().map(win_line)));
                }
            }
            Chapter::Gap(gap) => {
                blocks.push(format!("*{}: {}*", gap.period, escape(&gap.reason)));
            }
        }
    }
    if !resume.education.is_empty() {
        blocks.push("## Education".to_owned());
        blocks.push(bullets(resume.education.iter().map(|study| {
            let course = course(study)
                .map(|course| format!(", {course}"))
                .unwrap_or_default();
            format!("{}{course} ({})", study.school, study.period)
        })));
    }
    if !resume.certs.is_empty() {
        blocks.push("## Certifications".to_owned());
        blocks.push(bullets(resume.certs.iter().map(|cert| {
            let issued = cert
                .issued
                .map(|month| format!(" ({month})"))
                .unwrap_or_default();
            format!("{}, {}{issued}", cert.title, cert.issuer)
        })));
    }
    blocks.join("\n\n") + "\n"
}

fn bullets(lines: impl Iterator<Item = String>) -> String {
    lines
        .map(|line| format!("- {}", escape(&line)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Escapes what Markdown would otherwise read as formatting.
fn escape(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .fold(String::new(), |mut out, c| {
            if matches!(
                c,
                '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|'
            ) {
                out.push('\\');
            }
            out.push(c);
            out
        })
}
