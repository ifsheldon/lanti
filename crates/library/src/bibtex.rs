//! BibTeX: a parser that keeps every field as written, and the one canonical way `ref.bib` is
//! written (spec 4.4), so the same content always gives the same bytes and a canonical file read
//! and written back is unchanged.
//!
//! Canonical form:
//! ```bibtex
//! @article{vaswani2017attention,
//!   author = {Vaswani, Ashish and Shazeer, Noam},
//!   title = {Attention Is All You Need},
//!   year = {2017},
//! }
//! ```
//! - entry type and field names in lowercase; two spaces, `name = value,` a line, a comma after
//!   the last field too, `}` and a newline to close;
//! - known fields in [`ORDER`], then the rest alphabetically;
//! - a value is `{...}`: quotes and bare numbers become braces, white space runs become one
//!   space, accent and letter escapes become UTF-8 (`{\"u}` → `ü`); `url`, `doi`, `file` and
//!   `eprint` are kept exactly as written; macros (`jan`) and `#` concatenations stay, each literal braced;
//! - BibLaTeX's `journaltitle`, `location` and a year-only `date` are written as `journal`,
//!   `address` and `year` when those aren't there already.

use crate::latex;
use crate::names::{self, Person};
use std::borrow::Cow;

/// The canonical order of the fields people know; others follow alphabetically.
pub const ORDER: &[&str] = &[
    "author", "editor", "title", "booktitle", "journal", "series", "edition", "volume", "number", "chapter", "pages", "year", "month", "publisher", "organization", "institution", "school", "address", "howpublished", "type", "isbn", "issn", "doi", "eprint", "archiveprefix", "primaryclass", "url", "urldate", "language", "keywords", "note", "abstract",
];

/// Fields whose text is an identifier or a path, never LaTeX.
const VERBATIM: &[&str] = &["url", "doi", "file", "eprint"];

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// `{...}`, its content without the outer braces.
    Braced(String),
    /// `"..."`, its content without the quotes.
    Quoted(String),
    Number(String),
    /// A macro name (`jan`), as written.
    Macro(String),
}

/// A field's value: its parts, joined by `#` in the source.
#[derive(Clone, Debug, PartialEq)]
pub struct Value {
    pub parts: Vec<Part>,
}

impl Value {
    pub fn text(s: impl Into<String>) -> Self {
        Self { parts: vec![Part::Braced(s.into())] }
    }

    /// The value as LaTeX text: literals' contents and macro names, concatenated. Borrowed when
    /// it is one part, as nearly every field is.
    pub fn latex(&self) -> Cow<'_, str> {
        fn text(p: &Part) -> &str {
            match p {
                Part::Braced(t) | Part::Quoted(t) | Part::Number(t) | Part::Macro(t) => t,
            }
        }
        match self.parts.as_slice() {
            [one] => Cow::Borrowed(text(one)),
            parts => Cow::Owned(parts.iter().map(text).collect()),
        }
    }

    /// Plain text for display and search.
    pub fn clean(&self) -> String {
        latex::clean(&self.latex())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// Lowercase.
    pub name: String,
    pub value: Value,
}

/// One entry, its fields in source order.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Lowercase: `article`, `book`, `inproceedings`...
    pub kind: String,
    pub key: String,
    pub fields: Vec<Field>,
    /// Where the key is in the source it was parsed from (bytes), for renaming in place.
    key_span: (usize, usize),
}

/// A whole `.bib` file.
#[derive(Clone, Debug, Default)]
pub struct BibFile {
    pub entries: Vec<Entry>,
    /// `@string` definitions.
    pub strings: Vec<(String, Value)>,
    pub preambles: usize,
    /// Text outside any entry (BibTeX reads it as a comment).
    pub outside_text: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    pub message: String,
    /// 1-based.
    pub line: usize,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

struct Parser<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
}

fn is_name_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b':' | b'.' | b'/' | b'+')
}

