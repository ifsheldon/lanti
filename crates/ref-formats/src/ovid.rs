//! OVID tagged (`VN  - Ovid Technologies`, `TI  - Title`, `SO  - Journal. 12(3):45-67, 2001`):
//! what Ovid's databases (Ovid MEDLINE, Embase, PsycINFO, Books@Ovid) export as "Reprint/Medlars"
//! or "Citation Manager".
//!
//! A port of Zotero's "OVID Tagged" import translator (`OVID Tagged.js`), Copyright © 2013
//! Sebastian Karcher, part of Zotero, licensed under the GNU Affero General Public License,
//! version 3 or later. Most of a journal article's details are read out of its citation (`SO`).

use crate::item::{Creator, Item, clean_author, clean_doi, clean_isbn, trim_internal};
use crate::pattern::re;
use crate::tagged::{self, Context, Field, Grammar};
use crate::utilities::{capitalize_title, clean_issn, expand_page_ranges};
use crate::{Format, Reader, Source};
use regex::Regex;
use std::sync::OnceLock;

pub const FORMAT: Format = Format { id: "ovid", name: "OVID tagged", extensions: &["txt", "cgi"], detect, reader: Reader::Text(read) };

/// `detectImport`: one of the first five lines with something on them is `VN  - Ovid
/// Technologies`, which every Ovid database puts at the top of a record.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    let ovid = |l: &str| {
        let Some(rest) = l.strip_prefix("VN") else { return false };
        let spaces = rest.len() - rest.trim_start().len();
        (1..=2).contains(&spaces) && rest.trim_start().starts_with("- Ovid Technologies") && rest.chars().take(spaces).all(char::is_whitespace)
    };
    if text.split('\n').map(str::trim_start).filter(|l| !l.is_empty()).take(5).any(ovid) { 95 } else { 0 }
}

/// A tag line, `^[A-Z0-9]+\s*-`: the tag, and what follows the first `-`.
fn split(line: &str) -> Option<(&str, &str)> {
    let end = line.find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit()))?;
    let (tag, rest) = line.split_at_checked(end)?;
    if tag.is_empty() {
        return None;
    }
    Some((tag, rest.trim_start().strip_prefix('-')?))
}

/// A continuation line is added after a space (its indent is already gone).
fn join(f: &mut Field, line: &str, _: Context) {
    f.value.push(' ');
    f.value.push_str(line);
}

/// `VN` begins a record; blank lines are continuations (of nothing, once trimmed).
const GRAMMAR: Grammar = Grammar { split, start: &["VN"], end: &[], blank_ends: false, trim_start: true, join, clean: tagged::unchanged };

/// `fieldMap`.
const FIELDS: &[(&str, &str)] = &[
    ("TI", "title"),
    ("VI", "volume"),
    ("IP", "issue"),
    ("PL", "place"),
    ("PB", "publisher"),
    ("BT", "bookTitle"),
    ("JT", "publicationTitle"),
    ("TA", "journalAbbreviation"),
    ("PG", "pages"),
    ("PN", "patentNumber"),
    ("RO", "rights"),
    ("DG", "issueDate"),
    ("IB", "ISBN"),
    ("IS", "ISSN"),
    ("LG", "language"),
    ("EN", "edition"),
    ("DB", "libraryCatalog"),
    ("AB", "abstractNote"),
    ("AN", "callNumber"),
];

/// `inputTypeMap`: guessed from Ovid's records.
const TYPES: &[(&str, &str)] = &[
    ("Book", "book"),
    ("Book Chapter", "bookSection"),
    ("Book chapter", "bookSection"),
    ("Chapter", "bookSection"),
    ("Dissertation", "thesis"),
    ("Dissertation Abstract", "thesis"),
    ("Journal Article", "journalArticle"),
    ("Newspaper Article", "newspaperArticle"),
    ("Video-Audio Media", "videoRecording"),
    ("Technical Report", "report"),
    ("Legal Case", "case"),
    ("Legislation", "statute"),
    ("Patent", "patent"),
];

/// What the translator keeps on the item only until it is finished.
#[derive(Default)]
struct Held {
    creators: Vec<Creator>,
    pmid: Option<String>,
    citation: Option<String>,
    publishing: Option<String>,
}

