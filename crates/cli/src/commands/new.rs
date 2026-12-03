//! `resumec new`

use crate::args::{NAME, NewArgs};
use crate::console::Console;
use crate::failure::Failure;
use crate::file;
use crate::source::{is_standard, quoted};
use resume_rs::time::Month;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const SECONDS_PER_DAY: u64 = 86_400;

/// Writes a starting point that already compiles.
pub fn run(args: &NewArgs, console: &Console) -> Result<(), Failure> {
    if args.name.trim().is_empty() {
        return Err(Failure::BlankName);
    }
    let today = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let text = template(
        &identifier(&args.file),
        &args.name,
        month_of_day(today.as_secs() / SECONDS_PER_DAY),
    );
    if is_standard(&args.file) {
        return console.result(text.as_bytes());
    }
    if args.force {
        file::replace(&args.file, text.as_bytes())?;
    } else {
        file::create(&args.file, text.as_bytes())?;
    }
    console.status("Created", &quoted(&args.file));
    console.next_step(&format!("{NAME} check {}", quoted(&args.file)));
    Ok(())
}

fn template(identifier: &str, name: &str, as_of: Month) -> String {
    let began = Month::from_ordinal(as_of.ordinal() - 24).iso();
    let as_of = as_of.iso();
    format!(
        r#"// A resume is a program. If it contradicts itself, it does not compile.
resume {identifier} {{
    name: {name:?};
    as_of: {as_of};
    headline: "What you do, in a few words";
    email: "you@example.com";

    // Only in `{NAME} build --audience recruiter`.
    pub(recruiter) phone: "+1 555 0100";

    // A claim cannot exceed its evidence, and a win is what proves a skill.
    skill rust {{ label: "Rust"; claim: 2 years; }}

    role current: &mut FullTime {{
        title: "Your Title";
        org: "Your Employer";
        period: {began}..present;

        win "What you achieved, with a number behind it" proves [rust] {{ metric: 40%; }}
        // No number? Then say so: unsafe win "Transformed engineering culture";
    }}
}}
"#
    )
}

/// A name for the resume, from the name of its file.
fn identifier(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let name: String = stem
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if name.starts_with(|c: char| c.is_ascii_lowercase()) {
        name
    } else {
        "me".to_owned()
    }
}

/// The month that a day falls in, counting days from 1970-01-01.
///
/// This is the standard conversion that starts each year in March, so that the
/// leap day comes last.
fn month_of_day(days: u64) -> Month {
    let days = u32::try_from(days).unwrap_or_default() + 719_468;
    let era = days / 146_097;
    let day_of_era = days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    // March of the shifted year is month 2 of the calendar year, from zero.
    Month::from_ordinal((era * 400 + year_of_era) * 12 + shifted_month + 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use resume_rs::check_source;

    #[test]
    fn days_become_months() {
        for (days, month) in [
            (0, "1970-01"),
            (30, "1970-01"),
            (31, "1970-02"),
            (58, "1970-02"),
            (59, "1970-03"),
            (364, "1970-12"),
            (365, "1971-01"),
            (11_015, "2000-02"),
            (11_016, "2000-02"),
            (11_017, "2000-03"),
            (20_790, "2026-12"),
        ] {
            assert_eq!(month_of_day(days).iso(), month, "day {days}");
        }
    }

    #[test]
    fn the_template_compiles_without_warnings_whatever_the_name() {
        for name in [
            "Ferris",
            "Ferris \"The Crab\" O'Crab",
            "Łukasz \\ Żółć",
            "a\nb",
            "🦀",
        ] {
            for days in [0, 20_425, 40_000] {
                let source = template("me", name, month_of_day(days));
                let outcome = check_source(&source);
                assert_eq!(outcome.diagnostics, [], "{source}");
                let resume = outcome.resume.expect("it compiles");
                assert_eq!(resume.view().resume().name, name);
            }
        }
    }

    #[test]
    fn file_names_become_identifiers() {
        assert_eq!(identifier(Path::new("a/Ferris-Work.resume")), "ferris_work");
        assert_eq!(identifier(Path::new("2026.resume")), "me");
        assert_eq!(identifier(Path::new("日本.resume")), "me");
    }
}
