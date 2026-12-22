//! Crossref's UNIXREF XML (what doi.org answers for a Crossref or mEDRA DOI, and what
//! Crossref's own search exports) to items.
//!
//! A port of Zotero's "Crossref Unixref XML" translator (`Crossref Unixref XML.js`),
//! Copyright © 2019 Sebastian Karcher. Licensed under the GNU Affero General Public License,
//! version 3 or later. Left out: the note a peer review gets ("Review of …"), since notes are
//! not exported. One change for files: each `doi_record` is an item of its own (the translator
//! reads every record of a file into one item, each field the records' values joined by `, `).

use crate::item::{Creator, Item, capitalize_name, field_valid, trim_internal};
use crate::xml::{self, N, select, xpath_text};
use crate::{Format, Reader, Source};
use regex::Regex;
use std::sync::OnceLock;

/// How a contributor role maps: `Some(type)` for an override, `Some("")` to skip it.
type Overrides<'a> = &'a [(&'a str, &'a str)];

fn parse_creators(node: &[N], item: &mut Item, overrides: Overrides) {
    let mut contributors = select(node, "contributors/organization|person_name");
    // `contributors/organization | contributors/person_name`, else the same names directly.
    contributors.retain(|c| c.parent().is_some_and(|p| p.tag_name().name() == "contributors"));
    if contributors.is_empty() {
        contributors = select(node, "organization|person_name");
    }
    for c in contributors {
        let role = c.attribute("contributor_role").unwrap_or_default();
        let kind = match overrides.iter().find(|(r, _)| *r == role) {
            Some((_, t)) => *t,
            None if matches!(role, "author" | "editor" | "translator") => role,
            None => "contributor",
        };
        if kind.is_empty() {
            continue;
        }
        if c.tag_name().name() == "organization" {
            item.creators.push(Creator::institution(Some(xml::text(c)), kind));
        } else {
            let first = xpath_text(&[c], "given_name").map(|s| capitalize_name(&s));
            let last = xpath_text(&[c], "surname").map(|s| capitalize_name(&s));
            let single = first.as_deref().is_none_or(str::is_empty);
            item.creators.push(Creator { first, last, kind: kind.into(), single });
        }
    }
}

/// `year-month-day`, `month/year` or `year`.
fn parse_date(nodes: &[N]) -> Option<String> {
    let n = nodes.first()?;
    let year = xpath_text(&[*n], "year").filter(|s| !s.is_empty())?;
    let month = xpath_text(&[*n], "month").filter(|s| !s.is_empty());
    let day = xpath_text(&[*n], "day").filter(|s| !s.is_empty());
    Some(match (month, day) {
        (Some(m), Some(d)) => format!("{year}-{m}-{d}"),
        (Some(m), None) => format!("{m}/{year}"),
        _ => year,
    })
}

/// The translator's `removeUnsupportedMarkup`: CDATA wrappers dropped, rich-text tags Zotero
/// keeps (`i b sub sup span sc`) kept, `scp` made small caps, every other tag removed.
fn remove_unsupported_markup(s: &str) -> String {
    static CDATA: OnceLock<Regex> = OnceLock::new();
    static TAG: OnceLock<Regex> = OnceLock::new();
    let s = crate::pattern::re(&CDATA, r"<!\[CDATA\[([\s\S]*?)\]\]>").replace_all(s, "$1");
    crate::pattern::re(&TAG, r"(?i)<(/?)(\w+)[^<>]*>")
        .replace_all(&s, |c: &regex::Captures| {
            let name = c[2].to_lowercase();
            if ["i", "b", "sub", "sup", "span", "sc"].contains(&name.as_str()) {
                c[0].to_string()
            } else if name == "scp" {
                if c[1].is_empty() { "<span style=\"font-variant:small-caps;\">".into() } else { "</span>".into() }
            } else {
                String::new()
            }
        })
        .into_owned()
}

fn title_text(n: N) -> String {
    trim_internal(&remove_unsupported_markup(&xml::inner_xml(n).replace('\n', "")))
}

pub const FORMAT: Format = Format { id: "crossref-unixref", name: "Crossref UNIXREF XML", extensions: &["xml"], detect, reader: Reader::Text(read) };

