//! OpenURL ContextObjects in XML (`<ctx:context-objects xmlns:ctx="info:ofi/fmt:xml:xsd:ctx">`,
//! Z39.88-2004): what link resolvers, citation parsers (FreeCite) and some library services
//! export.
//!
//! A port of Zotero's "XML ContextObject" import translator (`XML ContextObject.js`),
//! Copyright © 2010 Avram Lyon, 2013 Sebastian Karcher, and of `parseContextObject` from
//! Zotero's OpenURL utilities (`openurl.js`), Copyright © 2009 Center for History and New
//! Media, George Mason University. Licensed under the GNU Affero General Public License,
//! version 3 or later. The translator turns each object into a COinS key/value string and reads
//! that back; here the pairs go across directly, with the one change the round trip makes to a
//! value kept (a `+` reads as a space).

use crate::item::{Creator, Item};
use crate::names::clean_author;
use crate::schema::item_type;
use crate::xml::{self, N, Ns};
use crate::{Format, Reader, Source};

pub const FORMAT: Format = Format { id: "context-object", name: "OpenURL ContextObject XML", extensions: &["xml"], detect, reader: Reader::Xml { record: &["context-object"], read } };

const CTX: Ns = Ns("info:ofi/fmt:xml:xsd:ctx");

/// `detectImport`: ContextObject's namespace on one of the first 100 lines; the root
/// `context-objects` or `context-object` in it is the signature.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    if xml::root(text).is_some_and(|r| r.namespace == Some(CTX.0) && matches!(r.name, "context-objects" | "context-object")) {
        return 95;
    }
    if text.split('\n').take(100).any(|l| l.contains(CTX.0)) { 80 } else { 0 }
}

/// `mapXMLtoKEV`: XML metadata formats to the key/value ones.
const FORMATS: &[(&str, &str)] = &[
    ("info:ofi/fmt:xml:xsd:book", "info:ofi/fmt:kev:mtx:book"),
    ("info:ofi/fmt:xml:xsd:oai_dc", "info:ofi/fmt:kev:mtx:dc"),
    ("info:ofi/fmt:xml:xsd:dissertation", "info:ofi/fmt:kev:mtx:dissertation"),
    ("info:ofi/fmt:xml:xsd:journal", "info:ofi/fmt:kev:mtx:journal"),
    ("info:ofi/fmt:xml:xsd:patent", "info:ofi/fmt:kev:mtx:patent"),
    ("info:ofi/fmt:xml:xsd:sch_svc", "info:ofi/fmt:kev:mtx:sch_svc"),
];

/// `contextObjectXMLToCOinS` for one object: its key/value pairs, the metadata's elements by
/// their qualified names with the colon a dot (`rft:atitle` → `rft.atitle`).
fn pairs(object: N) -> Vec<(String, String)> {
    let mut out = vec![("ctx_ver".to_string(), object.attribute("version").unwrap_or("undefined").to_string())];
    let format = object.descendants().filter(|n| CTX.is(*n, "format")).map(xml::text).collect::<Vec<_>>().join(", ");
    let format = FORMATS.iter().find(|(x, _)| *x == format).map_or("info:ofi/fmt:kev:mtx:journal", |(_, k)| k);
    out.push(("rft_val_fmt".into(), format.into()));
    for metadata in object.descendants().filter(|n| CTX.is(*n, "metadata")) {
        for field in xml::elements(metadata).flat_map(xml::elements) {
            out.push((xml::qualified_name(field).replacen(':', ".", 1), xml::text(field)));
        }
    }
    out
}

/// A creator from the `aufirst`/`aulast`/`aucorp` keys, with where it goes among the others.
struct Complex {
    creator: Creator,
    /// Whether it is an institution, whose name is whole.
    whole: bool,
    offset: usize,
}

