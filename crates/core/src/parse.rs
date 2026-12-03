//! Tokens to syntax tree, recovering at each entry so that every error is found.

use crate::diagnostic::{Code, Diagnostic, TokenSpan};
use crate::lint::{Level, Target};
use crate::model::Kind;
use crate::suggest::closest;
use crate::syntax::{
    Cert, Document, Education, End, Entry, EntryKind, Field, Gap, Link, PeriodExpr, Role, Skill,
    Spanned, Value, Win,
};
use crate::time::{Month, Tenure};
use proc_macro2::{Delimiter, Group, Span, TokenStream, TokenTree};

type Finding = Diagnostic<TokenSpan>;

/// The problem has already been added to the parser's diagnostics.
struct Reported;

type Parsed<T> = Result<T, Reported>;

/// What a field's value must look like.
#[derive(Debug, Clone, Copy)]
enum Type {
    Text,
    Month,
    Period,
    Tenure,
    Metric,
}

impl Type {
    const fn describe(self) -> &'static str {
        match self {
            Self::Text => "a string",
            Self::Month => "a month",
            Self::Period => "a period",
            Self::Tenure => "a length of time",
            Self::Metric => "a metric",
        }
    }

    const fn example(self) -> &'static str {
        match self {
            Self::Text => "\"Ferris\"",
            Self::Month => "2021-08",
            Self::Period => "2021-08..present",
            Self::Tenure => "8 years",
            Self::Metric => "40%",
        }
    }
}

/// A field that a block may have.
struct FieldSpec {
    name: &'static str,
    ty: Type,
    required: bool,
}

const fn required(name: &'static str, ty: Type) -> FieldSpec {
    FieldSpec {
        name,
        ty,
        required: true,
    }
}

const fn optional(name: &'static str, ty: Type) -> FieldSpec {
    FieldSpec {
        name,
        ty,
        required: false,
    }
}

const RESUME_FIELDS: &[FieldSpec] = &[
    optional("name", Type::Text),
    optional("as_of", Type::Month),
    optional("headline", Type::Text),
    optional("email", Type::Text),
    optional("phone", Type::Text),
    optional("location", Type::Text),
    optional("website", Type::Text),
    optional("summary", Type::Text),
    optional("clearance", Type::Text),
];
const SKILL_FIELDS: &[FieldSpec] = &[
    optional("label", Type::Text),
    optional("since", Type::Month),
    optional("claim", Type::Tenure),
];
const ROLE_FIELDS: &[FieldSpec] = &[
    required("org", Type::Text),
    required("title", Type::Text),
    required("period", Type::Period),
    optional("location", Type::Text),
];
const WIN_FIELDS: &[FieldSpec] = &[optional("metric", Type::Metric)];
const EDUCATION_FIELDS: &[FieldSpec] = &[
    required("school", Type::Text),
    required("period", Type::Period),
    optional("degree", Type::Text),
    optional("area", Type::Text),
];
const CERT_FIELDS: &[FieldSpec] = &[
    required("title", Type::Text),
    required("issuer", Type::Text),
    optional("issued", Type::Month),
];

const ITEMS: [&str; 6] = ["skill", "role", "education", "cert", "link", "gap"];

/// Parses a resume. The document is present only if there are no diagnostics.
pub(crate) fn parse(tokens: TokenStream) -> (Option<Document>, Vec<Finding>) {
    let mut parser = Parser {
        findings: Vec::new(),
    };
    let end = TokenSpan::of(tokens.clone(), Span::call_site());
    let mut cursor = Cursor::new(tokens, TokenSpan::at(end.end));
    let document = parser.document(&mut cursor);
    let sound = parser.findings.is_empty();
    (document.ok().filter(|_| sound), parser.findings)
}

/// A position in a list of tokens.
struct Cursor {
    tokens: Vec<TokenTree>,
    position: usize,
    end: TokenSpan,
    previous: TokenSpan,
}

impl Cursor {
    fn new(tokens: TokenStream, end: TokenSpan) -> Self {
        let mut flat = Vec::new();
        flatten(tokens, &mut flat);
        Self {
            tokens: flat,
            position: 0,
            end,
            previous: end,
        }
    }

    fn of_group(group: &Group) -> Self {
        Self::new(group.stream(), TokenSpan::at(group.span_close()))
    }

    fn peek(&self) -> Option<&TokenTree> {
        self.tokens.get(self.position)
    }

    fn peek_second(&self) -> Option<&TokenTree> {
        self.tokens.get(self.position + 1)
    }

    fn next(&mut self) -> Option<TokenTree> {
        let token = self.peek().cloned()?;
        self.previous = TokenSpan::at(token.span());
        self.position += 1;
        Some(token)
    }

    fn at_end(&self) -> bool {
        self.position >= self.tokens.len()
    }

    /// Where the next token is, or the end.
    fn span(&self) -> TokenSpan {
        self.peek()
            .map_or(self.end, |token| TokenSpan::at(token.span()))
    }

    fn at_punct(&self, wanted: char) -> bool {
        is_punct(self.peek(), wanted)
    }

