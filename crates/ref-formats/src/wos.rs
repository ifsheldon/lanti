//! Web of Science tagged (`FN Clarivate Analytics Web of Science`, `PT J`, `AU Last, F`, lines
//! indented three spaces continuing a field, `ER` ending a record, `EF` the file): Web of
//! Science's "Plain text file" export, and BIOSIS's and Derwent's from the same platform.
//!
//! A port of Zotero's "Web of Science Tagged" import translator (`Web of Science Tagged.js`),
//! Copyright © 2015-2021 Michael Berkowitz, Avram Lyon, and contributors, part of Zotero,
//! licensed under the GNU Affero General Public License, version 3 or later. Titles are left in
//! the capitals they come in, as in Zotero (its `capitalizeTitles` preference is off by default).

use crate::ids::clean_doi;
use crate::item::Item;
use crate::names::clean_author;
use crate::pattern::re;
use crate::text::{capitalize_title, trim_internal};
use crate::{Format, Reader, Source};
use regex::Regex;
use std::sync::OnceLock;

pub const FORMAT: Format = Format { id: "wos", name: "Web of Science tagged", extensions: &["txt", "ciw"], detect, reader: Reader::Text(read) };

/// `splitLine`: the end trimmed and any U+FEFF dropped; `None` for an empty line. A line that
/// isn't a two-character tag (or two spaces) and the rest is a continuation of its own whole.
fn split_line(line: &str) -> Option<(String, Option<String>)> {
    let line: String = line.trim_end().chars().filter(|&c| c != '\u{feff}').collect();
    if line.is_empty() {
        return None;
    }
    // `^( {2}|[A-Z][A-Z0-9])( .+)?$`
    let b = line.as_bytes();
    let tagged = b.len() >= 2 && ((b[0] == b' ' && b[1] == b' ') || (b[0].is_ascii_uppercase() && (b[1].is_ascii_uppercase() || b[1].is_ascii_digit())));
    let rest = line.get(2..).unwrap_or_default();
    if !tagged || !(rest.is_empty() || (rest.starts_with(' ') && rest.len() > 1)) {
        return Some(("  ".into(), Some(line)));
    }
    let content = rest.trim();
    Some((line.get(..2).unwrap_or_default().to_string(), (!rest.is_empty()).then(|| content.to_string())))
}

/// `detectImport`: `PT` or `DT` among the first ten lines with something on them. Ours also wants
/// it written as Web of Science writes it, the tag and one space (`PT J`): MEDLINE's and OVID's
/// `PT  - Journal Article` are theirs. The `FN` header first, or a one-letter `PT`, is surer.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    let mut header = false;
    for (i, (tag, content)) in text.split('\n').filter_map(split_line).take(10).enumerate() {
        let content = content.unwrap_or_default();
        if i == 0 && tag == "FN" {
            header = true;
        }
        if (tag == "PT" || tag == "DT") && !content.starts_with('-') {
            let one_letter = tag == "PT" && content.len() == 1;
            return if header || one_letter { 95 } else { 70 };
        }
    }
    0
}

/// `ITEM_TYPES`: `PT` values, and the `DT` values that say more.
const TYPES: &[(&str, &str)] = &[("J", "journalArticle"), ("S", "bookSection"), ("P", "patent"), ("B", "book"), ("PROCEEDINGS PAPER", "conferencePaper"), ("DATA SET", "dataset")];

/// `FIELD_MAP`.
const FIELDS: &[(&str, &str)] = &[
    ("AE", "assignee"),
    ("AB", "abstractNote"),
    ("AR", "pages"),
    ("AW", "url"),
    ("BN", "ISBN"),
    ("BP", "pages"),
    ("CE", "edition"),
    ("CL", "place"),
    ("CT", "conferenceName"),
    ("DI", "DOI"),
    ("FN", "libraryCatalog"),
    ("IO", "issuingAuthority"),
    ("IS", "issue"),
    ("JI", "journalAbbreviation"),
    ("LA", "language"),
    ("PA", "place"),
    ("PC", "country"),
    ("PD", "date"),
    ("PG", "numPages"),
    ("PI", "place"),
    ("PN", "patentNumber"),
    ("PS", "pages"),
    ("PU", "publisher"),
    ("PV", "place"),
    ("PY", "date"),
    ("UR", "url"),
    ("VL", "volume"),
    ("VN", "versionNumber"),
    ("SE", "seriesTitle"),
    ("SO", "publicationTitle"),
    ("TI", "title"),
];

