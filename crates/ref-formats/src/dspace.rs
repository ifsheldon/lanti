//! DSpace Intermediate Metadata (DIM, `<dim:dim>` with `<dim:field element="title">`): what
//! DSpace repositories show as an item's full record and serve over OAI-PMH, often inside a
//! METS wrapper.
//!
//! A port of Zotero's "DSpace Intermediate Metadata" import translator (`DSpace Intermediate
//! Metadata.js`), Copyright © 2022 Sebastian Karcher. Licensed under the GNU Affero General
//! Public License, version 3 or later. One change: a file with several `dim` records (an
//! OAI-PMH list) gives an item for each; the translator reads a whole file as one record.

use crate::item::{Attachment, Item, clean_author, trim_internal};
use crate::xml::{self, N};
use crate::{Format, Reader, Source};

pub const FORMAT: Format = Format { id: "dspace-dim", name: "DSpace Intermediate Metadata", extensions: &["xml"], detect, reader: Reader::Text(read) };

const DIM: &str = "http://www.dspace.org/xmlns/dspace/dim";
const METS: &str = "http://www.loc.gov/METS/";

/// `detectImport`: DIM's namespace in the first 1,000 characters. That is the signature even
/// in a METS wrapper (the METS reader skips DIM sections), so it outranks the METS root.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    let head = text.get(..text.floor_char_boundary(1000)).unwrap_or_default();
    if head.contains(DIM) { 96 } else { 0 }
}

/// `getType`.
fn item_type(s: &str) -> &'static str {
    let s = s.to_lowercase();
    if s.contains("book_section") || s.contains("chapter") {
        "bookSection"
    } else if s.contains("book") || s.contains("monograph") {
        "book"
    } else if s.contains("report") {
        "report"
    } else if s.contains("proceedings") || s.contains("conference") {
        "conferencePaper"
    } else {
        "journalArticle"
    }
}

/// `dim:field` elements below `scope` with this `element` and `qualifier` (`Some("")`: any,
/// `None`: none).
fn fields<'a, 'i>(scope: N<'a, 'i>, element: Option<&'a str>, qualifier: Option<Option<&'a str>>) -> impl Iterator<Item = N<'a, 'i>> + 'a {
    scope.descendants().filter(move |n| {
        n.is_element()
            && n.tag_name().namespace() == Some(DIM)
            && n.tag_name().name() == "field"
            && element.is_none_or(|e| n.attribute("element") == Some(e))
            && qualifier.is_none_or(|q| n.attribute("qualifier") == q)
    })
}

fn joined<'a, 'i: 'a>(nodes: impl Iterator<Item = N<'a, 'i>>) -> Option<String> {
    let texts: Vec<String> = nodes.map(xml::text).collect();
    (!texts.is_empty()).then(|| texts.join(", "))
}

/// The first `p`, `pp`, `p.` or `pp.` (any case) removed (`/pp?\.?/i`).
fn strip_p(s: &str) -> String {
    let Some(i) = s.find(['p', 'P']) else { return s.to_string() };
    let rest = s.get(i + 1..).unwrap_or_default();
    let rest = rest.strip_prefix(['p', 'P']).unwrap_or(rest);
    let rest = rest.strip_prefix('.').unwrap_or(rest);
    format!("{}{rest}", s.get(..i).unwrap_or_default())
}

/// One record: `scope` holds its fields; `files` is where its METS file list is, if anywhere.
fn record(scope: N, files: Option<N>) -> Item {
    let field = |e: &'static str, q: &'static str| joined(fields(scope, Some(e), Some(Some(q))));
    let mut item = Item::new("journalArticle");
    item.source = xml::leaves(scope);
    if let Some(t) = joined(fields(scope, Some("type"), None)).filter(|t| !t.is_empty()) {
        item.item_type = item_type(&t).into();
    }
    item.set("title", Some(trim_internal(&joined(fields(scope, Some("title"), None)).unwrap_or_default())));
    if let Some(a) = fields(scope, None, Some(Some("abstract"))).next() {
        item.set("abstractNote", Some(xml::text(a)));
    }
    item.set("date", field("date", "issued"));
    item.set("language", joined(fields(scope, Some("language"), None)));
    item.set("issue", field("bibliographicCitation", "issue"));
    item.set("volume", field("bibliographicCitation", "volume"));
    item.set("publicationTitle", field("title", "parent").filter(|s| !s.is_empty()).or_else(|| field("bibliographicCitation", "title")));
    item.set("conferenceName", field("bibliographicCitation", "conferencename"));
    item.set("publisher", joined(fields(scope, Some("publisher"), None).filter(|f| f.attribute("qualifier") != Some("place"))));
    item.set("place", field("publisher", "place"));
    item.set("series", field("relation", "ispartofseries"));
    item.set("ISSN", field("identifier", "issn"));
    if let Some(pages) = field("format", "pagerange").filter(|s| !s.is_empty()) {
        item.set("pages", Some(strip_p(&pages)));
    } else if let Some(start) = field("bibliographicCitation", "stpage").filter(|s| !s.is_empty()) {
        item.set("pages", Some(format!("{start}-{}", field("bibliographicCitation", "endpage").unwrap_or_else(|| "null".into()))));
    }
    if let Some(n) = field("format", "pages").filter(|s| !s.is_empty()) {
        item.set("numPages", Some(strip_p(&n)));
    }
    item.set("url", field("identifier", "uri"));
    for a in fields(scope, Some("contributor"), Some(Some("author"))) {
        item.creators.push(clean_author(&xml::text(a), "author", true));
    }
    item.tags.extend(fields(scope, Some("subject"), None).map(xml::text));
    // The first PDF of each file group.
    if let Some(files) = files {
        let pdfs: Vec<String> = files
            .descendants()
            .filter(|f| f.is_element() && f.tag_name().namespace() == Some(METS) && f.tag_name().name() == "file" && f.attribute("MIMETYPE") == Some("application/pdf"))
            .filter(|f| !f.prev_siblings().skip(1).any(|s| s.tag_name() == f.tag_name() && s.attribute("MIMETYPE") == Some("application/pdf")))
            .flat_map(|f| f.children().filter(|l| l.is_element() && l.tag_name().name() == "FLocat").filter_map(|l| xml::attr(l, "href").map(str::to_string)).collect::<Vec<_>>())
            .collect();
        if !pdfs.is_empty() {
            item.attachments.push(Attachment { title: "Full Text PDF".into(), path: pdfs.join(", "), mime_type: Some("application/pdf".into()) });
        }
    }
    item
}

/// Every `dim` record of the file (the whole file when there is one or none).
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    let doc = match xml::parse_file(text) {
        Ok(d) => d,
        Err(e) => return vec![Err(e)],
    };
    let dims: Vec<N> = doc.root().descendants().filter(|n| n.is_element() && n.tag_name().namespace() == Some(DIM) && n.tag_name().name() == "dim").collect();
    if dims.len() <= 1 {
        return vec![Ok(record(doc.root(), Some(doc.root())))];
    }
    dims.into_iter().map(|d| Ok(record(d, None))).collect()
}
