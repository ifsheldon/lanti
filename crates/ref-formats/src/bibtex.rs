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

use crate::date::run_together;
use crate::latex;
use crate::names::{self, Person};
use crate::text::collapse_ws;
use std::borrow::Cow;
use std::collections::HashMap;

/// The canonical order of the fields people know; others follow alphabetically.
pub const ORDER: &[&str] = &[
    "author", "editor", "title", "booktitle", "journal", "series", "edition", "volume", "number", "chapter", "pages", "year", "month", "publisher", "organization", "institution", "school", "address", "howpublished", "type", "isbn", "issn", "doi", "eprint", "archiveprefix", "primaryclass", "url", "urldate", "language", "keywords", "note", "abstract",
];

/// The fields that say where a work appeared, the one that counts first: the journal, else the
/// proceedings, else who published it.
pub const VENUES: [&str; 7] = ["journal", "journaltitle", "booktitle", "howpublished", "publisher", "school", "institution"];

/// The fields with a name of BibTeX's and another of BibLaTeX's (its manual, "Field Aliases").
const ALIASES: [(&str, &str); 8] = [
    ("address", "location"),
    ("annote", "annotation"),
    ("archiveprefix", "eprinttype"),
    ("journal", "journaltitle"),
    ("key", "sortkey"),
    ("pdf", "file"),
    ("primaryclass", "eprintclass"),
    ("school", "institution"),
];

/// Whether two names are one field's: in any case, and by the name BibTeX has for it or the one
/// BibLaTeX has (`address` is `location`).
pub fn same_field(a: &str, b: &str) -> bool {
    let one = |n: &str| ALIASES.iter().position(|(tex, latex)| tex.eq_ignore_ascii_case(n) || latex.eq_ignore_ascii_case(n));
    a.eq_ignore_ascii_case(b) || one(a).is_some_and(|i| one(b) == Some(i))
}

/// Fields whose text is an identifier or a path, never LaTeX.
const VERBATIM: &[&str] = &["url", "doi", "file", "eprint"];

/// How much text macros may put into a value, in bytes: 30 `@string`s each twice the last would be
/// a gigabyte, 400 KB of `title = s # s # …` took 2 GB, and one macro of 1 MB that 3,000 entries
/// name 3 GB.
const LONGEST: usize = 4096;

/// How many fields an entry may have; the fullest have some fifty. Each is compared with all before
/// it: 200,000 of them, a file of 2 MB, took 35 s.
const MOST_FIELDS: usize = 1000;

/// A piece of a value, as the source has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// `{...}`, its content without the outer braces.
    Braced(String),
    /// `"..."`, its content without the quotes.
    Quoted(String),
    /// A bare number.
    Number(String),
    /// A macro name (`jan`), as written.
    Macro(String),
}

/// A file's `@string` definitions, those made of others written out, by their names in lowercase:
/// a macro's case says nothing. The first of two of one name counts.
pub type Strings = HashMap<String, Value>;

/// A field's value: its parts, joined by `#` in the source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Value {
    /// One, unless `#` joins several.
    pub parts: Vec<Part>,
}

impl Value {
    /// `s` in braces.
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

    /// Write the macros `strings` defines in place of their names, unless together they are longer
    /// than [`LONGEST`]: then the value stays as it is.
    fn expand(&mut self, strings: &Strings) {
        let (mut found, mut len) = (Vec::new(), 0);
        for (i, p) in self.parts.iter().enumerate() {
            if let Part::Macro(m) = p
                && let Some(v) = strings.get(&m.to_ascii_lowercase())
            {
                let text = v.latex();
                len += text.len();
                if len > LONGEST {
                    return;
                }
                found.push((i, text.into_owned()));
            }
        }
        for (i, text) in found {
            self.parts[i] = Part::Braced(text);
        }
    }
}

/// A field of an entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// Lowercase.
    pub name: String,
    /// As written.
    pub value: Value,
}

impl Field {
    /// Its value as plain text: prose, or an address or an identifier, which has no dashes and spaces
    /// written as `--` and `~`.
    pub fn clean(&self) -> String {
        if matches!(self.name.as_str(), "url" | "doi") { latex::plain(&self.value.latex()) } else { self.value.clean() }
    }
}

/// One entry, its fields in source order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Lowercase: `article`, `book`, `inproceedings`...
    pub kind: String,
    /// The citation key.
    pub key: String,
    /// In the source's order.
    pub fields: Vec<Field>,
}