/// `detectImport`: `<crossref>` on one of the first lines with something on them (it gives up
/// after the ninth). The root `doi_records` is the signature.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    if xml::root(text).is_some_and(|r| r.name == "doi_records") {
        return 95;
    }
    if text.split('\n').filter(|l| !l.is_empty()).take(9).any(|l| l.contains("<crossref>")) { 80 } else { 0 }
}

/// Every `doi_record` of a file, each an item, or Crossref's error text for that record.
fn read(text: &str) -> Vec<Result<Item, String>> {
    let doc = match xml::parse_file(text) {
        Ok(d) => d,
        Err(e) => return vec![Err(e)],
    };
    let records = records(&doc);
    if records.is_empty() {
        return vec![Err("the file has no Crossref record (doi_record) in it".into())];
    }
    records
        .iter()
        .map(|r| {
            let mut item = from_records(&[*r])?;
            item.source = xml::leaves(*r);
            Ok(item)
        })
        .collect()
}

/// `//doi_records/doi_record`.
fn records<'a, 'i>(doc: &'a roxmltree::Document<'i>) -> Vec<N<'a, 'i>> {
    doc.root().descendants().filter(|n| n.is_element() && n.tag_name().name() == "doi_record" && n.parent().is_some_and(|p| p.tag_name().name() == "doi_records")).collect()
}

/// The item, or `Err` with Crossref's own error text.
pub fn import(text: &str) -> Result<Option<Item>, String> {
    let doc = xml::parse(text)?;
    from_records(&records(&doc)).map(Some)
}