    fn at_word(&self, wanted: &str) -> bool {
        is_word(self.peek(), wanted)
    }

    fn eat_punct(&mut self, wanted: char) -> bool {
        let found = self.at_punct(wanted);
        if found {
            self.next();
        }
        found
    }

    fn eat_word(&mut self, wanted: &str) -> bool {
        let found = self.at_word(wanted);
        if found {
            self.next();
        }
        found
    }

    fn eat_group(&mut self, wanted: Delimiter) -> Option<Group> {
        match self.peek() {
            Some(TokenTree::Group(group)) if group.delimiter() == wanted => {
                let group = group.clone();
                self.next();
                Some(group)
            }
            _ => None,
        }
    }

    /// Skips past the next `;` or `{ ... }`.
    fn recover(&mut self) {
        while let Some(token) = self.next() {
            let done = match &token {
                TokenTree::Punct(punct) => punct.as_char() == ';',
                TokenTree::Group(group) => group.delimiter() == Delimiter::Brace,
                _ => false,
            };
            if done {
                return;
            }
        }
    }

    fn describe(&self) -> String {
        self.peek().map_or_else(|| "the end".to_owned(), describe)
    }
}

/// Removes the invisible groups that macro expansion can add.
fn flatten(tokens: TokenStream, flat: &mut Vec<TokenTree>) {
    for token in tokens {
        match token {
            TokenTree::Group(group) if group.delimiter() == Delimiter::None => {
                flatten(group.stream(), flat);
            }
            other => flat.push(other),
        }
    }
}

fn is_punct(token: Option<&TokenTree>, wanted: char) -> bool {
    matches!(token, Some(TokenTree::Punct(punct)) if punct.as_char() == wanted)
}

fn is_word(token: Option<&TokenTree>, wanted: &str) -> bool {
    matches!(token, Some(TokenTree::Ident(ident)) if ident == wanted)
}

fn describe(token: &TokenTree) -> String {
    match token {
        TokenTree::Group(group) => match group.delimiter() {
            Delimiter::Brace => "`{`".to_owned(),
            Delimiter::Bracket => "`[`".to_owned(),
            Delimiter::Parenthesis | Delimiter::None => "`(`".to_owned(),
        },
        TokenTree::Literal(literal) => {
            let text = literal.to_string();
            if text.starts_with(['"', 'r']) {
                "a string".to_owned()
            } else {
                format!("`{text}`")
            }
        }
        other => format!("`{other}`"),
    }
}

/// Attributes in front of an entry or a win.
#[derive(Default)]
struct Attributes {
    audience: Option<Spanned<String>>,
    expected_gap: Option<Spanned<String>>,
    doc: Option<Spanned<String>>,
}

/// A field that was written. One whose value was bad is present without it.
struct Given {
    name: &'static str,
    span: TokenSpan,
    value: Option<(Value, TokenSpan)>,
}

/// The fields of one block.
struct Fields {
    given: Vec<Given>,
    sound: bool,
}

impl Fields {
    fn value(&self, name: &str) -> Option<&(Value, TokenSpan)> {
        self.given
            .iter()
            .find(|given| given.name == name)
            .and_then(|given| given.value.as_ref())
    }

    fn text(&self, name: &str) -> Option<String> {
        match self.value(name) {
            Some((Value::Text(text), _)) => Some(text.clone()),
            _ => None,
        }
    }

    fn month(&self, name: &str) -> Option<Spanned<Month>> {
        match self.value(name) {
            Some((Value::Month(value), span)) => Some(Spanned {
                value: *value,
                span: *span,
            }),
            _ => None,
        }
    }

    fn tenure(&self, name: &str) -> Option<Spanned<Tenure>> {
        match self.value(name) {
            Some((Value::Tenure(value), span)) => Some(Spanned {
                value: *value,
                span: *span,
            }),
            _ => None,
        }
    }

    fn period(&self, name: &str) -> Option<PeriodExpr> {
        match self.value(name) {
            Some((Value::Period(period), _)) => Some(*period),
            _ => None,
        }
    }

    fn metric(&self, name: &str) -> Option<Spanned<String>> {
        match self.value(name) {
            Some((Value::Metric(value), span)) => Some(Spanned {
                value: value.clone(),
                span: *span,
            }),
            _ => None,
        }
    }
}

struct Parser {
    findings: Vec<Finding>,
}

impl Parser {
    fn fail<T>(&mut self, finding: Finding) -> Parsed<T> {
        self.findings.push(finding);
        Err(Reported)
    }

    fn unexpected<T>(&mut self, cursor: &Cursor, wanted: &str) -> Parsed<T> {
        let message = format!("expected {wanted}, found {}", cursor.describe());
        self.fail(Finding::error(Code::R1001, cursor.span(), message))
    }

