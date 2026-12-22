//! MEDLINE / nbib (`PMID- 12345678`, `TI  - Title`, a blank line between records): what PubMed
//! saves as "PubMed format" (`.nbib`), and ERIC's and KoreaMed's exports.
//!
//! A port of Zotero's "MEDLINE/nbib" import translator (`MEDLINEnbib.js`), Copyright © 2014-15
//! Sebastian Karcher, part of Zotero, licensed under the GNU Affero General Public License,
//! version 3 or later.

use crate::item::{Attachment, Creator, Item, clean_author, clean_isbn};
use crate::pattern::re;
use crate::tagged::{self, Context, Field, Grammar};
use crate::utilities::{clean_issn, expand_page_ranges};
use crate::{Format, Reader, Source};
use regex::Regex;
use std::sync::OnceLock;

pub const FORMAT: Format = Format { id: "medline", name: "MEDLINE (nbib)", extensions: &["nbib", "txt"], detect, reader: Reader::Text(read) };

/// `detectImport`: one of the first five lines with something on them starts `PMID- ` (PubMed)
/// or holds `OWN - ERIC` (ERIC). The translator's `PMID( {1, 2})?- ` reads its `{1, 2}` as
/// text, so `PMID- ` is the only spelling it takes.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    let found = text.split('\n').map(str::trim_start).filter(|l| !l.is_empty()).take(5).any(|l| l.starts_with("PMID- ") || l.contains("OWN - ERIC"));
    if found { 95 } else { 0 }
}

/// A tag line, `^[A-Z0-9]+\s*-`: the tag, and what follows the first `-`, trimmed.
fn split(line: &str) -> Option<(&str, &str)> {
    let end = line.find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit()))?;
    let (tag, rest) = line.split_at_checked(end)?;
    if tag.is_empty() {
        return None;
    }
    let value = rest.trim_start().strip_prefix('-')?;
    Some((tag, value.trim()))
}

/// A continuation line is added after a space, its indent dropped.
fn join(f: &mut Field, line: &str, _: Context) {
    f.value.push(' ');
    f.value.push_str(line.trim_start());
}

/// A blank line ends a record. The translator ends one only on an empty line; one of spaces
/// alone ends it here too.
const GRAMMAR: Grammar = Grammar { split, start: &[], end: &[], blank_ends: true, trim_start: false, join, clean: tagged::unchanged };

/// `fieldMap`.
const FIELDS: &[(&str, &str)] = &[
    ("TI", "title"),
    ("VI", "volume"),
    ("IP", "issue"),
    ("PL", "place"),
    ("PB", "publisher"),
    ("BTI", "bookTitle"),
    ("JT", "publicationTitle"),
    ("TA", "journalAbbreviation"),
    ("PG", "pages"),
    ("CI", "rights"),
    ("ISBN", "ISBN"),
    ("ISSN", "ISSN"),
    ("LA", "language"),
    ("EN", "edition"),
    ("AB", "abstractNote"),
];

/// `inputTypeMap`: only the basic types; most of MEDLINE's publication types aren't item types.
const TYPES: &[(&str, &str)] = &[
    ("Book", "book"),
    ("Books", "book"),
    ("Book Chapter", "bookSection"),
    ("Case Reports", "journalArticle"),
    ("Case Report", "journalArticle"),
    ("Journal Article", "journalArticle"),
    ("Newspaper Article", "newspaperArticle"),
    ("Video-Audio Media", "videoRecording"),
    ("Technical Report", "report"),
    ("Legal Case", "case"),
    ("Preprint", "preprint"),
    ("Legislation", "statute"),
];

/// What the translator keeps on the item only until it is finished.
#[derive(Default)]
struct Held {
    item_type: Option<&'static str>,
    type_backup: Option<&'static str>,
    creators: Vec<Creator>,
    pages: Option<String>,
    citation: Option<String>,
}

/// Append `value` to a space-separated field.
fn add_spaced(item: &mut Item, field: &str, value: &str) {
    let joined = match item.get(field) {
        Some(have) => format!("{have} {value}"),
        None => value.to_string(),
    };
    item.set(field, Some(joined));
}

