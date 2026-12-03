//! Syntax tree to [`ValidatedResume`], one view at a time.

use crate::diagnostic::{Code, Diagnostic, SourceRange, TokenSpan};
use crate::evidence::{evidence, gaps};
use crate::lint::{Level, Lint, level};
use crate::model::{self, Kind, Resume, ValidatedResume};
use crate::parse::parse;
use crate::suggest::closest;
use crate::syntax::{Document, End, EntryKind, PeriodExpr, Role, Skill, Spanned, Value, Win};
use crate::time::{Interval, Month, Period};
use proc_macro2::TokenStream;
use std::collections::BTreeSet;

type Finding = Diagnostic<TokenSpan>;

/// The result of checking a resume.
#[derive(Debug, Clone)]
pub struct Outcome<S> {
    /// Everything found, in source order.
    pub diagnostics: Vec<Diagnostic<S>>,
    /// The proof, if there were no errors.
    pub resume: Option<ValidatedResume>,
}

/// Checks a resume given as tokens.
#[must_use]
pub fn check_tokens(tokens: TokenStream) -> Outcome<TokenSpan> {
    let (document, mut diagnostics) = parse(tokens);
    let resume = document.and_then(|document| {
        let (found, resume) = check(&document);
        diagnostics.extend(found);
        resume
    });
    diagnostics.sort_by_key(|finding| finding.span.range());
    Outcome {
        diagnostics,
        resume,
    }
}

/// Checks a resume given as text.
#[must_use]
pub fn check_source(source: &str) -> Outcome<SourceRange> {
    match source.parse::<TokenStream>() {
        Ok(tokens) => {
            let outcome = check_tokens(tokens);
            Outcome {
                diagnostics: outcome
                    .diagnostics
                    .into_iter()
                    .map(|finding| finding.map_span(TokenSpan::range))
                    .collect(),
                resume: outcome.resume,
            }
        }
        Err(error) => {
            let finding = Finding::error(
                Code::R1000,
                TokenSpan::at(error.span()),
                "this cannot be split into tokens",
            )
            .with_help("look for an unmatched bracket or an unfinished string");
            Outcome {
                diagnostics: vec![finding.map_span(TokenSpan::range)],
                resume: None,
            }
        }
    }
}

fn check(document: &Document) -> (Vec<Finding>, Option<ValidatedResume>) {
    let proved = proved_anywhere(document);
    let mut findings = Vec::new();
    let mut seen = BTreeSet::new();
    let mut views = Vec::new();
    let audiences: Vec<Option<String>> = std::iter::once(None)
        .chain(audiences(document).into_iter().map(Some))
        .collect();
    for audience in audiences {
        let view = ViewChecker::new(document, audience.as_deref(), &proved).run();
        for finding in view.findings {
            let Some(finding) = apply_level(finding, document) else {
                continue;
            };
            if !seen.insert((finding.code, finding.span.range(), finding.message.clone())) {
                continue;
            }
            findings.push(match &audience {
                Some(name) => finding.with_note(format!("in the view for audience `{name}`")),
                None => finding,
            });
        }
        views.push((audience, view.resume));
    }
    if findings.iter().any(Finding::is_error) {
        return (findings, None);
    }
    let mut default = None;
    let mut tailored = Vec::new();
    for (audience, resume) in views {
        match (audience, resume) {
            (None, resume) => default = resume,
            (Some(name), Some(resume)) => tailored.push((name, resume)),
            (Some(_), None) => return (findings, None),
        }
    }
    let resume = default.map(|default| ValidatedResume::__from_checked(default, tailored));
    (findings, resume)
}

/// Raises or drops a lint as the document's level attributes say.
fn apply_level(finding: Finding, document: &Document) -> Option<Finding> {
    let Code::Lint(lint) = finding.code else {
        return Some(finding);
    };
    match level(lint, &document.levels) {
        Level::Allow => None,
        Level::Warn => Some(finding),
        Level::Deny => Some(Finding {
            severity: crate::diagnostic::Severity::Error,
            ..finding.with_note("an attribute at the top of the resume denies this lint")
        }),
    }
}

