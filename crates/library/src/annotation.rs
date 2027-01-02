//! `annotation.jsonc`: an item's annotations, one per line (spec 5.1).
//!
//! ```jsonc
//! {
//!   "version": 1,
//!   "annotations": [
//!     // A comment on its own line belongs to the annotation after it.
//!     {"id": "k3f9", "file": "vaswani2017attention.pdf", "page": 3, "kind": "highlight", "quads": [[72.0, 540.2, 310.5, 540.2, 72.0, 552.0, 310.5, 552.0]], "quote": "attention mechanisms"}
//!   ]
//! }
//! ```
//! Written the one way below, so the same annotations give the same bytes and a file written
//! this way reads and writes back unchanged:
//! - `version`, then keys this version doesn't know (sorted), then `annotations`; two spaces a
//!   level, an annotation's comments above it at its indent;
//! - annotations by page, or a book's by chapter, then top to bottom, then left to right (PDF points from the page's
//!   bottom-left: the first quad's top, else `rect`'s, else the first `ink` stroke's first
//!   point, else the top of a `line` or of `points`), then by id;
//! - each annotation on one line, `"key": value` joined by `, `: [`KNOWN`] keys in that order,
//!   then the others sorted; numbers as written, strings in UTF-8 with JSON's escapes only.
//!
//! A comment at the end of an annotation's line moves above it. Whole-line comments elsewhere
//! (above `version`, after the last annotation, before the closing brace) stay where they are.
//! A book (EPUB) has no pages of its own: how many there are and what is on each depends on the size
//! its text is shown at. An annotation there has in place of `page` and its quads the `chapter` (from
//! 1, in the book's reading order) and `at`, where its text starts and ends in it ([`Annotation::at`]).
//! An annotation is marked unlocated (spec 5: its text wasn't found again in a new version of
//! its file) with `"unlocated": true`.

use crate::FileKind;
use crate::look::nums;
use crate::mark_kind::MarkKind;
use std::collections::HashSet;

pub(crate) const FORMAT_VERSION: u64 = 1;

/// The keys an annotation line starts with, in this order.
pub const KNOWN: &[&str] = &["id", "name", "file", "page", "chapter", "at", "kind", "color", "opacity", "width", "dash", "fill", "border", "size", "font", "align", "fit", "rect", "quads", "turn", "ink", "pressure", "line", "ends", "points", "measure", "quote", "before", "after", "comment", "subject", "status", "by", "created", "modified", "unlocated"];

/// The file's key for the PDFs' own annotations that aren't shown ([`AnnotationFile::hide`]).
const HIDDEN: &str = "hidden";

/// JSON, objects keeping their order and numbers their text.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// As written: `72.0` stays `72.0`.
    Num(String),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// A value on its own.
    pub(crate) fn parse(src: &str) -> Result<Json, String> {
        P { s: src, b: src.as_bytes(), i: 0, depth: 0 }.value()
    }

    pub fn num(n: impl std::fmt::Display) -> Json {
        Json::Num(n.to_string())
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => n.parse().ok(),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Json::Num(n) => n.parse().ok(),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(o) => o.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// One line, `, ` and `: ` between things.
    pub(crate) fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) => out.push_str(n),
            Json::Str(s) => write_str(s, out),
            Json::Arr(a) => {
                out.push('[');
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    v.write(out);
                }
                out.push(']');
            }
            Json::Obj(o) => write_members(o.iter(), out),
        }
    }
}

/// An object of these members, in the order given.
fn write_members<'a>(members: impl Iterator<Item = &'a (String, Json)>, out: &mut String) {
    out.push('{');
    for (i, (k, v)) in members.enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write_str(k, out);
        out.push_str(": ");
        v.write(out);
    }
    out.push('}');
}

fn write_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                out.push_str("\\u00");
                out.extend([c as u32 >> 4, c as u32 & 15].map(|d| char::from_digit(d, 16).unwrap_or('0')));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Page, minus the top, the left, the id.
type SortKey<'a> = (u64, f64, f64, &'a str);

/// One annotation: its fields in order, and the comment lines above it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Annotation {
    pub fields: Vec<(String, Json)>,
    pub comments: Vec<String>,
}