/// `processTag`.
fn process(item: &mut Item, held: &mut Held, f: &Field) {
    let value = f.value.trim();
    let tag = f.tag.as_str();
    if let Some((_, field)) = FIELDS.iter().find(|(t, _)| *t == tag) {
        item.set(field, Some(value));
        return;
    }
    match tag {
        "PT" => {
            if let Some((_, ty)) = TYPES.iter().find(|(n, _)| *n == value) {
                held.item_type = Some(ty);
            } else if value.contains("Dissertation") {
                held.item_type = Some("thesis");
            } else if value.contains("Report") {
                // ERIC gives several, and a report can be another type too: only a fallback.
                held.type_backup = Some("report");
            }
        }
        "FAU" | "FED" => item.creators.push(clean_author(value, if tag == "FAU" { "author" } else { "editor" }, value.contains(','))),
        "AU" | "ED" => {
            // `Mouse M` → `Mouse, M`: the initials after the last space.
            static INITIALS: OnceLock<Regex> = OnceLock::new();
            let v = re(&INITIALS, r"\s([A-Z]+)$").replace(value, ", $1");
            held.creators.push(clean_author(&v, if tag == "AU" { "author" } else { "editor" }, v.contains(',')));
        }
        "OID" => {
            static ERIC: OnceLock<Regex> = OnceLock::new();
            if re(&ERIC, r"E[JD][0-9]+").is_match(value) {
                item.set("extra", Some(format!("ERIC Number: {value}")));
            }
        }
        "PMID" => item.set("extra", Some(format!("PMID: {value}"))),
        "PMC" => {
            let extra = format!("{} \nPMCID: {value}", item.get("extra").unwrap_or_default());
            item.set("extra", Some(extra));
        }
        "IS" => {
            if let Some(issn) = clean_issn(value) {
                add_spaced(item, "ISSN", &issn);
            } else if let Some(isbn) = clean_isbn(value, false) {
                add_spaced(item, "ISBN", &isbn);
            }
        }
        "AID" if value.contains("[doi]") => {
            static DOI: OnceLock<Regex> = OnceLock::new();
            item.set("DOI", Some(re(&DOI, r"\s*\[doi\]").replace(value, "")));
        }
        "DP" => item.set("date", Some(value)),
        "SO" => held.citation = Some(value.to_string()),
        "LID" => {
            // PubMed puts all sorts of identifiers here: only a URL is a link, and a PII
            // stands in for the pages when there are none.
            if value.starts_with("http") {
                item.attachments.push(Attachment { title: "Catalog Link".into(), path: value.to_string(), mime_type: None });
            } else if value.contains("[pii]") {
                static PII: OnceLock<Regex> = OnceLock::new();
                held.pages = Some(re(&PII, r"\s*\[pii\]").replace(value, "").into_owned());
            }
        }
        // KoreaMed uses KW.
        "MH" | "OT" | "KW" => item.tags.push(value.to_string()),
        _ => {}
    }
}

/// `finalizeItem`.
fn finish(mut item: Item, held: Held) -> Item {
    // Full names came in only after 2002: the short ones otherwise.
    if item.creators.is_empty() {
        item.creators = held.creators;
    }
    if let Some(pages) = item.get("pages") {
        if let Some(full) = expand_page_ranges(pages, true) {
            item.set("pages", Some(full));
        }
    } else if let Some(p) = held.pages {
        item.set("pages", Some(p));
    }
    if let Some(issn) = item.get("ISSN").map(str::to_string) {
        if issn.contains(' ') {
            let mut seen: Vec<&str> = Vec::new();
            for one in issn.split(char::is_whitespace) {
                if !seen.contains(&one) {
                    seen.push(one);
                }
            }
            item.set("ISSN", Some(seen.join(" ")));
        } else {
            static E: OnceLock<Regex> = OnceLock::new();
            item.set("ISSN", clean_issn(&re(&E, "E?ISSN-").replace(&issn, "")));
        }
    }
    if let Some(isbn) = item.get("ISBN") {
        let clean = clean_isbn(&isbn.replacen("ISBN-", "", 1), false);
        item.set("ISBN", clean);
    }
    let mut ty = held.item_type;
    match ty {
        Some("book") => {
            let journal = item.get("publicationTitle").map(str::to_string);
            item.set("publisher", journal);
            item.set("publicationTitle", None::<String>);
        }
        Some("thesis") => {
            static UNIVERSITY: OnceLock<Regex> = OnceLock::new();
            if let Some(c) = held.citation.as_deref()
                && let Some(m) = re(&UNIVERSITY, r",\s*([^,]+ University)").captures(c)
            {
                item.set("university", m.get(1).map(|u| u.as_str()));
            }
            // Typically ProQuest.
            let journal = item.get("publicationTitle").map(str::to_string);
            item.set("archive", journal);
            item.set("publicationTitle", None::<String>);
        }
        Some(_) => {}
        None => {
            if let Some(backup) = held.type_backup
                && !item.get("extra").is_some_and(|e| e.contains("ERIC Number: EJ"))
            {
                ty = Some(backup);
                let journal = item.get("publicationTitle").map(str::to_string);
                item.set("institution", journal);
                item.set("publicationTitle", None::<String>);
            } else {
                ty = Some("journalArticle");
            }
        }
    }
    item.item_type = ty.unwrap_or("journalArticle").to_string();
    // A book's title is in BTI.
    if item.item_type == "book" {
        let title = item.get("bookTitle").map(str::to_string);
        item.set("title", title);
    }
    item
}

/// Every record; its type from `PT`, a journal article when none says.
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