/// The entries of a file by their keys, for the fields that name one (`crossref`): the one with
/// that very key, else one with it in another case, and the first of several, as BibTeX finds it.
pub(crate) struct Keys<'a> {
    exact: HashMap<&'a str, usize>,
    folded: HashMap<String, usize>,
}

impl<'a> Keys<'a> {
    /// Of the keys and their entries' places.
    pub fn new(keys: impl Iterator<Item = (usize, &'a str)>) -> Self {
        let mut all = Keys { exact: HashMap::new(), folded: HashMap::new() };
        for (i, k) in keys {
            all.exact.entry(k).or_insert(i);
            all.folded.entry(k.to_ascii_lowercase()).or_insert(i);
        }
        all
    }

    /// The place of the entry `key` names.
    pub fn find(&self, key: &str) -> Option<usize> {
        self.exact.get(key).or_else(|| self.folded.get(&key.to_ascii_lowercase())).copied()
    }
}

/// What an entry has from the one its `crossref` names when it hasn't got it itself, as BibTeX and
/// biber fill it in: what is said of the volume, not what is the parent's alone (its DOI, its
/// abstract).
const INHERITED: &[&str] = &[
    "year", "month", "date", "booktitle", "journal", "journaltitle", "editor", "publisher", "address", "location", "organization", "series", "volume", "number", "edition", "venue", "eventtitle", "eventdate", "issn",
];

/// Entries made whole where their `crossref` names another of `entries`: its fields are written
/// into them, its title as their `booktitle`, and `crossref` is gone, so each says all there is
/// without the other. `None` when none does.
pub fn inherit(entries: &[Entry]) -> Option<Vec<Entry>> {
    let named = |e: &Entry| e.clean("crossref").filter(|k| !k.is_empty());
    entries.iter().any(|e| e.get("crossref").is_some()).then(|| {
        let keys = Keys::new(entries.iter().map(|e| e.key.as_str()).enumerate());
        let whole = |e: &Entry| {
            let Some(parent) = named(e).and_then(|k| entries.get(keys.find(&k)?)).filter(|p| !std::ptr::eq(*p, e)) else { return e.clone() };
            let mut out = e.clone();
            out.fields.retain(|f| f.name != "crossref");
            let mut take = |name: &str, from: &str| {
                // A year of its own and its volume's date would be two.
                let has = out.get(name).is_some() || (matches!(name, "year" | "date") && (out.get("year").is_some() || out.get("date").is_some()));
                if let Some(v) = parent.get(from).filter(|_| !has) {
                    out.fields.push(Field { name: name.to_string(), value: v.clone() });
                }
            };
            for name in INHERITED {
                take(name, name);
            }
            if matches!(e.kind.as_str(), "inproceedings" | "conference" | "incollection" | "inbook") {
                take("booktitle", "title");
            }
            out
        };
        entries.iter().map(whole).collect()
    })
}

/// A whole `.bib` file.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct BibFile {
    /// In the file's order.
    pub entries: Vec<Entry>,
    /// Its `@string`s.
    pub strings: Strings,
    /// How many `@preamble`s it has.
    pub preambles: usize,
}

impl BibFile {
    /// The entries as they read without the rest of the file: its macros written into them, and what
    /// their `crossref` gives them ([`inherit`]).
    pub fn resolved(&self) -> Vec<Entry> {
        resolved(expanded(self.entries.iter(), &self.strings))
    }
}

/// `entries` with the macros `strings` defines written out.
fn expanded<'a>(entries: impl Iterator<Item = &'a Entry>, strings: &Strings) -> Vec<Entry> {
    entries
        .map(|e| {
            let mut e = e.clone();
            for f in &mut e.fields {
                f.value.expand(strings);
            }
            e
        })
        .collect()
}

/// The macros come first: one may be the key a `crossref` names.
fn resolved(expanded: Vec<Entry>) -> Vec<Entry> {
    inherit(&expanded).unwrap_or(expanded)
}

/// Why [`parse_file`] refuses a file, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ParseError {
    /// What is wrong, in English.
    pub message: String,
    /// 1-based.
    pub line: usize,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

/// Where a field is in the text it was read from (bytes): from its name to the end of its value,
/// and its value alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldSpan {
    /// The whole field, without the comma after it.
    pub field: (usize, usize),
    /// Its value, with the braces or quotes.
    pub value: (usize, usize),
}

