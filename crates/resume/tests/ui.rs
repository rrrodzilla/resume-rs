//! What rustc says when it rejects a resume.

#[test]
fn rustc_rejects_contradictions() {
    trybuild::TestCases::new().compile_fail("tests/ui/*.rs");
}
