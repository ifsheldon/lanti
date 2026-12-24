//! MAB2 (Maschinelles Austauschformat für Bibliotheken): the exchange format German-speaking
//! library catalogues used before MARC 21, as ISO 2709 records (a leader, a directory of fields,
//! fields of subfields, U+001D ending each record).
//!
//! A port of Zotero's "MAB2" import translator (`MAB2.js`), by Simon Kornblith, adapted for MAB2
//! by Leon Krauthausen (FUB), part of Zotero, licensed under the GNU Affero General Public
//! License, version 3 or later. Only UTF-8 records are read (the translator reads every file as
//! UTF-8; older MAB2 files in the MAB character set are refused rather than guessed at).

use crate::iso2709::{self, FIELD_END, RECORD_END, Record, SUBFIELD};
use crate::item::{Creator, Item, clean_author};
use crate::{Format, Reader, Source};

pub const FORMAT: Format = Format { id: "mab2", name: "MAB2", extensions: &["mab2", "mab"], detect, reader: Reader::Bytes(read) };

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

/// One record's fields, as the translator asks for them.
struct Fields<'a>(Record<'a>);

impl Fields<'_> {
    /// `getFieldSubfields`: each occurrence of the field as its subfields, in their order; a field
    /// without subfields is one subfield coded `?`.
    fn subfields(&self, tag: u32) -> Vec<Vec<(String, String)>> {
        let of = |bytes: &[u8]| -> Vec<(String, String)> {
            let value = String::from_utf8_lossy(bytes).into_owned();
            if !value.contains(SUBFIELD) {
                return vec![("?".to_string(), value)];
            }
            let n = self.0.code_len.saturating_sub(1);
            value.split(SUBFIELD).filter(|p| !p.is_empty()).map(|p| (p.chars().take(n).collect(), p.chars().skip(n).collect())).collect()
        };
        self.0.fields.iter().filter(|(t, _)| *t == tag).map(|(_, b)| of(b)).collect()
    }

    /// The record's fields as they are, for [`crate::audit`]; those under 10 are its own numbers
    /// and dates.
    fn source(&self) -> Vec<(String, String)> {
        let mut tags: Vec<u32> = self.0.fields.iter().map(|d| d.0).filter(|t| *t >= 10).collect();
        tags.dedup();
        tags.into_iter().flat_map(|t| self.subfields(t).into_iter().flatten().map(move |(code, v)| (format!("{t:03}{code}"), v))).collect()
    }

    /// The value `_associateDBField` makes of each occurrence: the subfields `codes` names, in
    /// that order (the first of a code), a space between, cleaned; `None` for an occurrence that has none of them.
    fn values(&self, tag: u32, codes: &str) -> Vec<String> {
        self.subfields(tag)
            .iter()
            .filter_map(|f| {
                let parts: Vec<&str> = codes.chars().filter_map(|c| f.iter().find(|(k, _)| k.chars().eq([c])).map(|(_, v)| v.as_str())).filter(|v| !v.is_empty()).collect();
                (!parts.is_empty()).then(|| clean(&parts.join(" ")))
            })
            .collect()
    }

    /// `_associateDBField` for a field: the first occurrence that has a value.
    fn first(&self, tag: u32, codes: &str) -> Option<String> {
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
fn translate(rec: &Fields) -> Item {
    let ty = match rec.0.leader.get(6) {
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
    let set_first = |item: &mut Item, field: &str, tag: u32, codes: &str, pull: Option<fn(&str) -> Option<String>>| {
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
    iso2709::records(bytes).map(|r| Record::parse(r).map(|rec| translate(&Fields(rec)))).collect()
}
