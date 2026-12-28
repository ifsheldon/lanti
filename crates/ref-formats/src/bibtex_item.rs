//! A BibTeX entry as an item, and an item as one BibTeX entry.
//!
//! A port of Zotero's "BibTeX" translator (`BibTeX.js`), "Copyright (C) 2019 CHNM, Simon
//! Kornblith, Richard Karnesky and Emiliano heyns". Licensed under the GNU Affero General Public
//! License, version 3 or later.
//!
//! [`crate::from_bibtex`] is its import half (`processField`, `beginRecord`). Four things differ: LaTeX is read
//! by [`crate::latex`] and names by [`crate::names`], as everywhere here; an entry type the
//! translator doesn't know is a document instead of being dropped; a `misc` with an arXiv number is
//! a preprint; and BibLaTeX's `date`, `eventdate`, `eprint` and the like are read here instead of
//! by its sister translator.
//!
//! [`write()`] is its export half, as it writes with UTF-8 output, notes (one `annote` field), no
//! files and full journal names. The citation key it makes is kept only as a placeholder: ingest
//! gives every item its own (spec 4.1).

use crate::bibtex::{Entry, Field, Part, Value, balanced, is_key, named_lines, opens_entry};
use crate::date::{Date, MONTHS_SHORT, first_day, str_to_date, str_to_iso};
use crate::html::unescape_html;
use crate::ids::clean_doi;
use crate::item::{Attachment, Creator, Item};
use crate::pattern::re;
use crate::schema::{creator_in_lower, field_in_lower, field_valid, primary_creator, specific_for_base, type_in_lower};
use crate::{Format, Reader, Source, latex, names};
use regex::Regex;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

pub const FORMAT: Format = Format { id: "bibtex", name: "BibTeX", extensions: &["bib", "bibtex"], detect, reader: Reader::Bibtex };

fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    // The first line with something on it that isn't a `%` comment; else an entry within the
    // first 200 lines (text before entries is a comment to BibTeX).
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('%'));
    if lines.next().is_some_and(opens_entry) {
        return 95;
    }
    if text.lines().take(200).any(|l| opens_entry(l.trim())) { 60 } else { 0 }
}

/// The item type an entry type is read as: `bibtex2zoteroTypeMap`, and BibLaTeX's own names.
const READ_TYPES: &[(&str, &str)] = &[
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
    // BibLaTeX's that the translator has no line for.
    ("mvreference", "book"),
    ("bookinbook", "bookSection"),
    ("suppbook", "bookSection"),
    ("suppcollection", "bookSection"),
    ("suppperiodical", "journalArticle"),
    ("review", "journalArticle"),
    ("legal", "statute"),
    ("image", "artwork"),
    ("music", "audioRecording"),
    ("website", "webpage"),
];

/// The entry type an item type is written as: `zotero2bibtexTypeMap`. The others are a `misc`.
/// The last three have types of their own in BibLaTeX, and the translator makes them a `misc` too:
/// they come back as what they were, and a BibTeX style prints a type it doesn't know as a `misc`.
const WRITE_TYPES: &[(&str, &str)] = &[
    ("book", "book"),
    ("bookSection", "incollection"),
    ("journalArticle", "article"),
    ("magazineArticle", "article"),
    ("newspaperArticle", "article"),
    ("thesis", "phdthesis"),
    ("letter", "misc"),
    ("manuscript", "unpublished"),
    ("patent", "patent"),
    ("interview", "misc"),
    ("film", "misc"),
    ("artwork", "misc"),
    ("conferencePaper", "inproceedings"),
    ("report", "techreport"),
    ("webpage", "online"),
    ("computerProgram", "software"),
    ("dataset", "dataset"),
];