/// An entry and where it is in the text (bytes).
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Placed {
    /// The entry itself.
    pub entry: Entry,
    /// From its `@` to just after its closing brace.
    pub span: (usize, usize),
    /// Its citation key.
    pub key: (usize, usize),
    /// Its fields' places, in `entry.fields`' order.
    pub fields: Vec<FieldSpan>,
    /// 1-based.
    pub line: usize,
}

/// A stretch of the text that should be an entry and can't be read as one.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Broken {
    /// Where its `@` is, 1-based: what is wrong is often seen only much further on.
    pub line: usize,
    /// What is wrong, in English.
    pub message: String,
    /// From its `@` to the next entry's.
    pub span: (usize, usize),
}

/// A comment: text outside entries, an `@comment`, or a line in an entry that starts with `%`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    /// Without the `%` or the `@comment` around it.
    pub text: String,
    /// The entry it stands before or in, by its place among those that read; their number for one
    /// after the last.
    pub entry: usize,
}

/// A `.bib` file read past what can't be ([`parse_loose`]).
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct Loose {
    /// What reads, in the file's order.
    pub entries: Vec<Placed>,
    /// What doesn't.
    pub broken: Vec<Broken>,
    /// Its `@string`s.
    pub strings: Strings,
    /// How many `@preamble`s it has.
    pub preambles: usize,
    /// In the file's order.
    pub comments: Vec<Comment>,
}

impl Loose {
    /// The entries with the file's macros written out, a `crossref` as it is.
    pub fn expanded(&self) -> Vec<Entry> {
        expanded(self.entries.iter().map(|p| &p.entry), &self.strings)
    }

    /// The entries as they read without the rest of the file: its macros written into them, and what
    /// their `crossref` gives them ([`inherit`]).
    pub fn resolved(&self) -> Vec<Entry> {
        resolved(self.expanded())
    }
}

struct Parser<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
    /// Whether an entry may hold `%` lines ([`parse_loose`]; `ref.bib` and what is added to a
    /// project may not, since writing them canonically would drop the lines).
    percent: bool,
    /// The `{` that never close, in order, worked out when the first is met: looking for the end
    /// of each took 15 s in a file of 40,000 of them.
    unclosed: Option<Vec<usize>>,
    /// Whether there is no `)` from here on.
    no_paren: bool,
    /// The last entry's key's and fields' places, and its `%` lines.
    key: (usize, usize),
    spans: Vec<FieldSpan>,
    notes: Vec<&'a str>,
}

/// What stopped a read, and where (bytes).
struct Stop {
    message: String,
    at: usize,
}

/// Whether `k` can be an entry's key: BibTeX reads one up to a comma, a closing brace or white
/// space, so `Smith(2010)` and a DOI are keys to it. (What a project takes is narrower.) Not what
/// is a field, though: `@book{title="Foo", year=2020}` has no key.
pub fn is_key(k: &str) -> bool {
    let field = k.split_once('=').is_some_and(|(name, value)| value.starts_with('"') || ORDER.contains(&name.to_ascii_lowercase().as_str()));
    !k.is_empty() && !field && !k.contains(|c: char| c.is_whitespace() || matches!(c, ',' | '{' | '}'))
}

/// Whether an entry can be of this type: a word in lower case, as [`Entry::kind`] is, that isn't one of
/// BibTeX's commands.
pub fn is_entry_type(kind: &str) -> bool {
    !kind.is_empty() && kind.bytes().all(|b| b.is_ascii_lowercase()) && !matches!(kind, "comment" | "preamble" | "string")
}

