//! The `resume!` macro. Use it through the `resume-rs` crate.

mod emit;

use proc_macro2::TokenStream;
use quote::quote_spanned;
use resume_rs_core::{Diagnostic, TokenSpan, check_tokens};

/// Checks a resume at compile time and evaluates to a `ValidatedResume`.
///
/// Contradictions are compile errors. The language is described in
/// `docs/spec.md`.
#[proc_macro]
pub fn resume(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let outcome = check_tokens(input.into());
    let expansion = match outcome.resume {
        Some(resume) => emit::resume(&resume),
        None => {
            let errors = outcome
                .diagnostics
                .iter()
                .filter(|finding| finding.is_error())
                .map(compile_error);
            quote::quote!({ #(#errors)* })
        }
    };
    expansion.into()
}

/// Everything a diagnostic says, as `compile_error!` calls.
///
/// Stable Rust gives a proc macro one span and one message per error and no
/// notes, so the notes join the message and each related place gets a call.
fn compile_error(finding: &Diagnostic<TokenSpan>) -> TokenStream {
    let mut message = format!("[{}] {}", finding.code, finding.message);
    if let Some(label) = &finding.label {
        message.push_str(&format!("\n  here: {label}"));
    }
    for note in &finding.notes {
        message.push_str(&format!("\n  note: {note}"));
    }
    if let Some(help) = &finding.help {
        message.push_str(&format!("\n  help: {help}"));
    }
    let related = finding.related.iter().map(|label| {
        error_at(
            label.span,
            &format!("[{}] related: {}", finding.code, label.message),
        )
    });
    let primary = error_at(finding.span, &message);
    quote::quote!(#primary #(#related)*)
}

/// A `compile_error!` that rustc underlines from one end of `span` to the other.
fn error_at(span: TokenSpan, message: &str) -> TokenStream {
    let path = quote_spanned!(span.start=> ::core::compile_error!);
    let body = quote_spanned!(span.end=> { #message });
    quote::quote!(#path #body)
}