impl Annotation {
    pub fn get(&self, key: &str) -> Option<&Json> {
        self.fields.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn set(&mut self, key: &str, v: Json) {
        match self.fields.iter_mut().find(|(k, _)| k == key) {
            Some(f) => f.1 = v,
            None => self.fields.push((key.to_string(), v)),
        }
    }

    pub fn id(&self) -> Option<&str> {
        self.get("id").and_then(Json::as_str)
    }

    pub fn file(&self) -> Option<&str> {
        self.get("file").and_then(Json::as_str)
    }

    pub fn page(&self) -> Option<u64> {
        self.get("page").and_then(Json::as_u64)
    }

    /// The chapter of a book it is in, from 1.
    pub fn chapter(&self) -> Option<u64> {
        self.get("chapter").and_then(Json::as_u64)
    }

    /// Where its text starts and ends in its chapter, in characters from the chapter's start; white
    /// space and hyphens don't count, for they change with the lines. A note placed by hand has both
    /// the same: it stands before that character.
    pub fn at(&self) -> Option<(u64, u64)> {
        match self.get("at")?.as_array()? {
            [from, to] => Some((from.as_u64()?, to.as_u64()?)).filter(|(from, to)| from <= to),
            _ => None,
        }
    }

    /// None for a kind this version doesn't know, which [`Self::kind_word`] still names.
    pub fn kind(&self) -> Option<MarkKind> {
        MarkKind::parse(self.kind_word())
    }

    /// Its kind as the file has it: for what tells records apart or names one, known or not.
    pub fn kind_word(&self) -> &str {
        self.get("kind").and_then(Json::as_str).unwrap_or("")
    }

    pub fn set_kind(&mut self, kind: MarkKind) {
        self.set("kind", Json::Str(kind.as_str().to_string()));
    }

    pub fn unset(&mut self, key: &str) {
        self.fields.retain(|(k, _)| k != key);
    }

    pub fn unlocated(&self) -> bool {
        self.get("unlocated") == Some(&Json::Bool(true))
    }

    /// What makes it unusable: no `file` text, no 1-based whole `page` on a PDF, no place in a book.
    pub(crate) fn invalid(&self) -> Option<String> {
        let Some(file) = self.file() else { return Some("no file".into()) };
        if FileKind::of_name(file) == Some(FileKind::Epub) {
            if self.chapter().is_none_or(|c| c == 0) {
                return Some("chapter must be a whole number from 1".into());
            }
            if self.at().is_none() {
                return Some("at must be where its text starts and ends in the chapter".into());
            }
        } else if self.page().is_none_or(|p| p == 0) {
            return Some("page must be a whole number from 1".into());
        }
        None
    }

    /// The top and left of where it sits on its page (PDF points, y up).
    fn position(&self) -> Option<(f64, f64)> {
        let first = |key: &str| self.get(key).and_then(Json::as_array).and_then(|a| a.first()).map(nums);
        let xy = |n: &[f64]| -> Option<(f64, f64)> {
            let ys = n.iter().skip(1).step_by(2);
            let xs = n.iter().step_by(2);
            Some((ys.copied().reduce(f64::max)?, xs.copied().reduce(f64::min)?))
        };
        if let Some(q) = first("quads").filter(|q| q.len() >= 2) {
            return xy(&q);
        }
        let r = self.get("rect").map_or_default(nums);
        if r.len() == 4 {
            return Some((r[1].max(r[3]), r[0].min(r[2])));
        }
        if let Some(s) = first("ink").filter(|s| s.len() >= 2) {
            return Some((s[1], s[0]));
        }
        ["line", "points"].iter().find_map(|k| self.get(k).map(nums)).and_then(|n| xy(&n))
    }

    /// The line it is written as.
    pub fn line(&self) -> String {
        let mut fields: Vec<&(String, Json)> = self.fields.iter().collect();
        fields.sort_by(|(a, _), (b, _)| {
            let rank = |k: &str| KNOWN.iter().position(|n| *n == k).unwrap_or(KNOWN.len());
            rank(a).cmp(&rank(b)).then_with(|| a.cmp(b))
        });
        let mut out = String::new();
        write_members(fields.into_iter(), &mut out);
        out
    }

    fn sort_key(&self) -> SortKey<'_> {
        if let (Some(chapter), Some((from, to))) = (self.chapter(), self.at()) {
            #[expect(clippy::cast_precision_loss, reason = "a chapter has far fewer characters")]
            return (chapter, from as f64, to as f64, self.id().unwrap_or(""));
        }
        let (top, left) = self.position().unwrap_or((f64::NEG_INFINITY, f64::INFINITY));
        (self.page().unwrap_or(u64::MAX), -top, left, self.id().unwrap_or(""))
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Member {
    key: String,
    value: Json,
    comments: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AnnotationFile {
    pub version: u64,
    pub annotations: Vec<Annotation>,
    version_comments: Vec<String>,
    others: Vec<Member>,
    list_comments: Vec<String>,
    end_comments: Vec<String>,
    tail_comments: Vec<String>,
}

impl Default for AnnotationFile {
    fn default() -> Self {
        Self { version: FORMAT_VERSION, annotations: Vec::new(), version_comments: Vec::new(), others: Vec::new(), list_comments: Vec::new(), end_comments: Vec::new(), tail_comments: Vec::new() }
    }
}

struct P<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
    /// How many values `value` is inside, against [`MAX_DEPTH`].
    depth: usize,
}

/// How deep values may nest. A record nests three deep (`quads`: a list of lists in an object
/// in the list); the parser recurses per level, and 5000 levels overflow a scan worker's 2 MB
/// stack, aborting the process. Deeper is an error.
const MAX_DEPTH: usize = 64;

/// How many keys an object may have. A record has some twenty; each is compared with all before
/// it, and with 100,000 in one, a file of a megabyte, reading it took half a minute.
const MAX_KEYS: usize = 1_000;

impl<'a> P<'a> {
    /// The text from `i` on. `i` only ever moves by whole characters (a byte the parser matched
    /// is ASCII, a string's characters are stepped over by their length), so it is a boundary;
    /// `get` keeps a slip from being a panic on someone's file.
    fn rest(&self) -> &'a str {
        self.s.get(self.i..).unwrap_or_default()
    }

    fn err<T>(&self, msg: &str) -> Result<T, String> {
        let line = self.b[..self.i.min(self.b.len())].split(|&c| c == b'\n').count();
        Err(format!("line {line}: {msg}"))
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    /// A comment at `i` (`//` to the line's end, or `/* */`), as its lines, trimmed.
    fn comment(&mut self) -> Result<Option<Vec<String>>, String> {
        let rest = self.rest();
        if rest.starts_with("//") {
            let line = rest.split_once('\n').map_or(rest, |(l, _)| l);
            self.i += line.len();
            return Ok(Some(vec![line.trim_end().to_string()]));
        }
        if let Some(body) = rest.strip_prefix("/*") {
            let Some((inside, _)) = body.split_once("*/") else { return self.err("a /* comment never closes") };
            // `/*`, what's inside, `*/`: four ASCII bytes around it.
            let whole = rest.get(..inside.len() + 4).unwrap_or(rest);
            self.i += whole.len();
            return Ok(Some(whole.lines().map(|l| l.trim().to_string()).collect()));
        }
        Ok(None)
    }

    /// White space and comments, the comments into `into`.
    fn skip(&mut self, into: &mut Vec<String>) -> Result<(), String> {
        loop {
            while self.peek().is_some_and(|c| c.is_ascii_whitespace()) {
                self.i += 1;
            }
            match self.comment()? {
                Some(c) => into.extend(c),
                None => return Ok(()),
            }
        }
    }

    /// Spaces and comments before the line ends; whether a comma came.
    fn skip_line(&mut self, into: &mut Vec<String>) -> Result<bool, String> {
        let mut comma = false;
        loop {
            while matches!(self.peek(), Some(b' ' | b'\t')) {
                self.i += 1;
            }
            if self.peek() == Some(b',') && !comma {
                comma = true;
                self.i += 1;
                continue;
            }
            match self.comment()? {
                Some(c) => into.extend(c),
                None => return Ok(comma),
            }
        }
    }

    fn expect(&mut self, c: u8, what: &str) -> Result<(), String> {
        if self.peek() == Some(c) {
            self.i += 1;
            Ok(())
        } else {
            self.err(&format!("expected {what}"))
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"', "a string")?;
        let mut out = String::new();
        loop {
            let Some(c) = self.rest().chars().next() else { return self.err("a string never closes") };
            self.i += c.len_utf8();
            match c {
                '"' => return Ok(out),
                '\\' => {
                    let Some(e) = self.peek() else { return self.err("a string never closes") };
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let mut code = self.hex4()?;
                            if (0xD800..0xDC00).contains(&code) && self.b[self.i..].starts_with(b"\\u") {
                                let back = self.i;
                                self.i += 2;
                                let low = self.hex4()?;
                                if (0xDC00..0xE000).contains(&low) {
                                    code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                } else {
                                    // Not its pair: the half alone reads as U+FFFD below, and the
                                    // escape after it is read for itself.
                                    self.i = back;
                                }
                            }
                            out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                        }
                        _ => return self.err("unknown escape in a string"),
                    }
                }
                c if (c as u32) < 0x20 => return self.err("a control character in a string"),
                c => out.push(c),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        // Digits only: `from_str_radix` alone would take a sign (`+041`).
        let h = self.s.get(self.i..self.i + 4).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit())).and_then(|h| u32::from_str_radix(h, 16).ok());
        match h {
            Some(v) => {
                self.i += 4;
                Ok(v)
            }
            None => self.err("expected four hex digits after \\u"),
        }
    }

    /// Any value; comments inside it are dropped.
    fn value(&mut self) -> Result<Json, String> {
        if self.depth >= MAX_DEPTH {
            return self.err(&format!("values nest more than {MAX_DEPTH} deep"));
        }
        self.depth += 1;
        let v = self.value_inner();
        self.depth -= 1;
        v
    }

    /// `key` may follow those `before` it in its object.
    fn new_key<'k>(&self, key: &str, mut before: impl ExactSizeIterator<Item = &'k String>) -> Result<(), String> {
        if before.len() >= MAX_KEYS {
            return self.err(&format!("an object has more than {MAX_KEYS} keys"));
        }
        if before.any(|k| k == key) {
            return self.err(&format!("key {key:?} appears twice"));
        }
        Ok(())
    }