/// BibTeX field → Zotero field, both ways; written in this order first.
pub const FIELDS: &[(&str, &str)] = &[
    ("address", "place"),
    ("chapter", "section"),
    ("edition", "edition"),
    ("type", "type"),
    ("series", "series"),
    ("title", "title"),
    ("volume", "volume"),
    ("copyright", "rights"),
    ("isbn", "ISBN"),
    ("issn", "ISSN"),
    ("shorttitle", "shortTitle"),
    ("url", "url"),
    ("doi", "DOI"),
    ("abstract", "abstractNote"),
    ("nationality", "country"),
    ("language", "language"),
    ("assignee", "assignee"),
    // Not in the translator's export: a program or a dataset is another one in another version.
    ("version", "versionNumber"),
];

/// BibTeX field → Zotero field, read beside [`FIELDS`].
const MORE_FIELDS: &[(&str, &str)] = &[
    ("volumes", "numberOfVolumes"),
    ("langid", "language"),
    ("booktitle", "publicationTitle"),
    ("school", "publisher"),
    ("publisher", "publisher"),
    ("issue", "issue"),
    ("journaltitle", "publicationTitle"),
    ("shortjournal", "journalAbbreviation"),
    ("eventtitle", "conferenceName"),
    ("pagetotal", "numPages"),
    ("library", "callNumber"),
    ("venue", "eventPlace"),
    ("origdate", "originalDate"),
    ("origpublisher", "originalPublisher"),
    ("origlocation", "originalPlace"),
];

/// BibLaTeX's names for the kinds of article that Zotero has types for.
const ARTICLES: &[(&str, &str)] = &[("magazine", "magazineArticle"), ("newspaper", "newspaperArticle")];

/// What Zotero has no field for, under the name its `Extra` knows it by.
const EXTRA_FIELDS: &[(&str, &str)] = &[("origtitle", "original-title"), ("eventdate", "event-date")];

/// The Zotero fields that share BibTeX's `number`: the first the item has is written.
pub const NUMBERS: [&str; 4] = ["reportNumber", "issue", "seriesNumber", "patentNumber"];

/// Fields whose capitals are protected with braces.
pub(crate) const CASE_PROTECTED: &[&str] = &["title", "type", "shorttitle", "booktitle", "series"];

/// `Extra` lines that are identifiers BibTeX has fields for, both ways.
const EXTRA_IDS: &[(&str, &str)] = &[("DOI", "doi"), ("LCCN", "lccn"), ("MR", "mrnumber"), ("Zbl", "zmnumber"), ("PMID", "pmid"), ("PMCID", "pmcid")];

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

/// A name as BibTeX has it: its suffix (`Jr.`) before the first name, an `and` in it no end of the name.
pub fn person(c: &Creator) -> String {
    let last = c.last.clone().unwrap_or_default();
    let s = match c.first.as_deref().filter(|f| !f.is_empty()) {
        Some(first) => {
            static SPLIT: OnceLock<Regex> = OnceLock::new();
            let mut parts: Vec<&str> = re(&SPLIT, r"\s*,!?\s*").split(first).collect();
            parts.rotate_left(1);
            format!("{last}, {}", parts.join(", "))
        }
        None => last,
    };
    let s = latex::escape(&s);
    if c.first.is_none() {
        return format!("{{{s}}}");
    }
    static AND: OnceLock<Regex> = OnceLock::new();
    re(&AND, r"(?i) (and) ").replace_all(&s, " {$1} ").into_owned()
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

/// The Zotero item type of the BibTeX or BibLaTeX entry type `kind` (lower case, as
/// [`Entry::kind`] has it).
pub fn zotero_type(kind: &str) -> Option<&'static str> {
    READ_TYPES.iter().find(|(b, _)| *b == kind).map(|(_, z)| *z)
}

/// The Zotero item type of the work `e` is: its entry type's, unless that says little (`misc`,
/// `article`) and `entrysubtype` says it. One that is neither BibTeX's nor BibLaTeX's may be
/// Zotero's name (`@preprint`); what is on arXiv and says no more is a preprint.
pub fn type_of(e: &Entry) -> &'static str {
    let says = |name: &str| e.get(name).map_or_default(|v| latex::clean(&v.latex()));
    let own = zotero_type(&e.kind).or_else(|| type_in_lower(&e.kind));
    let of_sub = match own {
        Some("journalArticle") => {
            let sub = says("entrysubtype");
            ARTICLES.iter().find(|(b, _)| b.eq_ignore_ascii_case(&sub)).map(|(_, z)| *z)
        }
        Some(_) => None,
        None => type_in_lower(&says("entrysubtype")),
    };
    let arxiv = || ["archiveprefix", "eprinttype", "publisher"].iter().any(|f| says(f).eq_ignore_ascii_case("arxiv"));
    of_sub.or(own).unwrap_or_else(|| if arxiv() { "preprint" } else { "document" })
}

