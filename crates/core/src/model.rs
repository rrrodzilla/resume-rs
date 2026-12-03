//! A resume that has been checked: plain data with no spans.

use crate::time::{Month, Period, Tenure};
use std::fmt;

/// What a role takes from you. See spec section 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A full-time job.
    FullTime,
    /// A part-time job.
    PartTime,
    /// Contract work.
    Contract,
    /// An advisory seat.
    Advisory,
    /// Volunteer work.
    Volunteer,
    /// Open source work.
    OpenSource,
    /// An internship.
    Internship,
    /// Founding a company.
    Founder,
}

impl Kind {
    /// Every kind.
    pub const ALL: [Self; 8] = [
        Self::FullTime,
        Self::PartTime,
        Self::Contract,
        Self::Advisory,
        Self::Volunteer,
        Self::OpenSource,
        Self::Internship,
        Self::Founder,
    ];

    /// The name used in source.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::FullTime => "FullTime",
            Self::PartTime => "PartTime",
            Self::Contract => "Contract",
            Self::Advisory => "Advisory",
            Self::Volunteer => "Volunteer",
            Self::OpenSource => "OpenSource",
            Self::Internship => "Internship",
            Self::Founder => "Founder",
        }
    }

    /// The name shown to readers, when it is worth showing.
    #[must_use]
    pub const fn label(self) -> Option<&'static str> {
        match self {
            Self::FullTime => None,
            Self::PartTime => Some("part-time"),
            Self::Contract => Some("contract"),
            Self::Advisory => Some("advisory"),
            Self::Volunteer => Some("volunteer"),
            Self::OpenSource => Some("open source"),
            Self::Internship => Some("internship"),
            Self::Founder => Some("founder"),
        }
    }
}

/// One audience's resume.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resume {
    /// Full name.
    pub name: String,
    /// The month the resume speaks from.
    pub as_of: Option<Month>,
    /// One-line description.
    pub headline: Option<String>,
    /// Email address.
    pub email: Option<String>,
    /// Phone number.
    pub phone: Option<String>,
    /// City or region.
    pub location: Option<String>,
    /// Website address.
    pub website: Option<String>,
    /// Opening paragraph.
    pub summary: Option<String>,
    /// Security clearance.
    pub clearance: Option<String>,
    /// Profiles elsewhere.
    pub links: Vec<Link>,
    /// Skills, in source order.
    pub skills: Vec<Skill>,
    /// Roles, in source order.
    pub roles: Vec<Role>,
    /// Explained gaps.
    pub gaps: Vec<Gap>,
    /// Education, in source order.
    pub education: Vec<Education>,
    /// Certifications, in source order.
    pub certs: Vec<Cert>,
}

/// A profile on another site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// Site name.
    pub site: String,
    /// Address.
    pub url: String,
}

/// A skill and what backs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    /// The name shown to readers.
    pub label: String,
    /// First used.
    pub since: Option<Month>,
    /// Experience claimed. Never more than `evidence`.
    pub claim: Option<Tenure>,
    /// Experience proved. See spec section 3.
    pub evidence: Tenure,
}

/// A job or similar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Role {
    /// What it takes from you.
    pub kind: Kind,
    /// Organization.
    pub org: String,
    /// Job title.
    pub title: String,
    /// City or region.
    pub location: Option<String>,
    /// When.
    pub period: Period,
    /// Doc comment.
    pub summary: Option<String>,
    /// Accomplishments, in source order.
    pub wins: Vec<Win>,
}

/// An accomplishment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Win {
    /// What happened.
    pub text: String,
    /// Doc comment.
    pub detail: Option<String>,
    /// The number behind it. Always present unless `is_unsafe`.
    pub metric: Option<String>,
    /// Labels of the skills it proves.
    pub proves: Vec<String>,
    /// Whether the author asked to be taken at their word.
    pub is_unsafe: bool,
}

/// An explained gap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    /// When.
    pub period: Period,
    /// Why.
    pub reason: String,
}

/// A course of study.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Education {
    /// School.
    pub school: String,
    /// Degree.
    pub degree: Option<String>,
    /// Field of study.
    pub area: Option<String>,
    /// When.
    pub period: Period,
}

/// A certification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cert {
    /// Title.
    pub title: String,
    /// Issuer.
    pub issuer: String,
    /// When it was issued.
    pub issued: Option<Month>,
}

/// A resume that passed every check, for every audience.
///
/// The only ways to get one are the `resume!` macro and the checker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedResume {
    default: Resume,
    tailored: Vec<(String, Resume)>,
}

impl ValidatedResume {
    /// Assembles a resume that has already been checked.
    ///
    /// For the checker and for code generated by `resume!`. Calling it by hand
    /// is the resume equivalent of `unsafe`.
    #[doc(hidden)]
    #[must_use]
    pub const fn __from_checked(default: Resume, tailored: Vec<(String, Resume)>) -> Self {
        Self { default, tailored }
    }

    /// The default view and then each audience's.
    #[doc(hidden)]
    #[must_use]
    pub fn __parts(&self) -> (&Resume, &[(String, Resume)]) {
        (&self.default, &self.tailored)
    }

    /// What someone who is in no particular audience sees.
    #[must_use]
    pub const fn view(&self) -> View<'_> {
        View {
            resume: &self.default,
        }
    }

    /// What `audience` sees.
    ///
    /// # Errors
    ///
    /// [`UnknownAudience`] if the source never mentions `audience`.
    pub fn view_for(&self, audience: &str) -> Result<View<'_>, UnknownAudience> {
        self.tailored
            .iter()
            .find(|(name, _)| name == audience)
            .map(|(_, resume)| View { resume })
            .ok_or_else(|| UnknownAudience {
                requested: audience.to_owned(),
                known: self.audiences().map(str::to_owned).collect(),
            })
    }

    /// The audiences the source mentions.
    pub fn audiences(&self) -> impl Iterator<Item = &str> {
        self.tailored.iter().map(|(name, _)| name.as_str())
    }
}

/// A checked resume as one audience sees it. Renderers accept only this.
#[derive(Debug, Clone, Copy)]
pub struct View<'a> {
    resume: &'a Resume,
}

impl<'a> View<'a> {
    /// The contents.
    #[must_use]
    pub const fn resume(self) -> &'a Resume {
        self.resume
    }
}

/// An audience the source never mentions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownAudience {
    /// The audience asked for.
    pub requested: String,
    /// The audiences there are.
    pub known: Vec<String>,
}

impl fmt::Display for UnknownAudience {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "this resume has no audience `{}`", self.requested)?;
        if self.known.is_empty() {
            f.write_str("; it mentions none")
        } else {
            write!(f, "; it has `{}`", self.known.join("`, `"))
        }
    }
}

impl std::error::Error for UnknownAudience {}