    fn value_inner(&mut self) -> Result<Json, String> {
        let mut drop = Vec::new();
        self.skip(&mut drop)?;
        match self.peek() {
            Some(b'{') => {
                self.i += 1;
                let mut o: Vec<(String, Json)> = Vec::new();
                loop {
                    self.skip(&mut drop)?;
                    if self.peek() == Some(b'}') {
                        self.i += 1;
                        return Ok(Json::Obj(o));
                    }
                    let k = self.string()?;
                    self.new_key(&k, o.iter().map(|(e, _)| e))?;
                    self.skip(&mut drop)?;
                    self.expect(b':', ":")?;
                    let v = self.value()?;
                    o.push((k, v));
                    self.skip(&mut drop)?;
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {}
                        _ => return self.err("expected , or }"),
                    }
                }
            }
            Some(b'[') => {
                self.i += 1;
                let mut a = Vec::new();
                loop {
                    self.skip(&mut drop)?;
                    if self.peek() == Some(b']') {
                        self.i += 1;
                        return Ok(Json::Arr(a));
                    }
                    a.push(self.value()?);
                    self.skip(&mut drop)?;
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b']') => {}
                        _ => return self.err("expected , or ]"),
                    }
                }
            }
            Some(b'"') => self.string().map(Json::Str),
            Some(b't') if self.b[self.i..].starts_with(b"true") => {
                self.i += 4;
                Ok(Json::Bool(true))
            }
            Some(b'f') if self.b[self.i..].starts_with(b"false") => {
                self.i += 5;
                Ok(Json::Bool(false))
            }
            Some(b'n') if self.b[self.i..].starts_with(b"null") => {
                self.i += 4;
                Ok(Json::Null)
            }
            Some(c) if c == b'-' || c.is_ascii_digit() => {
                let start = self.i;
                if c == b'-' {
                    self.i += 1;
                }
                let digits = |p: &mut Self| {
                    let s = p.i;
                    while p.peek().is_some_and(|c| c.is_ascii_digit()) {
                        p.i += 1;
                    }
                    p.i > s
                };
                if !digits(self) {
                    return self.err("expected a number");
                }
                if self.peek() == Some(b'.') {
                    self.i += 1;
                    if !digits(self) {
                        return self.err("expected digits after .");
                    }
                }
                if matches!(self.peek(), Some(b'e' | b'E')) {
                    self.i += 1;
                    if matches!(self.peek(), Some(b'+' | b'-')) {
                        self.i += 1;
                    }
                    if !digits(self) {
                        return self.err("expected an exponent");
                    }
                }
                Ok(Json::Num(self.s.get(start..self.i).unwrap_or_default().to_string()))
            }
            _ => self.err("expected a value"),
        }
    }

    fn list(&mut self, f: &mut AnnotationFile) -> Result<(), String> {
        self.expect(b'[', "the list of annotations")?;
        let mut pending = Vec::new();
        loop {
            self.skip(&mut pending)?;
            if self.peek() == Some(b']') {
                self.i += 1;
                f.end_comments = pending;
                return Ok(());
            }
            let fields = match self.value()? {
                Json::Obj(o) => o,
                _ => return self.err("each annotation must be an object"),
            };
            let mut a = Annotation { fields, comments: std::mem::take(&mut pending) };
            let mut inline = Vec::new();
            let mut comma = self.skip_line(&mut inline)?;
            a.comments.extend(inline);
            f.annotations.push(a);
            self.skip(&mut pending)?;
            if !comma && self.peek() == Some(b',') {
                self.i += 1;
                comma = true;
            }
            if !comma && self.peek() != Some(b']') && self.peek().is_some() {
                self.skip(&mut pending)?;
                if self.peek() != Some(b']') {
                    return self.err("expected , between annotations");
                }
            }
        }
    }

    fn file(&mut self) -> Result<AnnotationFile, String> {
        let mut f = AnnotationFile::default();
        let mut pending = Vec::new();
        let mut version = None;
        let mut seen_list = false;
        self.skip(&mut pending)?;
        self.expect(b'{', "{ at the start")?;
        loop {
            self.skip(&mut pending)?;
            if self.peek() == Some(b'}') {
                self.i += 1;
                break;
            }
            let key = self.string()?;
            let mut drop = Vec::new();
            self.skip(&mut drop)?;
            self.expect(b':', ":")?;
            self.skip(&mut drop)?;
            let comments = std::mem::take(&mut pending);
            match key.as_str() {
                "version" if version.is_none() => {
                    version = Some(self.value()?.as_u64().ok_or("version must be a whole number")?);
                    f.version_comments = comments;
                }
                "annotations" if !seen_list => {
                    seen_list = true;
                    f.list_comments = comments;
                    self.list(&mut f)?;
                }
                "version" | "annotations" => return self.err(&format!("key {key:?} appears twice")),
                _ => {
                    self.new_key(&key, f.others.iter().map(|m| &m.key))?;
                    let value = self.value()?;
                    f.others.push(Member { key, value, comments });
                }
            }
            self.skip(&mut pending)?;
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b'}') => {}
                _ => return self.err("expected , or }"),
            }
        }
        self.skip(&mut pending)?;
        if self.i < self.b.len() {
            return self.err("text after the closing }");
        }
        f.tail_comments = pending;
        f.version = version.ok_or("no version")?;
        if f.version > FORMAT_VERSION {
            return Err(format!("version {} is newer than this version reads ({FORMAT_VERSION})", f.version));
        }
        Ok(f)
    }
}

