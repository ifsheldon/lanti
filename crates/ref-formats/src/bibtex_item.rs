//! A BibTeX entry as an item, for writing it in another format.
//!
//! A port of the import half of Zotero's "BibTeX" translator (`BibTeX.js`: `processField`,
//! `beginRecord`), "Copyright (C) 2019 CHNM, Simon Kornblith, Richard Karnesky and Emiliano
//! heyns". Licensed under the GNU Affero General Public License, version 3 or later. Four things
//! differ: LaTeX is read by [`crate::latex`] and names by [`crate::names`], as everywhere here;
//! an entry type the translator doesn't know is a document instead of being dropped; a `misc`
//! with an arXiv number is a preprint; and BibLaTeX's `date`, `eventdate`, `eprint` and the like
//! are read here instead of by its sister translator.

use crate::bibtex::{Entry, Part, Value};
use crate::item::{Attachment, Creator, Item, clean_doi, field_valid, str_to_iso};
use crate::pattern::re;
use crate::{latex, names};
use regex::Regex;
use std::sync::OnceLock;

/// `bibtex2zoteroTypeMap`, and BibLaTeX's own names.
const TYPES: &[(&str, &str)] = &[
    ("book", "book"),
    ("inbook", "bookSection"),
    ("incollection", "bookSection"),
    ("article", "journalArticle"),
    ("patent", "patent"),
    ("phdthesis", "thesis"),
    ("unpublished", "manuscript"),
    ("inproceedings", "conferencePaper"),
    ("conference", "conferencePaper"),
    ("techreport", "report"),
    ("booklet", "book"),
    ("manual", "book"),
    ("mastersthesis", "thesis"),
    ("proceedings", "book"),
    ("online", "webpage"),
    ("electronic", "webpage"),
    ("www", "webpage"),
    ("thesis", "thesis"),
    ("letter", "letter"),
    ("movie", "film"),
    ("artwork", "artwork"),
    ("report", "report"),
    ("legislation", "bill"),
    ("jurisdiction", "case"),
    ("audio", "audioRecording"),
    ("video", "videoRecording"),
    ("software", "computerProgram"),
    ("dataset", "dataset"),
    ("inreference", "encyclopediaArticle"),
    ("reference", "book"),
    ("collection", "book"),
    ("mvbook", "book"),
    ("mvcollection", "book"),
    ("mvproceedings", "book"),
];

/// `fieldMap` and `inputFieldMap`: BibTeX field → Zotero field.
const FIELDS: &[(&str, &str)] = &[
    ("address", "place"),
    ("chapter", "section"),
    ("edition", "edition"),
    ("type", "type"),
    ("series", "series"),
    ("title", "title"),
    ("volume", "volume"),
    ("volumes", "numberOfVolumes"),
    ("copyright", "rights"),
    ("isbn", "ISBN"),
    ("issn", "ISSN"),
    ("shorttitle", "shortTitle"),
    ("doi", "DOI"),
    ("abstract", "abstractNote"),
    ("nationality", "country"),
    ("language", "language"),
    ("langid", "language"),
    ("assignee", "assignee"),
    ("booktitle", "publicationTitle"),
    ("school", "publisher"),
    ("publisher", "publisher"),
    ("issue", "issue"),
    ("journaltitle", "publicationTitle"),
    ("shortjournal", "journalAbbreviation"),
    ("eventtitle", "conferenceName"),
    ("pagetotal", "numPages"),
    ("version", "versionNumber"),
    ("library", "callNumber"),
];

/// `extraIdentifiers`: fields that become a line of `extra`.
const EXTRA_IDS: &[(&str, &str)] = &[("lccn", "LCCN"), ("mrnumber", "MR"), ("zmnumber", "Zbl"), ("pmid", "PMID"), ("pmcid", "PMCID")];

/// `eprintIds`: whose number an `eprint` is.
const EPRINTS: &[(&str, &str)] = &[("arxiv", "arXiv"), ("jstor", "JSTOR"), ("pubmed", "PMID"), ("hdl", "HDL"), ("googlebooks", "GoogleBooksID")];

/// `mapTeXmarkup`: the markup Zotero keeps in a title, as its tags.
fn markup(tex: &str) -> String {
    if !tex.contains(['\\', '$']) {
        return tex.to_string();
    }
    static I: OnceLock<Regex> = OnceLock::new();
    static B: OnceLock<Regex> = OnceLock::new();
    static SC: OnceLock<Regex> = OnceLock::new();
    static SUP: OnceLock<Regex> = OnceLock::new();
    static SUB: OnceLock<Regex> = OnceLock::new();
    let s = re(&I, r"\\(?:textit|emph)\{([^{}]+)\}").replace_all(tex, "<i>$1</i>");
    let s = re(&B, r"\\textbf\{([^{}]+)\}").replace_all(&s, "<b>$1</b>");
    let s = re(&SC, r"\\textsc\{([^{}]+)\}").replace_all(&s, "<span style=\"font-variant:small-caps;\">$1</span>");
    let s = re(&SUP, r"\$([^{}$]*)\^\{(?:\\textrm\{)?([^{}$]+)\}?\}\$").replace_all(&s, "$1<sup>$2</sup>");
    re(&SUB, r"\$([^{}$]*)_\{(?:\\textrm\{)?([^{}$]+)\}?\}\$").replace_all(&s, "$1<sub>$2</sub>").into_owned()
}