/// How a work of the Zotero type `ty` is written: its entry type, and the `entrysubtype` that says
/// what it is where the entry type doesn't.
pub fn entry_type(ty: &str) -> (&'static str, Option<String>) {
    let kind = WRITE_TYPES.iter().find(|(z, _)| *z == ty).map_or("misc", |(_, b)| b);
    let sub = match kind {
        "article" => ARTICLES.iter().find(|(_, z)| *z == ty).map(|(b, _)| (*b).to_string()),
        "misc" if ty != "document" => Some(ty.to_lowercase()),
        _ => None,
    };
    (kind, sub)
}

/// A note's text, its lines that name a field (`Original Date: 1920`) lines still.
fn note_lines(tex: &str, text: impl Fn(&str) -> String) -> String {
    named_lines(tex).iter().map(|l| text(l)).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// The entry as an item; the macros its file defines are written out already.
pub(crate) fn read(e: &Entry) -> Item {
    read_as(e, |_, tex| latex::clean(&markup(tex)))
}

/// [`read`], each field's LaTeX made text by `rich`.
pub(crate) fn read_as(e: &Entry, rich: impl Fn(&str, &str) -> String) -> Item {
    let field = |name: &str| e.get(name).map(|v| v.latex().into_owned());
    let text = |name: &str| field(name).map(|t| latex::clean(&t)).filter(|t| !t.is_empty());
    let ty = type_of(e);
    let mut item = Item::new(ty);
    match e.kind.as_str() {
        "mastersthesis" => item.set("type", Some("Master's Thesis")),
        "phdthesis" => item.set("type", Some("PhD Thesis")),
        _ => {}
    }
    if !e.key.is_empty() {
        item.set("citationKey", Some(e.key.as_str()));
    }
    let (mut publisher, mut place, mut words) = (None, None, None);
    for f in &e.fields {
        let raw = f.value.latex().into_owned();
        let value = rich(&f.name, &raw);
        if value.is_empty() {
            continue;
        }
        item.source.push((f.name.clone(), value.clone()));
        // An address or a DOI isn't prose: `~` and `--` in it are themselves.
        if f.name != "url"
            && let Some((_, z)) = FIELDS.iter().chain(MORE_FIELDS).find(|(b, _)| *b == f.name)
        {
            let doi = || {
                let it = latex::plain(&raw);
                clean_doi(&it).unwrap_or(it)
            };
            if *z == "DOI" && !field_valid("DOI", ty) {
                item.add_extra_named("DOI", &doi());
            } else if *z == "DOI" {
                item.set("DOI", Some(doi()));
            } else {
                item.set(z, Some(value));
            }
            continue;
        }
        match f.name.as_str() {
            "url" => item.set("url", Some(latex::plain(&raw))),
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
                let kind = if kind == "author" { primary_creator(ty) } else { kind };
                creators(&mut item, &raw, kind);
            }
            "collaborator" => creators(&mut item, &raw, "contributor"),
            "bookauthor" => creators(&mut item, &raw, "bookAuthor"),
            "institution" | "organization" => publisher = Some(value),
            "location" => place = Some(value),
            "number" => {
                // A paper's is its proceedings' in their series.
                let of = match ty {
                    "book" | "bookSection" => "seriesNumber",
                    "conferencePaper" if e.get("series").is_some() && e.get("seriesnumber").is_none() => "seriesNumber",
                    _ if field_valid("issue", ty) => "issue",
                    _ => specific_for_base(ty, "number").into_iter().chain(["number", "seriesNumber"]).find(|f| field_valid(f, ty) && e.get(&f.to_lowercase()).is_none_or(|_| *f == "number")).unwrap_or("issue"),
                };
                item.set(of, Some(value));
            }
            // Read together, after the loop.
            "year" | "month" | "day" => {}
            // `~` (about then) and `--` are the date's own, not LaTeX's.
            "date" | "datetext" => {
                let v = if raw.contains(['\\', '{']) { value } else { raw.trim().to_string() };
                if f.name == "date" {
                    item.set("date", Some(v));
                } else {
                    words = Some(v);
                }
            }
            "pages" => {
                // `--` was cleaned to an en dash.
                let of = if matches!(ty, "book" | "thesis" | "manuscript") { "numPages" } else { "pages" };
                item.set(of, Some(value.replace('–', "-")));
            }
            "note" | "addendum" | "howpublished" if ["http://", "https://"].iter().any(|p| value.starts_with(p)) && !item.has("url") => item.set("url", Some(value)),
            "howpublished" => item.add_extra_named("Published", &value),
            // `extra` is what the export writes `note` from, so it goes back there. The
            // translator makes it a note of the item's, which CSL JSON has no place for.
            "note" | "addendum" => item.add_extra(&note_lines(&raw, |line| rich(&f.name, line))),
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
                        item.add_extra_named(label, &value);
                    }
                }
            }
            name => {
                if let Some((label, _)) = EXTRA_IDS.iter().find(|(_, b)| *b == name) {
                    if field_valid(label, ty) {
                        item.set(label, Some(value));
                    } else {
                        item.add_extra_named(label, &value);
                    }
                } else if let Some((_, label)) = EXTRA_FIELDS.iter().find(|(b, _)| *b == name) {
                    item.add_extra_named(label, &value);
                } else if let Some(role) = creator_in_lower(name, ty) {
                    creators(&mut item, &raw, role);
                } else if let Some(own) = field_in_lower(name, ty).filter(|f| !item.has(f)) {
                    item.set(own, Some(value));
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
        // Before the common era.
        let year = year.strip_prefix('-').map_or_else(|| year.clone(), |y| format!("-{y:0>4}"));
        // `month` is a macro (`jun`), a number or a name; `1~jan` has the day in it.
        let day = text("day").map_or_default(|d| format!(" {d}"));
        let whole = text("month").map(|m| if m.bytes().all(|b| b.is_ascii_digit()) { format!("{year}-{m}{}", day.replace(' ', "-")) } else { format!("{m}{day} {year}") });
        // A year that isn't one (`in press`) is kept as it is. One before the common era has a sign.
        let bce = if year.starts_with('-') { "-" } else { "" };
        item.set("date", Some(whole.and_then(|w| str_to_iso(w.replace(" -", " ").trim_start_matches('-'))).map_or(year, |d| format!("{bce}{d}"))));
    }
    // What the date said before it was taken apart (`Spring 2020`), unless the year, the month or the day was
    // changed since, or added. As it is read now or as it was read once.
    let agree = |a: &Date, b: &Date| {
        let year = |d: &Date| d.year.as_ref().map(|y| y.trim_start_matches(['-', '0']).to_string());
        year(a) == year(b) && (a.month, a.day) == (b.month, b.day)
    };
    if let Some(w) = words
        && item.get("date").map(first_day).is_none_or(|d| agree(&d, &first_day(&w)) || agree(&d, &str_to_date(&w)))
    {
        item.set("date", Some(w));
    }
    item
}

