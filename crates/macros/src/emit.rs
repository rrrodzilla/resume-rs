//! Writes a checked resume as the Rust expression that rebuilds it.

use proc_macro2::{Ident, Span, TokenStream};
use quote::quote;
use resume_rs_core::ValidatedResume;
use resume_rs_core::model::{Cert, Education, Gap, Link, Resume, Role, Skill, Win};
use resume_rs_core::time::{Interval, Month, Period, Tenure};

/// The expression for a whole checked resume.
pub(crate) fn resume(checked: &ValidatedResume) -> TokenStream {
    let (default, tailored) = checked.__parts();
    let default = view(default);
    let tailored = tailored.iter().map(|(audience, resume)| {
        let resume = view(resume);
        quote!((::std::string::String::from(#audience), #resume))
    });
    quote!(::resume_rs::__private::ValidatedResume::__from_checked(
        #default,
        ::std::vec![#(#tailored),*],
    ))
}

fn view(resume: &Resume) -> TokenStream {
    let name = string(&resume.name);
    let as_of = option(resume.as_of.map(month));
    let headline = text(resume.headline.as_ref());
    let email = text(resume.email.as_ref());
    let phone = text(resume.phone.as_ref());
    let location = text(resume.location.as_ref());
    let website = text(resume.website.as_ref());
    let summary = text(resume.summary.as_ref());
    let clearance = text(resume.clearance.as_ref());
    let links = list(&resume.links, link);
    let skills = list(&resume.skills, skill);
    let roles = list(&resume.roles, role);
    let gaps = list(&resume.gaps, gap);
    let education = list(&resume.education, study);
    let certs = list(&resume.certs, cert);
    quote!(::resume_rs::__private::model::Resume {
        name: #name,
        as_of: #as_of,
        headline: #headline,
        email: #email,
        phone: #phone,
        location: #location,
        website: #website,
        summary: #summary,
        clearance: #clearance,
        links: #links,
        skills: #skills,
        roles: #roles,
        gaps: #gaps,
        education: #education,
        certs: #certs,
    })
}

fn link(link: &Link) -> TokenStream {
    let (site, url) = (string(&link.site), string(&link.url));
    quote!(::resume_rs::__private::model::Link { site: #site, url: #url })
}

fn skill(skill: &Skill) -> TokenStream {
    let label = string(&skill.label);
    let since = option(skill.since.map(month));
    let claim = option(skill.claim.map(tenure));
    let evidence = tenure(skill.evidence);
    quote!(::resume_rs::__private::model::Skill {
        label: #label,
        since: #since,
        claim: #claim,
        evidence: #evidence,
    })
}

fn role(role: &Role) -> TokenStream {
    let kind = Ident::new(role.kind.name(), Span::call_site());
    let org = string(&role.org);
    let title = string(&role.title);
    let location = text(role.location.as_ref());
    let when = period(role.period);
    let summary = text(role.summary.as_ref());
    let wins = list(&role.wins, win);
    quote!(::resume_rs::__private::model::Role {
        kind: ::resume_rs::__private::model::Kind::#kind,
        org: #org,
        title: #title,
        location: #location,
        period: #when,
        summary: #summary,
        wins: #wins,
    })
}

fn win(win: &Win) -> TokenStream {
    let what = string(&win.text);
    let detail = text(win.detail.as_ref());
    let metric = text(win.metric.as_ref());
    let proves = list(&win.proves, |skill| string(skill));
    let is_unsafe = win.is_unsafe;
    quote!(::resume_rs::__private::model::Win {
        text: #what,
        detail: #detail,
        metric: #metric,
        proves: #proves,
        is_unsafe: #is_unsafe,
    })
}

fn gap(gap: &Gap) -> TokenStream {
    let when = period(gap.period);
    let reason = string(&gap.reason);
    quote!(::resume_rs::__private::model::Gap { period: #when, reason: #reason })
}

fn study(study: &Education) -> TokenStream {
    let school = string(&study.school);
    let degree = text(study.degree.as_ref());
    let area = text(study.area.as_ref());
    let when = period(study.period);
    quote!(::resume_rs::__private::model::Education {
        school: #school,
        degree: #degree,
        area: #area,
        period: #when,
    })
}

fn cert(cert: &Cert) -> TokenStream {
    let title = string(&cert.title);
    let issuer = string(&cert.issuer);
    let issued = option(cert.issued.map(month));
    quote!(::resume_rs::__private::model::Cert {
        title: #title,
        issuer: #issuer,
        issued: #issued,
    })
}

fn period(period: Period) -> TokenStream {
    let Interval { start, end } = period.interval;
    let (start, end) = (month(start), month(end));
    let until = month(period.until);
    let ongoing = period.ongoing;
    quote!(::resume_rs::__private::time::Period {
        interval: ::resume_rs::__private::time::Interval { start: #start, end: #end },
        until: #until,
        ongoing: #ongoing,
    })
}

fn month(month: Month) -> TokenStream {
    let ordinal = month.ordinal();
    quote!(::resume_rs::__private::time::Month::from_ordinal(#ordinal))
}

fn tenure(tenure: Tenure) -> TokenStream {
    let months = tenure.months();
    quote!(::resume_rs::__private::time::Tenure::from_months(#months))
}

fn string(text: &str) -> TokenStream {
    quote!(::std::string::String::from(#text))
}

fn text(text: Option<&String>) -> TokenStream {
    option(text.map(|text| string(text)))
}

fn option(value: Option<TokenStream>) -> TokenStream {
    match value {
        Some(value) => quote!(::std::option::Option::Some(#value)),
        None => quote!(::std::option::Option::None),
    }
}

fn list<T>(items: &[T], emit: impl Fn(&T) -> TokenStream) -> TokenStream {
    let items = items.iter().map(emit);
    quote!(::std::vec![#(#items),*])
}