/// One record's tags in the order first seen, each with its lines (`ItemMap.records`, a
/// JavaScript `Map`: setting a tag again replaces its lines but keeps its place).
#[derive(Default)]
struct Record(Vec<(String, Vec<String>)>);

impl Record {
    fn get(&self, tag: &str) -> Option<&Vec<String>> {
        self.0.iter().find(|(t, _)| t == tag).map(|(_, v)| v)
    }

    fn has(&self, tag: &str) -> bool {
        self.get(tag).is_some()
    }

    fn first(&self, tag: &str) -> Option<String> {
        self.get(tag).and_then(|v| v.first()).cloned()
    }

    fn set(&mut self, tag: &str, lines: Vec<String>) {
        match self.0.iter_mut().find(|(t, _)| t == tag) {
            Some(slot) => slot.1 = lines,
            None => self.0.push((tag.to_string(), lines)),
        }
    }

    fn delete(&mut self, tag: &str) {
        self.0.retain(|(t, _)| t != tag);
    }

    /// `normalize`, which also takes the item type out of the record.
    fn normalize(&mut self) -> &'static str {
        let type_of = |tag: &str| self.first(tag).and_then(|v| TYPES.iter().find(|(w, _)| *w == v.to_uppercase()).map(|(_, z)| *z));
        let ty = type_of("DT").or_else(|| type_of("PT")).unwrap_or("journalArticle");
        self.delete("PT");
        self.delete("DT");
        if self.has("AF") {
            self.delete("AU");
        }
        if self.has("PS") {
            self.delete("BP");
            self.delete("EP");
        } else if let Some(begin) = self.first("BP") {
            let end = self.first("EP").map_or_default(|e| format!("-{e}"));
            self.set("PS", vec![format!("{begin}{end}")]);
            self.delete("BP");
            self.delete("EP");
        }
        // An article number only when there are no pages.
        if self.has("AR") && (self.has("PS") || self.has("BP")) {
            self.delete("AR");
        }
        // PY is the year; PD the rest (`JAN 1`, `SPR`), sometimes with the year again.
        if let Some(py) = self.get("PY").cloned() {
            match (self.first("PD"), py.first()) {
                (Some(pd), Some(year)) => {
                    if !pd.contains(year.as_str()) {
                        self.set("PD", vec![format!("{pd} {year}")]);
                    }
                }
                (Some(_), None) => {}
                (None, _) => self.set("PD", py),
            }
            self.delete("PY");
        }
        // The city alone rather than the whole address.
        if let Some(city) = self.first("PI") {
            self.set("PI", vec![capitalize_title(&city, true)]);
            self.delete("PA");
        }
        let issn: Vec<String> = self.get("SN").into_iter().chain(self.get("EI")).flatten().filter(|s| !s.is_empty()).cloned().collect();
        if !issn.is_empty() {
            self.set("SN", issn);
            self.delete("EI");
        }
        ty
    }
}

/// `stringToCreator`: what's in brackets dropped; `LAST F` read as `LAST, F`.
fn creator(author: &str, kind: &str) -> crate::Creator {
    static PARENS: OnceLock<Regex> = OnceLock::new();
    let mut a = re(&PARENS, r"\(.*\)").replace_all(author, "").into_owned();
    if !a.contains(',') {
        a = a.replacen(' ', ", ", 1);
    }
    clean_author(&a, kind, true)
}