    /// Reports a missing `;` after the previous token, then carries on.
    fn semicolon(&mut self, cursor: &mut Cursor) {
        if cursor.eat_punct(';') {
            return;
        }
        let message = format!("expected `;`, found {}", cursor.describe());
        self.findings.push(
            Finding::error(Code::R1001, cursor.previous, message).with_label("add `;` after this"),
        );
        // Anything but the start of a new entry belongs to the same mistake.
        let starts_entry = matches!(cursor.peek(), Some(TokenTree::Ident(_)))
            || cursor.at_punct('#')
            || cursor.at_end();
        if !starts_entry {
            cursor.recover();
        }
    }

    fn word(&mut self, cursor: &mut Cursor, wanted: &str) -> Parsed<Spanned<String>> {
        match cursor.peek() {
            Some(TokenTree::Ident(ident)) => {
                let spanned = Spanned {
                    value: ident.to_string(),
                    span: TokenSpan::at(ident.span()),
                };
                cursor.next();
                Ok(spanned)
            }
            _ => self.unexpected(cursor, wanted),
        }
    }

    fn punct(&mut self, cursor: &mut Cursor, wanted: char) -> Parsed<()> {
        if cursor.eat_punct(wanted) {
            return Ok(());
        }
        self.unexpected(cursor, &format!("`{wanted}`"))
    }

    fn group(&mut self, cursor: &mut Cursor, delimiter: Delimiter, text: &str) -> Parsed<Group> {
        match cursor.eat_group(delimiter) {
            Some(group) => Ok(group),
            None => self.unexpected(cursor, text),
        }
    }

    fn finished(&mut self, cursor: &Cursor) -> Parsed<()> {
        if cursor.at_end() {
            return Ok(());
        }
        let message = format!("unexpected {}", cursor.describe());
        self.fail(Finding::error(Code::R1001, cursor.span(), message))
    }

    // ---- documents and entries ----

    fn document(&mut self, cursor: &mut Cursor) -> Parsed<Document> {
        let mut levels = Vec::new();
        self.level_attributes(cursor, &mut levels);
        if !cursor.eat_word("resume") {
            return self.unexpected(cursor, "`resume NAME { ... }`");
        }
        let name = self.word(cursor, "a name")?;
        let body = self.group(cursor, Delimiter::Brace, "`{`")?;
        let mut inside = Cursor::of_group(&body);
        self.level_attributes(&mut inside, &mut levels);
        let mut entries = Vec::new();
        while !inside.at_end() {
            if let Ok(entry) = self.entry(&mut inside) {
                entries.push(entry);
            }
        }
        self.finished(cursor)?;
        Ok(Document {
            name,
            levels,
            entries,
        })
    }

    fn level_attributes(&mut self, cursor: &mut Cursor, levels: &mut Vec<(Target, Level)>) {
        while cursor.at_punct('#') && is_punct(cursor.peek_second(), '!') {
            cursor.next();
            cursor.next();
            // A bad attribute has no `;`, so the next one can still be read.
            if let Ok(group) = self.group(cursor, Delimiter::Bracket, "`[`") {
                let _: Parsed<()> = self.level_attribute(&group, levels);
            } else {
                cursor.recover();
            }
        }
    }

    fn level_attribute(&mut self, group: &Group, levels: &mut Vec<(Target, Level)>) -> Parsed<()> {
        let mut cursor = Cursor::of_group(group);
        let word = self.word(&mut cursor, "`allow` or `deny`")?;
        let level = match word.value.as_str() {
            "allow" => Level::Allow,
            "deny" => Level::Deny,
            other => {
                let message = format!("unknown attribute `{other}`");
                return self.fail(
                    Finding::error(Code::R1003, word.span, message)
                        .with_help("use `#![allow(...)]` or `#![deny(...)]`"),
                );
            }
        };
        let list = self.group(&mut cursor, Delimiter::Parenthesis, "`(`")?;
        self.finished(&cursor)?;
        for name in self.word_list(&list, "a lint")? {
            match Target::from_name(&name.value) {
                Some(target) => levels.push((target, level)),
                None => {
                    let finding = Finding::error(
                        Code::R1006,
                        name.span,
                        format!("unknown lint `{}`", name.value),
                    );
                    self.findings
                        .push(with_suggestion(finding, &name.value, Target::names()));
                }
            }
        }
        Ok(())
    }

    fn word_list(&mut self, group: &Group, wanted: &str) -> Parsed<Vec<Spanned<String>>> {
        let mut cursor = Cursor::of_group(group);
        let mut words = Vec::new();
        while !cursor.at_end() {
            words.push(self.word(&mut cursor, wanted)?);
            if !cursor.at_end() {
                self.punct(&mut cursor, ',')?;
            }
        }
        Ok(words)
    }

    /// Parses one entry. On failure, skips to the next one.
    fn entry(&mut self, cursor: &mut Cursor) -> Parsed<Entry> {
        let attributes = self.attributes(cursor);
        if cursor.at_end() {
            return self.unexpected(cursor, "an item after the attribute");
        }
        let start = cursor.position;
        let entry = self.entry_after(cursor, attributes);
        if entry.is_err() && !self.resynchronized(cursor, start) {
            cursor.recover();
        }
        entry
    }