/// Braces around words with capitals, except a first word whose only capital is its first
/// letter: `(.)\b([\p{L}\d]*\p{Lu}[\p{L}\d]*)|^([\p{L}\d]+\p{Lu}[\p{L}\d]*)` → `$1{$2$3}`, with
/// JavaScript's ASCII-only `\b`.
fn protect_caps(s: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(.)(?-u:\b)([\p{L}\d]*\p{Lu}[\p{L}\d]*)|^([\p{L}\d]+\p{Lu}[\p{L}\d]*)").replace_all(s, "$1{$2$3}").into_owned()
}

/// `mapHTMLmarkup`: Zotero's rich-text tags (already escaped to `{\textless}i{\textgreater}`)
/// as LaTeX.
fn map_html(s: &str) -> String {
    static I: OnceLock<Regex> = OnceLock::new();
    static B: OnceLock<Regex> = OnceLock::new();
    static SUP: OnceLock<Regex> = OnceLock::new();
    static SUB: OnceLock<Regex> = OnceLock::new();
    static SC1: OnceLock<Regex> = OnceLock::new();
    static SC2: OnceLock<Regex> = OnceLock::new();
    let s = re(&I, r"\{\\textless\}i\{\\textgreater\}(.+?)\{\\textless\}/i\{\\textgreater\}").replace_all(s, "\\textit{$1}");
    let s = re(&B, r"\{\\textless\}b\{\\textgreater\}(.+?)\{\\textless\}/b\{\\textgreater\}").replace_all(&s, "\\textbf{$1}");
    let s = re(&SUP, r"\{\\textless\}sup\{\\textgreater\}(.+?)\{\\textless\}/sup\{\\textgreater\}").replace_all(&s, "$$^{\\textrm{$1}}$$");
    let s = re(&SUB, r"\{\\textless\}sub\{\\textgreater\}(.+?)\{\\textless\}/sub\{\\textgreater\}").replace_all(&s, "$$_{\\textrm{$1}}$$");
    let s = re(&SC1, r#"\{\\textless\}span\sstyle="small-caps"\{\\textgreater\}(.+?)\{\\textless\}/span\{\\textgreater\}"#).replace_all(&s, "\\textsc{$1}");
    re(&SC2, r"\{\\textless\}sc\{\\textgreater\}(.+?)\{\\textless\}/sc\{\\textgreater\}").replace_all(&s, "\\textsc{$1}").into_owned()
}

/// How a field's value is written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    /// LaTeX's special characters escaped, capitals protected where that applies.
    Text,
    /// LaTeX already, or an identifier: as it is.
    Raw,
}

