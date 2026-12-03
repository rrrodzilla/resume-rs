//! The command as a user runs it.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
const BINARY: &str = env!("CARGO_BIN_EXE_resumec");
const CLEAN: &str = include_str!("../../../examples/ferris.resume");

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

/// What a run left behind.
struct Run {
    code: Option<i32>,
    out: String,
    err: String,
}

impl From<Output> for Run {
    fn from(output: Output) -> Self {
        Self {
            code: output.status.code(),
            out: String::from_utf8_lossy(&output.stdout).into_owned(),
            err: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }
}

/// The command, with none of the developer's color settings.
fn command(folder: impl AsRef<Path>, args: &[&str]) -> Command {
    let mut command = Command::new(BINARY);
    command.args(args).current_dir(folder).stdin(Stdio::null());
    for name in ["NO_COLOR", "FORCE_COLOR", "CLICOLOR", "CLICOLOR_FORCE"] {
        command.env_remove(name);
    }
    command
}

fn resume(args: &[&str]) -> Result<Run> {
    Ok(command(EXAMPLES, args).output()?.into())
}

fn resume_in(folder: &Path, args: &[&str]) -> Result<Run> {
    Ok(command(folder, args).output()?.into())
}

/// A new folder with these files in it.
fn folder(files: &[(&str, &str)]) -> Result<PathBuf> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let path =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{}-{number}", std::process::id()));
    if path.exists() {
        fs::remove_dir_all(&path)?;
    }
    fs::create_dir_all(&path)?;
    for (name, text) in files {
        fs::write(path.join(name), text)?;
    }
    Ok(path)
}

// ---- check ----

#[test]
fn check_accepts_a_consistent_resume() -> Result {
    let run = resume(&["check", "ferris.resume", "--deny-warnings"])?;
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert_eq!(run.out, "");
    assert!(
        run.err
            .contains("no contradictions; 1 unsafe win; audiences: "),
        "{}",
        run.err
    );
    Ok(())
}

#[test]
fn check_rejects_a_contradictory_one_and_says_where_to_read_more() -> Result {
    let run = resume(&["check", "fraud.resume"])?;
    assert_eq!(run.code, Some(1));
    for code in ["R0133", "R0308", "R0425", "R0499", "R0597"] {
        assert!(run.err.contains(&format!("error[{code}]")), "{}", run.err);
    }
    assert!(
        run.err.contains("try `resumec explain R0308`"),
        "{}",
        run.err
    );
    let verdict = run.err.lines().last().unwrap_or_default();
    assert!(
        verdict.contains("5 previous errors; 2 warnings"),
        "the verdict is last: {verdict}"
    );
    Ok(())
}

#[test]
fn check_reports_every_file_before_failing() -> Result {
    let run = resume(&["check", "fraud.resume", "ferris.resume"])?;
    assert_eq!(run.code, Some(1));
    assert!(
        run.err.contains("`ferris.resume`: no contradictions"),
        "{}",
        run.err
    );
    assert!(run.err.ends_with("1 of 2 resumes compile\n"), "{}", run.err);

    let run = resume(&["check", "missing.resume", "ferris.resume"])?;
    assert_eq!(run.code, Some(2));
    assert!(
        run.err.contains("cannot read missing.resume"),
        "{}",
        run.err
    );
    assert!(
        run.err.contains("`ferris.resume`: no contradictions"),
        "{}",
        run.err
    );
    Ok(())
}

#[test]
fn denied_warnings_fail_with_a_reason() -> Result {
    let folder = folder(&[("a.resume", "resume r { name: \"N\"; skill cobol; }")])?;
    assert_eq!(resume_in(&folder, &["check", "a.resume"])?.code, Some(0));
    let run = resume_in(&folder, &["check", "a.resume", "--deny-warnings"])?;
    assert_eq!(run.code, Some(1));
    assert!(
        run.err
            .contains("--deny-warnings does not allow its 1 warning"),
        "{}",
        run.err
    );
    let run = resume_in(&folder, &["check", "a.resume", "--deny-warnings", "-q"])?;
    assert_eq!(run.code, Some(1));
    assert!(
        run.err.contains("warning[dead_code]"),
        "quiet keeps the reason: {}",
        run.err
    );

    let args = ["check", "a.resume", "--deny-warnings", "--json"];
    let report: serde_json::Value = serde_json::from_str(&resume_in(&folder, &args)?.out)?;
    assert_eq!(report["passes"], false);
    assert_eq!(report["compiles"], true);
    assert_eq!(report["files"][0]["passes"], false);
    Ok(())
}