impl<'a> Parser<'a> {
    /// The text from `a` to `b`. The parser stops only at ASCII bytes, so both are boundaries;
    /// `get` keeps a slip from being a panic on someone's file.
    fn span(&self, a: usize, b: usize) -> &'a str {
        self.s.get(a..b).unwrap_or_default()
    }

    fn rest(&self) -> &'a str {
        self.s.get(self.i..).unwrap_or_default()
    }

    fn err<T>(&self, msg: impl Into<String>) -> Result<T, ParseError> {
        let line = self.b[..self.i.min(self.b.len())].split(|&c| c == b'\n').count();
        Err(ParseError { message: msg.into(), line })
    }

    fn ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn name(&mut self) -> &'a str {
        let start = self.i;
        while self.i < self.b.len() && is_name_byte(self.b[self.i]) {
            self.i += 1;
        }
        self.span(start, self.i)
    }

    fn expect(&mut self, c: u8, what: impl std::fmt::Display) -> Result<(), ParseError> {
        self.ws();
        if self.peek() == Some(c) {
            self.i += 1;
            Ok(())
        } else {
            self.err(format!("expected {what}"))
        }
    }

    /// From just after an opening brace to just after its closing one; the content.
    fn braced(&mut self) -> Result<&'a str, ParseError> {
        let start = self.i;
        let mut depth = 1;
        while self.i < self.b.len() {
            match self.b[self.i] {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        self.i += 1;
                        return Ok(self.span(start, self.i - 1));
                    }
                }
                _ => {}
            }
            self.i += 1;
        }
        self.i = start;
        self.err("unbalanced braces")
    }

    fn quoted(&mut self) -> Result<&'a str, ParseError> {
        let start = self.i;
        let mut depth = 0;
        while self.i < self.b.len() {
            match self.b[self.i] {
                b'{' => depth += 1,
                b'}' if depth > 0 => depth -= 1,
                b'}' => return self.err("unbalanced braces in a quoted value"),
                b'"' if depth == 0 => {
                    self.i += 1;
                    return Ok(self.span(start, self.i - 1));
                }
                _ => {}
            }
            self.i += 1;
        }
        self.i = start;
        self.err("a quoted value never closes")
    }

    fn value(&mut self) -> Result<Value, ParseError> {
        let mut parts = Vec::new();
        loop {
            self.ws();
            let part = match self.peek() {
                Some(b'{') => {
                    self.i += 1;
                    Part::Braced(self.braced()?.to_string())
                }
                Some(b'"') => {
                    self.i += 1;
                    Part::Quoted(self.quoted()?.to_string())
                }
                Some(c) if c.is_ascii_digit() => {
                    let start = self.i;
                    while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                        self.i += 1;
                    }
                    Part::Number(self.span(start, self.i).to_string())
                }
                Some(c) if is_name_byte(c) => Part::Macro(self.name().to_string()),
                _ => return self.err("expected a value"),
            };
            parts.push(part);
            self.ws();
            if self.peek() == Some(b'#') {
                self.i += 1;
            } else {
                return Ok(Value { parts });
            }
        }
    }

    fn file(&mut self) -> Result<BibFile, ParseError> {
        let mut f = BibFile::default();
        loop {
            let Some((before, _)) = self.rest().split_once('@') else {
                f.outside_text |= !self.rest().trim().is_empty();
                return Ok(f);
            };
            let at = before.len();
            f.outside_text |= !before.trim().is_empty();
            self.i += at + 1;
            self.ws();
            let kind = self.name().to_ascii_lowercase();
            if kind.is_empty() {
                return self.err("expected an entry type after @");
            }
            self.ws();
            let close = match self.peek() {
                Some(b'{') => b'}',
                Some(b'(') => b')',
                _ => return self.err("expected { after the entry type"),
            };
            self.i += 1;
            match kind.as_str() {
                "comment" => {
                    if close == b'}' {
                        self.braced()?;
                    } else {
                        match self.rest().find(')') {
                            Some(n) => self.i += n + 1,
                            None => return self.err("@comment never closes"),
                        }
                    }
                }
                "preamble" => {
                    self.value()?;
                    self.expect(close, "the end of @preamble")?;
                    f.preambles += 1;
                }
                "string" => {
                    self.ws();
                    let name = self.name().to_string();
                    if name.is_empty() {
                        return self.err("expected a name in @string");
                    }
                    self.expect(b'=', "= in @string")?;
                    let v = self.value()?;
                    self.ws();
                    if self.peek() == Some(b',') {
                        self.i += 1;
                    }
                    self.expect(close, "the end of @string")?;
                    f.strings.push((name, v));
                }
                _ => f.entries.push(self.entry(kind, close)?),
            }
        }
    }

    fn entry(&mut self, kind: String, close: u8) -> Result<Entry, ParseError> {
        self.ws();
        let start = self.i;
        while self.i < self.b.len() && !matches!(self.b[self.i], b',' | b'}' | b')' | b'{' | b'"' | b'=' | b'#') && !self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
        let key_span = (start, self.i);
        let key = self.span(start, self.i).to_string();
        if key.is_empty() {
            return self.err("expected the entry's key");
        }
        let mut fields: Vec<Field> = Vec::new();
        self.ws();
        loop {
            match self.peek() {
                Some(c) if c == close => {
                    self.i += 1;
                    return Ok(Entry { kind, key, fields, key_span });
                }
                Some(b',') => self.i += 1,
                _ => return self.err(format!("expected , or the end of entry {key}")),
            }
            self.ws();
            if self.peek() == Some(close) {
                continue;
            }
            let name = self.name().to_ascii_lowercase();
            if name.is_empty() {
                return self.err("expected a field name");
            }
            if fields.iter().any(|f| f.name == name) {
                return self.err(format!("field {name} appears twice"));
            }
            self.expect(b'=', format_args!("= after {name}"))?;
            let value = self.value()?;
            fields.push(Field { name, value });
            self.ws();
        }
    }
}

