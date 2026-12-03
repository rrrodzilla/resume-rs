//! A panic is a bug in this program, so say so and make it easy to report.

use crate::args::NAME;
use std::io::Write as _;
use std::panic::PanicHookInfo;

/// Replaces the usual panic message with one that asks for a report.
pub fn report_panics() {
    std::panic::set_hook(Box::new(|panic: &PanicHookInfo<'_>| {
        let place = panic
            .location()
            .map_or_else(String::new, ToString::to_string);
        let message = panic
            .payload()
            .downcast_ref::<&str>()
            .map(|text| (*text).to_owned())
            .or_else(|| panic.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        // If standard error is closed there is nobody to tell.
        let _ = writeln!(std::io::stderr(), "{}", report(&message, &place));
    }));
}

/// The message may quote a resume, so it is shown but not put in the link.
fn report(message: &str, place: &str) -> String {
    let version = env!("CARGO_PKG_VERSION");
    let title = format!("Crash in {NAME} {version} at {place}");
    format!(
        "error: {NAME} crashed, which is a bug: {message}
  Version: {version}, {os} {arch}
  Place: {place}
  help: please report it, with the command you ran:
  {repository}/issues/new?title={title}",
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        repository = env!("CARGO_PKG_REPOSITORY"),
        title = percent_encoded(&title),
    )
}

fn percent_encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_report_has_a_link_without_the_message() {
        let report = report("secret name", "src/main.rs:1:2");
        let link = report.lines().last().unwrap_or_default();
        assert!(report.contains("secret name"));
        assert!(
            link.contains("/issues/new?title=Crash%20in%20resumec%20"),
            "{link}"
        );
        assert!(link.ends_with("at%20src%2Fmain.rs%3A1%3A2"), "{link}");
        assert!(!link.contains("secret"));
    }
}
