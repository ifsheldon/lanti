//! MAB2 (Maschinelles Austauschformat für Bibliotheken): the exchange format German-speaking
//! library catalogues used before MARC 21, as ISO 2709 records (a leader, a directory of fields,
//! fields of subfields, U+001D ending each record).
//!
//! A port of Zotero's "MAB2" import translator (`MAB2.js`), by Simon Kornblith, adapted for MAB2
//! by Leon Krauthausen (FUB), part of Zotero, licensed under the GNU Affero General Public
//! License, version 3 or later. Only UTF-8 records are read (the translator reads every file as
//! UTF-8; older MAB2 files in the MAB character set are refused rather than guessed at).

use crate::item::{Creator, Item, clean_author};
use crate::{Format, Reader, Source};

pub const FORMAT: Format = Format { id: "mab2", name: "MAB2", extensions: &["mab2", "mab"], detect, reader: Reader::Bytes(read) };

const FIELD_END: u8 = 0x1e;
const RECORD_END: u8 = 0x1d;
const SUBFIELD: char = '\u{1f}';

/// `detectImport` reads the first 8 bytes against `^[0-9]{3}[a-z ]{2}[a-z ]{3}$`. A MAB2 leader
/// as the standard writes it (`01234nM2.01200024      h`: the length, the status, `M2.0`, the
/// indicator and subfield code lengths, the base address) doesn't match that, and plain text
/// (`100 years`) does; so ours takes either, and only with the field and record terminators
/// that every record the translator reads has. UTF-8 only.
fn detect(src: &Source) -> u8 {
    if src.text.is_none() {
        return 0;
    }
    let b = src.bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(src.bytes);
    if !b.contains(&RECORD_END) || !b.contains(&FIELD_END) {
        return 0;
    }
    let digits = |r: std::ops::Range<usize>| b.get(r).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
    let leader = digits(0..5) && b.get(5).is_some_and(u8::is_ascii_lowercase) && b.get(6..10) == Some(b"M2.0") && digits(10..17);
    let lower = |i: usize| b.get(i).is_some_and(|&c| c.is_ascii_lowercase() || c == b' ');
    let translator = digits(0..3) && (3..8).all(lower);
    if leader {
        95
    } else if translator {
        90
    } else {
        0
    }
}

/// JavaScript's `parseInt` of digits at the start: `None` for none.
fn number(b: &[u8]) -> Option<usize> {
    let end = b.iter().position(|c| !c.is_ascii_digit()).unwrap_or(b.len());
    std::str::from_utf8(b.get(..end)?).ok()?.parse().ok()
}

/// One record: its leader, its fields by tag (in the directory's order), and the lengths the
/// leader gives.
struct Record<'a> {
    leader: &'a [u8],
    content: &'a [u8],
    directory: Vec<(usize, usize, usize)>,
    indicator: usize,
    code: usize,
}

impl<'a> Record<'a> {
    /// `importBinary`: the leader and directory up to the first field terminator; positions and
    /// lengths are in bytes from the base address.
    fn parse(record: &'a [u8]) -> Option<Self> {
        let head = record.get(..record.iter().position(|&c| c == FIELD_END)?)?;
        let leader = head.get(..24)?;
        let indicator = number(leader.get(10..11)?)?;
        let code = number(leader.get(11..12)?)?;
        let base = number(leader.get(12..17)?)?;
        let content = record.get(base..).unwrap_or_default();
        let directory = head.get(24..).unwrap_or_default().chunks(12).filter_map(|e| Some((number(e.get(..3)?)?, number(e.get(3..7)?)?, number(e.get(7..12)?)?))).collect();
        Some(Record { leader, content, directory, indicator, code })
    }

