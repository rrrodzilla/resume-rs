# The resume language, v0.1

A resume is a program. If it contradicts itself, it does not compile.

The language proves that a resume is **consistent**. It does not prove that a
resume is **true**. A fabricated job with tidy dates passes.

The key words MUST, MUST NOT and MAY are used as in RFC 2119.

## 1. One grammar, two hosts

A resume is a sequence of Rust tokens. The same grammar is read by:

- the `resume! { ... }` macro, at compile time, with errors underlined by rustc;
- the `resume` CLI, from a `.resume` file.

Because both read Rust tokens, `//` comments, raw strings and doc comments work
as they do in Rust. Plain `//` comments are discarded. Doc comments (`///`) are
content.

```ebnf
file       = { inner } "resume" IDENT "{" { inner } { entry } "}" ;
inner      = "#!" "[" ( "allow" | "deny" ) "(" lint { "," lint } ")" "]" ;

entry      = { attr } ( field | skill | role | education | cert | link | gap ) ;
attr       = "#" "[" "cfg" "(" "audience" "=" STRING ")" "]"
           | "#" "[" "expect" "(" "gap" "," "reason" "=" STRING ")" "]"
           | "#" "[" "doc" "=" STRING "]" ;               (* that is, "///" *)

field      = [ "pub" "(" IDENT ")" ] IDENT ":" value ";" ;
skill      = "skill" IDENT ( ";" | "{" { field } "}" ) ;
role       = "role" IDENT ":" "&" [ "mut" ] KIND "{" { field | win } "}" ;
win        = { attr } [ "unsafe" ] "win" STRING [ "proves" list ]
             ( ";" | "{" { field } "}" ) ;
education  = "education" IDENT "{" { field } "}" ;
cert       = "cert" IDENT "{" { field } "}" ;
link       = "link" IDENT ":" STRING ";" ;
gap        = "gap" period ";" ;

list       = "[" [ IDENT { "," IDENT } [ "," ] ] "]" ;
period     = month ( ".." | "..=" ) ( month | "present" ) ;
month      = INT "-" INT ;                                 (* 2021-08 *)
duration   = INT ( "year" | "years" | "month" | "months" ) ;
metric     = STRING | NUMBER [ "%" | IDENT ] ;             (* 40%, 12 teams *)
```

Literals MUST NOT carry a suffix: write `8 years`, not `8years`.

### Fields

| Block | Required | Optional |
|---|---|---|
| resume | `name` | `as_of`, `headline`, `email`, `phone`, `location`, `website`, `summary`, `clearance` |
| `skill` | | `label`, `since`, `claim` |
| `role` | `org`, `title`, `period` | `location` |
| `win` | | `metric` |
| `education` | `school`, `period` | `degree`, `area` |
| `cert` | `title`, `issuer` | `issued` |

Role kinds: `FullTime`, `PartTime`, `Contract`, `Advisory`, `Volunteer`,
`OpenSource`, `Internship`, `Founder`.

The vocabularies are closed. An unknown field, kind, item, attribute or lint is
an error, never ignored.

Doc comments (`///`) are allowed on a `role`, where they are its summary, and on
a `win`, where they add detail. Anywhere else they are R1003. Consecutive lines
are joined.

## 2. Time

All arithmetic is in whole months, as integers.

- `A..B` excludes month `B`. `A..=B` includes it.
- A job left in August and a job started in August are `..2021-08` and
  `2021-08..`. They do not overlap.
- Readers see the end month as written: `..2021-08` and `..=2021-08` both render
  "Aug 2021". Only the arithmetic differs.
- `present` means `as_of`, under the same rules: `A..present` excludes the
  `as_of` month and `A..=present` includes it.
- `as_of` MUST be given if `present` is used (R0282). The clock is never read,
  so the same source always gives the same answer.
- A period MUST contain at least one month (R0579, or R0030 for `..=`).
- If `as_of` is given, no period may end, and no other month may fall, after
  the `as_of` month (R0381).

## 3. Evidence

Evidence is what backs a skill's `claim`.

A role **proves** skill *S* when it contains a win that is not `unsafe` and
whose `proves` list names *S*.

> **evidence(S)** = the number of distinct months in the union of the periods
> of every role that proves *S*, after removing months before `since(S)`.

1. **Union, not sum.** Two concurrent roles that both prove Rust add up once.
2. **The whole role counts.** A win has no date of its own, so it vouches for
   its role's whole period.
3. **`since` clips, and can reject.** A role that ended before `since` cannot
   have used the skill. Proving it there is R0597. A role that straddles
   `since` is clipped.
4. **`claim` is checked against evidence.** `evidence < claim` is R0308.
   `evidence >= claim + 12 months` is the lint `underclaim`.
5. **`unsafe` wins prove nothing.** Their `proves` names are still resolved.

Worked example, `as_of: 2026-12`:

| Role | Period | Months | Proves `rust` |
|---|---|---|---|
| `acme` | `2021-08..present` | 64 | yes |
| `initech` | `2022-01..=2023-06` | 18, all inside `acme` | yes |
| `hooli` | `2018-03..2020-09` | 30 | yes |