/// Every entry, string and preamble of a `.bib` file.
pub fn parse_file(src: &str) -> Result<BibFile, ParseError> {
    Parser { s: src, b: src.as_bytes(), i: 0 }.file()
}

fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for w in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

impl Entry {
    pub fn new(kind: &str, key: &str) -> Self {
        Self { kind: kind.to_ascii_lowercase(), key: key.to_string(), fields: Vec::new(), key_span: (0, 0) }
    }

    /// The one entry of a `ref.bib`: anything else (none, several, `@string`, `@preamble`)
    /// is an error, since the file is joined with others into the project's `.bib`.
    pub fn parse_one(src: &str) -> Result<Entry, ParseError> {
        let f = parse_file(src)?;
        if !f.strings.is_empty() || f.preambles > 0 {
            return Err(ParseError { message: "a ref.bib holds one entry: no @string or @preamble (write the text into the field)".into(), line: 1 });
        }
        let mut entries = f.entries;
        match entries.len() {
            1 => Ok(entries.remove(0)),
            0 => Err(ParseError { message: "no BibTeX entry".into(), line: 1 }),
            n => Err(ParseError { message: format!("{n} entries; a ref.bib holds one"), line: 1 }),
        }
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.fields.iter().find(|f| f.name.eq_ignore_ascii_case(name)).map(|f| &f.value)
    }

    /// A field as plain text, `None` when absent or empty.
    pub fn clean(&self, name: &str) -> Option<String> {
        self.get(name).map(Value::clean).filter(|s| !s.is_empty())
    }

    /// Set a field to braced text, keeping its place (or adding it at the end).
    pub fn set(&mut self, name: &str, text: impl Into<String>) {
        let name = name.to_ascii_lowercase();
        let value = Value::text(text);
        match self.fields.iter_mut().find(|f| f.name == name) {
            Some(f) => f.value = value,
            None => self.fields.push(Field { name, value }),
        }
    }

    pub fn remove(&mut self, name: &str) -> Option<Value> {
        let i = self.fields.iter().position(|f| f.name.eq_ignore_ascii_case(name))?;
        Some(self.fields.remove(i).value)
    }

    pub fn title(&self) -> Option<String> {
        self.clean("title")
    }