/// Whether an entry can have a field of this name.
pub fn is_field_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'+' | b'.' | b':'))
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

    fn err<T>(&self, msg: impl Into<String>) -> Result<T, Stop> {
        Err(Stop { message: msg.into(), at: self.i })
    }

    fn ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    /// White space, and `%` lines where they are read as comments.
    fn gap(&mut self) {
        self.ws();
        while self.percent && self.peek() == Some(b'%') {
            let line = self.rest().split(['\n', '\r']).next().unwrap_or_default();
            self.notes.push(line);
            self.i += line.len();
            self.ws();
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

    fn expect(&mut self, c: u8, what: impl std::fmt::Display) -> Result<(), Stop> {
        self.ws();
        if self.peek() == Some(c) {
            self.i += 1;
            Ok(())
        } else {
            self.err(format!("expected {what}"))
        }
    }

    /// From just after an opening brace to just after its closing one; the content.
    fn braced(&mut self) -> Result<&'a str, Stop> {
        let start = self.i;
        if self.never_closes(start.saturating_sub(1)) {
            return self.err("unbalanced braces");
        }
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
        self.find_unclosed();
        self.err("unbalanced braces")
    }

    fn never_closes(&self, brace: usize) -> bool {
        self.unclosed.as_ref().is_some_and(|u| u.binary_search(&brace).is_ok())
    }

    fn find_unclosed(&mut self) {
        let b = self.b;
        self.unclosed.get_or_insert_with(|| {
            let mut open = Vec::new();
            for (i, c) in b.iter().enumerate() {
                match c {
                    b'{' => open.push(i),
                    // One that closes nothing changes nothing for the others.
                    b'}' => drop(open.pop()),
                    _ => {}
                }
            }
            open
        });
    }

    fn quoted(&mut self) -> Result<&'a str, Stop> {
        let start = self.i;
        let mut depth = 0;
        while self.i < self.b.len() {
            match self.b[self.i] {
                b'{' if self.never_closes(self.i) => break,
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
        self.find_unclosed();
        self.err("a quoted value never closes")
    }

    fn value(&mut self) -> Result<Value, Stop> {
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

    fn file(&mut self) -> Result<BibFile, Stop> {
        let mut f = BibFile::default();
        loop {
            let Some((before, _)) = self.rest().split_once('@') else {
                return Ok(f);
            };
            let at = before.len();
            self.i += at + 1;
            let head = self.head()?;
            if let Some(e) = self.block(head, &mut f.strings, &mut f.preambles)? {
                f.entries.push(e);
            }
        }
    }

    /// Just after an `@`: the block's type, in lowercase, and the byte that closes it.
    fn head(&mut self) -> Result<(String, u8), Stop> {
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
        Ok((kind, close))
    }

    /// The rest of the block `head` opened: an entry, or `None` for a comment, a preamble or a
    /// string (kept in `strings`).
    fn block(&mut self, (kind, close): (String, u8), strings: &mut Strings, preambles: &mut usize) -> Result<Option<Entry>, Stop> {
        match kind.as_str() {
            "comment" => {
                if close == b'}' {
                    self.braced()?;
                } else {
                    // Looked for once when there is none.
                    let end = if self.no_paren { None } else { self.rest().find(')') };
                    let Some(n) = end else {
                        self.no_paren = true;
                        return self.err("@comment never closes");
                    };
                    self.i += n + 1;
                }
            }
            "preamble" => {
                self.value()?;
                self.expect(close, "the end of @preamble")?;
                *preambles += 1;
            }
            "string" => {
                self.ws();
                let name = self.name().to_ascii_lowercase();
                if name.is_empty() {
                    return self.err("expected a name in @string");
                }
                self.expect(b'=', "= in @string")?;
                let mut v = self.value()?;
                // One made of others is their text, as BibTeX has it.
                let mut whole = v.clone();
                whole.expand(strings);
                if whole.latex().len() <= LONGEST {
                    v = whole;
                }
                self.ws();
                if self.peek() == Some(b',') {
                    self.i += 1;
                }
                self.expect(close, "the end of @string")?;
                strings.entry(name).or_insert(v);
            }
            _ => return self.entry(kind, close).map(Some),
        }
        Ok(None)
    }

    /// The whole text, past what can't be read. After an error reading goes on at the next line
    /// that opens a block: an entry whose brace never closes would otherwise take the rest of the
    /// file with it.
    fn loose(&mut self) -> Loose {
        let mut out = Loose::default();
        // A lone `\r` ends the lines of files from old Macs.
        let end = if self.s.contains('\n') { '\n' } else { '\r' };
        // Counted on from the last `@`: from the start each time is quadratic.
        let (mut line, mut line_start, mut counted) = (1, 0, 0);
        // Where the text outside blocks starts.
        let mut outside = self.i;
        let comment = |out: &mut Loose, text: &str| {
            // The `%` people start such lines with isn't part of what they say.
            let text = text.split(end).map(|l| l.trim_suffix('\r')).map(|l| l.trim_start().strip_prefix('%').map_or(l, |r| r.trim_start_matches('%').trim_start())).collect::<Vec<_>>().join("\n");
            let text = text.trim();
            // A bracket left over isn't one.
            if text.contains(char::is_alphanumeric) {
                out.comments.push(Comment { text: text.to_string(), entry: out.entries.len() });
            }
        };
        while let Some(at) = self.rest().find('@').map(|n| n + self.i) {
            self.i = at + 1;
            let since = self.span(counted, at);
            line += since.matches(end).count();
            line_start = since.rfind(end).map_or(line_start, |n| counted + n + 1);
            counted = at;
            let starts_line = self.span(line_start, at).trim_start().is_empty();
            let head = self.head();
            // An `@` inside a line of text is an address or the like.
            if head.is_err() && !starts_line {
                self.i = at + 1;
                continue;
            }
            comment(&mut out, self.span(outside, at));
            self.spans.clear();
            self.notes.clear();
            let after_head = self.i;
            let read = head.and_then(|h| {
                let kind = h.0.clone();
                self.block(h, &mut out.strings, &mut out.preambles).map(|e| (kind, e))
            });
            match read {
                Ok((_, Some(entry))) => {
                    for n in std::mem::take(&mut self.notes) {
                        comment(&mut out, n);
                    }
                    out.entries.push(Placed { key: self.key, entry, span: (at, self.i), fields: std::mem::take(&mut self.spans), line });
                }
                Ok((kind, None)) if kind == "comment" => comment(&mut out, self.span(after_head, self.i.saturating_sub(1))),
                Ok((_, None)) => {}
                Err(e) => {
                    self.i = next_block(self.s, at + 1);
                    out.broken.push(Broken { line, message: e.message, span: (at, self.i) });
                }
            }
            outside = self.i;
        }
        comment(&mut out, self.span(outside, self.s.len()));
        out
    }

    fn entry(&mut self, kind: String, close: u8) -> Result<Entry, Stop> {
        self.ws();
        let start = self.i;
        // What [`is_key`] says; in an `@article(…)` its `)` ends the key too.
        while self.peek().is_some_and(|c| c != close && !matches!(c, b',' | b'{' | b'}') && !c.is_ascii_whitespace()) {
            self.i += 1;
        }
        self.key = (start, self.i);
        let key = self.span(start, self.i).to_string();
        if !is_key(&key) {
            return self.err("expected the entry's key");
        }
        let mut fields: Vec<Field> = Vec::new();
        self.gap();
        loop {
            match self.peek() {
                Some(c) if c == close => {
                    self.i += 1;
                    return Ok(Entry { kind, key, fields });
                }
                Some(b',') => self.i += 1,
                _ => return self.err(format!("expected , or the end of entry {key}")),
            }
            self.gap();
            if self.peek() == Some(close) {
                continue;
            }
            if fields.len() == MOST_FIELDS {
                return self.err(format!("entry {key} has more than {MOST_FIELDS} fields"));
            }
            let from = self.i;
            let name = self.name().to_ascii_lowercase();
            if name.is_empty() {
                return self.err("expected a field name");
            }
            if fields.iter().any(|f| f.name == name) {
                return self.err(format!("field {name} appears twice"));
            }
            self.expect(b'=', format_args!("= after {name}"))?;
            self.ws();
            let start = self.i;
            let value = self.value()?;
            // `value` reads on past white space, looking for a `#`.
            let end = start + self.span(start, self.i).trim_ascii_end().len();
            self.spans.push(FieldSpan { field: (from, end), value: (start, end) });
            fields.push(Field { name, value });
            self.gap();
        }
    }
}

/// Every entry, string and preamble of a `.bib` file.
pub fn parse_file(src: &str) -> Result<BibFile, ParseError> {
    parser(src, false).file().map_err(|e| ParseError { message: e.message, line: src.as_bytes().iter().take(e.at).filter(|b| **b == b'\n').count() + 1 })
}

fn parser(src: &str, percent: bool) -> Parser<'_> {
    Parser { s: src, b: src.as_bytes(), i: 0, percent, unclosed: None, no_paren: false, key: (0, 0), spans: Vec::new(), notes: Vec::new() }
}

/// Every entry of a `.bib` file that reads, each with its place in the text, and what doesn't:
/// for looking at someone's file and changing it where it is. [`parse_file`] is for taking
/// entries into a project, where one mistake refuses the file.
pub fn parse_loose(src: &str) -> Loose {
    parser(src, true).loose()
}

/// Entries as a `.bib` file: each in the canonical form, a blank line between them, and comments as
/// `%` lines before the entry they belong to.
pub fn write_file<'a>(entries: impl IntoIterator<Item = &'a Entry>, comments: &[Comment]) -> String {
    let mut out = String::new();
    let mut waiting: Vec<&Comment> = comments.iter().collect();
    waiting.sort_by_key(|c| c.entry);
    let mut waiting = waiting.into_iter().peekable();
    let mut say = |out: &mut String, until: usize| {
        while let Some(c) = waiting.next_if(|c| c.entry <= until) {
            for l in c.text.lines() {
                out.push_str("% ");
                // BibTeX looks for an entry after any `@`, a comment's too.
                out.push_str(&l.replace('@', "(at)"));
                out.push('\n');
            }
            out.push('\n');
        }
    };
    for (n, e) in entries.into_iter().enumerate() {
        if n > 0 {
            out.push('\n');
        }
        say(&mut out, n);
        out.push_str(&e.to_canonical());
    }
    let mut last = String::new();
    say(&mut last, usize::MAX);
    if !last.is_empty() {
        out.push('\n');
        out.push_str(&last);
    }
    out
}