fn comments(lines: &[String], indent: &str, out: &mut String) {
    for l in lines {
        out.push_str(indent);
        out.push_str(l);
        out.push('\n');
    }
}

impl AnnotationFile {
    pub fn new() -> Self {
        Self::default()
    }

    /// A byte order mark at the start is passed over (some editors on Windows write one), and gone
    /// when the file is next written.
    pub fn parse(src: &str) -> Result<Self, String> {
        let src = src.strip_prefix('\u{feff}').unwrap_or(src);
        P { s: src, b: src.as_bytes(), i: 0, depth: 0 }.file()
    }

    pub fn get(&self, id: &str) -> Option<&Annotation> {
        self.annotations.iter().find(|a| a.id() == Some(id))
    }

    pub(crate) fn get_mut(&mut self, id: &str) -> Option<&mut Annotation> {
        self.annotations.iter_mut().find(|a| a.id() == Some(id))
    }

    /// Add one; it takes its place by page and position when written.
    pub fn insert(&mut self, a: Annotation) {
        self.annotations.push(a);
    }

    pub(crate) fn remove(&mut self, id: &str) -> Option<Annotation> {
        let i = self.annotations.iter().position(|a| a.id() == Some(id))?;
        Some(self.annotations.remove(i))
    }

    /// Which of attachment `file`'s own annotations aren't shown, by the names
    /// `lanti_library_pdf::own` gives them: each is in this file too, or was and has been deleted.
    pub fn hidden(&self, file: &str) -> Vec<&str> {
        let names = self.others.iter().find(|m| m.key == HIDDEN).and_then(|m| m.value.get(file)).and_then(Json::as_array);
        names.unwrap_or_default().iter().filter_map(Json::as_str).collect()
    }