    /// The year's four digits, from `year` (else a BibLaTeX `date`).
    pub fn year(&self) -> Option<String> {
        let four = |s: String| -> Option<String> {
            let b = s.as_bytes();
            (0..b.len().saturating_sub(3)).find_map(|i| s.get(i..i + 4).filter(|w| w.bytes().all(|c| c.is_ascii_digit()) && (i == 0 || !b[i - 1].is_ascii_digit()) && b.get(i + 4).is_none_or(|c| !c.is_ascii_digit())).map(str::to_string))
        };
        self.clean("year").and_then(four).or_else(|| self.clean("date").and_then(four))
    }

    pub fn authors(&self) -> Vec<Person> {
        self.get("author").map_or_default(|v| names::parse(&v.latex()))
    }

    pub fn editors(&self) -> Vec<Person> {
        self.get("editor").map_or_default(|v| names::parse(&v.latex()))
    }

    /// Where it appeared: the journal, else the proceedings, else who published it.
    pub fn venue(&self) -> Option<String> {
        ["journal", "journaltitle", "booktitle", "howpublished", "publisher", "school", "institution"].iter().find_map(|f| self.clean(f))
    }

    /// The source with this entry's key replaced, everything else byte for byte as it was: a
    /// rename changes only the key. `src` must be what the entry was parsed from: `None` when
    /// the key's place isn't one in it.
    pub fn replace_key_in(&self, src: &str, new_key: &str) -> Option<String> {
        let (a, b) = self.key_span;
        Some(format!("{}{new_key}{}", src.get(..a)?, src.get(b..)?))
    }

    /// The canonical text (see the module's comment).
    pub fn to_canonical(&self) -> String {
        self.to_canonical_as(&self.key)
    }

    /// The canonical text under another key: an export gives each entry its folder's name
    /// without copying the entry to change it.
    pub fn to_canonical_as(&self, key: &str) -> String {
        let mut fields: Vec<(&str, String)> = self.fields.iter().map(|f| (f.name.as_str(), canonical_value(&f.name, &f.value))).collect();
        let has = |fields: &[(&str, String)], n: &str| fields.iter().any(|(k, _)| *k == n);
        for (from, to) in [("journaltitle", "journal"), ("location", "address")] {
            if !has(&fields, to)
                && let Some(f) = fields.iter_mut().find(|(k, _)| *k == from)
            {
                f.0 = to;
            }
        }
        if !has(&fields, "year")
            && let Some(f) = fields.iter_mut().find(|(k, v)| *k == "date" && v.len() == 6 && v.get(1..5).is_some_and(|y| y.bytes().all(|c| c.is_ascii_digit())))
        {
            f.0 = "year";
        }
        fields.sort_by(|(a, _), (b, _)| {
            let rank = |n: &str| ORDER.iter().position(|o| *o == n).unwrap_or(ORDER.len());
            rank(a).cmp(&rank(b)).then_with(|| a.cmp(b))
        });
        let mut s = format!("@{}{{{key},\n", self.kind.to_ascii_lowercase());
        for (k, v) in fields {
            s.push_str("  ");
            s.push_str(k);
            s.push_str(" = ");
            s.push_str(&v);
            s.push_str(",\n");
        }
        s.push_str("}\n");
        s
    }
}

fn canonical_value(name: &str, v: &Value) -> String {
    let verbatim = VERBATIM.contains(&name);
    // White space at a literal's edge is part of a concatenation (`jan # " 1"`): kept as one
    // space there, dropped from a value of one part.
    let single = v.parts.len() == 1;
    let norm = |s: &str| {
        // An identifier or a path is kept as written, its white space too (`:My  Paper.pdf:PDF`).
        if verbatim {
            return s.to_string();
        }
        let mut c = collapse_ws(s);
        if !single {
            if s.starts_with(|ch: char| ch.is_whitespace()) {
                c.insert(0, ' ');
            }
            if s.len() > 1 && s.ends_with(|ch: char| ch.is_whitespace()) {
                c.push(' ');
            }
        }
        latex::unescape(&c)
    };
    let parts: Vec<String> = v
        .parts
        .iter()
        .map(|p| match p {
            Part::Braced(s) | Part::Quoted(s) => format!("{{{}}}", norm(s)),
            Part::Number(n) => format!("{{{n}}}"),
            Part::Macro(m) => m.to_ascii_lowercase(),
        })
        .collect();
    parts.join(" # ")
}