/// `selectiveTitleCase`: `capitalizeTitle`, but some names keep their own form (`IEEE`, `PLoS`).
fn title_case(s: &str, force: bool) -> String {
    const FORMS: &[(&str, &str)] = &[("IOP", "IoP"), ("PEERJ", "PeerJ"), ("PLOS", "PLoS"), ("ACM", "ACM"), ("AIP", "AIP"), ("BMC", "BMC"), ("BMJ", "BMJ"), ("CRC", "CRC"), ("IEEE", "IEEE"), ("JAMA", "JAMA"), ("MDPI", "MDPI"), ("SAGE", "SAGE"), ("USA", "USA")];
    let clean = trim_internal(s);
    let at: Vec<Option<&str>> = clean.split(' ').map(|w| FORMS.iter().find(|(word, _)| *word == w).map(|(_, form)| *form)).collect();
    let out = capitalize_title(&clean, force);
    out.split(' ').enumerate().map(|(i, w)| at.get(i).copied().flatten().unwrap_or(w)).collect::<Vec<_>>().join(" ")
}

/// `ItemMap.save`: `None` when no tag of the record was one the translator knows.
fn save(mut record: Record) -> Option<Item> {
    let source = record.0.iter().map(|(t, lines)| (t.clone(), lines.join("\n"))).collect();
    let ty = record.normalize();
    let mut item = Item::new(ty);
    item.source = source;
    let mut extra: Vec<String> = Vec::new();
    let mut missed = 0;
    for (tag, lines) in &record.0 {
        let joined = trim_internal(&lines.join(" "));
        let add = |item: &mut Item, kind: &str| item.creators.extend(lines.iter().map(|a| creator(a, kind)));
        match tag.as_str() {
            "AF" | "AU" => add(&mut item, if ty == "patent" { "inventor" } else { "author" }),
            "BE" | "ED" => add(&mut item, "editor"),
            "TR" => add(&mut item, "translator"),
            "AA" => add(&mut item, "contributor"),
            "BD" | "DE" | "ID" | "IP" | "MC" | "MQ" | "OR" => item.tags.extend(joined.split("; ").map(str::to_string)),
            "NO" => extra.push(format!("Comments, Corrections, Erratum: {joined}")),
            "NT" => extra.push(format!("Notes: {joined}")),
            "UT" => {
                if !joined.trim().is_empty() {
                    extra.push(format!("Web of Science ID: {joined}"));
                }
            }
            "SN" => item.set("ISSN", Some(lines.join(", "))),
            "SE" => item.set("seriesTitle", Some(title_case(&joined, false))),
            "SO" => item.set("publicationTitle", Some(title_case(&joined, false))),
            "TI" => item.set("title", Some(title_case(&joined, false))),
            "DI" => item.set("DOI", clean_doi(&joined)),
            t => {
                let value = if matches!(t, "AE" | "CT" | "PU") { title_case(&joined, true) } else { joined };
                match FIELDS.iter().find(|(f, _)| *f == t) {
                    Some((_, field)) => item.set(field, Some(value)),
                    None => missed += 1,
                }
            }
        }
    }
    if missed == record.0.len() {
        return None;
    }
    if !extra.is_empty() {
        item.set("extra", Some(extra.join("\n")));
    }
    Some(item)
}

/// Every record. A continuation line before any tag of its record is dropped (the translator
/// stops the whole import there); what follows a last record without `ER` is still a record.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    let mut out = Vec::new();
    let mut record = Record::default();
    let mut current: Option<String> = None;
    for line in text.split('\n') {
        let Some((head, content)) = split_line(line) else { continue };
        if head == "  " {
            if let Some(tag) = &current
                && let Some(content) = content.filter(|c| !c.is_empty())
                && let Some(slot) = record.0.iter_mut().find(|(t, _)| t == tag)
            {
                slot.1.push(content);
            }
            continue;
        }
        match head.as_str() {
            "ER" => {
                out.extend(save(std::mem::take(&mut record)).map(Ok));
                current = None;
            }
            "EF" => break,
            _ => {
                record.set(&head, content.filter(|c| !c.is_empty()).into_iter().collect());
                current = Some(head);
            }
        }
    }
    out.extend(save(record).map(Ok));
    out
}
