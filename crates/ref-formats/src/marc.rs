//! MARC records to items, by MARC 21's fields or UNIMARC's: what library catalogues hold and
//! export, as binary records (ISO 2709) or as MARCXML.
//!
//! A port of Zotero's "MARC" translator (`MARC.js`), Copyright © 2020 Simon Kornblith, Sylvain
//! Machefert, and of its "MARCXML" translator (`MARCXML.js`), Copyright © 2012 Sebastian
//! Karcher. Licensed under the GNU Affero General Public License, version 3 or later.
//!
//! A record is kept the way the translator keeps it: each field as its text after the
//! indicators, subfields separated by U+001F and split when they are read, so that a code that
//! repeats, a field without subfields and a code with no text read as they do in Zotero.

use crate::item::{Creator, Item, clean_author, first_ws_to_space, trim_internal};
use crate::{Format, Reader, Source};
use regex::Regex;
use roxmltree::Node;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The subfield delimiter, in binary records and in the fields the translators build.
pub const SUBFIELD_DELIMITER: char = '\u{1f}';
const FIELD_TERMINATOR: u8 = 0x1e;
const RECORD_TERMINATOR: u8 = 0x1d;

/// Binary MARC (ISO 2709), as catalogues export it (`.mrc`).
pub const FORMAT: Format = Format { id: "marc", name: "MARC", extensions: &["mrc", "marc"], detect, reader: Reader::Bytes(read) };

/// `detectImport`: the first eight bytes are a leader's start, the record's length in five
/// digits then its status, type and level (lowercase letters or blanks). With a field and a
/// record terminator in the file as well, nothing else looks like it.
fn detect(src: &Source) -> u8 {
    let b = src.bytes;
    let Some(head) = b.get(..8) else { return 0 };
    let leader = head.iter().take(5).all(u8::is_ascii_digit) && head.iter().skip(5).all(|c| c.is_ascii_lowercase() || *c == b' ');
    match leader {
        false => 0,
        true if b.contains(&FIELD_TERMINATOR) && b.contains(&RECORD_TERMINATOR) => 95,
        true => 50,
    }
}

/// `doImport`: every record, split at the record terminators. Ours on top: blank lines between
/// records are skipped (the translator would read the line break as the leader's first byte),
/// and a last record without its terminator is read (the translator drops it without a word).
pub fn read(bytes: &[u8]) -> Vec<Result<Item, String>> {
    bytes
        .split(|b| *b == RECORD_TERMINATOR)
        .map(<[u8]>::trim_ascii_start)
        .filter(|r| !r.is_empty())
        .map(|r| Record::from_binary(r).and_then(|rec| rec.translate()))
        .collect()
}

/// A field's subfields by code (`?` for a field without subfields: its whole text), a repeated
/// code's values joined with a space (`extractSubfields`).
#[derive(Debug, Default)]
struct Subfields(BTreeMap<String, String>);

impl Subfields {
    /// A subfield's text, when it has some (the translator tests `field[code]`, so an empty one
    /// is no subfield).
    fn get(&self, code: &str) -> Option<&str> {
        self.0.get(code).map(String::as_str).filter(|v| !v.is_empty())
    }
}

/// One record: its leader and its fields in order, each as its text after the indicators.
#[derive(Debug, Default)]
pub struct Record {
    pub leader: String,
    /// The length of a subfield code with its delimiter (leader position 11; 2 in every MARC
    /// in use).
    code_len: usize,
    fields: Vec<(u32, String)>,
}