    /// `getFieldSubfields`: each occurrence of the field as its subfields, the first of a code
    /// winning; a field without subfields is one subfield coded `?`.
    fn subfields(&self, tag: usize) -> Vec<Vec<(String, String)>> {
        self.directory
            .iter()
            .filter(|(t, _, _)| *t == tag)
            .map(|&(_, len, pos)| {
                let start = pos + self.indicator;
                let end = (pos + len).saturating_sub(1).max(start);
                let value = String::from_utf8_lossy(self.content.get(start..end.min(self.content.len())).unwrap_or_default()).into_owned();
                let parts: Vec<&str> = value.split(SUBFIELD).collect();
                if parts.len() == 1 {
                    return vec![("?".to_string(), value)];
                }
                let mut out: Vec<(String, String)> = Vec::new();
                for p in parts.into_iter().filter(|p| !p.is_empty()) {
                    let n = self.code.saturating_sub(1);
                    let code: String = p.chars().take(n).collect();
                    let rest: String = p.chars().skip(n).collect();
                    if !out.iter().any(|(c, _)| *c == code) {
                        out.push((code, rest));
                    }
                }
                out
            })
            .collect()
    }

    /// The record's fields as they are, for [`crate::audit`]; those under 10 are its own numbers
    /// and dates.
    fn source(&self) -> Vec<(String, String)> {
        let mut tags: Vec<usize> = self.directory.iter().map(|d| d.0).filter(|t| *t >= 10).collect();
        tags.dedup();
        tags.into_iter().flat_map(|t| self.subfields(t).into_iter().flatten().map(move |(code, v)| (format!("{t:03}{code}"), v))).collect()
    }

    /// The value `_associateDBField` makes of each occurrence: the subfields `codes` names, in
    /// that order, a space between, cleaned; `None` for an occurrence that has none of them.
    fn values(&self, tag: usize, codes: &str) -> Vec<String> {
        self.subfields(tag)
            .iter()
            .filter_map(|f| {
                let parts: Vec<&str> = codes.chars().filter_map(|c| f.iter().find(|(k, _)| k.chars().eq([c])).map(|(_, v)| v.as_str())).filter(|v| !v.is_empty()).collect();
                (!parts.is_empty()).then(|| clean(&parts.join(" ")))
            })
            .collect()
    }

    /// `_associateDBField` for a field: the first occurrence that has a value.
    fn first(&self, tag: usize, codes: &str) -> Option<String> {
        self.values(tag, codes).into_iter().next()
    }
}

/// `clean`: punctuation trimmed from both ends, the non-sorting marks `<<` `>>` dropped, runs
/// of spaces made one, and one pair of brackets around the whole taken off.
fn clean(v: &str) -> String {
    let junk = |c: char| c.is_whitespace() || matches!(c, '.' | ',' | '/' | ':' | ';');
    let v = v.trim_start_matches(junk).trim_end_matches(junk);
    let mut out = String::with_capacity(v.len());
    let mut rest = v;
    while let Some(c) = rest.chars().next() {
        if (c == '<' && rest.starts_with("<<")) || (c == '>' && rest.starts_with(">>")) {
            rest = rest.trim_start_matches(c);
            continue;
        }
        if c == ' ' && out.ends_with(' ') {
            rest = rest.get(1..).unwrap_or_default();
            continue;
        }
        out.push(c);
        rest = rest.get(c.len_utf8()..).unwrap_or_default();
    }
    match out.strip_circumfix('[', ']').or_else(|| out.strip_circumfix('(', ')')) {
        Some(inner) => inner.to_string(),
        None => out,
    }
}

/// `pullNumber`: the first run of digits.
fn pull_number(s: &str) -> Option<String> {
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let run = s.get(start..)?;
    Some(run.chars().take_while(char::is_ascii_digit).collect())
}

/// `pullISBN`: the first run of digits, `X` and `-`.
fn pull_isbn(s: &str) -> Option<String> {
    let start = s.find(|c: char| c.is_ascii_digit() || c == 'X' || c == '-')?;
    let run = s.get(start..)?;
    Some(run.chars().take_while(|&c| c.is_ascii_digit() || c == 'X' || c == '-').collect())
}