/// A value's text, each macro the file defines written out.
pub fn expand(v: &Value, strings: &[(String, Value)]) -> String {
    v.parts
        .iter()
        .map(|p| match p {
            Part::Macro(m) => strings.iter().find(|(n, _)| n.eq_ignore_ascii_case(m)).map_or_else(|| m.clone(), |(_, v)| v.latex().into_owned()),
            Part::Braced(t) | Part::Quoted(t) | Part::Number(t) => t.clone(),
        })
        .collect()
}

fn creators(item: &mut Item, tex: &str, kind: &str) {
    for p in names::parse(tex) {
        let last = if p.von.is_empty() { p.family } else { format!("{} {}", p.von, p.family) };
        item.creators.push(if p.given.is_empty() && p.suffix.is_empty() {
            Creator::institution(Some(last), kind)
        } else {
            let first = if p.suffix.is_empty() { p.given } else { format!("{}, {}", p.given, p.suffix) };
            Creator::person(Some(first), Some(last), kind)
        });
    }
}

/// The attachments of a `file` field: `description:path:type`, `;` between several (JabRef,
/// Mendeley, Zotero), with `\` before a `:` or `;` that is part of a path; or a path alone.
fn files(item: &mut Item, raw: &str) {
    let mut records: Vec<Vec<String>> = vec![vec![String::new()]];
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        let Some(record) = records.last_mut() else { return };
        match c {
            '\\' if matches!(chars.peek(), Some(':' | ';' | '\\' | '$' | '{' | '}' | '_' | '&' | '%' | '#')) => {
                if let (Some(part), Some(c)) = (record.last_mut(), chars.next()) {
                    part.push(c);
                }
            }
            ':' => record.push(String::new()),
            ';' => records.push(vec![String::new()]),
            c => {
                if let Some(part) = record.last_mut() {
                    part.push(c);
                }
            }
        }
    }
    for r in records {
        let (title, path, mime) = match r.as_slice() {
            [title, path @ .., mime] if !path.is_empty() => (title.trim().to_string(), path.join(":"), mime.trim().to_string()),
            all => (String::new(), all.join(":"), String::new()),
        };
        let path = path.trim().to_string();
        if path.is_empty() {
            continue;
        }
        let pdf = mime.to_lowercase().contains("pdf") || path.to_lowercase().ends_with(".pdf");
        let mime_type = if pdf { Some("application/pdf".to_string()) } else { Some(mime).filter(|m| m.contains('/')) };
        item.attachments.push(Attachment { title, path, mime_type });
    }
}

/// Add `line` to the item's `extra`.
fn extra(item: &mut Item, line: &str) {
    let joined = item.get("extra").map_or_else(|| line.to_string(), |e| format!("{e}\n{line}"));
    item.set("extra", Some(joined));
}