#[test]
fn the_json_report_covers_every_file_and_is_all_of_standard_output() -> Result {
    let run = resume(&[
        "check",
        "fraud.resume",
        "ferris.resume",
        "missing.resume",
        "--json",
    ])?;
    let report: serde_json::Value = serde_json::from_str(&run.out)?;
    assert_eq!(run.code, Some(2));
    assert_eq!(report["version"], 1);
    assert_eq!(report["compiles"], false);
    let files = &report["files"];
    assert_eq!(files[0]["file"], "fraud.resume");
    assert_eq!(files[0]["compiles"], false);
    assert_eq!(files[0]["diagnostics"][0]["code"], "R0308");
    assert_eq!(files[0]["diagnostics"][0]["span"]["line"], 6);
    assert_eq!(files[1]["compiles"], true);
    assert_eq!(files[1]["unsafe_wins"], 1);
    assert_eq!(
        files[1]["audiences"],
        serde_json::json!(["recruiter", "federal"])
    );
    assert_eq!(
        files[2]["error"],
        "cannot read missing.resume: it does not exist"
    );
    Ok(())
}

// ---- build ----

#[test]
fn build_refuses_to_render_what_does_not_compile() -> Result {
    let folder = folder(&[("out.md", "precious")])?;
    let output = folder.join("out.md");
    let run = resume(&["build", "fraud.resume", "-o", &output.to_string_lossy()])?;
    assert_eq!(run.code, Some(1));
    assert_eq!(run.out, "");
    assert_eq!(fs::read_to_string(output)?, "precious");
    Ok(())
}

#[test]
fn build_tailors_to_an_audience() -> Result {
    let run = resume(&[
        "build",
        "ferris.resume",
        "--to",
        "text",
        "--audience",
        "federal",
    ])?;
    assert!(run.out.contains("Clearance: Public Trust"));
    assert_eq!(run.err, "");
    let run = resume(&["build", "ferris.resume", "--audience", "recuiter"])?;
    assert_eq!(run.code, Some(2));
    assert!(
        run.err.contains("help: did you mean `recruiter`?"),
        "{}",
        run.err
    );
    let folder = folder(&[("a.resume", "resume r { name: \"N\"; }")])?;
    let run = resume_in(&folder, &["build", "--audience", "friends"])?;
    assert!(
        run.err
            .contains("help: limit a field to it with `pub(friends)`"),
        "{}",
        run.err
    );
    Ok(())
}

#[test]
fn the_name_of_the_output_decides_the_format_unless_told_otherwise() -> Result {
    let folder = folder(&[("a.resume", CLEAN)])?;
    for (args, name, start) in [
        ([].as_slice(), "a.md", "# Ferris"),
        (&[], "a.txt", "Ferris Crabsworth\n"),
        (&[], "a.JSON", "{"),
        (&["--to", "text"], "a.weird", "Ferris Crabsworth\n"),
        (&["--to", "txt"], "b.md", "Ferris Crabsworth\n"),
    ] {
        let args = [&["build", "-o", name], args].concat();
        let run = resume_in(&folder, &args)?;
        assert_eq!(run.code, Some(0), "{args:?}: {}", run.err);
        assert_eq!(run.out, "", "{args:?}");
        assert!(run.err.contains(&format!("Wrote {name} (")), "{}", run.err);
        assert!(
            fs::read_to_string(folder.join(name))?.starts_with(start),
            "{args:?}"
        );
    }
    let run = resume_in(&folder, &["build", "-o", "a.docx"])?;
    assert_eq!(run.code, Some(2));
    assert!(
        run.err.contains("add --to with one of: markdown, text"),
        "{}",
        run.err
    );
    assert!(!folder.join("a.docx").exists());
    Ok(())
}

