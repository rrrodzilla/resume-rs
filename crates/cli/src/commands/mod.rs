//! One module per subcommand.

pub mod build;
pub mod check;
pub mod completions;
pub mod explain;
pub mod man;
pub mod new;

use serde_json::Value;

/// Indented JSON with a final newline.
fn pretty(value: &Value) -> Vec<u8> {
    format!("{value:#}\n").into_bytes()
}

/// "1 error", "2 errors"
fn plural(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}