/// An `@type{` or `@type(` at the start of `line`.
pub(crate) fn opens_entry(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('@') else { return false };
    let name = rest.trim_start().split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or_default();
    !name.is_empty() && rest.trim_start().get(name.len()..).is_some_and(|r| r.trim_start().starts_with(['{', '(']))
}

/// Where the next line that opens a block (`@name{`) starts, from `from` on; the end of the text
/// when none does.
fn next_block(s: &str, from: usize) -> usize {
    let mut at = from;
    while let Some(n) = s.get(at..).and_then(|r| r.find(['\n', '\r'])) {
        at += n + 1;
        let line = s.get(at..).unwrap_or_default();
        let line = line.split(['\n', '\r']).next().unwrap_or_default();
        if opens_entry(line.trim_start()) {
            return at + (line.len() - line.trim_start().len());
        }
    }
    s.len()
}

/// Every `}` closes a `{` before it, and every `{` is closed: the value stays one field.
pub(crate) fn balanced(s: &str) -> bool {
    let mut depth = 0usize;
    for b in s.bytes() {
        match b {
            b'{' => depth += 1,
            b'}' if depth == 0 => return false,
            b'}' => depth -= 1,
            _ => {}
        }
    }
    depth == 0
}

/// How the canonical text orders two fields, by their names: as [`ORDER`] has them, then alphabetically.
pub fn in_order(a: &str, b: &str) -> std::cmp::Ordering {
    let rank = |n: &str| ORDER.iter().position(|o| *o == n).unwrap_or(ORDER.len());
    rank(a).cmp(&rank(b)).then_with(|| a.cmp(b))
}

