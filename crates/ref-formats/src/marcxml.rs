//! MARCXML files: catalogues' records as XML (the Library of Congress's MARCXML, a
//! `<collection>` of `<record>`s), every record in the file.
//!
//! A port of Zotero's "MARCXML" translator (`MARCXML.js`), Copyright © 2012 Sebastian
//! Karcher, part of Zotero, licensed under the GNU Affero General Public License, version 3 or
//! later. The records are translated by [`crate::marc`], the port of its MARC translator.

use crate::item::Item;
use crate::marc::{Record, SUBFIELD_DELIMITER};
use crate::xml::{self, children};
use crate::{Format, Reader, Source};
use roxmltree::Node;

pub const FORMAT: Format = Format { id: "marcxml", name: "MARCXML", extensions: &["xml", "marcxml"], detect, reader: Reader::Text(read) };

/// `detectImport`: one of the first seven lines with something on them declares MARCXML's
/// namespace (`xmlns` or `xmlns:marc`). Ours also takes the declaration in single quotes, as
/// the National Library of Poland writes it.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    let declares = |l: &str| ["xmlns", "xmlns:marc"].iter().any(|a| ['"', '\''].iter().any(|q| l.contains(&format!("{a}={q}{MARCXML_NS}{q}"))));
    if text.split('\n').filter(|l| !l.is_empty()).take(7).any(declares) { 90 } else { 0 }
}

/// Every record with data fields; a file that isn't XML is one error.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    match xml::parse_file(text) {
        Ok(doc) => items_in(doc.root()),
        Err(e) => vec![Err(e)],
    }
}

/// The MARCXML records at or below `n`, each as an item: a file's, or a METS section's.
pub fn items_in(n: Node) -> Vec<Result<Item, String>> {
    records_in(n, MARCXML_NS).iter().map(Record::translate).collect()
}

/// MARCXML's namespace.
pub const MARCXML_NS: &str = "http://www.loc.gov/MARC21/slim";

/// The records of a MARCXML document that have data fields; `Err` when it doesn't parse
/// (`parseDocument`).
pub fn parse(text: &str) -> Result<Vec<Record>, String> {
    parse_ns(text, MARCXML_NS)
}

/// [`parse`] for records in namespace `ns`: MarcXchange (ISO 25577), which the BnF answers, is
/// MARCXML in a namespace of its own, and its translator reads it as MARCXML.
pub fn parse_ns(text: &str, ns: &str) -> Result<Vec<Record>, String> {
    Ok(records_in(xml::parse(text)?.root(), ns))
}

fn records_in(n: Node, ns: &str) -> Vec<Record> {
    let mut out = Vec::new();
    for r in n.descendants().filter(|n| n.is_element() && n.tag_name().name() == "record" && n.tag_name().namespace() == Some(ns)) {
        let datafields: Vec<_> = children(r, "datafield").collect();
        if datafields.is_empty() {
            continue;
        }
        let leader = children(r, "leader").map(xml::text).collect::<Vec<_>>().join(", ");
        let mut record = Record::new(&leader);
        for f in datafields {
            let mut content = String::new();
            for s in children(f, "subfield") {
                // Direct text only, its nodes joined as `xpathText` joins them.
                let text: String = s.children().filter(Node::is_text).filter_map(|c| c.text()).collect::<Vec<_>>().join(", ");
                let Some(code) = s.attribute("code") else { continue };
                if text.is_empty() {
                    continue;
                }
                // The catalogues' non-sorting marks (C1 controls) removed:
                // `&#152;Das&#156; Adam-Smith-Projekt`.
                content.push(SUBFIELD_DELIMITER);
                content.push_str(code);
                content.extend(text.chars().filter(|c| !('\u{80}'..='\u{9f}').contains(c)));
            }
            record.add_field(f.attribute("tag").unwrap_or_default(), &content);
        }
        out.push(record);
    }
    out
}