    /// Stop showing these of `file`'s own annotations: the marks they are were brought into this
    /// file, and drawn from both there would be two of each, one of which can't be changed.
    /// Deleting the mark here later doesn't bring the page's back.
    pub(crate) fn hide(&mut self, file: &str, names: &[String]) {
        let mut all: Vec<String> = self.hidden(file).into_iter().map(str::to_string).collect();
        all.extend(names.iter().cloned());
        all.sort();
        all.dedup();
        if all.is_empty() {
            return;
        }
        let all = Json::Arr(all.into_iter().map(Json::Str).collect());
        let at = self.others.iter().position(|m| m.key == HIDDEN).unwrap_or_else(|| {
            self.others.push(Member { key: HIDDEN.to_string(), value: Json::Obj(Vec::new()), comments: Vec::new() });
            self.others.len() - 1
        });
        let value = &mut self.others[at].value;
        if !matches!(value, Json::Obj(_)) {
            *value = Json::Obj(Vec::new());
        }
        if let Json::Obj(files) = value {
            files.retain(|(k, _)| k != file);
            files.push((file.to_string(), all));
            files.sort_by(|a, b| a.0.cmp(&b.0));
        }
    }

    /// Rename the attachment annotations point at (`lib rename`). How many lines changed.
    pub(crate) fn rename_file(&mut self, f: impl Fn(&str) -> Option<String>) -> usize {
        let mut n = 0;
        // Two files can be one now: what isn't shown of either isn't shown of it.
        let mut again: Vec<(String, Vec<String>)> = Vec::new();
        if let Some(Json::Obj(files)) = self.others.iter_mut().find(|m| m.key == HIDDEN).map(|m| &mut m.value) {
            let mut names = HashSet::new();
            files.retain_mut(|(k, v)| {
                if let Some(new) = f(k) {
                    *k = new;
                    n += 1;
                }
                let first = names.insert(k.clone());
                if !first {
                    again.push((k.clone(), v.as_array().unwrap_or_default().iter().filter_map(Json::as_str).map(str::to_string).collect()));
                }
                first
            });
        }
        for (file, names) in again {
            self.hide(&file, &names);
        }
        for a in &mut self.annotations {
            if let Some(new) = a.file().and_then(&f) {
                a.set("file", Json::Str(new));
                n += 1;
            }
        }
        n
    }
}