    /// Whether the cursor already sits just past an entry.
    fn resynchronized(&self, cursor: &Cursor, start: usize) -> bool {
        if cursor.position <= start {
            return false;
        }
        match cursor.tokens.get(cursor.position - 1) {
            Some(TokenTree::Punct(punct)) => punct.as_char() == ';',
            Some(TokenTree::Group(group)) => group.delimiter() == Delimiter::Brace,
            _ => cursor.at_end(),
        }
    }

    fn entry_after(&mut self, cursor: &mut Cursor, attributes: Attributes) -> Parsed<Entry> {
        let visibility = self.visibility(cursor)?;
        let named_field = is_punct(cursor.peek_second(), ':');
        let word = match cursor.peek() {
            Some(TokenTree::Ident(ident)) => Spanned {
                value: ident.to_string(),
                span: TokenSpan::at(ident.span()),
            },
            _ => return self.unexpected(cursor, "a field or an item"),
        };
        if let Some(visibility) = &visibility
            && !named_field
        {
            return self.fail(
                Finding::error(
                    Code::R1001,
                    visibility.span,
                    "`pub(...)` goes on fields only",
                )
                .with_help("use `#[cfg(audience = \"...\")]` on an item"),
            );
        }
        let keyword = if named_field { "" } else { word.value.as_str() };
        self.misplaced(&attributes, keyword)?;
        let audience = self.one_audience(attributes.audience, visibility)?;
        if named_field {
            let field = self.field(cursor, RESUME_FIELDS, "a resume")?;
            return Ok(Entry {
                audience,
                kind: EntryKind::Field(field),
            });
        }
        if ITEMS.contains(&keyword) {
            cursor.next();
        }
        let kind = match keyword {
            "skill" => EntryKind::Skill(self.skill(cursor)?),
            "role" => EntryKind::Role(self.role(cursor, attributes.doc)?),
            "education" => EntryKind::Education(self.education(cursor)?),
            "cert" => EntryKind::Cert(self.cert(cursor)?),
            "link" => EntryKind::Link(self.link(cursor)?),
            "gap" => EntryKind::Gap(self.gap(cursor, word.span, attributes.expected_gap)?),
            other => {
                let is_field = RESUME_FIELDS.iter().any(|field| field.name == other);
                let finding =
                    Finding::error(Code::R1002, word.span, format!("unknown item `{other}`"));
                return self.fail(if is_field {
                    finding.with_help(format!("a field needs a colon: `{other}: ...;`"))
                } else {
                    with_suggestion(finding, other, ITEMS)
                });
            }
        };
        Ok(Entry { audience, kind })
    }

    fn visibility(&mut self, cursor: &mut Cursor) -> Parsed<Option<Spanned<String>>> {
        if !cursor.at_word("pub") {
            return Ok(None);
        }
        let start = cursor.span();
        cursor.next();
        let group = self.group(cursor, Delimiter::Parenthesis, "`(` and an audience")?;
        let mut inside = Cursor::of_group(&group);
        let audience = self.word(&mut inside, "an audience")?;
        self.finished(&inside)?;
        Ok(Some(Spanned {
            value: audience.value,
            span: start.to(cursor.previous),
        }))
    }

    fn one_audience(
        &mut self,
        attribute: Option<Spanned<String>>,
        visibility: Option<Spanned<String>>,
    ) -> Parsed<Option<String>> {
        match (attribute, visibility) {
            (Some(attribute), Some(visibility)) => self.fail(
                Finding::error(
                    Code::R1003,
                    attribute.span,
                    "`pub(...)` already says who this is for",
                )
                .with_related(visibility.span, "audience given here"),
            ),
            (Some(one), None) | (None, Some(one)) => Ok(Some(one.value)),
            (None, None) => Ok(None),
        }
    }

    fn misplaced(&mut self, attributes: &Attributes, keyword: &str) -> Parsed<()> {
        if let Some(doc) = &attributes.doc
            && keyword != "role"
        {
            return self.fail(
                Finding::error(
                    Code::R1003,
                    doc.span,
                    "doc comment does not document anything",
                )
                .with_help("`///` goes on a `role` or a `win`; use `//` for other comments"),
            );
        }
        if let Some(expected) = &attributes.expected_gap
            && keyword != "gap"
        {
            return self.fail(
                Finding::error(
                    Code::R1003,
                    expected.span,
                    "`expect(gap)` is not on a `gap`",
                )
                .with_help("put it in front of `gap A..B;`"),
            );
        }
        Ok(())
    }

    // ---- attributes ----

    fn attributes(&mut self, cursor: &mut Cursor) -> Attributes {
        let mut attributes = Attributes::default();
        while cursor.at_punct('#') {
            let start = cursor.span();
            cursor.next();
            if cursor.at_punct('!') {
                cursor.next();
                cursor.eat_group(Delimiter::Bracket);
                self.findings.push(
                    Finding::error(
                        Code::R1003,
                        start.to(cursor.previous),
                        "an inner attribute must come before every entry",
                    )
                    .with_help("move it to the top of the resume"),
                );
                continue;
            }
            match cursor.eat_group(Delimiter::Bracket) {
                Some(group) => {
                    let span = start.to(TokenSpan::at(group.span_close()));
                    // Failures are recorded; the next attribute can still be read.
                    let _: Parsed<()> = self.attribute(&group, span, &mut attributes);
                }
                None => {
                    let _: Parsed<()> = self.unexpected(cursor, "`[`");
                    return attributes;
                }
            }
        }
        attributes
    }