/// Every audience mentioned, in order of first mention.
fn audiences(document: &Document) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for entry in &document.entries {
        let wins = match &entry.kind {
            EntryKind::Role(role) => role.wins.as_slice(),
            _ => &[],
        };
        for name in entry
            .audience
            .iter()
            .chain(wins.iter().filter_map(|w| w.audience.as_ref()))
        {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
    }
    names
}

/// Skills that a win proves in some view.
fn proved_anywhere(document: &Document) -> BTreeSet<String> {
    document
        .entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Role(role) => Some(role),
            _ => None,
        })
        .flat_map(|role| &role.wins)
        .filter(|win| win.unsafety.is_none())
        .flat_map(|win| &win.proves)
        .map(|skill| skill.value.clone())
        .collect()
}

struct CheckedView {
    findings: Vec<Finding>,
    resume: Option<Resume>,
}

/// A role whose period is known.
struct TimedRole<'a> {
    role: &'a Role,
    wins: Vec<&'a Win>,
    period: Period,
}

struct ViewChecker<'a> {
    document: &'a Document,
    audience: Option<&'a str>,
    proved: &'a BTreeSet<String>,
    as_of: Option<Month>,
    asked_for_as_of: bool,
    every_period_known: bool,
    findings: Vec<Finding>,
}

impl<'a> ViewChecker<'a> {
    fn new(
        document: &'a Document,
        audience: Option<&'a str>,
        proved: &'a BTreeSet<String>,
    ) -> Self {
        Self {
            document,
            audience,
            proved,
            as_of: None,
            asked_for_as_of: false,
            every_period_known: true,
            findings: Vec::new(),
        }
    }

    fn visible(&self, audience: Option<&str>) -> bool {
        audience.is_none() || audience == self.audience
    }

