//! `resumec completions`

use crate::args::{Cli, CompletionsArgs, NAME};
use crate::console::Console;
use crate::failure::Failure;
use clap::CommandFactory as _;

/// Prints a completion script.
pub fn run(args: &CompletionsArgs, console: &Console) -> Result<(), Failure> {
    let mut script = Vec::new();
    clap_complete::generate(args.shell, &mut Cli::command(), NAME, &mut script);
    console.result(&script)
}
