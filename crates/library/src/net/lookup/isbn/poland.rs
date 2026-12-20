//! The National Library of Poland's catalogue (its data API, MARCXML), for Polish ISBNs.
//!
//! A port of Zotero's "National Library of Poland ISBN" translator (`National Library of Poland
//! ISBN.js`), Copyright © 2023 Maciej Nux Jaros, part of Zotero, licensed under the GNU Affero
//! General Public License, version 3 or later.

use super::super::Lookup;
use lanti_ref_formats::item::Item;

/// `detectSearch`: Poland's group, 83, in an ISBN-13 (`97883`, `97983`) or an ISBN-10.
pub(super) fn accepts(isbn: &str) -> bool {
    let isbn: String = isbn.chars().filter(|c| !matches!(c, ' ' | '-')).collect();
    ["97883", "97983", "83"].iter().any(|p| isbn.starts_with(p))
}

/// The first record of the answer (Zotero reads it whatever its status: `doGet`).
pub(super) fn search(l: &mut Lookup, isbn: &str) -> Option<Item> {
    let body = l.get_any_status(&format!("https://data.bn.org.pl/api/institutions/bibs.marcxml?isbnIssn={isbn}"), "application/xml")?;
    let mut item = super::records(l, "the National Library of Poland", &body).first()?.translate().ok()?;
    item.base_done();
    item.search_done();
    Some(item)
}