    fn attribute(
        &mut self,
        group: &Group,
        span: TokenSpan,
        attributes: &mut Attributes,
    ) -> Parsed<()> {
        let mut cursor = Cursor::of_group(group);
        let word = self.word(&mut cursor, "an attribute")?;
        match word.value.as_str() {
            "doc" => {
                self.punct(&mut cursor, '=')?;
                let line = self.any_string(&mut cursor)?.value;
                self.finished(&cursor)?;
                let line = line.trim().to_owned();
                attributes.doc = Some(match attributes.doc.take() {
                    Some(earlier) => Spanned {
                        value: format!("{} {line}", earlier.value).trim().to_owned(),
                        span: earlier.span.to(span),
                    },
                    None => Spanned { value: line, span },
                });
                Ok(())
            }
            "cfg" => {
                let args = self.group(&mut cursor, Delimiter::Parenthesis, "`(`")?;
                self.finished(&cursor)?;
                let mut args = Cursor::of_group(&args);
                let value = self.named_string(&mut args, "audience")?;
                self.finished(&args)?;
                if attributes.audience.is_some() {
                    return self.fail(
                        Finding::error(Code::R1003, span, "an element has one audience at most")
                            .with_help("write it once per audience"),
                    );
                }
                attributes.audience = Some(Spanned { value, span });
                Ok(())
            }
            "expect" => {
                let args = self.group(&mut cursor, Delimiter::Parenthesis, "`(`")?;
                self.finished(&cursor)?;
                let mut args = Cursor::of_group(&args);
                let lint = self.word(&mut args, "`gap`")?;
                if lint.value != "gap" {
                    let message = format!("`{}` cannot be expected", lint.value);
                    return self.fail(
                        Finding::error(Code::R1003, lint.span, message).with_help("only `gap` can"),
                    );
                }
                self.punct(&mut args, ',')?;
                let value = self.named_string(&mut args, "reason")?;
                self.finished(&args)?;
                attributes.expected_gap = Some(Spanned { value, span });
                Ok(())
            }
            other => {
                let finding = Finding::error(
                    Code::R1003,
                    word.span,
                    format!("unknown attribute `{other}`"),
                );
                self.fail(with_suggestion(finding, other, ["cfg", "expect"]))
            }
        }
    }

    fn named_string(&mut self, cursor: &mut Cursor, name: &str) -> Parsed<String> {
        if !cursor.eat_word(name) {
            return self.unexpected(cursor, &format!("`{name} = \"...\"`"));
        }
        self.punct(cursor, '=')?;
        Ok(self.string(cursor)?.value)
    }

    // ---- items ----

    fn skill(&mut self, cursor: &mut Cursor) -> Parsed<Skill> {
        let name = self.word(cursor, "a skill name")?;
        let fields = self.optional_block(cursor, &name, "skill", SKILL_FIELDS)?;
        Ok(Skill {
            label: fields.text("label"),
            since: fields.month("since"),
            claim: fields.tenure("claim"),
            name,
        })
    }

    fn role(&mut self, cursor: &mut Cursor, doc: Option<Spanned<String>>) -> Parsed<Role> {
        let name = self.word(cursor, "a role name")?;
        self.punct(cursor, ':')?;
        let ampersand = cursor.span();
        if !cursor.at_punct('&') {
            let message = format!("expected `&` or `&mut`, found {}", cursor.describe());
            return self.fail(
                Finding::error(Code::R1001, cursor.span(), message)
                    .with_help("a role borrows your time: `&mut FullTime` or `&Advisory`"),
            );
        }
        cursor.next();
        let exclusive = cursor.eat_word("mut");
        let kind_name = self.word(cursor, "a kind of role")?;
        let kind = Kind::ALL
            .into_iter()
            .find(|kind| kind.name() == kind_name.value);
        if kind.is_none() {
            let finding = Finding::error(
                Code::R0412,
                kind_name.span,
                format!("cannot find kind `{}`", kind_name.value),
            );
            let names = Kind::ALL.map(Kind::name);
            self.findings.push(match closest(&kind_name.value, names) {
                Some(near) => finding.with_help(format!("did you mean `{near}`?")),
                None => finding.with_help(format!("the kinds are `{}`", names.join("`, `"))),
            });
        }
        let body = self.group(cursor, Delimiter::Brace, "`{`")?;
        let mut wins = Vec::new();
        let fields = self.block(&body, &name, "role", ROLE_FIELDS, Some(&mut wins));
        let (Some(kind), true) = (kind, fields.sound) else {
            return Err(Reported);
        };
        match (
            fields.text("org"),
            fields.text("title"),
            fields.period("period"),
        ) {
            (Some(org), Some(title), Some(period)) => Ok(Role {
                name,
                exclusive,
                kind: Spanned {
                    value: kind,
                    span: ampersand.to(kind_name.span),
                },
                org,
                title,
                location: fields.text("location"),
                period,
                summary: doc.map(|doc| doc.value),
                wins,
            }),
            _ => Err(Reported),
        }
    }