impl std::fmt::Display for AnnotationFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut out = String::from("{\n");
        comments(&self.version_comments, "  ", &mut out);
        std::fmt::Write::write_fmt(&mut out, format_args!("  \"version\": {},\n", self.version))?;
        let mut others: Vec<&Member> = self.others.iter().collect();
        others.sort_by(|a, b| a.key.cmp(&b.key));
        for m in others {
            comments(&m.comments, "  ", &mut out);
            out.push_str("  ");
            write_str(&m.key, &mut out);
            out.push_str(": ");
            m.value.write(&mut out);
            out.push_str(",\n");
        }
        comments(&self.list_comments, "  ", &mut out);
        if self.annotations.is_empty() && self.end_comments.is_empty() {
            out.push_str("  \"annotations\": []\n");
        } else {
            out.push_str("  \"annotations\": [\n");
            let mut sorted: Vec<(&Annotation, SortKey, String)> = self.annotations.iter().map(|a| (a, a.sort_key(), a.line())).collect();
            sorted.sort_by(|(_, a, la), (_, b, lb)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2)).then_with(|| a.3.cmp(b.3)).then_with(|| la.cmp(lb)));
            let last = sorted.len().saturating_sub(1);
            for (i, (a, _, line)) in sorted.iter().enumerate() {
                comments(&a.comments, "    ", &mut out);
                out.push_str("    ");
                out.push_str(line);
                if i < last {
                    out.push(',');
                }
                out.push('\n');
            }
            comments(&self.end_comments, "    ", &mut out);
            out.push_str("  ]\n");
        }
        comments(&self.tail_comments, "  ", &mut out);
        out.push_str("}\n");
        f.write_str(&out)
    }
}
