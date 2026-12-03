# resume-rs

Compiler-enforced resumes. If your resume contradicts itself, it does not compile.

```text
error[R0499]: cannot borrow your time as `&mut FullTime` more than once at a time
  --> examples/fraud.resume:18:18
   |
10 |     role acme: &mut FullTime {
   |                ------------- `acme` holds it for Jan 2024 to May 2025 (1 year 5 months)
...
18 |     role globex: &mut FullTime {
   |                  ^^^^^^^^^^^^^ `globex` borrows it again
   = help: fix a date, or make one of them another kind of role
```

It proves that a resume is consistent. It does not prove that a resume is true.

| In Rust | In a resume |
|---|---|
| two `&mut` borrows | two full-time jobs at once |
| mismatched types | "8 years of Rust" with 5 years of evidence |
| does not live long enough | using a skill before you learned it |
| unresolved name | a win that proves a skill you never listed |
| dead code | a listed skill that nothing proves |
| `unsafe` | "Transformed engineering culture" |
| `#[expect(gap, reason = "...")]` | parental leave |
| `pub(recruiter)` | your phone number |

## As a macro

Errors are rustc errors, underlined in your source. It needs Rust 1.92, and it
is not on crates.io yet:

```toml
[dependencies]
resume-rs = { git = "https://github.com/rrrodzilla/resume-rs" }
```

```rust
use resume_rs::{render, resume};

fn main() {
    let me = resume! {
        resume ferris {
            name: "Ferris Crabsworth";
            as_of: 2026-12;

            skill rust { claim: 5 years; }

            role acme: &mut FullTime {
                title: "Staff Engineer";
                org: "Acme";
                period: 2021-08..present;
                win "Cut p99 latency by 40%" proves [rust] { metric: 40%; }
                unsafe win "Transformed engineering culture";
            }
        }
    };
    println!("{}", render::markdown(me.view()));
}
```

Give Ferris a second full-time job and it does not compile. This is what
[a test](crates/resume/tests/ui/overemployed.rs) of that says:

```text
error: [R0499] cannot borrow your time as `&mut FullTime` more than once at a time
         here: `globex` borrows it again
         help: fix a date, or make one of them another kind of role
  --> tests/ui/overemployed.rs:18:26
   |
18 |             role globex: &mut FullTime {
   |                          ^^^^^^^^^^^^^

error: [R0499] related: `acme` holds it for Jan 2024 to May 2025 (1 year 5 months)
  --> tests/ui/overemployed.rs:11:24
   |
11 |             role acme: &mut FullTime {
   |                        ^^^^^^^^^^^^^
```

Every rejection that the tests pin is in
[crates/resume/tests/ui](crates/resume/tests/ui). A macro on stable Rust cannot
warn, so lints show there only when denied with `#![deny(warnings)]`.

## As a command

The same grammar, in a `.resume` file.

```sh
cargo install --git https://github.com/rrrodzilla/resume-rs resume-rs-cli

resumec new --name "Ferris Crabsworth"   # a template that compiles
resumec check                            # every contradiction, not only the first
resumec explain R0499                    # what a code means, with examples
resumec build -o ferris.pdf              # the format comes from the name
resumec build --to text --audience recruiter | less
```

With one `.resume` file in the folder there is no need to name it. Every
subcommand has examples: `resumec help build`.

Formats: Markdown, plain text for applicant tracking systems,
[JSON Resume](https://jsonresume.org/schema), and PDF.

The PDF is set by an embedded [Typst](https://typst.app) and is exported as
PDF/UA-1, the accessibility standard. It has one column and one reading
order, so parsers and screen readers get the words in sequence. Only the fonts
that ship with Typst are used, which cover Latin, Greek and Cyrillic. Text they
cannot show, such as Chinese, Japanese, Korean or emoji, is an error and not a
blank. Typst is a large dependency: the
library has it behind the `pdf` feature, which is off by default, and
adding `--no-default-features` to `cargo install` leaves it out.

### In scripts

- **Exit codes:** 0 if it worked, 1 if a resume does not compile, 2 for anything
  else.
- **Streams:** results go to standard output, and everything said to a person
  goes to standard error. `-` is standard input or output.
- **JSON:** `resumec check --json` and `resumec explain --json`. The report of
  `check` has a `version`. Fields may be added within a version, but not
  changed or removed. `passes` agrees with the exit code; `compiles` leaves
  `--deny-warnings` out of it. The wording for people may change at any time.
- **Color:** only on a terminal. `--color`, `--no-color`, `NO_COLOR`,
  `FORCE_COLOR` and `TERM=dumb` are respected.
- **Files:** `build` writes a file whole or not at all, and only if the resume
  compiles.
- **Never:** prompts, network requests, configuration files or telemetry.

```sh
resumec check *.resume --deny-warnings --quiet
resumec check --json | jq -r '.files[].diagnostics[].code'
```

### Completions and manual pages

```sh
resumec completions zsh > ~/.zfunc/_resumec    # also bash, elvish, fish, powershell
resumec man | man -l -
resumec man build > ~/.local/share/man/man1/resumec-build.1
```

## More

The language and every error code are in [docs/spec.md](docs/spec.md).

The JSON Resume schema in `crates/resume/tests/schema` is version 1.2.1 of
`@jsonresume/schema`, used under its own
[MIT license](crates/resume/tests/schema/LICENSE-json-resume). Only the tests
use it.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
