//! The Bibliothèque nationale de France's catalogue, over SRU, for every ISBN. Its records are
//! UNIMARC in MarcXchange, which is MARCXML in a namespace of its own.
//!
//! A port of Zotero's "BnF ISBN" translator (`BnF ISBN.js`), Copyright © 2021 Abe Jellinek,
//! part of Zotero, licensed under the GNU Affero General Public License, version 3 or later.

use super::super::Lookup;
use lanti_ref_formats::item::Item;
use lanti_ref_formats::marcxml;

const MARCXCHANGE: &str = "info:lc/xmlns/marcxchange-v2";

/// The first MarcXchange record of the answer (read whatever its status: `doGet`).
///
/// The translator checks the schema with `//srw:recordSchema`, which reads every record's
/// schema joined with ", ", so an answer with two records never equals `marcxchange` and gives
/// nothing; and it then translates every record of the answer once per record. Ours takes the
/// first record, as the check means to; the catalogue sends MarcXchange for every record.
pub(super) fn search(l: &mut Lookup, isbn: &str) -> Option<Item> {
    let body = l.get_any_status(&format!("https://catalogue.bnf.fr/api/SRU?version=1.2&operation=searchRetrieve&query=bib.isbn%20all%20%22{isbn}%22"), "application/xml")?;
    let records = marcxml::parse_ns(&body, MARCXCHANGE).unwrap_or_else(|e| {
        l.note_rejected(format!("the BnF: {e}"));
        Vec::new()
    });
    let mut item = records.first()?.translate().ok()?;
    item.base_done();
    item.search_done();
    Some(item)
}