    fn win(&mut self, cursor: &mut Cursor, attributes: Attributes) -> Parsed<Win> {
        if let Some(expected) = &attributes.expected_gap {
            return self.fail(Finding::error(
                Code::R1003,
                expected.span,
                "`expect(gap)` is not on a `gap`",
            ));
        }
        let unsafety = cursor.at_word("unsafe").then(|| cursor.span());
        if unsafety.is_some() {
            cursor.next();
        }
        if !cursor.eat_word("win") {
            return self.unexpected(cursor, "`win`");
        }
        let text = self.string(cursor)?;
        let proves = if cursor.eat_word("proves") {
            let list = self.group(cursor, Delimiter::Bracket, "`[` and a list of skills")?;
            self.word_list(&list, "a skill")?
        } else {
            Vec::new()
        };
        let anchor = Spanned {
            value: text.value.clone(),
            span: text.span,
        };
        let fields = self.optional_block(cursor, &anchor, "win", WIN_FIELDS)?;
        Ok(Win {
            audience: attributes.audience.map(|audience| audience.value),
            unsafety,
            text,
            detail: attributes.doc.map(|doc| doc.value),
            proves,
            metric: fields.metric("metric"),
        })
    }

    fn education(&mut self, cursor: &mut Cursor) -> Parsed<Education> {
        let name = self.word(cursor, "a name")?;
        let body = self.group(cursor, Delimiter::Brace, "`{`")?;
        let fields = self.block(&body, &name, "education", EDUCATION_FIELDS, None);
        match (fields.sound, fields.text("school"), fields.period("period")) {
            (true, Some(school), Some(period)) => Ok(Education {
                name,
                school,
                degree: fields.text("degree"),
                area: fields.text("area"),
                period,
            }),
            _ => Err(Reported),
        }
    }

    fn cert(&mut self, cursor: &mut Cursor) -> Parsed<Cert> {
        let name = self.word(cursor, "a name")?;
        let body = self.group(cursor, Delimiter::Brace, "`{`")?;
        let fields = self.block(&body, &name, "cert", CERT_FIELDS, None);
        match (fields.sound, fields.text("title"), fields.text("issuer")) {
            (true, Some(title), Some(issuer)) => Ok(Cert {
                name,
                title,
                issuer,
                issued: fields.month("issued"),
            }),
            _ => Err(Reported),
        }
    }

    fn link(&mut self, cursor: &mut Cursor) -> Parsed<Link> {
        let site = self.word(cursor, "a site name")?;
        self.punct(cursor, ':')?;
        let url = self.string(cursor)?.value;
        self.semicolon(cursor);
        Ok(Link { site, url })
    }

    fn gap(
        &mut self,
        cursor: &mut Cursor,
        keyword: TokenSpan,
        reason: Option<Spanned<String>>,
    ) -> Parsed<Gap> {
        let period = self.period(cursor)?;
        self.semicolon(cursor);
        match reason {
            Some(reason) => Ok(Gap {
                period,
                reason: reason.value,
            }),
            None => self.fail(
                Finding::error(
                    Code::R1010,
                    keyword.to(period.span()),
                    "a gap needs a reason",
                )
                .with_help("write `#[expect(gap, reason = \"...\")]` in front of it"),
            ),
        }
    }

    // ---- blocks and fields ----

    fn optional_block(
        &mut self,
        cursor: &mut Cursor,
        name: &Spanned<String>,
        what: &str,
        specs: &[FieldSpec],
    ) -> Parsed<Fields> {
        let fields = match cursor.eat_group(Delimiter::Brace) {
            Some(body) => self.block(&body, name, what, specs, None),
            None => {
                self.semicolon(cursor);
                Fields {
                    given: Vec::new(),
                    sound: true,
                }
            }
        };
        if fields.sound {
            Ok(fields)
        } else {
            Err(Reported)
        }
    }

    fn block(
        &mut self,
        body: &Group,
        name: &Spanned<String>,
        what: &str,
        specs: &[FieldSpec],
        mut wins: Option<&mut Vec<Win>>,
    ) -> Fields {
        let before = self.findings.len();
        let mut cursor = Cursor::of_group(body);
        let mut given: Vec<Given> = Vec::new();
        while !cursor.at_end() {
            let start = cursor.position;
            let is_field = is_punct(cursor.peek_second(), ':');
            let outcome = match wins.as_deref_mut() {
                Some(wins) if !is_field => {
                    let attributes = self.attributes(&mut cursor);
                    self.win(&mut cursor, attributes).map(|win| wins.push(win))
                }
                _ => self.block_field(&mut cursor, specs, what, &mut given),
            };
            if outcome.is_err() && !self.resynchronized(&cursor, start) {
                cursor.recover();
            }
        }
        for spec in specs.iter().filter(|spec| spec.required) {
            if !given.iter().any(|given| given.name == spec.name) {
                self.findings.push(
                    Finding::error(
                        Code::R0063,
                        name.span,
                        format!("missing field `{}` in {what} `{}`", spec.name, name.value),
                    )
                    .with_help(format!(
                        "add `{}: {};`",
                        spec.name,
                        spec.ty.example()
                    )),
                );
            }
        }
        Fields {
            given,
            sound: self.findings.len() == before,
        }
    }