The union is 64 + 30 = 94 months, 7 years 10 months. `claim: 7 years` (84)
compiles. `claim: 8 years` (96) is R0308, although the plain sum (112) would
have passed.

## 4. Borrowing your time

A role kind is a field of your time, and a role borrows it.

- `&mut K` is exclusive. `&K` is shared.
- Two roles of the same kind with overlapping periods conflict if either is
  `&mut`: R0499 if both are, R0502 if one is.
- Different kinds are different fields, so their borrows are disjoint. A
  full-time job and an advisory seat may overlap.
- `FullTime` MUST be borrowed `&mut` (R0596). Nobody has two.

## 5. Safety

A win MUST have a `metric`, or be marked `unsafe` (R0133). `unsafe win` means
"trust me", and `resume check` reports how many there are.

## 6. Audiences

`#[cfg(audience = "x")]` may be placed on a field, an item or a win. `pub(x)` on
a top-level field means the same thing. Each limits that element to audience
`x`. An unmarked element is for everyone.

- A document with audiences `a` and `b` has three views: the default view
  (unmarked elements only), `a`, and `b`.
- **Every view is validated.** A resume passes only if all of its views do. So
  a tailored version cannot break a rule that the full one obeys.
- A finding that occurs in several views is reported once.
- Asking a renderer for an audience the document does not mention is an error.

## 7. Gaps

A gap is a run of 3 or more months, between the first role's start and `as_of`
(or the last role's end), covered by no role or education period. Each one
triggers the lint `gap`.

`#[expect(gap, reason = "...")] gap A..B;` accounts for one. The attribute is
required (R1010). It silences a `gap` lint whose months it wholly contains, and
the reason is rendered. If any role or education covers part of the declared
gap, or there is no gap there, that is the lint `unfulfilled_lint_expectations`.

## 8. Diagnostics

Every diagnostic has a code, a severity, a span and a message, and MAY have
`help` and secondary labels. All errors are collected: the parser recovers at
the next entry, and a reported error never hides an unrelated one.
Cross-reference checks (sections 2 to 7) run only if the syntax is sound.

Codes are permanent. They are never reused or renumbered.

- **R0001 to R0999** share their number with the rustc error they mirror.
- **R1000 and up** have no rustc counterpart.
- **Lints** are named, as in rustc, and have no number.

### Errors that mirror rustc

| Code | Meaning | rustc's version |
|---|---|---|
| R0030 | inclusive period is empty | empty range pattern |
| R0063 | required field is missing | missing struct field |
| R0124 | field given twice | duplicate struct field |
| R0133 | win has no metric and is not `unsafe` | unsafe call outside `unsafe` |
| R0282 | `present` without `as_of` | type annotations needed |
| R0308 | value has the wrong type, or a claim exceeds its evidence | mismatched types |
| R0381 | month is after `as_of` | used before initialization |
| R0412 | unknown role kind | unknown type |
| R0425 | skill is not declared | unresolved name |
| R0428 | name defined twice | duplicate definition |
| R0499 | two `&mut` roles of one kind overlap | second mutable borrow |
| R0502 | `&mut` and `&` roles of one kind overlap | mutable and shared borrow |
| R0560 | block has no such field | unknown struct field |
| R0579 | exclusive period is empty | lower bound not below upper |
| R0596 | `FullTime` borrowed as `&` | borrow must be mutable |
| R0597 | skill proved in a role that ended before `since` | does not live long enough |

### Errors of our own

| Code | Meaning |
|---|---|
| R1000 | text is not Rust tokens (unbalanced brace, unterminated string). The lexer stops here, so this is always the only error |
| R1001 | unexpected token |
| R1002 | unknown item |
| R1003 | unknown or misplaced attribute |
| R1004 | not a month |
| R1005 | literal has a suffix or is out of range |
| R1006 | unknown lint |
| R1007 | string is empty |
| R1010 | `gap` without `#[expect(gap, reason = "...")]` |

### Lints

| Lint | Fires when |
|---|---|
| `dead_code` | a skill is declared and no win in any view proves it |
| `gap` | section 7 |
| `underclaim` | section 3 |
| `unfulfilled_lint_expectations` | section 7 |
| `unused_unsafe` | an `unsafe win` has a metric |

Lints warn by default. `#![allow(lint)]` silences and `#![deny(lint)]` makes it
an error; `warnings` means all of them, and a specific name outranks it. Stable
Rust gives a proc macro no way to warn, so inside `resume!` only denied lints
are visible. The CLI shows all of them.

## 9. The proof type

`ValidatedResume` can only be obtained by passing every check above, from the
macro or from the checker. Renderers accept nothing else.

Rendering is deterministic. The same view gives the same bytes in every format,
PDF included: only the fonts that ship with Typst are used, and neither the
clock nor the file system is read.

## 10. Not in v0.1

`include_resume!`, `fmt`, `explain`, `import` and HTML.