/// `parseInt` of a tag: its leading digits; none, no tag.
fn tag_number(tag: &str) -> Option<u32> {
    let digits: String = tag.trim_start().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

impl Record {
    /// An empty record with this leader, for fields built by hand ([`Record::add_field`]).
    pub fn new(leader: &str) -> Self {
        Record { leader: leader.to_string(), code_len: 2, fields: Vec::new() }
    }

    /// `addField`: a field by its tag (`245`, as text) and its text after the indicators, the
    /// subfields each opened by [`SUBFIELD_DELIMITER`] and its code. A tag that isn't a number
    /// is no field the translation reads, and is dropped.
    pub fn add_field(&mut self, tag: &str, value: &str) {
        if let Some(t) = tag_number(tag) {
            self.fields.push((t, value.to_string()));
        }
    }

    /// `importBinary`: one ISO 2709 record (without its record terminator), read as UTF-8 the
    /// way Zotero reads the file. The directory's lengths and positions count bytes, so a field
    /// is cut from the bytes and then decoded (Zotero pads multi-byte characters with NULs to the
    /// same end). `Err` for a record whose text is MARC-8 rather than UTF-8: Zotero has no MARC-8
    /// decoder and reads such a record's accents and scripts as garbage, so it is refused instead.
    pub fn from_binary(rec: &[u8]) -> Result<Record, String> {
        let leader_bytes = rec.get(..24).ok_or("the record is shorter than its 24-byte leader")?;
        let leader = String::from_utf8_lossy(leader_bytes).into_owned();
        // Leader position 9: `a` is UCS/Unicode, blank MARC-8. MARC-8's own characters are
        // bytes above 0x7F or escape sequences (ESC, then ASCII bytes for CJK and other
        // scripts), so a MARC-8 record without either is plain ASCII and reads the same. A
        // record marked MARC-8 whose bytes are valid UTF-8 without escapes was written as UTF-8
        // and mislabelled (UNIMARC doesn't use position 9 for this at all), and is read.
        let utf8 = std::str::from_utf8(rec).is_ok();
        let escapes = rec.contains(&0x1b);
        if leader_bytes.get(9) != Some(&b'a') && (escapes || !utf8) {
            return Err("the record is in MARC-8, which isn't read (Zotero reads it as garbage): export it as MARC with UTF-8 (Unicode) and add it again".into());
        }
        if !utf8 {
            return Err("the record says it is UTF-8 but its text isn't".into());
        }
        let digit = |i: usize| leader_bytes.get(i).and_then(|b| char::from(*b).to_digit(10)).and_then(|d| usize::try_from(d).ok());
        let indicator_len = digit(10).unwrap_or(2);
        let code_len = digit(11).unwrap_or(2);
        let base: usize = leader.get(12..17).and_then(|b| b.trim().parse().ok()).ok_or("the record's leader has no base address of data")?;
        let directory_end = rec.iter().position(|b| *b == FIELD_TERMINATOR).unwrap_or(rec.len());
        let directory = rec.get(24..directory_end).unwrap_or_default();
        let content = rec.get(base..).unwrap_or_default();
        let mut out = Record { leader, code_len, fields: Vec::new() };
        for entry in directory.chunks(12) {
            let text = |a: usize, b: usize| entry.get(a..b).and_then(|s| std::str::from_utf8(s).ok()).unwrap_or_default();
            let Some(tag) = tag_number(text(0, 3)) else { continue };
            let (Ok(len), Ok(pos)) = (text(3, 7).trim().parse::<usize>(), text(7, 12).trim().parse::<usize>()) else { continue };
            // The field's text: after the indicators, without its terminator; cut short where
            // the record is (`substr` doesn't fail past the end).
            let start = pos.saturating_add(indicator_len).min(content.len());
            let end = pos.saturating_add(len).saturating_sub(1).clamp(start, content.len());
            let bytes = content.get(start..end).unwrap_or_default();
            out.fields.push((tag, String::from_utf8_lossy(bytes).replace('\0', "")));
        }
        Ok(out)
    }

    fn field(&self, tag: u32) -> impl Iterator<Item = &str> {
        self.fields.iter().filter(move |(t, _)| *t == tag).map(|(_, s)| s.as_str())
    }

    /// `extractSubfields`.
    fn split(&self, s: &str) -> Subfields {
        let mut out = BTreeMap::new();
        if !s.contains(SUBFIELD_DELIMITER) {
            out.insert("?".to_string(), s.to_string());
            return Subfields(out);
        }
        let n = self.code_len.saturating_sub(1);
        for part in s.split(SUBFIELD_DELIMITER).filter(|p| !p.is_empty()) {
            let cut = part.char_indices().nth(n).map_or(part.len(), |(i, _)| i);
            let (code, value) = part.split_at_checked(cut).unwrap_or((part, ""));
            match out.get_mut(code) {
                Some(prev) if !String::is_empty(prev) => {
                    prev.push(' ');
                    prev.push_str(value);
                }
                _ => {
                    out.insert(code.to_string(), value.to_string());
                }
            }
        }
        Subfields(out)
    }

    /// `getFieldSubfields`.
    fn subfields(&self, tag: u32) -> impl Iterator<Item = Subfields> {
        self.field(tag).map(|f| self.split(f))
    }

    fn first(&self, tag: u32) -> Option<Subfields> {
        self.subfields(tag).next()
    }

    fn has(&self, tag: u32) -> bool {
        self.field(tag).next().is_some()
    }

    /// `_associateDBField`: the named subfields of each such field joined with spaces and
    /// cleaned (then `f`); the first non-empty one sets `field`, except for ISBNs (every one,
    /// space-separated) and creators (every one added).
    fn associate(&self, item: &mut Item, tag: u32, part: &str, field: &str, f: Option<fn(&str) -> String>) {
        for sub in self.subfields(tag) {
            let value: Vec<&str> = part.chars().filter_map(|c| sub.get(c.encode_utf8(&mut [0; 4]))).collect();
            if value.is_empty() {
                continue;
            }
            let mut v = clean(&value.join(" "));
            if let Some(f) = f {
                v = f(&v);
            }
            if field == "ISBN" {
                let joined = match item.get("ISBN") {
                    Some(prev) => format!("{prev} {v}"),
                    None => v,
                };
                item.set("ISBN", Some(joined));
            } else {
                item.set(field, Some(v));
                return;
            }
        }
    }

    /// `_associateDBField(…, "creator", author, "author", true)`: every such field's names, as
    /// authors.
    fn associate_authors(&self, item: &mut Item, tag: u32) {
        for sub in self.subfields(tag) {
            if let Some(a) = sub.get("a") {
                item.creators.push(clean_author(&clean(a), "author", true));
            }
        }
    }

    /// `_associateNotes`: the named subfields of every such field, cleaned, as one note.
    fn notes(&self, item: &mut Item, tag: u32, part: &str) {
        let mut texts = Vec::new();
        for sub in self.subfields(tag) {
            for c in part.chars() {
                if let Some(v) = sub.get(c.encode_utf8(&mut [0; 4])) {
                    texts.push(clean(v));
                }
            }
        }
        let text = texts.join(" ");
        if !text.trim().is_empty() {
            item.notes.push(text);
        }
    }

    /// `_associateTags`.
    fn tags(&self, item: &mut Item, tag: u32, part: &str) {
        for sub in self.subfields(tag) {
            for c in part.chars() {
                if let Some(v) = sub.get(c.encode_utf8(&mut [0; 4])) {
                    item.tags.push(clean(v));
                }
            }
        }
    }
}

/// `clean`: punctuation and spaces trimmed off both ends, runs of spaces made one, one pair of
/// enclosing brackets or parentheses dropped.
fn clean(v: &str) -> String {
    let junk = |c: char| c.is_whitespace() || matches!(c, '.' | ',' | '/' | ':' | ';');
    let v = v.trim_start_matches(junk).trim_end_matches(junk);
    let mut out = String::with_capacity(v.len());
    for c in v.chars() {
        if !(c == ' ' && out.ends_with(' ')) {
            out.push(c);
        }
    }
    match out.strip_circumfix('[', ']').or_else(|| out.strip_circumfix('(', ')')) {
        Some(inner) => inner.to_string(),
        None => out,
    }
}

fn pull_number(t: &str) -> String {
    t.split(|c: char| !c.is_ascii_digit()).find(|s| !s.is_empty()).unwrap_or_default().to_string()
}

fn pull_isbn(t: &str) -> String {
    t.split(|c: char| !(c.is_ascii_digit() || c == 'X' || c == '-')).find(|s| !s.is_empty()).unwrap_or_default().to_string()
}

/// `glueTogether`: the two parts joined by `delim`, or by a space when the first already ends
/// in punctuation.
fn glue(a: Option<String>, b: Option<String>, delim: &str) -> Option<String> {
    let a = a.filter(|s| !s.is_empty());
    let b = b.filter(|s| !s.is_empty());
    match (a, b) {
        (None, None) => None,
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (Some(a), Some(b)) => {
            let ends_punct = a.trim_end().ends_with(['?', ':', ',', '.', '!', ';']);
            Some(if ends_punct { format!("{a} {b}") } else { format!("{a}{delim}{b}") })
        }
    }
}

/// Element children of `n` named `name`.
fn children<'a, 'i>(n: Node<'a, 'i>, name: &'a str) -> impl Iterator<Item = Node<'a, 'i>> + 'a {
    n.children().filter(move |c| c.is_element() && c.tag_name().name() == name)
}

/// `node.textContent`: all the text below it.
fn text_content(n: Node) -> String {
    n.descendants().filter(Node::is_text).filter_map(|d| d.text()).collect()
}

/// Parse a catalogue's XML: a DOCTYPE is allowed and ignored, as the translators' `DOMParser`
/// allows it, but a document that declares an entity is refused. roxmltree expands internal
/// entities in full, so one big entity referenced a few thousand times grows to gigabytes; no
/// catalogue declares any.
fn parse_xml(s: &str) -> Result<roxmltree::Document<'_>, String> {
    if s.contains("<!ENTITY") {
        return Err("the answer declares XML entities, which are refused".into());
    }
    roxmltree::Document::parse_with_options(s, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|e| format!("the answer isn't XML: {e}"))
}

/// MARCXML's namespace.
pub const MARCXML_NS: &str = "http://www.loc.gov/MARC21/slim";

/// The records of a MARCXML document that have data fields; `Err` when it doesn't parse
/// (`parseDocument`).
pub fn parse(text: &str) -> Result<Vec<Record>, String> {
    parse_ns(text, MARCXML_NS)
}

/// [`parse`] for records in namespace `ns`: MarcXchange (ISO 25577), which the BnF answers, is
/// MARCXML in a namespace of its own, and its translator reads it as MARCXML.
pub fn parse_ns(text: &str, ns: &str) -> Result<Vec<Record>, String> {
    let doc = parse_xml(text)?;
    let mut out = Vec::new();
    for r in doc.descendants().filter(|n| n.is_element() && n.tag_name().name() == "record" && n.tag_name().namespace() == Some(ns)) {
        let datafields: Vec<_> = children(r, "datafield").collect();
        if datafields.is_empty() {
            continue;
        }
        let leader = children(r, "leader").map(text_content).collect::<Vec<_>>().join(", ");
        let mut record = Record::new(&leader);
        for f in datafields {
            let mut content = String::new();
            for s in children(f, "subfield") {
                // Direct text only, its nodes joined as `xpathText` joins them.
                let text: String = s.children().filter(Node::is_text).filter_map(|c| c.text()).collect::<Vec<_>>().join(", ");
                let Some(code) = s.attribute("code") else { continue };
                if text.is_empty() {
                    continue;
                }
                // The catalogues' non-sorting marks (C1 controls) removed:
                // `&#152;Das&#156; Adam-Smith-Projekt`.
                content.push(SUBFIELD_DELIMITER);
                content.push_str(code);
                content.extend(text.chars().filter(|c| !('\u{80}'..='\u{9f}').contains(c)));
            }
            record.add_field(f.attribute("tag").unwrap_or_default(), &content);
        }
        out.push(record);
    }
    Ok(out)
}

/// What a relator code in `$4` makes a creator (`pbl` and `pub` are skipped: not people).
const RELATOR_CODES: &[(&str, &str)] = &[("act", "castMember"), ("asn", "contributor"), ("aut", "author"), ("cmp", "composer"), ("ctb", "contributor"), ("drt", "director"), ("edt", "editor"), ("pbl", "SKIP"), ("prf", "performer"), ("pro", "producer"), ("pub", "SKIP"), ("trl", "translator")];

/// Relator terms in `$e`, in English and some other languages.
const RELATOR_TERMS: &[(&str, &str)] = &[
    ("author", "author"),
    ("joint author", "author"),
    ("yazar", "author"),
    ("auteur", "author"),
    ("autor", "author"),
    ("verfasser", "author"),
    ("editor", "editor"),
    ("ed", "editor"),
    ("eds", "editor"),
    ("edited by", "editor"),
    ("compiler", "editor"),
    ("comp", "editor"),
    ("hrsg", "editor"),
    ("herausgeber", "editor"),
    ("éditeur scientifique", "editor"),
    ("éd", "editor"),
    ("editör", "editor"),
    ("derleyen", "editor"),
    ("hazırlayan", "editor"),
    ("haz", "editor"),
    ("a cura di", "editor"),
    ("curatore", "editor"),
    ("translator", "translator"),
    ("tr", "translator"),
    ("trans", "translator"),
    ("transl", "translator"),
    ("translated by", "translator"),
    ("çeviren", "translator"),
    ("çev", "translator"),
    ("çevirmen", "translator"),
    ("tercüme", "translator"),
    ("mütercim", "translator"),
    ("traducteur", "translator"),
    ("traductrice", "translator"),
    ("traductor", "translator"),
    ("traductora", "translator"),
    ("trad", "translator"),
    ("übersetzer", "translator"),
    ("übers", "translator"),
    ("traduttore", "translator"),
    ("illustrator", "contributor"),
    ("ill", "contributor"),
    ("illus", "contributor"),
];

fn relator_term(term: &str) -> Option<&'static str> {
    let junk = |c: char| c.is_whitespace() || matches!(c, '.' | ',' | ';' | ':' | '(' | ')' | '[' | ']');
    let norm = |s: &str| s.to_lowercase().trim_matches(junk).to_string();
    let lookup = |s: &str| RELATOR_TERMS.iter().find(|(k, _)| *k == s).map(|(_, v)| *v);
    let t = norm(term);
    if let Some(v) = lookup(&t) {
        return Some(v);
    }
    static SPLIT: OnceLock<Regex> = OnceLock::new();
    let split = crate::pattern::re(&SPLIT, r"\s*[,;]\s*|\s+(?:and|ve|et|und)\s+");
    split.split(&t).find_map(|p| lookup(&norm(p)))
}