/// `writeField`: the value escaped (not a URL or DOI), capitals protected where that applies,
/// rich text mapped. False when it can't be the field's value as it is: an identifier whose
/// braces don't pair would end the field early and start others (`x}, eprint = {…`). A URL's are
/// percent-encoded instead (they aren't valid in one raw).
fn field(e: &mut Entry, name: &str, value: &str, how: How) -> bool {
    if value.is_empty() {
        return true;
    }
    let verbatim = matches!(name, "url" | "doi" | "file" | "lccn");
    let mut v = value.to_string();
    if name == "url" {
        v = latex::escape_url(&v);
    } else if how == How::Text && !verbatim {
        v = latex::escape(&v);
        if CASE_PROTECTED.contains(&name) {
            v = protect_caps(&v);
        }
    }
    if !matches!(name, "url" | "doi" | "file") {
        v = map_html(&v);
    }
    if !balanced(&v) {
        return false;
    }
    e.set(name, v);
    true
}

/// Whether two values name the same record of `name`'s: a DOI with or without its address, in
/// any case; any other as written.
fn same_id(name: &str, a: &str, b: &str) -> bool {
    let plain = |s: &str| if name == "doi" { clean_doi(s) } else { None }.unwrap_or_else(|| s.trim().to_string());
    plain(a).eq_ignore_ascii_case(&plain(b))
}

/// `parseExtraFields`: each line, and its `Field: value` split when it has one.
fn extra_lines(extra: &str) -> Vec<(String, Option<(String, String)>)> {
    extra
        .split(['\r', '\n'])
        .filter(|l| !l.is_empty())
        .map(|raw| {
            let line = raw.trim();
            let kv = line.split_once(':').filter(|(k, _)| k.chars().count() > 1).map(|(k, v)| (k.trim().to_string(), v.trim().to_string()));
            (raw.to_string(), kv)
        })
        .collect()
}