/// Everyone an entry is found by ([`Entry::credits`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Credits {
    pub authors: Vec<Person>,
    /// Its editors; where it has neither, [`Entry::people`].
    pub others: Vec<Person>,
}

impl Credits {
    /// Whose work it is, as [`Entry::people`] says.
    pub fn people(&self) -> &[Person] {
        if self.authors.is_empty() { &self.others } else { &self.authors }
    }

    pub fn everyone(&self) -> impl Iterator<Item = &Person> {
        self.authors.iter().chain(&self.others)
    }
}

impl Entry {
    /// An entry without fields.
    pub fn new(kind: &str, key: &str) -> Self {
        Self { kind: kind.to_ascii_lowercase(), key: key.to_string(), fields: Vec::new() }
    }

    /// The one entry of a text that has to be whole by itself: anything else (none, several,
    /// `@string`, `@preamble`) is an error.
    pub fn parse_one(src: &str) -> Result<Entry, ParseError> {
        let f = parse_file(src)?;
        if !f.strings.is_empty() || f.preambles > 0 {
            return Err(ParseError { message: "only one entry is wanted: no @string or @preamble (write the text into the field)".into(), line: 1 });
        }
        let mut entries = f.entries;
        match entries.len() {
            1 => Ok(entries.remove(0)),
            0 => Err(ParseError { message: "no BibTeX entry".into(), line: 1 }),
            n => Err(ParseError { message: format!("{n} entries, and only one is wanted"), line: 1 }),
        }
    }