    fn block_field(
        &mut self,
        cursor: &mut Cursor,
        specs: &[FieldSpec],
        what: &str,
        given: &mut Vec<Given>,
    ) -> Parsed<()> {
        if cursor.at_punct('#') {
            let message = format!("attributes are not allowed inside a {what}'s fields");
            return self.fail(Finding::error(Code::R1003, cursor.span(), message));
        }
        let (name, span) = self.field_name(cursor, specs, &format!("a {what}"))?;
        if let Some(first) = given.iter().find(|given| given.name == name.name) {
            self.findings.push(
                Finding::error(
                    Code::R0124,
                    span,
                    format!("field `{}` is given more than once", name.name),
                )
                .with_related(first.span, "first given here"),
            );
        }
        match self.value(cursor, name) {
            Ok(value) => {
                given.push(Given {
                    name: name.name,
                    span,
                    value: Some(value),
                });
                self.semicolon(cursor);
                Ok(())
            }
            Err(reported) => {
                given.push(Given {
                    name: name.name,
                    span,
                    value: None,
                });
                Err(reported)
            }
        }
    }

    fn field(&mut self, cursor: &mut Cursor, specs: &[FieldSpec], what: &str) -> Parsed<Field> {
        let (spec, span) = self.field_name(cursor, specs, what)?;
        let (value, value_span) = self.value(cursor, spec)?;
        self.semicolon(cursor);
        Ok(Field {
            key: Spanned {
                value: spec.name,
                span,
            },
            value,
            value_span,
        })
    }