/// The translator's citation key: the item's own (`citationKey`), else `%a_%t_%y`: first
/// creator's last name, first title word that isn't an article or a small preposition, year;
/// folded to ASCII.
fn cite_key(item: &Item) -> String {
    // `buildCiteKey`: the item's own key first. One BibTeX couldn't parse back as a key (a
    // space, a comma, a brace) is made as if there were none.
    if let Some(k) = item.get("citationKey").filter(|k| is_key(k)) {
        return k.to_string();
    }
    static BANNED: OnceLock<Regex> = OnceLock::new();
    let banned = re(&BANNED, r#"(?-u:\b)(a|an|the|some|from|on|in|to|of|do|with|der|die|das|ein|eine|einer|eines|einem|einen|un|une|la|le|l'|les|el|las|los|al|uno|una|unos|unas|de|des|del|d')(\s+|(?-u:\b))|(</?(i|b|sup|sub|sc|span style="small-caps"|span)>)"#);
    let a = item.creators.first().and_then(|c| c.last.clone()).filter(|l| !l.is_empty()).map_or_else(|| "noauthor".to_string(), |l| l.to_lowercase().replace(' ', "_").replace(',', ""));
    let t = item.legacy("title").map_or_else(|| "notitle".to_string(), |t| banned.replace_all(&t.to_lowercase(), "").split_whitespace().next().unwrap_or_default().to_string());
    let y = item.legacy("date").and_then(|d| str_to_date(d).year).filter(|y| y.starts_with(|c: char| c.is_ascii_digit())).unwrap_or_else(|| "nodate".into());
    let key = format!("{a}_{t}_{y}").to_lowercase();
    let folded: String = key.nfd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect();
    folded.chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "!$&*+-./:;<>?[]^_`|".contains(*c)).collect()
}

/// Take out of an item what its entry ([`write()`]) has in the fields `gone` picks, and in no other.
pub fn take_out(item: &mut Item, gone: impl Fn(&str) -> bool) {
    let fields: Vec<(String, String)> = item.fields().map(|(name, value)| (name.to_string(), value.to_string())).collect();
    for (name, value) in fields {
        let mut alone = Item::new(&item.item_type);
        alone.set(&name, Some(value));
        let made = write(&alone).fields;
        // The day a page was looked at isn't among what is written.
        if if made.is_empty() { name == "accessDate" && gone("urldate") } else { made.iter().all(|f| gone(&f.name)) } {
            item.set(&name, None::<String>);
        }
    }
    if gone("month")
        && let Some(year) = item.get("date").and_then(|d| first_day(d).year)
    {
        item.set("date", Some(year));
    }
    for (field, list) in [("keywords", &mut item.tags), ("annote", &mut item.notes)] {
        if gone(field) {
            list.clear();
        }
    }
    if gone("file") {
        item.attachments.clear();
    }
}