/// The entry as an item; `strings` are the file's macros.
pub fn from_entry(e: &Entry, strings: &[(String, Value)]) -> Item {
    let field = |name: &str| e.get(name).map(|v| expand(v, strings));
    let text = |name: &str| field(name).map(|t| latex::clean(&t)).filter(|t| !t.is_empty());
    let arxiv = ["archiveprefix", "eprinttype"].iter().any(|f| text(f).is_some_and(|t| t.eq_ignore_ascii_case("arxiv")));
    let ty = TYPES.iter().find(|(b, _)| *b == e.kind).map_or(if arxiv { "preprint" } else { "document" }, |(_, z)| z);
    let mut item = Item::new(ty);
    match e.kind.as_str() {
        "mastersthesis" => item.set("type", Some("Master's Thesis")),
        "phdthesis" => item.set("type", Some("PhD Thesis")),
        _ => {}
    }
    if !e.key.is_empty() {
        item.set("citationKey", Some(e.key.as_str()));
    }
    let (mut publisher, mut place) = (None, None);
    for f in &e.fields {
        let raw = expand(&f.value, strings);
        let value = latex::clean(&markup(&raw));
        if value.is_empty() {
            continue;
        }
        item.source.push((f.name.clone(), value.clone()));
        if let Some((_, z)) = FIELDS.iter().find(|(b, _)| *b == f.name) {
            if *z == "DOI" && !field_valid("DOI", ty) {
                extra(&mut item, &format!("DOI: {}", clean_doi(&raw).unwrap_or(value)));
            } else if *z == "DOI" {
                item.set("DOI", Some(clean_doi(&raw).unwrap_or(value)));
            } else {
                item.set(z, Some(value));
            }
            continue;
        }
        match f.name.as_str() {
            "url" => item.set("url", Some(raw.trim())),
            "subtitle" | "booksubtitle" => {
                let of = if f.name == "subtitle" { "title" } else { "publicationTitle" };
                let main = item.get(of).unwrap_or_default().trim().to_string();
                let sep = match main.chars().last() {
                    None => "",
                    Some('-' | '–' | '—' | ':' | '!' | '?' | '.' | ';') => " ",
                    Some(_) => ": ",
                };
                item.set(of, Some(format!("{main}{sep}{value}")));
            }
            "journal" if item.has("publicationTitle") => item.set("journalAbbreviation", Some(value)),
            "journal" => item.set("publicationTitle", Some(value)),
            "fjournal" => {
                let short = item.get("publicationTitle").map(str::to_string);
                item.set("journalAbbreviation", short);
                item.set("publicationTitle", Some(value));
            }
            kind @ ("author" | "editor" | "translator") => {
                let kind = if kind == "author" { crate::item::primary_creator(ty) } else { kind };
                creators(&mut item, &raw, kind);
            }
            "collaborator" => creators(&mut item, &raw, "contributor"),
            "bookauthor" => creators(&mut item, &raw, "bookAuthor"),
            "institution" | "organization" => publisher = Some(value),
            "location" => place = Some(value),
            "number" => {
                let of = match ty {
                    "report" => "reportNumber",
                    "book" | "bookSection" => "seriesNumber",
                    "patent" => "patentNumber",
                    _ => "issue",
                };
                item.set(of, Some(value));
            }
            // Read together, after the loop.
            "year" | "month" | "day" => {}
            "date" => item.set("date", Some(value)),
            "pages" => {
                // `--` was cleaned to an en dash.
                let of = if matches!(ty, "book" | "thesis" | "manuscript") { "numPages" } else { "pages" };
                item.set(of, Some(value.replace('–', "-")));
            }
            "note" | "addendum" | "howpublished" if ["http://", "https://"].iter().any(|p| value.starts_with(p)) && !item.has("url") => item.set("url", Some(value)),
            "howpublished" => extra(&mut item, &format!("Published: {value}")),
            // `extra` is what the export writes `note` from, so it goes back there. The
            // translator makes it a note of the item's, which CSL JSON has no place for.
            "note" | "addendum" => extra(&mut item, &value),
            "lastchecked" | "urldate" => item.set("accessDate", Some(value)),
            "keywords" | "keyword" => item.tags = value.split([',', ';']).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect(),
            "comment" | "annote" | "annotation" | "review" | "notes" => item.notes.push(value),
            "pdf" | "path" => item.attachments.push(Attachment { title: String::new(), path: raw.trim().to_string(), mime_type: Some("application/pdf".into()) }),
            "file" => files(&mut item, &raw),
            "eprint" => {
                let whose = text("eprinttype").or_else(|| text("archiveprefix"));
                if let Some((_, label)) = whose.and_then(|w| EPRINTS.iter().find(|(n, _)| w.eq_ignore_ascii_case(n))) {
                    if *label == "arXiv" && ty == "preprint" {
                        item.set("archiveID", Some(format!("arXiv:{value}")));
                        item.set("repository", Some("arXiv"));
                    } else {
                        extra(&mut item, &format!("{label}: {value}"));
                    }
                }
            }
            name => {
                if let Some((_, label)) = EXTRA_IDS.iter().find(|(b, _)| *b == name) {
                    extra(&mut item, &format!("{label}: {value}"));
                }
            }
        }
    }
    if let Some(p) = place
        && !item.has("place")
    {
        item.set("place", Some(p));
    }
    if let Some(p) = publisher
        && !item.has("publisher")
    {
        item.set("publisher", Some(p));
    }
    if !item.has("date")
        && let Some(year) = text("year")
    {
        // `month` is a macro (`jun`), a number or a name; `1~jan` has the day in it.
        let day = text("day").map_or_default(|d| format!(" {d}"));
        let whole = text("month").map(|m| if m.bytes().all(|b| b.is_ascii_digit()) { format!("{year}-{m}{}", day.replace(' ', "-")) } else { format!("{m}{day} {year}") });
        // A year that isn't one (`in press`) is kept as it is.
        item.set("date", Some(whole.and_then(|w| str_to_iso(&w)).unwrap_or(year)));
    }
    item
}