    fn field_name<'s>(
        &mut self,
        cursor: &mut Cursor,
        specs: &'s [FieldSpec],
        what: &str,
    ) -> Parsed<(&'s FieldSpec, TokenSpan)> {
        let word = self.word(cursor, "a field")?;
        self.punct(cursor, ':')?;
        match specs.iter().find(|spec| spec.name == word.value) {
            Some(spec) => Ok((spec, word.span)),
            None => {
                let finding = Finding::error(
                    Code::R0560,
                    word.span,
                    format!("{what} has no field `{}`", word.value),
                );
                let names: Vec<&str> = specs.iter().map(|spec| spec.name).collect();
                self.fail(match closest(&word.value, names.iter().copied()) {
                    Some(near) => finding.with_help(format!("did you mean `{near}`?")),
                    None => finding.with_help(format!("the fields are `{}`", names.join("`, `"))),
                })
            }
        }
    }

    // ---- values ----

    fn value(&mut self, cursor: &mut Cursor, spec: &FieldSpec) -> Parsed<(Value, TokenSpan)> {
        let start = cursor.span();
        let value = match spec.ty {
            Type::Text => Value::Text(self.string(cursor)?.value),
            Type::Month => Value::Month(self.month(cursor)?.value),
            Type::Period => Value::Period(self.period(cursor)?),
            Type::Tenure => Value::Tenure(self.tenure(cursor)?),
            Type::Metric => Value::Metric(self.metric(cursor)?),
        };
        Ok((value, start.to(cursor.previous)))
    }

    fn mismatch<T>(&mut self, cursor: &Cursor, ty: Type) -> Parsed<T> {
        let message = format!("expected {}, found {}", ty.describe(), cursor.describe());
        self.fail(
            Finding::error(Code::R0308, cursor.span(), message)
                .with_help(format!("it looks like `{}`", ty.example())),
        )
    }

    /// A string that says something.
    fn string(&mut self, cursor: &mut Cursor) -> Parsed<Spanned<String>> {
        let string = self.any_string(cursor)?;
        if string.value.trim().is_empty() {
            return self.fail(Finding::error(
                Code::R1007,
                string.span,
                "this string is empty",
            ));
        }
        Ok(string)
    }

    fn any_string(&mut self, cursor: &mut Cursor) -> Parsed<Spanned<String>> {
        let Some(TokenTree::Literal(literal)) = cursor.peek() else {
            return self.mismatch(cursor, Type::Text);
        };
        let span = TokenSpan::at(literal.span());
        match litrs::StringLit::parse(literal.to_string()) {
            Ok(string) if string.suffix().is_empty() => {
                cursor.next();
                Ok(Spanned {
                    value: string.value().to_owned(),
                    span,
                })
            }
            Ok(string) => {
                let message = format!("a string cannot have the suffix `{}`", string.suffix());
                self.fail(Finding::error(Code::R1005, span, message))
            }
            Err(_) => self.mismatch(cursor, Type::Text),
        }
    }

    /// A plain decimal integer, or a mismatch against `ty`.
    fn integer(&mut self, cursor: &mut Cursor, ty: Type) -> Parsed<u32> {
        let Some(TokenTree::Literal(literal)) = cursor.peek() else {
            return self.mismatch(cursor, ty);
        };
        let span = TokenSpan::at(literal.span());
        let text = literal.to_string();
        let Ok(integer) = litrs::IntegerLit::parse(text.as_str()) else {
            return self.mismatch(cursor, ty);
        };
        if !integer.suffix().is_empty() {
            let (number, suffix) = (integer.raw_main_part(), integer.suffix());
            return self.fail(
                Finding::error(Code::R1005, span, format!("`{text}` has a suffix"))
                    .with_help(format!("write `{number} {suffix}`")),
            );
        }
        match integer.value::<u32>() {
            Some(value) if integer.base() == litrs::IntegerBase::Decimal => {
                cursor.next();
                Ok(value)
            }
            _ => self.fail(Finding::error(
                Code::R1005,
                span,
                format!("`{text}` is not a decimal number in range"),
            )),
        }
    }

    fn month(&mut self, cursor: &mut Cursor) -> Parsed<Spanned<Month>> {
        let start = cursor.span();
        let year = self.integer(cursor, Type::Month)?;
        if !cursor.eat_punct('-') {
            return self.fail(
                Finding::error(
                    Code::R1004,
                    start,
                    format!("expected a month, found the year `{year}`"),
                )
                .with_help(format!("add the month, as in `{year}-01`")),
            );
        }
        let number = self.integer(cursor, Type::Month)?;
        let span = start.to(cursor.previous);
        match Month::new(year, number) {
            Some(value) => Ok(Spanned { value, span }),
            None => self.fail(
                Finding::error(
                    Code::R1004,
                    span,
                    format!("there is no month {year}-{number:02}"),
                )
                .with_note("years run from 1900 to 2199 and months from 01 to 12"),
            ),
        }
    }

    fn period(&mut self, cursor: &mut Cursor) -> Parsed<PeriodExpr> {
        let start = self.month(cursor)?;
        if !(cursor.at_punct('.') && is_punct(cursor.peek_second(), '.')) {
            return self.unexpected(cursor, "`..` or `..=`");
        }
        cursor.next();
        cursor.next();
        let inclusive = cursor.eat_punct('=');
        let end = if cursor.at_word("present") {
            let span = cursor.span();
            cursor.next();
            Spanned {
                value: End::Present,
                span,
            }
        } else {
            let month = self.month(cursor)?;
            Spanned {
                value: End::At(month.value),
                span: month.span,
            }
        };
        Ok(PeriodExpr {
            start,
            inclusive,
            end,
        })
    }

    fn tenure(&mut self, cursor: &mut Cursor) -> Parsed<Tenure> {
        let start = cursor.span();
        let number = self.integer(cursor, Type::Tenure)?;
        let unit = match cursor.peek() {
            Some(TokenTree::Ident(ident)) => ident.to_string(),
            _ => String::new(),
        };
        let tenure = match unit.as_str() {
            "year" | "years" => Tenure::from_years(number),
            "month" | "months" => Some(Tenure::from_months(number)),
            _ => return self.unexpected(cursor, "`years` or `months`"),
        };
        cursor.next();
        match tenure {
            Some(tenure) => Ok(tenure),
            None => self.fail(Finding::error(
                Code::R1005,
                start.to(cursor.previous),
                "that is longer than recorded history",
            )),
        }
    }

    fn metric(&mut self, cursor: &mut Cursor) -> Parsed<String> {
        let Some(TokenTree::Literal(literal)) = cursor.peek() else {
            return self.mismatch(cursor, Type::Metric);
        };
        let text = literal.to_string();
        if text.starts_with(['"', 'r']) {
            return Ok(self.string(cursor)?.value);
        }
        let span = TokenSpan::at(literal.span());
        let suffix = match litrs::Literal::parse(text.as_str()) {
            Ok(litrs::Literal::Integer(number)) => number.suffix().to_owned(),
            Ok(litrs::Literal::Float(number)) => number.suffix().to_owned(),
            _ => return self.mismatch(cursor, Type::Metric),
        };
        if !suffix.is_empty() {
            let number = text.strip_suffix(suffix.as_str()).unwrap_or(&text);
            return self.fail(
                Finding::error(Code::R1005, span, format!("`{text}` has a suffix"))
                    .with_help(format!("write `{number} {suffix}`")),
            );
        }
        cursor.next();
        let number = text.replace('_', ",");
        if cursor.eat_punct('%') {
            return Ok(format!("{number}%"));
        }
        match cursor.peek() {
            Some(TokenTree::Ident(unit)) => {
                let unit = unit.to_string();
                cursor.next();
                Ok(format!("{number} {unit}"))
            }
            _ => Ok(number),
        }
    }
}

fn with_suggestion<'a>(
    finding: Finding,
    word: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Finding {
    let candidates: Vec<&str> = candidates.into_iter().collect();
    match closest(word, candidates.iter().copied()) {
        Some(near) => finding.with_help(format!("did you mean `{near}`?")),
        None => finding.with_help(format!("expected one of `{}`", candidates.join("`, `"))),
    }
}