#[test]
fn build_never_replaces_the_resume_itself() -> Result {
    let folder = folder(&[("a.resume", CLEAN)])?;
    let run = resume_in(
        &folder,
        &["build", "a.resume", "--to", "text", "-o", "./a.resume"],
    )?;
    assert_eq!(run.code, Some(2));
    assert_eq!(fs::read_to_string(folder.join("a.resume"))?, CLEAN);
    Ok(())
}

#[test]
fn a_dash_is_standard_input_and_output() -> Result {
    let folder = folder(&[])?;
    let mut child = command(&folder, &["build", "-", "--to", "text", "-o", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().ok_or("stdin is piped")?;
    input.write_all(b"resume r { name: \"N\"; skill cobol; }")?;
    drop(input);
    let run = Run::from(child.wait_with_output()?);
    assert_eq!(run.code, Some(0));
    assert!(run.err.contains("warning[dead_code]"), "{}", run.err);
    assert_eq!(run.out, "N\n\nSKILLS\ncobol\n");
    assert_eq!(fs::read_dir(&folder)?.count(), 0);
    Ok(())
}

#[test]
fn a_reader_that_stops_early_is_not_an_error() -> Result {
    // The output cannot exist before the input ends, and by then the reader is gone.
    let mut child = command(EXAMPLES, &["build", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    drop(child.stdout.take());
    let mut input = child.stdin.take().ok_or("stdin is piped")?;
    input.write_all(CLEAN.as_bytes())?;
    drop(input);
    let run = Run::from(child.wait_with_output()?);
    assert_eq!((run.code, run.err.as_str()), (Some(0), ""));
    Ok(())
}

#[cfg(feature = "pdf")]
#[test]
fn build_writes_a_pdf() -> Result {
    let folder = folder(&[("a.resume", CLEAN)])?;
    let run = resume_in(&folder, &["build", "-o", "a.pdf"])?;
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert!(fs::read(folder.join("a.pdf"))?.starts_with(b"%PDF-"));
    Ok(())
}

#[cfg(not(feature = "pdf"))]
#[test]
fn a_build_without_pdf_says_so() -> Result {
    let folder = folder(&[("a.resume", CLEAN)])?;
    for args in [["build", "-o", "a.pdf"], ["build", "--to", "pdf"]] {
        let run = resume_in(&folder, &args)?;
        assert_eq!(run.code, Some(2), "{args:?}");
        assert!(
            run.err.contains("this build of resumec cannot make PDFs"),
            "{}",
            run.err
        );
    }
    assert!(!folder.join("a.pdf").exists());
    assert!(!resume(&["help", "build"])?.out.contains("pdf"));
    Ok(())
}

#[cfg(unix)]
#[test]
fn writing_keeps_links_and_permissions_and_leaves_nothing_behind() -> Result {
    use std::os::unix::fs::{PermissionsExt as _, symlink};
    let folder = folder(&[("a.resume", CLEAN), ("real.md", "old")])?;
    fs::set_permissions(folder.join("real.md"), fs::Permissions::from_mode(0o600))?;
    symlink("real.md", folder.join("link.md"))?;
    assert_eq!(
        resume_in(&folder, &["build", "-o", "link.md"])?.code,
        Some(0)
    );
    assert!(fs::symlink_metadata(folder.join("link.md"))?.is_symlink());
    assert!(fs::read_to_string(folder.join("real.md"))?.starts_with("# Ferris"));
    assert_eq!(
        fs::metadata(folder.join("real.md"))?.permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(fs::read_dir(&folder)?.count(), 3);
    let run = resume_in(&folder, &["build", "--to", "text", "-o", "/dev/null"])?;
    assert_eq!(run.code, Some(0), "{}", run.err);
    Ok(())
}

// ---- which file ----

#[test]
fn the_only_resume_here_needs_no_name() -> Result {
    let empty = folder(&[])?;
    let run = resume_in(&empty, &["check"])?;
    assert_eq!(run.code, Some(2));
    assert!(
        run.err.contains("start one with `resumec new`"),
        "{}",
        run.err
    );

    let one = folder(&[("a.resume", CLEAN)])?;
    let run = resume_in(&one, &["check"])?;
    assert_eq!(run.code, Some(0));
    assert!(
        run.err.starts_with("Using a.resume\n"),
        "the choice is visible: {}",
        run.err
    );

    let two = folder(&[("a.resume", CLEAN), ("b.resume", CLEAN)])?;
    let run = resume_in(&two, &["build"])?;
    assert_eq!(run.code, Some(2));
    assert!(
        run.err
            .contains("help: name one of them: a.resume, b.resume"),
        "{}",
        run.err
    );
    Ok(())
}

#[test]
fn file_problems_are_explained_without_error_numbers() -> Result {
    let folder = folder(&[("ferris.resume", CLEAN)])?;
    fs::write(folder.join("binary.resume"), [0xff, 0xfe])?;
    for (args, problem, help) in [
        (
            ["check", "feris.resume"].as_slice(),
            "it does not exist",
            "did you mean ferris.resume?",
        ),
        (
            &["check", "."],
            "it is a folder",
            "name a file in it, such as binary.resume",
        ),
        (
            &["check", "binary.resume"],
            "it is not text",
            "a resume is UTF-8 text",
        ),
        (
            &["build", "ferris.resume", "-o", "no/a.md"],
            "its folder does not exist",
            "create the folder first: mkdir -p no",
        ),
    ] {
        let run = resume_in(&folder, args)?;
        assert_eq!(run.code, Some(2), "{args:?}");
        assert!(run.err.starts_with("error: "), "{args:?}: {}", run.err);
        assert!(run.err.contains(problem), "{args:?}: {}", run.err);
        assert!(
            run.err.contains(&format!("help: {help}")),
            "{args:?}: {}",
            run.err
        );
        assert!(!run.err.contains("os error"), "{args:?}: {}", run.err);
    }
    Ok(())
}

// ---- new ----

#[test]
fn new_starts_a_resume_that_compiles_and_never_overwrites_silently() -> Result {
    let folder = folder(&[])?;
    let run = resume_in(&folder, &["new", "--name", "Ferris \"The Crab\""])?;
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert_eq!(
        resume_in(&folder, &["check", "--deny-warnings"])?.code,
        Some(0)
    );
    let first = fs::read_to_string(folder.join("me.resume"))?;

    let run = resume_in(&folder, &["new"])?;
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("me.resume already exists"), "{}", run.err);
    assert_eq!(fs::read_to_string(folder.join("me.resume"))?, first);

    assert_eq!(resume_in(&folder, &["new", "--force"])?.code, Some(0));
    assert_ne!(fs::read_to_string(folder.join("me.resume"))?, first);

    let run = resume_in(&folder, &["new", "-"])?;
    assert!(run.out.contains("resume me {"), "{}", run.out);
    assert!(!folder.join("-").exists());
    Ok(())
}

// ---- explain ----

#[test]
fn explain_knows_every_code_and_guesses_at_the_rest() -> Result {
    let list = resume(&["explain"])?;
    assert_eq!(list.out.lines().count(), 30);
    let one = resume(&["explain", "e499"])?;
    assert!(one.out.starts_with("error[R0499]: "), "{}", one.out);
    assert!(
        resume(&["explain", "dead-code"])?
            .out
            .starts_with("warning[dead_code]: ")
    );
    let json: serde_json::Value = serde_json::from_str(&resume(&["explain", "--json"])?.out)?;
    assert_eq!(json.as_array().map(Vec::len), Some(30));

    let run = resume(&["explain", "ded_code"])?;
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("did you mean `dead_code`?"), "{}", run.err);
    Ok(())
}

// ---- color and volume ----

#[test]
fn color_is_for_people_and_never_changes_the_words() -> Result {
    let plain = resume(&["check", "fraud.resume"])?.err;
    assert!(!plain.contains('\x1b'), "a pipe gets no color");
    for args in [["--color", "always"].as_slice(), &["--color=always"]] {
        let colored = resume(&[&["check", "fraud.resume"], args].concat())?.err;
        assert!(colored.contains("\x1b["), "{args:?}");
        assert_eq!(stripped(&colored), plain, "{args:?}");
    }
    let forced = |vars: &[(&str, &str)], args: &[&str]| -> Result<bool> {
        let mut command = command(EXAMPLES, args);
        let run = Run::from(command.envs(vars.iter().copied()).output()?);
        Ok(run.err.contains('\x1b') || run.out.contains('\x1b'))
    };
    for args in [
        ["check", "fraud.resume"].as_slice(),
        &["--help"],
        &["chekc"],
    ] {
        assert!(forced(&[("FORCE_COLOR", "1")], args)?, "{args:?}");
        assert!(!forced(&[("FORCE_COLOR", "0")], args)?, "{args:?}");
        assert!(
            !forced(&[("FORCE_COLOR", "1"), ("NO_COLOR", "1")], args)?,
            "{args:?}"
        );
        let never = [&["--no-color"], args].concat();
        assert!(!forced(&[("FORCE_COLOR", "1")], &never)?, "{never:?}");
        let always = [&["--color", "always"], args].concat();
        assert!(forced(&[("NO_COLOR", "1")], &always)?, "{always:?}");
    }
    Ok(())
}

/// Text without its escape sequences, all of which end in `m`.
fn stripped(text: &str) -> String {
    let mut pieces = text.split('\x1b');
    let first = pieces.next().unwrap_or_default().to_owned();
    pieces.fold(first, |mut plain, piece| {
        plain.push_str(piece.split_once('m').map_or("", |(_, rest)| rest));
        plain
    })
}

#[test]
fn rendered_resumes_are_never_colored() -> Result {
    let plain = resume(&["build", "ferris.resume"])?.out;
    let colored = resume(&["build", "ferris.resume", "--color", "always"])?.out;
    assert_eq!(colored, plain);
    Ok(())
}

#[test]
fn quiet_leaves_errors_only() -> Result {
    let folder = folder(&[("a.resume", CLEAN)])?;
    for args in [["-q", "check"].as_slice(), &["build", "-q", "-o", "a.md"]] {
        assert_eq!(resume_in(&folder, args)?.err, "", "{args:?}");
    }
    let run = resume(&["check", "-q", "fraud.resume"])?;
    assert_eq!(run.code, Some(1));
    assert!(run.err.contains("error[R0308]"), "{}", run.err);
    assert!(!run.err.contains("warning["), "{}", run.err);
    Ok(())
}

// ---- help ----

fn subcommands() -> [&'static str; 6] {
    ["new", "check", "build", "explain", "completions", "man"]
}

#[test]
fn help_is_wherever_people_look_for_it() -> Result {
    let bare = resume(&[])?;
    assert_eq!(bare.code, Some(2));
    assert!(bare.err.contains("Examples:"), "{}", bare.err);
    for args in [["-h"].as_slice(), &["--help"], &["help"]] {
        let run = resume(args)?;
        assert_eq!(run.code, Some(0), "{args:?}");
        assert!(run.out.contains("Examples:"), "{args:?}");
        for name in subcommands() {
            assert!(
                run.out.contains(&format!("\n  {name} ")),
                "{args:?} lists {name}"
            );
        }
    }
    for name in subcommands() {
        let run = resume(&["help", name])?;
        assert_eq!(run.out, resume(&[name, "--help"])?.out, "{name}");
        assert!(run.out.contains("Examples:"), "{name}");
    }
    let long = resume(&["--help"])?.out;
    for section in ["Exit codes:", "Environment:", "Learn more:"] {
        assert!(long.contains(section), "{section}");
    }
    let version = resume(&["--version"])?.out;
    assert!(
        version.starts_with(concat!("resumec ", env!("CARGO_PKG_VERSION"))),
        "{version}"
    );
    Ok(())
}

#[test]
fn misspelled_words_get_a_suggestion() -> Result {
    for (args, suggestion) in [
        (["chekc"].as_slice(), "'check'"),
        (&["build", "--audence", "x"], "'--audience'"),
        (&["build", "--to", "markdwn"], "'markdown'"),
    ] {
        let run = resume(args)?;
        assert_eq!(run.code, Some(2), "{args:?}");
        assert!(run.err.contains(suggestion), "{args:?}: {}", run.err);
    }
    let run = resume(&["chec", "ferris.resume"])?;
    assert_eq!(
        run.code,
        Some(2),
        "abbreviations would stop new subcommands from being added"
    );
    Ok(())
}

/// The lines under "Examples:" in some help.
fn examples(help: &str) -> Vec<String> {
    help.lines()
        .skip_while(|line| *line != "Examples:")
        .skip(1)
        .take_while(|line| line.starts_with("  "))
        .map(|line| line.trim().to_owned())
        .collect()
}

#[cfg(unix)]
#[test]
fn every_example_in_the_help_works() -> Result {
    let bin = Path::new(BINARY).parent().ok_or("it is in a folder")?;
    let path = format!("{}:{}", bin.display(), std::env::var("PATH")?);
    let mut pages = vec![resume(&["--help"])?.out];
    for name in subcommands() {
        pages.push(resume(&["help", name])?.out);
    }
    for page in pages {
        let examples = examples(&page);
        assert!(!examples.is_empty(), "{page}");
        for example in examples {
            let folder = folder(&[("ferris.resume", CLEAN)])?;
            for part in [
                ".local/share/bash-completion/completions",
                ".local/share/man/man1",
                ".config/fish/completions",
                ".zfunc",
            ] {
                fs::create_dir_all(folder.join(part))?;
            }
            assert!(example.starts_with("resumec "), "`{example}`");
            // What comes after a pipe is not ours to test.
            let ours = example.split(" | ").next().unwrap_or_default();
            let output = Command::new("sh")
                .args(["-c", ours])
                .current_dir(&folder)
                .env("HOME", &folder)
                .env("PATH", &path)
                .stdin(Stdio::null())
                .output()?;
            let run = Run::from(output);
            assert_eq!(run.code, Some(0), "`{example}`: {}", run.err);
        }
    }
    Ok(())
}

/// One folder for all of it, as if a newcomer typed it from top to bottom.
#[cfg(all(unix, feature = "pdf"))]
#[test]
fn every_command_in_the_readme_works() -> Result {
    let readme = include_str!("../../../README.md");
    let bin = Path::new(BINARY).parent().ok_or("it is in a folder")?;
    let path = format!("{}:{}", bin.display(), std::env::var("PATH")?);
    let folder = folder(&[])?;
    for part in [".zfunc", ".local/share/man/man1"] {
        fs::create_dir_all(folder.join(part))?;
    }
    let commands: Vec<&str> = readme
        .split("```sh\n")
        .skip(1)
        .filter_map(|rest| rest.split("```").next())
        .flat_map(str::lines)
        .filter(|line| line.starts_with("resumec "))
        .collect();
    assert!(commands.len() >= 10, "{commands:?}");
    assert!(
        !readme.contains("\nresume check"),
        "the command has another name"
    );
    for line in commands {
        let ours = line.split(" | ").next().unwrap_or_default();
        let output = Command::new("sh")
            .args(["-c", ours])
            .current_dir(&folder)
            .env("HOME", &folder)
            .env("PATH", &path)
            .stdin(Stdio::null())
            .output()?;
        let run = Run::from(output);
        assert_eq!(run.code, Some(0), "`{line}`: {}", run.err);
    }
    Ok(())
}

#[test]
fn every_shell_has_completions_and_every_subcommand_a_manual_page() -> Result {
    for shell in ["bash", "elvish", "fish", "powershell", "zsh"] {
        let run = resume(&["completions", shell])?;
        assert_eq!(run.code, Some(0), "{shell}");
        for word in ["explain", "audience"] {
            assert!(run.out.contains(word), "{shell} completes {word}");
        }
    }
    for shell in ["bash", "fish", "zsh"] {
        let run = resume(&["completions", shell])?;
        assert!(run.out.contains("json-resume"), "{shell} completes formats");
    }
    let overview = resume(&["man"])?.out;
    assert!(overview.contains(".SH \"EXIT CODES\""), "{overview}");
    assert!(
        !overview.contains("resumec\\-help"),
        "there is no such page"
    );
    for name in subcommands() {
        let page = resume(&["man", name])?.out;
        assert!(page.contains(".SH \"EXAMPLES\""), "{name}");
        assert!(page.contains(".SH \"SEE ALSO\""), "{name}");
        assert!(!page.contains('\x1b'), "{name}");
        assert!(
            overview.contains(&format!("\\fBresumec\\-{name}\\fR(1)")),
            "{name}"
        );
    }
    assert_eq!(resume(&["man", "help"])?.code, Some(2));
    Ok(())
}