/// `parseContextObject`: the item the pairs describe; `None` when the format names no type.
fn parse(pairs: &[(String, String)]) -> Option<Item> {
    let has = |k: &str, v: &str| pairs.iter().any(|(a, b)| a == k && b == v);
    let ty = pairs.iter().find(|(k, _)| k == "rft_val_fmt").and_then(|(_, f)| match f.as_str() {
        "info:ofi/fmt:kev:mtx:journal" => Some("journalArticle"),
        "info:ofi/fmt:kev:mtx:book" if has("rft.genre", "bookitem") => Some("bookSection"),
        "info:ofi/fmt:kev:mtx:book" if has("rft.genre", "conference") || has("rft.genre", "proceeding") => Some("conferencePaper"),
        "info:ofi/fmt:kev:mtx:book" if has("rft.genre", "report") => Some("report"),
        "info:ofi/fmt:kev:mtx:book" if has("rft.genre", "document") => Some("document"),
        "info:ofi/fmt:kev:mtx:book" => Some("book"),
        "info:ofi/fmt:kev:mtx:dissertation" => Some("thesis"),
        "info:ofi/fmt:kev:mtx:patent" => Some("patent"),
        "info:ofi/fmt:kev:mtx:dc" => Some("webpage"),
        _ => None,
    })?;
    let mut item = Item::new(ty);
    item.source = pairs.iter().filter(|(k, _)| k.starts_with("rft.")).cloned().collect();
    let mut pages_key = "";
    let mut complex: Vec<Complex> = Vec::new();
    for (key, value) in pairs {
        let value = value.replace('+', " ");
        if value.is_empty() {
            continue;
        }
        let ty = item.item_type.clone();
        let is = |types: &[&str]| types.contains(&ty.as_str());
        match key.as_str() {
            "rft_id" => {
                let lower = value.to_lowercase();
                if lower.starts_with("info:doi") {
                    item.set("DOI", value.get(9..));
                } else if lower.starts_with("urn:isbn") {
                    item.set("ISBN", value.get(9..));
                } else if value.starts_with("http://") || value.starts_with("https://") {
                    item.set("url", Some(value));
                }
            }
            "rft.btitle" => {
                if is(&["book", "report"]) {
                    item.set("title", Some(value));
                } else if is(&["bookSection", "conferencePaper"]) {
                    item.set("publicationTitle", Some(value));
                }
            }
            "rft.atitle" if is(&["journalArticle", "bookSection", "conferencePaper"]) => item.set("title", Some(value)),
            "rft.jtitle" if ty == "journalArticle" => item.set("publicationTitle", Some(value)),
            "rft.stitle" if ty == "journalArticle" => item.set("journalAbbreviation", Some(value)),
            "rft.title" => item.set(if is(&["journalArticle", "bookSection", "conferencePaper"]) { "publicationTitle" } else { "title" }, Some(value)),
            "rft.date" => item.set(if ty == "patent" { "issueDate" } else { "date" }, Some(value)),
            "rft.volume" => item.set("volume", Some(value)),
            "rft.issue" => item.set("issue", Some(value)),
            "rft.pages" => {
                pages_key = "rft.pages";
                item.set("pages", Some(value));
            }
            "rft.spage" | "rft.epage" if pages_key != "rft.pages" => {
                let other = if key == "rft.spage" { "rft.epage" } else { "rft.spage" };
                let have = item.get("pages").unwrap_or_default().to_string();
                if pages_key == other {
                    if value != have {
                        item.set("pages", Some(if key == "rft.spage" { format!("{value}-{have}") } else { format!("{have}-{value}") }));
                    }
                } else {
                    item.set("pages", Some(value));
                }
                pages_key = if key == "rft.spage" { "rft.spage" } else { "rft.epage" };
            }
            "rft.issn" => item.set("ISSN", Some(value)),
            "rft.eissn" if !item.has("ISSN") => item.set("ISSN", Some(value)),
            "rft.aulast" | "rft.invlast" => match complex.last_mut() {
                Some(c) if c.creator.last.is_none() => c.creator.last = Some(value),
                _ => complex.push(Complex { creator: Creator::person(None, Some(value), if key == "rft.aulast" { "author" } else { "inventor" }), whole: false, offset: item.creators.len() }),
            },
            "rft.aufirst" | "rft.invfirst" => match complex.last_mut() {
                Some(c) if c.creator.first.is_none() && !c.whole => c.creator.first = Some(value),
                _ => complex.push(Complex { creator: Creator::person(Some(value), None, if key == "rft.aufirst" { "author" } else { "inventor" }), whole: false, offset: item.creators.len() }),
            },
            "rft.au" | "rft.creator" | "rft.contributor" | "rft.inventor" => {
                let kind = match key.as_str() {
                    "rft.contributor" => "contributor",
                    "rft.inventor" => "inventor",
                    _ => "author",
                };
                item.creators.push(clean_author(&value, kind));
            }
            // The translator gives a corporate author no place among the others (its offset
            // is undefined, which `splice` reads as 0).
            "rft.aucorp" => complex.push(Complex { creator: Creator::institution(Some(value), "author"), whole: true, offset: 0 }),
            "rft.isbn" if !item.has("ISBN") => item.set("ISBN", Some(value)),
            "rft.pub" | "rft.publisher" => item.set("publisher", Some(value)),
            "rft.place" => item.set("place", Some(value)),
            "rft.tpages" => item.set("numPages", Some(value)),
            "rft.edition" => item.set("edition", Some(value)),
            "rft.series" => item.set(if ty == "report" { "seriesTitle" } else { "series" }, Some(value)),
            k if ty == "thesis" => match k {
                "rft.inst" => item.set("publisher", Some(value)),
                "rft.degree" => item.set("type", Some(value)),
                _ => {}
            },
            k if ty == "patent" => match k {
                "rft.assignee" => item.set("assignee", Some(value)),
                "rft.number" => item.set("patentNumber", Some(value)),
                "rft.appldate" => item.set("date", Some(value)),
                _ => {}
            },
            // Dublin Core's keys, read for any format (it isn't always given).
            "rft.identifier" if value.chars().count() > 8 => {
                if let Some(isbn) = value.strip_prefix("ISBN ") {
                    item.set("ISBN", Some(isbn));
                } else if let Some(issn) = value.strip_prefix("ISSN ") {
                    item.set("ISSN", Some(issn));
                } else if value.starts_with("urn:doi:") {
                    item.set("DOI", value.get(4..));
                } else if value.starts_with("http://") || value.starts_with("https://") {
                    item.set("url", Some(value));
                }
            }
            "rft.description" => item.set("abstractNote", Some(value)),
            "rft.rights" => item.set("rights", Some(value)),
            "rft.language" => item.set("language", Some(value)),
            "rft.subject" => item.tags.push(value),
            "rft.type" => {
                if let Some(t) = item_type(&value) {
                    item.item_type = t.name.to_string();
                }
            }
            "rft.source" => item.set("publicationTitle", Some(value)),
            _ => {}
        }
    }
    // The plain authors first, each named creator spliced in where it came unless a plain one
    // is the same person (same last name, a first name that starts like it).
    let mut inserted = 0;
    for c in complex {
        let first = c.creator.first.as_deref().unwrap_or_default();
        let same = item.creators.iter().any(|p| p.last == c.creator.last && p.first.as_deref().is_some_and(|f| !f.is_empty() && f.starts_with(first)));
        if !same {
            let at = (c.offset + inserted).min(item.creators.len());
            item.creators.insert(at, c.creator);
            inserted += 1;
        }
    }
    Some(item)
}