/// `processTag`.
fn process(item: &mut Item, held: &mut Held, f: &Field) {
    let value = f.value.trim();
    let tag = f.tag.as_str();
    // Books@Ovid's books say so nowhere else.
    if tag == "DB" && value == "Books@Ovid" {
        item.item_type = "book".into();
    }
    if let Some((_, field)) = FIELDS.iter().find(|(t, _)| *t == tag) {
        item.set(field, Some(value));
        return;
    }
    match tag {
        "PT" | "DT" => {
            if let Some((_, ty)) = TYPES.iter().find(|(n, _)| *n == value) {
                item.item_type = (*ty).to_string();
            }
        }
        "FA" | "FED" => item.creators.push(clean_author(value, if tag == "FA" { "author" } else { "editor" }, value.contains(','))),
        "AU" | "ED" => {
            static TAIL: OnceLock<Regex> = OnceLock::new();
            static PHD: OnceLock<Regex> = OnceLock::new();
            static BRACKET: OnceLock<Regex> = OnceLock::new();
            static DEGREES: OnceLock<Regex> = OnceLock::new();
            static ROLE: OnceLock<Regex> = OnceLock::new();
            let kind = if tag == "AU" { "author" } else { "editor" };
            // `Werner, S. M. [Author, Reprint Author; E-mail: …]`: the translator splits names
            // at `;` first, which makes the e-mail address after it a name of its own (its test
            // cases expect none). The roles in brackets go first here.
            let names = re(&ROLE, r"\[[^\]]*\]").replace_all(value, "");
            for name in names.split(';') {
                // Affiliation numbers, degrees and what's in brackets go.
                let name = re(&TAIL, r"[0-9,+*\s]+$").replace(name, "");
                let name = re(&PHD, r" Ph\.?D\.?.*").replace(&name, "");
                let name = re(&BRACKET, r"\[.+").replace(&name, "");
                let name = re(&DEGREES, r"(?i)((?-u:\b)(?:MD|[BM]Sc|[BM]A|MPH|MB)(,\s*)?)+$").replace(&name, "");
                held.creators.push(clean_author(&name, kind, value.contains(',')));
            }
        }
        "UI" => held.pmid = Some(format!("PMID: {value}")),
        "DI" | "DO" => {
            if value.contains("10.") {
                item.set("DOI", Some(value));
            }
        }
        "YR" => item.set("date", Some(value)),
        "IN" => item.set("institution", Some(value)),
        "SO" => held.citation = Some(value.to_string()),
        "PU" => held.publishing = Some(value.to_string()),
        "KW" => {
            static SEMI: OnceLock<Regex> = OnceLock::new();
            item.tags.extend(re(&SEMI, r";\s*").split(value).map(str::to_string));
        }
        _ => {}
    }
}

/// The first match of `pattern` in `s`, group `g`.
fn group<'a>(r: &Regex, s: &'a str, g: usize) -> Option<&'a str> {
    r.captures(s).and_then(|m| m.get(g)).map(|m| m.as_str())
}