/// The item's entry. A field is there once, whatever the item says twice: a second value for an
/// identifier (a DOI of its own and another in `extra`) stays a line of `note`.
pub fn write(item: &Item) -> Entry {
    let (ty, sub) = entry_type(&item.item_type);
    let mut ty = ty.to_string();
    let mut thesis_type_cleared = false;
    if ty == "phdthesis" {
        static T: OnceLock<Regex> = OnceLock::new();
        let t = item.legacy("type").map(|t| re(&T, r"[\s.]+|thesis|unpublished").replace_all(&t.to_lowercase(), "").into_owned());
        if t.is_some_and(|t| ["master", "masters", "master's", "ms", "msc", "ma"].contains(&t.as_str())) {
            ty = "mastersthesis".into();
            thesis_type_cleared = true;
        }
    }
    let mut out = Entry::new(&ty, &cite_key(item));
    if let Some(sub) = sub.as_deref().filter(|_| out.kind == "article") {
        field(&mut out, "entrysubtype", sub, How::Raw);
    }
    for (bib, zotero) in FIELDS {
        if *zotero == "type" && thesis_type_cleared {
            continue;
        }
        if let Some(v) = item.legacy(zotero) {
            field(&mut out, bib, v, How::Text);
        }
    }
    for (bib, zotero) in [("pmid", "PMID"), ("pmcid", "PMCID")] {
        if let Some(v) = item.legacy(zotero) {
            field(&mut out, bib, v, How::Raw);
        }
    }
    if let Some(n) = NUMBERS.iter().find_map(|f| item.get(f)) {
        field(&mut out, "number", n, How::Text);
    }
    if let Some(p) = item.legacy("publicationTitle") {
        let name = if matches!(item.item_type.as_str(), "bookSection" | "conferencePaper") { "booktitle" } else { "journal" };
        field(&mut out, name, p, How::Text);
    }
    if let Some(p) = item.legacy("publisher") {
        let name = match item.item_type.as_str() {
            "thesis" => "school",
            "report" => "institution",
            _ => "publisher",
        };
        field(&mut out, name, p, How::Text);
    }
    if !item.creators.is_empty() {
        let primary = primary_creator(&item.item_type);
        let (mut author, mut editor, mut translator, mut collaborator) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for c in &item.creators {
            let s = person(c);
            match c.kind.as_str() {
                "editor" | "seriesEditor" => editor.push(s),
                "translator" => translator.push(s),
                k if k == primary => author.push(s),
                _ => collaborator.push(s),
            }
        }
        for (name, list) in [("author", author), ("editor", editor), ("translator", translator), ("collaborator", collaborator)] {
            if !list.is_empty() {
                field(&mut out, name, &list.join(" and "), How::Raw);
            }
        }
    }
    // A patent's is its `issueDate`, a case's its `dateDecided`.
    if let Some(d) = item.legacy("date") {
        let date = first_day(d);
        match date.year {
            Some(y) => {
                let y = y.strip_prefix('-').map_or_else(|| y.clone(), |y| format!("-{}", y.trim_start_matches('0')));
                if let Some(m) = date.month {
                    out.fields.push(Field { name: "month".into(), value: Value { parts: vec![Part::Macro(MONTHS_SHORT[m as usize % 12].into())] } });
                }
                field(&mut out, "year", &y, How::Text);
            }
            // `in press`, `n.d.`: what is said in the year's place (the translator leaves it out).
            // Digits there would be read as a year, and `19` (of `[19--?]`) isn't one.
            None if d.contains(char::is_alphabetic) => {
                field(&mut out, "year", d, How::Text);
            }
            None => {}
        }
    }
    if let Some(extra) = item.get("extra") {
        let mut rest = Vec::new();
        for (raw, kv) in extra_lines(extra) {
            let id = kv.as_ref().and_then(|(k, v)| EXTRA_IDS.iter().find(|(z, _)| z == k).map(|(_, b)| (*b, v.as_str()))).filter(|(_, v)| !v.is_empty());
            let kept = id.is_some_and(|(bib, v)| match out.get(bib) {
                Some(have) => same_id(bib, &have.latex(), v),
                None => field(&mut out, bib, v, How::Raw),
            });
            if !kept {
                rest.push(raw);
            }
        }
        field(&mut out, "note", &rest.join("\n"), How::Text);
    }
    if !item.tags.is_empty() {
        field(&mut out, "keywords", &item.tags.join(", "), How::Text);
    }
    // The translator writes an `annote` field for each note (its "Export Notes" option); a
    // BibTeX entry can't hold a field twice (`ref.bib` refuses it), so they are one field, a
    // blank line between notes. The lookups never make notes: their entries are unchanged.
    if !item.notes.is_empty() {
        let notes: Vec<String> = item.notes.iter().map(|n| unescape_html(n)).filter(|n| !n.is_empty()).collect();
        field(&mut out, "annote", &notes.join("\n\n"), How::Text);
    }
    if let Some(p) = item.legacy("pages") {
        static DASH: OnceLock<Regex> = OnceLock::new();
        field(&mut out, "pages", &re(&DASH, r"[-\u{2012}-\u{2015}\u{2053}]+").replace_all(p, "--"), How::Text);
    }
    // Not in the translator's export: what a `misc` is, unless the entry says it already (a paper
    // on arXiv).
    if let Some(sub) = sub.filter(|_| type_of(&out) != item.item_type) {
        field(&mut out, "entrysubtype", &sub, How::Raw);
    }
    out
}