impl Record {
    /// `record.prototype.translate`: UNIMARC when the record has a 200 (UNIMARC's title) and no
    /// 245 (MARC 21's), else MARC 21. `Err` for a MARC 21 record without a 245, on which the
    /// translator fails.
    pub fn translate(&self) -> Result<Item, String> {
        let ty = match self.leader.chars().nth(6) {
            Some('g') => "film",
            Some('j' | 'i') => "audioRecording",
            Some('e' | 'f') => "map",
            Some('k') => "artwork",
            // `b` is UNIMARC's manuscript, unused in MARC 21.
            Some('t' | 'b') => "manuscript",
            _ => "book",
        };
        let mut item = Item::new(ty);
        if self.has(200) && !self.has(245) {
            self.unimarc(&mut item);
        } else {
            self.marc21(&mut item)?;
        }
        // Editors come out as contributors, and so do many others: a book without an author
        // has its contributors made editors.
        if item.item_type == "book" && !item.creators.iter().any(|c| c.kind == "author") {
            for c in &mut item.creators {
                if c.kind == "contributor" {
                    c.kind = "editor".into();
                }
            }
        }
        Ok(item)
    }

    fn unimarc(&self, item: &mut Item) {
        // A 328 is a dissertation note.
        if self.has(328) {
            item.item_type = "thesis".into();
        }
        self.associate(item, 10, "a", "ISBN", Some(pull_isbn));
        self.associate(item, 11, "a", "ISSN", Some(pull_isbn));
        for tag in 700..703 {
            for aut in self.subfields(tag) {
                let text = match (aut.get("a"), aut.get("b")) {
                    (Some(a), Some(b)) => format!("{}, {b}", a.trim_end().strip_suffix(',').unwrap_or(a)),
                    (Some(a), None) => a.to_string(),
                    _ => continue,
                };
                item.creators.push(clean_author(&text, "author", true));
            }
        }
        for tag in 710..713 {
            for aut in self.subfields(tag) {
                if let Some(a) = aut.get("a") {
                    item.creators.push(Creator::institution(Some(a.to_string()), "contributor"));
                }
            }
        }
        self.associate(item, 101, "a", "language", None);
        self.associate(item, 328, "a", "abstractNote", None);
        self.associate(item, 330, "a", "abstractNote", None);
        self.tags(item, 610, "a");
        self.associate(item, 206, "a", "scale", None);
        // The title, with any parallel titles ($d onwards, which may repeat $e) cut off; the
        // field isn't repeatable.
        if let Some(t) = self.field(200).next() {
            let t = match t.find("\u{1f}d").filter(|i| t.get(i + 2..).is_some_and(|r| !r.is_empty() && !r.starts_with('\n'))) {
                Some(i) => t.get(..i).unwrap_or(t),
                None => t,
            };
            let t = self.split(t);
            item.set("title", glue(t.get("a").map(clean), t.get("e").map(clean), ": "));
        }
        self.associate(item, 205, "a", "edition", None);
        // 214 replaces 210 in newer UNIMARC; a record has one or the other.
        let tag = if self.has(214) { 214 } else { 210 };
        self.associate(item, tag, "a", "place", None);
        self.associate(item, tag, "c", if item.item_type == "film" { "distributor" } else { "publisher" }, None);
        self.associate(item, tag, "d", "date", Some(pull_number));
        // 215$a (pages) is left out, as the translator leaves it: it often holds the volumes too.
        self.associate(item, 225, "a", "series", None);
        self.associate(item, 225, "v", "seriesNumber", None);
        self.associate(item, 686, "ab", "callNumber", None);
        self.associate(item, 676, "a", "callNumber", None);
        self.associate(item, 675, "a", "callNumber", None);
        self.associate(item, 680, "ab", "callNumber", None);
    }