    /// A field as written; its name in any case.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.fields.iter().find(|f| f.name.eq_ignore_ascii_case(name)).map(|f| &f.value)
    }

    /// A field as plain text, `None` when absent or empty.
    pub fn clean(&self, name: &str) -> Option<String> {
        self.fields.iter().find(|f| f.name.eq_ignore_ascii_case(name)).map(Field::clean).filter(|s| !s.is_empty())
    }

    /// Set a field to braced text, keeping its place (or adding it at the end).
    pub fn set(&mut self, name: &str, text: impl Into<String>) {
        self.put(name, Value::text(text));
    }

    /// Set a field, keeping its place (or adding it at the end).
    pub fn put(&mut self, name: &str, value: Value) {
        let name = name.to_ascii_lowercase();
        match self.fields.iter_mut().find(|f| f.name == name) {
            Some(f) => f.value = value,
            None => self.fields.push(Field { name, value }),
        }
    }

    /// Take a field out.
    pub fn remove(&mut self, name: &str) -> Option<Value> {
        let i = self.fields.iter().position(|f| f.name.eq_ignore_ascii_case(name))?;
        Some(self.fields.remove(i).value)
    }

    /// The title as plain text.
    pub fn title(&self) -> Option<String> {
        self.clean("title")
    }

    /// The year's four digits, from `year` (else a BibLaTeX `date`).
    pub fn year(&self) -> Option<String> {
        let four = |s: String| -> Option<String> {
            // `20050315` begins with one.
            s.split(|c: char| !c.is_ascii_digit()).find(|n| n.len() == 4 || run_together(n).is_some())?.get(..4).map(str::to_string)
        };
        self.clean("year").and_then(four).or_else(|| self.clean("date").and_then(four))
    }

    /// Those `author` names.
    pub fn authors(&self) -> Vec<Person> {
        self.get("author").map_or_default(|v| names::parse(&v.latex()))
    }

    /// Those `editor` names.
    pub fn editors(&self) -> Vec<Person> {
        self.get("editor").map_or_default(|v| names::parse(&v.latex()))
    }

    /// Whose work it is, and the field that says so: its authors, else its editors, its director
    /// or those who took part, as Zotero names a work (`firstCreator`).
    fn who(&self) -> Option<(&'static str, Vec<Person>)> {
        ["author", "editor", "director", "collaborator", "contributor"].into_iter().find_map(|f| {
            let people = names::parse(&self.get(f)?.latex());
            (!people.is_empty()).then_some((f, people))
        })
    }

    /// Whose work it is: its authors, else its editors, its director or those who took part.
    pub fn people(&self) -> Vec<Person> {
        self.who().map_or_default(|w| w.1)
    }

    /// The field [`Entry::people`] are from.
    pub fn people_field(&self) -> Option<&'static str> {
        self.who().map(|w| w.0)
    }

    /// Everyone it is found by.
    pub fn credits(&self) -> Credits {
        let (authors, editors) = (self.authors(), self.editors());
        let others = if authors.is_empty() && editors.is_empty() { self.people() } else { editors };
        Credits { authors, others }
    }

    /// Where it appeared ([`VENUES`]).
    pub fn venue(&self) -> Option<String> {
        VENUES.iter().find_map(|f| self.clean(f))
    }

    /// Its fields in the canonical text's order, for an entry made of another format's record.
    pub fn sort_fields(&mut self) {
        self.fields.sort_by(|a, b| in_order(&a.name, &b.name));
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
        fields.sort_by(|(a, _), (b, _)| in_order(a, b));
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

/// The text in lines, each with its white space run together: a new one only where it names a field
/// (`Original Date: 1920`), as the lines of Zotero's `Extra` do, and after one that does, unless it is
/// set in and so goes on with it. Elsewhere a line's end is a space.
pub(crate) fn named_lines(s: &str) -> Vec<String> {
    let named = |line: &str| {
        line.split_once(':').is_some_and(|(name, value)| {
            let name = name.trim_start();
            name.len() > 1 && name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b" -_.".contains(&b)) && value.starts_with(|c: char| c.is_whitespace())
        })
    };
    let mut lines: Vec<String> = Vec::new();
    for raw in s.lines() {
        let line = collapse_ws(raw);
        if line.is_empty() {
            continue;
        }
        match lines.last_mut() {
            Some(last) if !named(&line) && (raw.starts_with(|c: char| c.is_whitespace()) || !named(last)) => {
                last.push(' ');
                last.push_str(&line);
            }
            _ => lines.push(line),
        }
    }
    lines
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
        let mut c = if name == "note" { named_lines(s).join("\n") } else { collapse_ws(s) };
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
