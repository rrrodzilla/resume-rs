//! Damaged input must be reported, never panicked on.

use proptest::prelude::*;
use resume_rs_core::{check_source, render_diagnostic};

const EXAMPLE: &str = include_str!("../../../examples/ferris.resume");

proptest! {
    #[test]
    fn damaged_resumes_are_accepted_or_explained(
        start in 0..EXAMPLE.len(),
        length in 0usize..40,
        insert in "[ -~]{0,6}",
    ) {
        let end = (start + length).min(EXAMPLE.len());
        let damaged = format!("{}{insert}{}", &EXAMPLE[..start], &EXAMPLE[end..]);
        let outcome = check_source(&damaged);
        let rejected = outcome.diagnostics.iter().any(|finding| finding.is_error());
        prop_assert_eq!(outcome.resume.is_none(), rejected);
        for finding in &outcome.diagnostics {
            prop_assert!(!render_diagnostic("x", &damaged, finding).is_empty());
        }
    }
}