    fn marc21(&self, item: &mut Item) -> Result<(), String> {
        // A dissertation note without an ISBN: a thesis (with one, a book from a publisher).
        if self.has(502) && !self.has(20) {
            item.item_type = "thesis".into();
        }
        self.associate(item, 20, "a", "ISBN", Some(pull_isbn));
        self.associate(item, 22, "a", "ISSN", Some(pull_isbn));
        self.associate(item, 41, "a", "language", None);
        let has_100 = self.has(100);
        for tag in [100, 110, 700, 710, 720] {
            for sub in self.subfields(tag) {
                let Some(name) = sub.get("a") else { continue };
                let code = sub.get("4").and_then(|c| RELATOR_CODES.iter().find(|(k, _)| *k == c)).map(|(_, v)| *v);
                if code == Some("SKIP") {
                    continue;
                }
                let mut c = match tag {
                    100 | 700 => clean_author(name, "author", true),
                    720 => clean_author(name, "contributor", true),
                    _ => {
                        let junk = |c: char| c.is_whitespace() || matches!(c, '\u{a0}' | '.' | ',' | '/' | '[' | ']' | ':');
                        let n = name.trim_start_matches(junk).trim_end_matches(junk);
                        Creator::institution(Some(first_ws_to_space(n)), "contributor")
                    }
                };
                // A book without a person as main entry: its 700s are likely editors.
                if tag == 700 && !has_100 && item.item_type == "book" {
                    c.kind = "editor".into();
                }
                if let Some(k) = code {
                    c.kind = k.into();
                } else if let Some(k) = sub.get("e").and_then(relator_term) {
                    c.kind = k.into();
                }
                item.creators.push(c);
            }
        }
        self.associate(item, 111, "a", "meetingName", None);
        self.associate(item, 711, "a", "meetingName", None);
        if item.item_type == "book" && item.creators.is_empty() {
            // Some LoC records have the author only as the first personal subject.
            if let Some(a) = self.first(600).as_ref().and_then(|s| s.get("a")) {
                item.creators.push(clean_author(a, "author", true));
            }
        }
        for (tag, part) in [(600, "aqtxyzv"), (610, "abxyzv"), (611, "abtxyzv"), (630, "acetxyzv"), (648, "atxyzv"), (650, "axyzv"), (651, "abcxyzv"), (653, "axyzv"), (654, "abcyzv"), (655, "abcxyzv"), (656, "axyzv"), (657, "axyzv"), (658, "ab"), (662, "abcdfgh")] {
            self.tags(item, tag, part);
        }
        // Notes: general, dissertation, contents, then the summary (the abstract when it is the
        // only one), biographical or historical data.
        self.notes(item, 500, "a");
        self.notes(item, 502, "a");
        self.notes(item, 505, "art");
        if !item.has("abstractNote") && self.field(520).count() == 1 {
            self.associate(item, 520, "ab", "abstractNote", None);
        } else {
            self.notes(item, 520, "ab");
        }
        self.notes(item, 545, "ab");
        // The translator reads the 245's subfields without asking whether there is one.
        let t = self.first(245).ok_or("the record has no title field (245 in MARC 21, 200 in UNIMARC)")?;
        let opt = |c: &str| t.get(c).map(clean);
        let title = glue(glue(opt("a"), opt("b"), ": "), glue(opt("n"), opt("p"), ": "), ". ");
        item.set("title", title);
        self.associate(item, 250, "a", "edition", None);
        self.associate(item, 260, "a", "place", None);
        let publisher = if item.item_type == "film" { "distributor" } else { "publisher" };
        self.associate(item, 260, "b", publisher, None);
        self.associate(item, 260, "c", "date", Some(pull_number));
        self.associate(item, 300, "a", "numPages", Some(pull_number));
        // 490 is current; 440 was made obsolete in 2008.
        self.associate(item, 490, "a", "series", None);
        self.associate(item, 490, "v", "seriesNumber", None);
        self.associate(item, 440, "a", "series", None);
        self.associate(item, 440, "v", "seriesNumber", None);
        for (tag, part) in [(84, "ab"), (82, "a"), (80, "ab"), (70, "ab"), (60, "ab"), (50, "ab"), (90, "ab"), (99, "a"), (852, "khim")] {
            self.associate(item, tag, part, "callNumber", None);
        }
        if let Some(n) = self.first(35).as_ref().and_then(|s| s.get("a")).and_then(|a| a.strip_prefix("(OCoLC)")) {
            item.set("extra", Some(format!("OCLC: {n}")));
        }
        self.associate(item, 245, "h", "medium", None);
        if matches!(item.get("medium"), Some("electronic resource" | "Elektronische Ressource")) {
            self.associate(item, 856, "u", "url", None);
        }
        // 264 instead of 260.
        if !item.has("place") {
            self.associate(item, 264, "a", "place", None);
        }
        if !item.has("publisher") {
            self.associate(item, 264, "b", "publisher", None);
        }
        if !item.has("date") {
            self.associate(item, 264, "c", "date", Some(pull_number));
        }
        // German (MAB-like) fields.
        if !item.has("place") {
            self.associate(item, 410, "a", "place", None);
        }
        if !item.has("publisher") {
            self.associate(item, 412, "a", "publisher", None);
        }
        if !item.has("title") {
            self.associate(item, 331, "a", "title", None);
        }
        if !item.has("title") {
            self.associate(item, 1300, "a", "title", None);
        }
        if !item.has("date") {
            self.associate(item, 425, "a", "date", Some(pull_number));
        }
        if !item.has("date") {
            self.associate(item, 595, "a", "date", Some(pull_number));
        }
        self.associate_authors(item, 104);
        self.associate_authors(item, 800);
        // Spanish. (The translator's 700–702 fallback after these runs only when `creators` is
        // falsy, which an array never is, so it is left out.)
        if !item.has("title") {
            self.associate(item, 200, "a", "title", None);
        }
        if !item.has("place") {
            self.associate(item, 210, "a", "place", None);
        }
        if !item.has("publisher") {
            self.associate(item, 210, "c", "publisher", None);
        }
        if !item.has("date") {
            self.associate(item, 210, "d", "date", None);
        }
        // `capitalizeTitle` with Zotero's default (no title case): white space and " : ".
        if let Some(t) = item.get("title") {
            let t = trim_internal(t).replace(" : ", ": ");
            item.set("title", Some(t));
        }
        if let Some(sub) = self.first(335) {
            // JavaScript's string concatenation: a title never found is `null`, a missing $a
            // `undefined`.
            let t = format!("{}: {}", item.get("title").unwrap_or("null"), sub.get("a").unwrap_or("undefined"));
            item.set("title", Some(t));
        }
        for id in self.subfields(24) {
            if id.get("2") == Some("doi") {
                item.set("DOI", id.get("a"));
            }
        }
        if let Some(c) = self.first(773) {
            container(item, &c);
        }
        Ok(())
    }
}

