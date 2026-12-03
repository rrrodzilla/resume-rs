//! The macro and the file reader must agree.

use resume_rs::{check_source, resume};

macro_rules! both {
    ($($token:tt)*) => {
        (resume! { $($token)* }, check_source(stringify!($($token)*)).resume)
    };
}

#[test]
fn the_macro_and_the_file_reader_build_the_same_resume() {
    let (from_macro, from_text) = both! {
        resume ferris {
            name: "Ferris \"The Crab\" Crabsworth";
            as_of: 2026-12;
            headline: r#"Raw "string""#;
            pub(recruiter) phone: "+1 555 0100";
            link GitHub: "https://github.com/example";
            #[cfg(audience = "federal")]
            clearance: "Public Trust";

            skill rust { label: "Rust"; since: 2016-03; claim: 5 years; }

            /// Two lines
            /// of summary.
            role acme: &mut FullTime {
                title: "Staff Engineer";
                org: "Acme";
                location: "Remote";
                period: 2021-08..=present;
                /// Detail.
                win "Cut p99 latency by 40%" proves [rust] { metric: 40%; }
                win "Served users" { metric: 12_000 users; }
                win "Kept it up" { metric: 99.95%; }
                unsafe win "Transformed engineering culture";
            }
            #[expect(gap, reason = "Leave")]
            gap 2020-08..2021-08;
            role hooli: &Contract {
                title: "Engineer"; org: "Hooli"; period: 2019-08..2020-08;
            }
            education reef { school: "Reef"; degree: "B.S."; area: "CS"; period: 2012-09..2016-06; }
            cert cka { title: "CKA"; issuer: "CNCF"; issued: 2023-04; }
        }
    };
    assert_eq!(Some(from_macro), from_text);
}