/// The translator's `doImport` on these records.
fn from_records(records: &[N]) -> Result<Item, String> {
    if let Some(e) = xpath_text(records, "crossref/error") {
        return Err(e);
    }
    // What a path selects from the records, when it selects anything.
    let one = |p: &str| Some(select(records, p)).filter(|found| !found.is_empty());
    let mut item;
    let item_xml;
    let mut ref_xml: Vec<N> = Vec::new();
    let mut metadata_xml: Vec<N> = Vec::new();
    let mut series_xml: Vec<N> = Vec::new();
    if let Some(found) = one("crossref/journal") {
        item_xml = found;
        item = Item::new("journalArticle");
        ref_xml = select(&item_xml, "journal_article");
        metadata_xml = select(&item_xml, "journal_metadata");
        item.set("publicationTitle", xpath_text(&metadata_xml, "full_title[1]"));
        item.set("journalAbbreviation", xpath_text(&metadata_xml, "abbrev_title[1]"));
        item.set("volume", xpath_text(&item_xml, "journal_issue/journal_volume/volume"));
        item.set("issue", xpath_text(&item_xml, "journal_issue/journal_volume/issue"));
        // Sometimes <issue> isn't inside the volume (10.1007/BF00938486).
        if !item.has("issue") {
            item.set("issue", xpath_text(&item_xml, "journal_issue/issue"));
        }
    } else if let Some(found) = one("crossref/report-paper") {
        item_xml = found;
        item = Item::new("report");
        ref_xml = select(&item_xml, "report-paper_metadata");
        if ref_xml.is_empty() {
            ref_xml = select(&item_xml, "report-paper_series_metadata");
            series_xml = select(&ref_xml, "series_metadata");
        }
        metadata_xml.clone_from(&ref_xml);
        item.set("reportNumber", xpath_text(&ref_xml, "publisher_item/item_number"));
        if !item.has("reportNumber") {
            item.set("reportNumber", xpath_text(&ref_xml, "volume"));
        }
        item.set("institution", xpath_text(&ref_xml, "publisher/publisher_name"));
        item.set("place", xpath_text(&ref_xml, "publisher/publisher_place"));
    } else if let Some(found) = one("crossref/book") {
        item_xml = found;
        // A content_item is there only when the DOI names a part of the book.
        let component = xpath_text(&item_xml[..1], "content_item/@component_type").filter(|s| !s.is_empty());
        if component.is_some() {
            item = Item::new("bookSection");
            ref_xml = select(&item_xml, "content_item");
            for p in ["book_metadata", "book_series_metadata", "book_set_metadata"] {
                if metadata_xml.is_empty() {
                    metadata_xml = select(&item_xml, p);
                }
            }
            let book_title = xpath_text(&metadata_xml, "titles[1]/title[1]").filter(|s| !s.is_empty()).or_else(|| xpath_text(&metadata_xml, "series_metadata/titles[1]/title[1]"));
            item.set("bookTitle", book_title);
            series_xml = select(&metadata_xml, "series_metadata");
            parse_creators(&metadata_xml, &mut item, &[("author", "bookAuthor")]);
        } else {
            item = Item::new("book");
            for p in ["book_metadata", "book_series_metadata", "book_set_metadata"] {
                if ref_xml.is_empty() {
                    ref_xml = select(&item_xml, p);
                }
            }
            metadata_xml.clone_from(&ref_xml);
            series_xml = select(&ref_xml, "series_metadata");
        }
        item.set("place", xpath_text(&metadata_xml, "publisher/publisher_place"));
    } else if let Some(found) = one("crossref/standard") {
        item_xml = found;
        item = Item::new("standard");
        ref_xml = select(&item_xml, "standard_metadata");
        metadata_xml.clone_from(&ref_xml);
    } else if let Some(found) = one("crossref/conference") {
        item_xml = found;
        item = Item::new("conferencePaper");
        ref_xml = select(&item_xml, "conference_paper");
        metadata_xml = select(&item_xml, "proceedings_metadata");
        series_xml = select(&metadata_xml, "proceedings_metadata");
        item.set("publicationTitle", xpath_text(&metadata_xml, "proceedings_title"));
        item.set("place", xpath_text(&item_xml, "event_metadata/conference_location"));
        item.set("conferenceName", xpath_text(&item_xml, "event_metadata/conference_name"));
    } else if let Some(found) = one("crossref/database") {
        item_xml = found;
        item = Item::new("dataset");
        ref_xml = select(&item_xml, "dataset");
        metadata_xml = select(&item_xml, "database_metadata");
        let mut pub_date = select(&ref_xml, "database_date/publication_date");
        if pub_date.is_empty() {
            pub_date = select(&metadata_xml, "database_date/publication_date");
        }
        item.set("date", parse_date(&pub_date));
        if xpath_text(&ref_xml, "contributors").is_none_or(|s| s.is_empty()) {
            parse_creators(&metadata_xml, &mut item, &[]);
        }
        if xpath_text(&metadata_xml, "publisher").is_none_or(|s| s.is_empty()) {
            item.set("institution", xpath_text(&metadata_xml, "institution/institution_name"));
        }
    } else if let Some(found) = one("crossref/dissertation") {
        item_xml = found;
        item = Item::new("thesis");
        item.set("date", parse_date(&select(&item_xml, "approval_date[1]")));
        item.set("university", xpath_text(&item_xml, "institution/institution_name"));
        item.set("place", xpath_text(&item_xml, "institution/institution_place"));
        if let Some(t) = xpath_text(&item_xml, "degree") {
            static PAREN: OnceLock<Regex> = OnceLock::new();
            item.set("thesisType", Some(crate::pattern::re(&PAREN, r"\(.+\)").replace(&t, "").into_owned()));
        }
    } else if let Some(found) = one("crossref/posted_content") {
        item_xml = found;
        if xpath_text(&item_xml, "@type").as_deref() == Some("preprint") {
            item = Item::new("preprint");
            item.set("repository", xpath_text(&item_xml, "group_title"));
        } else {
            item = Item::new("blogPost");
            item.set("blogTitle", xpath_text(&item_xml, "institution/institution_name"));
        }
        item.set("date", parse_date(&select(&item_xml, "posted_date")));
    } else if let Some(found) = one("crossref/peer_review") {
        item_xml = found;
        item = Item::new("manuscript");
        item.set("date", parse_date(&select(&item_xml, "reviewed_date")));
        // The translator tests `ZU.xpath(itemXML, "/contributors/anonymous")`, an array, which
        // is always true: every review gets this author.
        item.creators.push(Creator::institution(Some("Anonymous Reviewer".into()), "author"));
        item.set("type", Some("peer review"));
    } else {
        item_xml = Vec::new();
        item = Item::new("document");
    }

    if ref_xml.is_empty() {
        ref_xml.clone_from(&item_xml);
    }
    if metadata_xml.is_empty() {
        metadata_xml.clone_from(&ref_xml);
    }

    item.set("abstractNote", xpath_text(&ref_xml, "description|abstract"));
    item.set("language", xpath_text(&metadata_xml, "@language"));
    item.set("ISBN", xpath_text(&metadata_xml, "isbn"));
    item.set("ISSN", xpath_text(&metadata_xml, "issn"));
    item.set("publisher", xpath_text(&metadata_xml, "publisher/publisher_name"));
    item.set("edition", xpath_text(&metadata_xml, "edition_number"));
    if !item.has("volume") {
        item.set("volume", xpath_text(&metadata_xml, "volume"));
    }
    // A chapter's own editors are skipped (the book's came in above).
    let chapter = item.item_type == "bookSection";
    parse_creators(&ref_xml, &mut item, if chapter { &[("editor", "")] } else { &[] });
    if !series_xml.is_empty() {
        parse_creators(&series_xml, &mut item, &[("editor", "seriesEditor")]);
        item.set("series", xpath_text(&series_xml, "titles[1]/title[1]"));
        item.set("seriesNumber", xpath_text(&series_xml, "series_number"));
        item.set("reportType", xpath_text(&series_xml, "titles[1]/title[1]"));
    }
    // The article's date before the journal's, print before any other.
    let mut pub_date = Vec::new();
    for (from, path) in [(&ref_xml, "publication_date"), (&ref_xml, ""), (&metadata_xml, "publication_date"), (&metadata_xml, "")] {
        if !pub_date.is_empty() {
            break;
        }
        pub_date = if path.is_empty() { select(from, "publication_date") } else { select(from, path).into_iter().filter(|n| n.attribute("media_type") == Some("print")).collect() };
    }
    if !pub_date.is_empty() {
        item.set("date", parse_date(&pub_date));
    }
    let pages = select(&ref_xml, "pages[1]");
    if !pages.is_empty() {
        let mut p = xpath_text(&pages, "first_page[1]").unwrap_or_default();
        if let Some(last) = xpath_text(&pages, "last_page[1]").filter(|s| !s.is_empty()) {
            p = format!("{p}-{last}");
        }
        item.set("pages", Some(p));
    } else {
        // The article number instead.
        item.set("pages", xpath_text(&ref_xml, "publisher_item/item_number"));
    }
    item.set("DOI", xpath_text(&ref_xml, "doi_data/doi"));
    if let Some(doi) = item.get("DOI").map(str::to_string)
        && !field_valid("DOI", &item.item_type)
    {
        let extra = match item.get("extra") {
            Some(e) => format!("{e}\nDOI: {doi}"),
            None => format!("DOI: {doi}"),
        };
        item.set("extra", Some(extra));
    }
    item.set("rights", xpath_text(&ref_xml, "program/license_ref[1]"));
    item.set("url", xpath_text(&ref_xml, "doi_data/resource"));
    let title = select(&ref_xml, "titles[1]/title[1]").into_iter().next().or_else(|| select(&metadata_xml, "titles[1]/title[1]").into_iter().next());
    if let Some(t) = title {
        let mut title = title_text(t);
        if let Some(sub) = select(&ref_xml, "titles[1]/subtitle[1]").into_iter().next().map(title_text).filter(|s| !s.is_empty()) {
            title = format!("{}: {sub}", title.trim_suffix(':'));
        }
        static SUBSUP: OnceLock<Regex> = OnceLock::new();
        title = crate::pattern::re(&SUBSUP, r"\s+<(sub|sup)>").replace_all(&title, "<$1>").into_owned();
        item.set("title", Some(title));
    }
    if !item.has("title") {
        item.set("title", Some("[No title found]"));
    }
    fix_mojibake(&mut item);
    Ok(item)
}

/// UTF-8 read as Latin-1 and served again as UTF-8 (`â\u{80}\u{93}` for an en dash, as in
/// 10.1057/9780230391116.0016) shows as C1 control characters: such a field is decoded again,
/// or, when that fails, stripped of control characters (`decodeURIComponent(escape(s))`).
fn fix_mojibake(item: &mut Item) {
    let bad: Vec<(String, String)> = item.fields().filter(|(_, v)| v.chars().any(|c| ('\u{7f}'..='\u{9f}').contains(&c))).map(|(k, v)| (k.to_string(), v.to_string())).collect();
    for (k, v) in bad {
        let fixed = redecode(&v).unwrap_or_else(|| v.chars().filter(|c| !matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}')).collect());
        item.set(&k, Some(fixed));
    }
}

/// The string's characters as bytes (all below 256), read as UTF-8.
pub fn redecode(s: &str) -> Option<String> {
    let bytes: Option<Vec<u8>> = s.chars().map(|c| u8::try_from(u32::from(c)).ok()).collect();
    String::from_utf8(bytes?).ok()
}
