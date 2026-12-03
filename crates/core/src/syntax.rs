//! The syntax tree: what the source says, with spans.

use crate::diagnostic::TokenSpan;
use crate::lint::{Level, Target};
use crate::model::Kind;
use crate::time::{Month, Tenure};

/// A value and where it came from.
#[derive(Debug, Clone, Copy)]
pub struct Spanned<T> {
    /// The value.
    pub value: T,
    /// Where it is.
    pub span: TokenSpan,
}

/// A whole resume.
#[derive(Debug, Clone)]
pub struct Document {
    /// The name after `resume`.
    pub name: Spanned<String>,
    /// Lint levels, in source order.
    pub levels: Vec<(Target, Level)>,
    /// Everything inside, in source order.
    pub entries: Vec<Entry>,
}

/// Something at the top level of a resume.
#[derive(Debug, Clone)]
pub struct Entry {
    /// Who it is for. `None` is everyone.
    pub audience: Option<String>,
    /// What it is.
    pub kind: EntryKind,
}

/// The kinds of [`Entry`].
#[derive(Debug, Clone)]
pub enum EntryKind {
    /// `email: "..."`
    Field(Field),
    /// `skill rust;`
    Skill(Skill),
    /// `role acme: &mut FullTime { ... }`
    Role(Role),
    /// `education mit { ... }`
    Education(Education),
    /// `cert cka { ... }`
    Cert(Cert),
    /// `link github: "..."`
    Link(Link),
    /// `gap A..B;`
    Gap(Gap),
}

/// The value of a field.
#[derive(Debug, Clone)]
pub enum Value {
    /// A string.
    Text(String),
    /// `2021-08`
    Month(Month),
    /// `2021-08..present`
    Period(PeriodExpr),
    /// `8 years`
    Tenure(Tenure),
    /// `40%`, already as text.
    Metric(String),
}

/// A top-level field.
#[derive(Debug, Clone)]
pub struct Field {
    /// Its name.
    pub key: Spanned<&'static str>,
    /// Its value.
    pub value: Value,
    /// Where the value is.
    pub value_span: TokenSpan,
}

/// The end of a period.
#[derive(Debug, Clone, Copy)]
pub enum End {
    /// A month.
    At(Month),
    /// `present`
    Present,
}

/// A period as written.
#[derive(Debug, Clone, Copy)]
pub struct PeriodExpr {
    /// First month.
    pub start: Spanned<Month>,
    /// Whether it was written `..=`.
    pub inclusive: bool,
    /// Last month, or the one after.
    pub end: Spanned<End>,
}

impl PeriodExpr {
    /// Where the whole period is.
    #[must_use]
    pub const fn span(&self) -> TokenSpan {
        self.start.span.to(self.end.span)
    }
}

/// A skill.
#[derive(Debug, Clone)]
pub struct Skill {
    /// Its name.
    pub name: Spanned<String>,
    /// How it is shown.
    pub label: Option<String>,
    /// First used.
    pub since: Option<Spanned<Month>>,
    /// Experience claimed.
    pub claim: Option<Spanned<Tenure>>,
}

/// A role.
#[derive(Debug, Clone)]
pub struct Role {
    /// Its name.
    pub name: Spanned<String>,
    /// Whether it was written `&mut`.
    pub exclusive: bool,
    /// What it borrows. The span covers the whole borrow.
    pub kind: Spanned<Kind>,
    /// Organization.
    pub org: String,
    /// Job title.
    pub title: String,
    /// City or region.
    pub location: Option<String>,
    /// When.
    pub period: PeriodExpr,
    /// Doc comment.
    pub summary: Option<String>,
    /// Accomplishments.
    pub wins: Vec<Win>,
}

/// An accomplishment.
#[derive(Debug, Clone)]
pub struct Win {
    /// Who it is for.
    pub audience: Option<String>,
    /// Where `unsafe` is, if it was written.
    pub unsafety: Option<TokenSpan>,
    /// What happened.
    pub text: Spanned<String>,
    /// Doc comment.
    pub detail: Option<String>,
    /// Skills it proves.
    pub proves: Vec<Spanned<String>>,
    /// The number behind it.
    pub metric: Option<Spanned<String>>,
}

/// A course of study.
#[derive(Debug, Clone)]
pub struct Education {
    /// Its name.
    pub name: Spanned<String>,
    /// School.
    pub school: String,
    /// Degree.
    pub degree: Option<String>,
    /// Field of study.
    pub area: Option<String>,
    /// When.
    pub period: PeriodExpr,
}

/// A certification.
#[derive(Debug, Clone)]
pub struct Cert {
    /// Its name.
    pub name: Spanned<String>,
    /// Title.
    pub title: String,
    /// Issuer.
    pub issuer: String,
    /// When it was issued.
    pub issued: Option<Spanned<Month>>,
}

/// A profile elsewhere.
#[derive(Debug, Clone)]
pub struct Link {
    /// Site.
    pub site: Spanned<String>,
    /// Address.
    pub url: String,
}

/// A declared gap.
#[derive(Debug, Clone)]
pub struct Gap {
    /// When.
    pub period: PeriodExpr,
    /// Why.
    pub reason: String,
}