/// `finalizeItem`.
fn finish(mut item: Item, held: Held) -> Item {
    if item.creators.is_empty() {
        item.creators = held.creators;
    }
    if item.item_type.is_empty() {
        item.item_type = "journalArticle".into();
    }
    if let Some(title) = item.get("title") {
        static LABEL: OnceLock<Regex> = OnceLock::new();
        static QUOTED: OnceLock<Regex> = OnceLock::new();
        let t = re(&LABEL, r"(\.\s*)?(\[(Article|Report|Miscellaneous|References)\])?([.\s]*)?$").replace(title, "");
        let t = re(&QUOTED, r#"^\s*"(.+)"\s*$"#).replace(&t, "$1").into_owned();
        item.set("title", Some(t));
    }
    static MONTH: OnceLock<Regex> = OnceLock::new();
    let month_re = re(&MONTH, r"(?:[-/]?(?:Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|May|Jun(?:e)?|Jul(?:y)?|Aug(?:ust)?|Sep(?:tember)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?))+(?-u:\b)");
    let value = held.citation.or_else(|| if item.item_type == "bookSection" { item.get("bookTitle").map(str::to_string) } else { None });
    static RANGE: OnceLock<Regex> = OnceLock::new();
    static PP: OnceLock<Regex> = OnceLock::new();
    let range = re(&RANGE, r":\s*([0-9]+-[0-9]+)");
    let pp = re(&PP, r"pp\.\s*([0-9]+-[0-9]+)");
    if item.item_type == "journalArticle"
        && let Some(v) = value.as_deref()
    {
        static YEAR: OnceLock<Regex> = OnceLock::new();
        static VOLISS: OnceLock<Regex> = OnceLock::new();
        static VOL: OnceLock<Regex> = OnceLock::new();
        static VOL_YEAR: OnceLock<Regex> = OnceLock::new();
        static NO: OnceLock<Regex> = OnceLock::new();
        static JOURNAL: OnceLock<Regex> = OnceLock::new();
        static CUT: OnceLock<Regex> = OnceLock::new();
        if let Some(y) = group(re(&YEAR, r"[0-9]{4}"), v, 0)
            && !item.has("date")
        {
            item.set("date", Some(y));
        }
        if let Some(m) = group(month_re, v, 0) {
            let date = format!("{} {m}", item.get("date").unwrap_or_default());
            item.set("date", Some(date));
        }
        if let Some(m) = re(&VOLISS, r"([0-9]+)\(([0-9]+(?:-[0-9]+)?)\)").captures(v) {
            item.set("volume", m.get(1).map(|x| x.as_str()));
            item.set("issue", m.get(2).map(|x| x.as_str()));
        }
        if let Some(vol) = group(re(&VOL, r"vol\.\s*([0-9]+)"), v, 1) {
            item.set("volume", Some(vol));
        }
        if !item.has("volume")
            && let Some(vol) = group(re(&VOL_YEAR, r"[0-9]{4};([0-9]+):"), v, 1)
        {
            item.set("volume", Some(vol));
        }
        if let Some(no) = group(re(&NO, r"vol\.\s*[0-9]+\s*,\s*no\.\s*([0-9]+)"), v, 1) {
            item.set("issue", Some(no));
        }
        if let Some(p) = group(range, v, 1) {
            item.set("pages", Some(p));
        }
        if let Some(p) = group(pp, v, 1) {
            item.set("pages", Some(p));
        }
        let journal = match group(re(&JOURNAL, r"^\s*[J|j]ournal[-\sA-Za-z0-9_&:]+"), v, 0) {
            Some(j) => j.to_string(),
            None => trim_internal(re(&CUT, r"\.|;|,\s*vol\.").split(v).next().unwrap_or_default()),
        };
        let journal = month_re.split(&journal).next().unwrap_or_default().to_string();
        item.set("publicationTitle", Some(journal));
    }
    if item.item_type == "bookSection"
        && let Some(v) = value.as_deref()
    {
        if !item.has("pages") {
            if let Some(p) = group(range, v, 1) {
                item.set("pages", Some(p));
            }
            if let Some(p) = group(pp, v, 1) {
                item.set("pages", Some(p));
            }
        }
        // The editors are only in the citation.
        static EDITOR: OnceLock<Regex> = OnceLock::new();
        static ED_TAIL: OnceLock<Regex> = OnceLock::new();
        static ED_HEAD: OnceLock<Regex> = OnceLock::new();
        static BOOK: OnceLock<Regex> = OnceLock::new();
        for m in re(&EDITOR, r".+?\[Ed(itor|\.|\])").find_iter(v) {
            let e = re(&ED_TAIL, r"\[Ed(itor|\.|\]).*$").replace(m.as_str(), "");
            let e = re(&ED_HEAD, r".*?\][,\s]*").replace(&e, "");
            item.creators.push(clean_author(&e, "editor", true));
        }
        if let Some(b) = group(re(&BOOK, r".+\[Ed(?:\.|itor)?\][.\s]*(?:\([0-9]{4}\)\.)?([^.]+)"), v, 1) {
            item.set("bookTitle", Some(b));
        }
    }
    // Names in capitals.
    for c in &mut item.creators {
        if let Some(last) = c.last.as_mut()
            && *last == last.to_uppercase()
        {
            *last = capitalize_title(&last.to_lowercase(), true);
        }
    }
    if let Some(full) = item.get("pages").and_then(|p| expand_page_ranges(p, false)) {
        item.set("pages", Some(full));
    }
    if (item.item_type == "book" || item.item_type == "bookSection") && !item.has("publisher") {
        item.set("publisher", held.publishing);
    }
    // `Publisher, Place`.
    if let Some(p) = item.get("publisher").map(str::to_string)
        && let Some((name, place)) = p.split_once(',').filter(|(_, place)| !place.is_empty())
    {
        item.set("place", Some(place));
        item.set("publisher", Some(name));
    }
    if item.item_type == "thesis"
        && let Some(i) = item.get("institution")
    {
        static INST: OnceLock<Regex> = OnceLock::new();
        let p = re(&INST, r"^.+:\s*").replace(i, "").into_owned();
        item.set("publisher", Some(p));
        item.set("institution", None::<String>);
    }
    if let Some(isbn) = item.get("ISBN") {
        let clean = clean_isbn(isbn, false);
        item.set("ISBN", clean);
    }
    if let Some(issn) = item.get("ISSN") {
        let clean = clean_issn(issn);
        item.set("ISSN", clean);
    }
    if let Some(doi) = item.get("DOI") {
        let clean = clean_doi(doi);
        item.set("DOI", clean);
    }
    if let Some(c) = item.get("callNumber") {
        let clean = c.trim_end_matches(|ch: char| ch == '.' || ch.is_whitespace()).to_string();
        item.set("callNumber", Some(clean));
    }
    if item.get("libraryCatalog").is_some_and(|c| c.contains("MEDLINE"))
        && let Some(pmid) = held.pmid
    {
        item.set("extra", Some(pmid));
    }
    item
}

/// Every record, from one `VN` to the next; a journal article unless `PT` or `DT` says otherwise.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    tagged::read(text, &GRAMMAR)
        .into_iter()
        .map(|record| {
            let mut item = Item::new("");
            item.source = tagged::source(&record);
            let mut held = Held::default();
            for f in &record {
                process(&mut item, &mut held, f);
            }
            Ok(finish(item, held))
        })
        .collect()
}