    fn entries(&self) -> Vec<&'a EntryKind> {
        self.document
            .entries
            .iter()
            .filter(|entry| self.visible(entry.audience.as_deref()))
            .map(|entry| &entry.kind)
            .collect()
    }

    fn run(mut self) -> CheckedView {
        let entries = self.entries();
        let mut resume = self.header(&entries);
        let skills: Vec<&Skill> = entries
            .iter()
            .filter_map(|entry| match entry {
                EntryKind::Skill(skill) => Some(skill),
                _ => None,
            })
            .collect();
        self.duplicate_names(&entries);

        let mut roles = Vec::new();
        let mut covered = Vec::new();
        for entry in &entries {
            match entry {
                EntryKind::Role(role) => {
                    if let Some(period) = self.period(&role.period) {
                        let wins = role
                            .wins
                            .iter()
                            .filter(|win| self.visible(win.audience.as_deref()))
                            .collect();
                        covered.push(period.interval);
                        roles.push(TimedRole { role, wins, period });
                    }
                }
                EntryKind::Education(education) => {
                    if let Some(period) = self.period(&education.period) {
                        covered.push(period.interval);
                        resume.education.push(model::Education {
                            school: education.school.clone(),
                            degree: education.degree.clone(),
                            area: education.area.clone(),
                            period,
                        });
                    }
                }
                EntryKind::Cert(cert) => {
                    if let Some(issued) = cert.issued {
                        self.not_after_as_of(issued);
                    }
                    resume.certs.push(model::Cert {
                        title: cert.title.clone(),
                        issuer: cert.issuer.clone(),
                        issued: cert.issued.map(|month| month.value),
                    });
                }
                EntryKind::Link(link) => resume.links.push(model::Link {
                    site: link.site.value.clone(),
                    url: link.url.clone(),
                }),
                EntryKind::Gap(gap) => {
                    if let Some(period) = self.period(&gap.period) {
                        resume.gaps.push(model::Gap {
                            period,
                            reason: gap.reason.clone(),
                        });
                    }
                }
                EntryKind::Field(_) | EntryKind::Skill(_) => {}
            }
        }

        self.borrows(&roles);
        for timed in &roles {
            self.wins(timed, &skills);
        }
        resume.skills = skills
            .iter()
            .map(|skill| self.skill(skill, &roles))
            .collect();
        if self.every_period_known {
            self.employment_gaps(&entries, &roles, &covered, &resume.gaps);
        }
        resume.roles = roles
            .iter()
            .map(|timed| checked_role(timed, &skills))
            .collect();

        let sound = !self.findings.iter().any(Finding::is_error);
        CheckedView {
            findings: self.findings,
            resume: sound.then_some(resume),
        }
    }

    // ---- header ----

    fn header(&mut self, entries: &[&'a EntryKind]) -> Resume {
        let mut resume = Resume {
            name: String::new(),
            as_of: None,
            headline: None,
            email: None,
            phone: None,
            location: None,
            website: None,
            summary: None,
            clearance: None,
            links: Vec::new(),
            skills: Vec::new(),
            roles: Vec::new(),
            gaps: Vec::new(),
            education: Vec::new(),
            certs: Vec::new(),
        };
        let mut given: Vec<Spanned<&'static str>> = Vec::new();
        for entry in entries {
            let EntryKind::Field(field) = entry else {
                continue;
            };
            if let Some(first) = given.iter().find(|key| key.value == field.key.value) {
                let message = format!("field `{}` is given more than once", field.key.value);
                let finding = Finding::error(Code::R0124, field.key.span, message)
                    .with_related(first.span, "first given here");
                self.findings.push(finding);
                continue;
            }
            given.push(field.key);
            match (&field.value, field.key.value) {
                (Value::Month(month), _) => resume.as_of = Some(*month),
                (Value::Text(text), "name") => resume.name.clone_from(text),
                (Value::Text(text), key) => {
                    let slot = match key {
                        "headline" => &mut resume.headline,
                        "email" => &mut resume.email,
                        "phone" => &mut resume.phone,
                        "location" => &mut resume.location,
                        "website" => &mut resume.website,
                        "summary" => &mut resume.summary,
                        _ => &mut resume.clearance,
                    };
                    *slot = Some(text.clone());
                }
                _ => {}
            }
        }
        if !given.iter().any(|key| key.value == "name") {
            let name = &self.document.name;
            self.findings.push(
                Finding::error(
                    Code::R0063,
                    name.span,
                    format!("missing field `name` in resume `{}`", name.value),
                )
                .with_help("add `name: \"...\";`"),
            );
        }
        self.as_of = resume.as_of;
        resume
    }

    fn duplicate_names(&mut self, entries: &[&'a EntryKind]) {
        let mut given: Vec<(&str, &Spanned<String>)> = Vec::new();
        for entry in entries {
            let (what, name) = match entry {
                EntryKind::Skill(skill) => ("skill", &skill.name),
                EntryKind::Role(role) => ("role", &role.name),
                EntryKind::Education(education) => ("education", &education.name),
                EntryKind::Cert(cert) => ("cert", &cert.name),
                EntryKind::Link(link) => ("link", &link.site),
                EntryKind::Field(_) | EntryKind::Gap(_) => continue,
            };
            let first = given
                .iter()
                .find(|(kind, other)| *kind == what && other.value == name.value);
            if let Some((_, first)) = first {
                self.findings.push(
                    Finding::error(
                        Code::R0428,
                        name.span,
                        format!("the {what} `{}` is defined more than once", name.value),
                    )
                    .with_related(first.span, "first defined here"),
                );
            } else {
                given.push((what, name));
            }
        }
    }

    // ---- time ----

    fn not_after_as_of(&mut self, month: Spanned<Month>) {
        let Some(as_of) = self.as_of else { return };
        if month.value > as_of {
            self.findings
                .push(after_as_of(month.span, month.value, as_of));
        }
    }

    fn period(&mut self, expr: &PeriodExpr) -> Option<Period> {
        let resolved = self.resolve(expr);
        if resolved.is_none() {
            self.every_period_known = false;
        }
        resolved
    }

    fn resolve(&mut self, expr: &PeriodExpr) -> Option<Period> {
        let (last, ongoing) = match (expr.end.value, self.as_of) {
            (End::At(month), _) => (month, false),
            (End::Present, Some(as_of)) => (as_of, true),
            (End::Present, None) => {
                if !self.asked_for_as_of {
                    self.asked_for_as_of = true;
                    self.findings.push(
                        Finding::error(
                            Code::R0282,
                            expr.end.span,
                            "`present` needs to know when the resume was written",
                        )
                        .with_label("cannot tell when this is")
                        .with_help("add `as_of: YYYY-MM;` to the resume"),
                    );
                }
                return None;
            }
        };
        let start = expr.start.value;
        let interval = Interval {
            start,
            end: if expr.inclusive { last.next() } else { last },
        };
        if let Some(as_of) = self.as_of
            && start > as_of
        {
            self.findings
                .push(after_as_of(expr.start.span, start, as_of));
            return None;
        }
        if interval.is_empty() {
            let (code, message) = if expr.inclusive {
                (Code::R0030, "this period ends before it starts")
            } else {
                (Code::R0579, "this period contains no months")
            };
            let finding = Finding::error(code, expr.span(), message);
            self.findings.push(if start == last {
                finding.with_help("`..` excludes the last month; use `..=` to include it")
            } else {
                finding
            });
            return None;
        }
        if let Some(as_of) = self.as_of
            && interval.end.previous() > as_of
        {
            self.findings
                .push(after_as_of(expr.end.span, interval.end.previous(), as_of));
            return None;
        }
        Some(Period {
            interval,
            until: last,
            ongoing,
        })
    }

    // ---- roles ----

    fn borrows(&mut self, roles: &[TimedRole<'a>]) {
        for timed in roles {
            let role = timed.role;
            if role.kind.value == Kind::FullTime && !role.exclusive {
                self.findings.push(
                    Finding::error(
                        Code::R0596,
                        role.kind.span,
                        format!("`{}` must borrow `FullTime` as mutable", role.name.value),
                    )
                    .with_label("full time is never shared")
                    .with_help("write `&mut FullTime`, or pick another kind"),
                );
            }
        }
        for (index, later) in roles.iter().enumerate() {
            for earlier in roles.iter().take(index) {
                if let Some(conflict) = conflict(earlier, later) {
                    self.findings.push(conflict);
                }
            }
        }
    }

    fn wins(&mut self, timed: &TimedRole<'a>, skills: &[&'a Skill]) {
        for win in &timed.wins {
            match (&win.metric, win.unsafety) {
                (None, None) => self.findings.push(
                    Finding::error(
                        Code::R0133,
                        win.text.span,
                        "a win with no metric is unsafe and requires `unsafe`",
                    )
                    .with_label("trust me")
                    .with_help("add `{ metric: 40%; }`, or write `unsafe win`"),
                ),
                (Some(_), Some(unsafety)) => self.findings.push(
                    Finding::lint(Lint::UnusedUnsafe, unsafety, "unnecessary `unsafe` win")
                        .with_help("it has a metric; remove `unsafe`"),
                ),
                _ => {}
            }
            for name in &win.proves {
                match skills.iter().find(|skill| skill.name.value == name.value) {
                    None => {
                        let finding = self.unresolved(name, skills);
                        self.findings.push(finding);
                    }
                    Some(skill) if win.unsafety.is_none() => {
                        self.findings.extend(outlived(timed, name, skill));
                    }
                    Some(_) => {}
                }
            }
        }
    }

    fn unresolved(&self, name: &Spanned<String>, skills: &[&Skill]) -> Finding {
        let finding = Finding::error(
            Code::R0425,
            name.span,
            format!("cannot find skill `{}` in this resume", name.value),
        );
        let elsewhere = self
            .document
            .entries
            .iter()
            .find_map(|entry| match &entry.kind {
                EntryKind::Skill(skill) if skill.name.value == name.value => {
                    Some((skill.name.span, entry.audience.as_deref()?))
                }
                _ => None,
            });
        if let Some((span, audience)) = elsewhere {
            return finding
                .with_related(span, format!("declared for audience `{audience}` only"))
                .with_help("give the win the same audience, or the skill no audience");
        }
        match closest(
            &name.value,
            skills.iter().map(|skill| skill.name.value.as_str()),
        ) {
            Some(near) => finding.with_help(format!("did you mean `{near}`?")),
            None => finding.with_help(format!("declare it: `skill {};`", name.value)),
        }
    }

    // ---- skills ----

    fn skill(&mut self, skill: &Skill, roles: &[TimedRole<'a>]) -> model::Skill {
        let name = &skill.name.value;
        if let Some(since) = skill.since {
            self.not_after_as_of(since);
        }
        if !self.proved.contains(name) {
            self.findings.push(
                Finding::lint(
                    Lint::DeadCode,
                    skill.name.span,
                    format!("skill `{name}` is never proved"),
                )
                .with_help(format!("add `proves [{name}]` to a win, or remove it")),
            );
        }
        let proving: Vec<&TimedRole> = roles.iter().filter(|timed| proves(timed, name)).collect();
        let found = evidence(
            proving.iter().map(|timed| timed.period.interval),
            skill.since.map(|since| since.value),
        );
        if let Some(claim) = skill.claim
            && self.every_period_known
        {
            if found < claim.value {
                let mut finding = Finding::error(
                    Code::R0308,
                    claim.span,
                    format!(
                        "mismatched experience: `{name}` claims {}, the evidence shows {}",
                        claim.value, found
                    ),
                )
                .with_label(format!("expected at most {found}, found {}", claim.value));
                for timed in &proving {
                    let interval = timed.period.interval;
                    finding = finding.with_related(
                        timed.role.period.span(),
                        format!("`{}` proves {}", timed.role.name.value, interval.tenure()),
                    );
                }
                if proving.is_empty() {
                    finding = finding.with_note(format!("no win proves `{name}`"));
                } else if overlapping(&proving) {
                    finding = finding.with_note("months that overlap count once");
                }
                if let Some(since) = skill.since {
                    finding =
                        finding.with_note(format!("months before {} do not count", since.value));
                }
                self.findings.push(finding);
            } else if found.months() >= claim.value.months().saturating_add(12) {
                self.findings.push(
                    Finding::lint(
                        Lint::Underclaim,
                        claim.span,
                        format!(
                            "`{name}` claims {}, but the evidence shows {found}",
                            claim.value
                        ),
                    )
                    .with_help(format!("you can claim {} years", found.whole_years())),
                );
            }
        }
        model::Skill {
            label: label_of(skill),
            since: skill.since.map(|since| since.value),
            claim: skill.claim.map(|claim| claim.value),
            evidence: found,
        }
    }

    // ---- gaps ----

    fn employment_gaps(
        &mut self,
        entries: &[&'a EntryKind],
        roles: &[TimedRole<'a>],
        covered: &[Interval],
        declared: &[model::Gap],
    ) {
        let start = roles.iter().map(|timed| timed.period.interval.start).min();
        let end = roles.iter().map(|timed| timed.period.interval.end).max();
        let window = match (start, end) {
            (Some(start), Some(end)) => Interval {
                start,
                end: self.as_of.unwrap_or(end).max(end),
            },
            _ => Interval {
                start: Month::from_ordinal(0),
                end: Month::from_ordinal(0),
            },
        };
        let found = gaps(covered.iter().copied(), window);
        for gap in &found {
            if declared
                .iter()
                .any(|declared| declared.period.interval.contains(*gap))
            {
                continue;
            }
            let before = roles
                .iter()
                .filter(|timed| timed.period.interval.end <= gap.end)
                .max_by_key(|timed| timed.period.interval.end);
            let Some(before) = before else { continue };
            self.findings.push(
                Finding::lint(
                    Lint::Gap,
                    before.role.period.span(),
                    format!("nothing covers {gap} ({})", gap.tenure()),
                )
                .with_help(format!(
                    "explain it: `#[expect(gap, reason = \"...\")] gap {}..{};`",
                    gap.start.iso(),
                    gap.end.iso()
                )),
            );
        }
        let spans = entries.iter().filter_map(|entry| match entry {
            EntryKind::Gap(gap) => Some(gap.period.span()),
            _ => None,
        });
        for (span, gap) in spans.zip(declared) {
            let interval = gap.period.interval;
            let occupied = covered.iter().any(|block| block.overlaps(interval));
            if occupied || !found.iter().any(|gap| interval.contains(*gap)) {
                self.findings.push(
                    Finding::lint(
                        Lint::UnfulfilledLintExpectations,
                        span,
                        "this gap expectation is unfulfilled",
                    )
                    .with_note(if occupied {
                        "a role or education covers part of it"
                    } else {
                        "there is no whole gap of 3 or more months here"
                    }),
                );
            }
        }
    }
}

fn after_as_of(span: TokenSpan, month: Month, as_of: Month) -> Finding {
    Finding::error(Code::R0381, span, format!("{month} has not happened yet"))
        .with_label(format!("after `as_of`, which is {}", as_of.iso()))
}

/// Whether a role proves a skill (spec section 3).
fn proves(timed: &TimedRole<'_>, name: &str) -> bool {
    timed
        .wins
        .iter()
        .filter(|win| win.unsafety.is_none())
        .flat_map(|win| &win.proves)
        .any(|skill| skill.value == name)
}

/// Whether any two of the roles share a month.
fn overlapping(roles: &[&TimedRole<'_>]) -> bool {
    roles.iter().enumerate().any(|(index, later)| {
        roles
            .iter()
            .take(index)
            .any(|earlier| earlier.period.interval.overlaps(later.period.interval))
    })
}

/// The borrow conflict between two roles, if there is one (spec section 4).
fn conflict(earlier: &TimedRole<'_>, later: &TimedRole<'_>) -> Option<Finding> {
    let kind = later.role.kind.value;
    let shared = earlier.period.interval.intersection(later.period.interval);
    if earlier.role.kind.value != kind || shared.is_empty() {
        return None;
    }
    // A shared `FullTime` is already R0596; treat it as what it should be.
    let exclusive = |role: &Role| role.exclusive || kind == Kind::FullTime;
    let (code, message) = match (exclusive(earlier.role), exclusive(later.role)) {
        (false, false) => return None,
        (true, true) => (
            Code::R0499,
            format!(
                "cannot borrow your time as `&mut {}` more than once at a time",
                kind.name()
            ),
        ),
        _ => (
            Code::R0502,
            format!("cannot borrow `{}` as both mutable and shared", kind.name()),
        ),
    };
    let held = |name: &str| format!("`{name}` holds it for {shared} ({})", shared.tenure());
    Some(
        Finding::error(code, later.role.kind.span, message)
            .with_label(format!("`{}` borrows it again", later.role.name.value))
            .with_related(earlier.role.kind.span, held(&earlier.role.name.value))
            .with_help("fix a date, or make one of them another kind of role"),
    )
}

/// R0597: the role ended before the skill began.
fn outlived(timed: &TimedRole<'_>, name: &Spanned<String>, skill: &Skill) -> Option<Finding> {
    let since = skill.since?;
    let end = timed.period.interval.end;
    (end <= since.value).then(|| {
        Finding::error(
            Code::R0597,
            name.span,
            format!("`{}` does not live long enough", name.value),
        )
        .with_label(format!(
            "`{}` ended in {}, before you knew this",
            timed.role.name.value, timed.period.until
        ))
        .with_related(since.span, format!("`{}` begins here", name.value))
        .with_help("fix `since`, the role's period, or the `proves` list")
    })
}

fn label_of(skill: &Skill) -> String {
    skill
        .label
        .clone()
        .unwrap_or_else(|| skill.name.value.clone())
}

fn checked_role(timed: &TimedRole<'_>, skills: &[&Skill]) -> model::Role {
    let role = timed.role;
    model::Role {
        kind: role.kind.value,
        org: role.org.clone(),
        title: role.title.clone(),
        location: role.location.clone(),
        period: timed.period,
        summary: role.summary.clone(),
        wins: timed
            .wins
            .iter()
            .map(|win| model::Win {
                text: win.text.value.clone(),
                detail: win.detail.clone(),
                metric: win.metric.as_ref().map(|metric| metric.value.clone()),
                proves: win
                    .proves
                    .iter()
                    .filter_map(|name| skills.iter().find(|skill| skill.name.value == name.value))
                    .map(|skill| label_of(skill))
                    .collect(),
                is_unsafe: win.unsafety.is_some(),
            })
            .collect(),
    }
}