/// `translate`.
fn translate(rec: &Record) -> Item {
    let ty = match rec.leader.get(6) {
        Some(b'g') => "film",
        Some(b'k' | b'e' | b'f') => "artwork",
        Some(b't') => "manuscript",
        _ => "book",
    };
    let mut item = Item::new(ty);
    item.source = rec.source();
    // Persons, 100 to 196: the name in `a` (or `p`), the role in `b` of the first occurrence
    // (`[Hrsg.]` editor, `[Mitarb.]` contributor, `[Übers.]` translator, else as written).
    for tag in 100..=196 {
        let fields = rec.subfields(tag);
        let Some(first) = fields.first() else { continue };
        let get = |code: &str| first.iter().find(|(c, _)| c == code).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty());
        let codes = if get("a").is_some() { "a" } else { "p" };
        let kind = get("b").map_or_else(|| "author".to_string(), |b| b.replace("[Hrsg.]", "editor").replace("[Mitarb.]", "contributor").replace("[Übers.]", "translator"));
        for name in rec.values(tag, codes) {
            item.creators.push(clean_author(&name, &kind, true));
        }
    }
    let set_first = |item: &mut Item, field: &str, tag: usize, codes: &str, pull: Option<fn(&str) -> Option<String>>| {
        if let Some(v) = rec.first(tag, codes) {
            let v = match pull {
                Some(p) => p(&v),
                None => Some(v),
            };
            item.set(field, v);
        }
    };
    set_first(&mut item, "language", 37, "a", None);
    for name in rec.values(200, "a") {
        item.creators.push(Creator::institution(Some(name), "author"));
    }
    set_first(&mut item, "title", 331, "a", None);
    set_first(&mut item, "extra", 304, "a", None);
    // The subtitle, as it is (the translator writes "undefined" when there is no title or no
    // subtitle; neither here).
    if let Some(sub) = rec.subfields(335).first().and_then(|f| f.iter().find(|(c, _)| c == "a").map(|(_, v)| v.clone())) {
        let title = match item.get("title") {
            Some(t) => format!("{t}: {sub}"),
            None => sub,
        };
        item.set("title", Some(title));
    }
    let unset = |item: &Item, f: &str| !item.has(f);
    if unset(&item, "edition") {
        set_first(&mut item, "edition", 403, "a", None);
    }
    if unset(&item, "place") {
        set_first(&mut item, "place", 410, "a", None);
    }
    if unset(&item, "publisher") {
        set_first(&mut item, "publisher", 412, "a", None);
    }
    if unset(&item, "date") {
        set_first(&mut item, "date", 425, "a", Some(pull_number));
    }
    if unset(&item, "pages") {
        set_first(&mut item, "pages", 433, "a", Some(pull_number));
    }
    if unset(&item, "series") {
        set_first(&mut item, "series", 451, "a", None);
    }
    // Each one replaces the last, as in the translator.
    set_first(&mut item, "extra", 501, "a", None);
    set_first(&mut item, "extra", 519, "a", None);
    if unset(&item, "edition") {
        set_first(&mut item, "edition", 523, "a", None);
    }
    if unset(&item, "ISBN") {
        set_first(&mut item, "ISBN", 540, "a", Some(pull_isbn));
    }
    if unset(&item, "date") {
        set_first(&mut item, "date", 595, "a", Some(pull_number));
    }
    if unset(&item, "url") {
        set_first(&mut item, "url", 655, "u", None);
    }
    // German subject headings (RSWK), the authority number after `|` dropped. The translator
    // also drops the last character of a heading without one (`slice(0, -1)`); not here.
    for tag in [902, 907, 912, 917, 922, 927, 932, 937, 942] {
        for f in rec.subfields(tag) {
            for code in "acfgpkstz".chars() {
                if let Some((_, v)) = f.iter().find(|(k, _)| k.chars().eq([code])).filter(|(_, v)| !v.is_empty()) {
                    item.tags.push(v.split_once('|').map_or(v.as_str(), |(head, _)| head).to_string());
                }
            }
        }
    }
    item
}

/// Every record ended by U+001D (what follows the last one isn't read, as in the translator).
pub fn read(bytes: &[u8]) -> Vec<Result<Item, String>> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let mut records: Vec<&[u8]> = bytes.split(|&c| c == RECORD_END).collect();
    records.pop();
    records.into_iter().map(|r| Record::parse(r).map(|rec| translate(&rec)).ok_or_else(|| "the record's leader or directory can't be read".to_string())).collect()
}