/// The host item (773): a book section, conference paper or journal article in it.
fn container(item: &mut Item, c: &Subfields) {
    let g = |k: &str| c.get(k).map(str::to_string);
    match g("7").as_deref() {
        Some("nnam") => item.item_type = "bookSection".into(),
        Some("nnas") => item.item_type = "journalArticle".into(),
        Some("m2am") => item.item_type = "conferencePaper".into(),
        _ if g("t").is_some() && g("z").is_some() => item.item_type = "bookSection".into(),
        _ if g("t").is_some() => item.item_type = "journalArticle".into(),
        _ => {}
    }
    let re = cached;
    let publication = g("t");
    if item.item_type == "bookSection" || item.item_type == "conferencePaper" {
        if let Some(info) = g("d") {
            item.set("place", Some(re(r":.+").replace(&info, "").into_owned()));
            if let Some(m) = re(r":\s*(.+),\s*\d{4}").captures(&info) {
                item.set("publisher", Some(m[1].to_string()));
            }
            if let Some(m) = re(r",\s*(\d{4})").captures(&info) {
                item.set("date", Some(m[1].to_string()));
            }
        }
        if let Some(p) = &publication {
            let title = re(r"\..*").replace(p, "").into_owned();
            item.set(if item.item_type == "bookSection" { "bookTitle" } else { "proceedingsTitle" }, Some(title));
            if let Some(m) = re(r"Edited by\s+(.+)\.?").captures(p) {
                for e in re(r"\s+and\s+|\s*,\s*|\s*;\s*").split(&m[1]) {
                    item.creators.push(clean_author(e, "editor", false));
                }
            }
        }
        if let Some(pages) = g("g") {
            let range = re(r"[ps]\.\s*(\d+(-\d+)?)").captures(&pages).or_else(|| re(r"(\d+-\d+)").captures(&pages));
            if let Some(m) = range {
                item.set("pages", Some(m[1].to_string()));
            }
        }
        if let Some(event) = g("a") {
            item.set("conferenceName", Some(event.replace(['{', '}'], "")));
        }
        item.set("ISBN", g("z"));
    } else {
        if let Some(p) = &publication {
            item.set("publicationTitle", Some(p.trim_end_matches(|c: char| c == '.' || c == ',' || c.is_whitespace()).to_string()));
        }
        item.set("journalAbbreviation", g("p"));
        if let Some(loc) = g("g") {
            // Journals: issue ranges abound, so a bare range needs two digits first.
            let range = re(r"[ps]\.\s*(\d+(-\d+)?)").captures(&loc).or_else(|| re(r"(\d\d+-\d+)").captures(&loc));
            if let Some(m) = range {
                item.set("pages", Some(m[1].to_string()));
            }
            if let Some(m) = re(r"((Jan(uary)?|Feb(ruary)?|Mar(ch)?|Apr(il)?|May|Jun(e)?|Jul(y)?|Aug(ust)?|Sep(tember)?|Oct(ober)?|Nov(ember)?|Dec(ember)?)\.?\s*)?\d{4}").find(&loc) {
                item.set("date", Some(m.as_str().to_string()));
            }
            if let Some(m) = re(r"(?i)(?:vol\.|bd\.)\s*(\d+)").captures(&loc) {
                item.set("volume", Some(m[1].to_string()));
            }
            if let Some(m) = re(r"(?i)(?:vol\.|bd\.)\s*\d+\s*,\s*(?:no\.|nr\.)\s*(\d[\d/]*)").captures(&loc) {
                item.set("issue", Some(m[1].to_string()));
            }
            if !item.has("volume")
                && let Some(m) = re(r"(\d+):(\d+)").captures(&loc)
            {
                item.set("volume", Some(m[1].to_string()));
                item.set("issue", Some(m[2].to_string()));
            }
            item.set("ISSN", g("x"));
        }
    }
}

/// A pattern compiled once per process and shared (a `Regex` clone is a reference count): the
/// translation above names a dozen, which were compiled again for every record.
fn cached(pattern: &'static str) -> Regex {
    static CACHE: OnceLock<std::sync::Mutex<std::collections::HashMap<&'static str, Regex>>> = OnceLock::new();
    let mut c = CACHE.get_or_init(Default::default).lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    c.entry(pattern).or_insert_with(|| crate::pattern::compile(pattern)).clone()
}
