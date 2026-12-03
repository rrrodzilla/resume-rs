//! `resumec man`

use crate::args::{Cli, ManArgs, NAME};
use crate::console::Console;
use crate::failure::Failure;
use clap::CommandFactory as _;
use clap_mangen::Man;
use std::io;

/// Prints a manual page.
pub fn run(args: &ManArgs, console: &Console) -> Result<(), Failure> {
    // There is no page about `help`, so the overview must not point to one.
    let mut cli = Cli::command().disable_help_subcommand(true);
    cli.build();
    let names: Vec<String> = cli
        .get_subcommands()
        .map(|command| command.get_name().to_owned())
        .collect();
    let (title, command, related) = match &args.command {
        None => {
            let related = names.iter().map(|name| format!("{NAME}-{name}")).collect();
            (NAME.to_owned(), cli, related)
        }
        Some(name) => {
            let found = cli.find_subcommand(name);
            let Some(command) = found.cloned() else {
                return Err(Failure::UnknownPage {
                    name: name.clone(),
                    known: names,
                });
            };
            (format!("{NAME}-{name}"), command, vec![NAME.to_owned()])
        }
    };
    let page = page(title, command, &related).map_err(Failure::Output)?;
    console.result(&page)
}

/// The help's own sections become sections of the page.
fn page(title: String, command: clap::Command, related: &[String]) -> io::Result<Vec<u8>> {
    let examples = command
        .get_before_help()
        .map(ToString::to_string)
        .unwrap_or_default();
    let closing = command
        .get_after_long_help()
        .map(ToString::to_string)
        .unwrap_or_default();
    let has_subcommands = command.get_subcommands().next().is_some();
    let man = Man::new(command).title(title);
    let mut page = Vec::new();
    man.render_title(&mut page)?;
    man.render_name_section(&mut page)?;
    man.render_synopsis_section(&mut page)?;
    man.render_description_section(&mut page)?;
    page.extend(sections(&examples).into_bytes());
    man.render_options_section(&mut page)?;
    if has_subcommands {
        man.render_subcommands_section(&mut page)?;
    }
    page.extend(sections(&closing).into_bytes());
    let related: Vec<String> = related
        .iter()
        .map(|name| format!("\\fB{}\\fR(1)", escaped(name)))
        .collect();
    page.extend(format!(".SH \"SEE ALSO\"\n{}\n", related.join(", ")).into_bytes());
    Ok(page)
}

/// Help text as roff: a line that is not indented is a heading, and the lines
/// under it are kept as they are.
fn sections(help: &str) -> String {
    let mut roff = String::new();
    let mut open = false;
    for line in help.lines().filter(|line| !line.trim().is_empty()) {
        if line.starts_with(' ') {
            roff.push_str(&format!("{}\n", escaped(line.trim())));
        } else {
            if open {
                roff.push_str(".fi\n");
            }
            let heading = line.trim_end_matches(':').to_uppercase();
            roff.push_str(&format!(".SH \"{}\"\n.nf\n", escaped(&heading)));
            open = true;
        }
    }
    if open {
        roff.push_str(".fi\n");
    }
    roff
}

/// Text that roff shows as it is, and that can be pasted from the page.
fn escaped(text: &str) -> String {
    let text = text
        .replace('\\', "\\e")
        .replace('-', "\\-")
        .replace('\'', "\\(aq")
        .replace('~', "\\(ti");
    if text.starts_with('.') {
        format!("\\&{text}")
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_sections_become_roff_sections() {
        assert_eq!(
            sections("Exit codes:\n  0  yes\n\nMore:\n  .x -o '~'\n"),
            ".SH \"EXIT CODES\"\n.nf\n0  yes\n.fi\n.SH \"MORE\"\n.nf\n\\&.x \\-o \\(aq\\(ti\\(aq\n.fi\n"
        );
        assert_eq!(sections(""), "");
    }
}