/// Every ContextObject of the file, as an item when it has a type.
pub fn read(doc: &roxmltree::Document) -> Vec<Result<Item, String>> {
    doc.root()
        .descendants()
        .filter(|n| CTX.is(*n, "context-object"))
        .map(|o| {
            let mut item = parse(&pairs(o)).ok_or("its kind of metadata isn't that of a work")?;
            if !item.has("publicationTitle")
                && let Some(abbr) = item.get("journalAbbreviation").map(str::to_string)
            {
                item.set("publicationTitle", Some(abbr));
            }
            Ok(item)
        })
        .collect()
}

/// `createContextObject`: the item as the string a web page carries it in (COinS), for a browser's
/// extension to find there. `sid`, which names the program that wrote it, is left out.
pub(crate) fn write(item: &Item) -> String {
    let mut out = String::new();
    let mut put = |key: &str, value: &str| {
        if value.is_empty() {
            return;
        }
        if !out.is_empty() {
            out.push('&');
        }
        out.push_str(key);
        out.push('=');
        for b in value.bytes() {
            if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
                out.push(char::from(b));
            } else {
                out.push('%');
                out.extend([b >> 4, b & 15].iter().filter_map(|n| char::from_digit(u32::from(*n), 16)).map(|c| c.to_ascii_uppercase()));
            }
        }
    };
    let ty = item.item_type.as_str();
    let get = |f: &str| item.legacy(f).unwrap_or_default();
    let ids = [("info:doi/", get("DOI")), ("urn:isbn:", get("ISBN")), ("info:pmid/", item.get("PMID").or_else(|| item.in_extra("PMID")).unwrap_or_default())];
    put("url_ver", "Z39.88-2004");
    put("ctx_ver", "Z39.88-2004");
    for (scheme, id) in ids.iter().filter(|(_, id)| !id.is_empty()) {
        put("rft_id", &format!("{scheme}{id}"));
    }
    let (format, genre, title, within) = match ty {
        "journalArticle" => ("journal", "article", "rft.atitle", "rft.jtitle"),
        "book" => ("book", "book", "rft.btitle", ""),
        "conferencePaper" => ("book", "proceeding", "rft.atitle", "rft.btitle"),
        "report" => ("book", "report", "rft.btitle", ""),
        "bookSection" => ("book", "bookitem", "rft.atitle", "rft.btitle"),
        "thesis" => ("dissertation", "", "rft.title", ""),
        "patent" => ("patent", "", "rft.title", ""),
        _ => ("dc", "", "rft.title", "rft.source"),
    };
    put("rft_val_fmt", &format!("info:ofi/fmt:kev:mtx:{format}"));
    put("rft.genre", genre);
    if format == "dc" {
        put("rft.type", ty);
    }
    put(title, get("title"));
    if !within.is_empty() {
        put(within, get("publicationTitle"));
    }
    let more: &[(&str, &str)] = match format {
        "journal" => &[("rft.stitle", "journalAbbreviation"), ("rft.volume", "volume"), ("rft.issue", "issue")],
        "book" => &[("rft.place", "place"), ("rft.publisher", "publisher"), ("rft.edition", "edition"), ("rft.series", "series")],
        "dissertation" => &[("rft.inst", "publisher"), ("rft.degree", "type")],
        "patent" => &[("rft.assignee", "assignee"), ("rft.number", "patentNumber")],
        _ => &[("rft.rights", "rights"), ("rft.publisher", "publisher"), ("rft.description", "abstractNote")],
    };
    for (key, field) in more {
        put(key, get(field));
    }
    if format == "dc" {
        if let Some(doi) = item.legacy("DOI") {
            put("rft.identifier", &format!("urn:doi:{doi}"));
        } else {
            put("rft.identifier", get("url"));
        }
    }
    let patent = format == "patent";
    let primary = crate::schema::primary_creator(ty);
    let of = |kinds: [&str; 2]| item.creators.iter().find(|c| kinds.contains(&c.kind.as_str()));
    if let Some(c) = of([primary, "author"]).or_else(|| of(["editor", "editor"])) {
        let (first, last) = (c.first.as_deref().unwrap_or_default(), c.last.as_deref().unwrap_or_default());
        if c.first.is_none() && !patent {
            put("rft.aucorp", last);
        } else {
            put(if patent { "rft.invfirst" } else { "rft.aufirst" }, first);
            put(if patent { "rft.invlast" } else { "rft.aulast" }, last);
        }
    }
    for c in &item.creators {
        let name = [c.first.as_deref(), c.last.as_deref()].into_iter().flatten().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" ");
        put(if patent { "rft.inventor" } else { "rft.au" }, &name);
    }
    if let Some(d) = item.legacy("date").and_then(crate::date::str_to_iso) {
        put(if patent { "rft.appldate" } else { "rft.date" }, &d);
    }
    let pages = get("pages");
    put("rft.pages", pages);
    if let Some((from, to)) = pages.split_once(['-', '–']) {
        put("rft.spage", from);
        put("rft.epage", to.split(['-', '–']).next().unwrap_or_default());
    }
    for (key, field) in [("rft.tpages", "numPages"), ("rft.isbn", "ISBN"), ("rft.issn", "ISSN"), ("rft.language", "language")] {
        put(key, get(field));
    }
    out
}
