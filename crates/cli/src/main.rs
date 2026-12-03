//! The `resumec` command: check `.resume` files and render them.

mod args;
mod commands;
mod console;
mod crash;
mod failure;
mod file;
mod source;

use args::{Cli, Command};
use clap::{CommandFactory as _, FromArgMatches as _};
use console::Console;
use std::process::ExitCode;

fn main() -> ExitCode {
    crash::report_panics();
    let help_color = console::help_color(std::env::args_os().skip(1));
    let matches = Cli::command().color(help_color).get_matches();
    let cli = match Cli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(error) => error.exit(),
    };
    let console = Console::from_environment(cli.color(), cli.quiet);
    let outcome = match &cli.command {
        Command::New(args) => commands::new::run(args, &console),
        Command::Check(args) => commands::check::run(args, &console),
        Command::Build(args) => commands::build::run(args, &console),
        Command::Explain(args) => commands::explain::run(args, &console),
        Command::Completions(args) => commands::completions::run(args, &console),
        Command::Man(args) => commands::man::run(args, &console),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            console.failure(&failure);
            ExitCode::from(failure.exit_code())
        }
    }
}
