//! LIBRIS, the Swedish union catalogue (its Xsearch API, MARCXML), for Swedish ISBNs.
//!
//! A port of Zotero's "LIBRIS ISBN" translator (`LIBRIS ISBN.js`), Copyright © 2023 Sebastian
//! Berlin, part of Zotero, licensed under the GNU Affero General Public License, version 3 or
//! later. One change: the request goes over https (the translator asks over plain http; the
//! resolver's requests are https only).

use super::super::Lookup;
use lanti_ref_formats::item::Item;

/// `detectSearch`: Sweden's group, 91, in an ISBN-13 or an ISBN-10.
pub(super) fn accepts(isbn: &str) -> bool {
    ["97891", "97991", "91"].iter().any(|p| isbn.starts_with(p))
}

/// The first record; the tag "Bok" (book) dropped, since the item type says it.
pub(super) fn search(l: &mut Lookup, isbn: &str) -> Option<Item> {
    let body = l.get(&format!("https://libris.kb.se/xsearch?query=ISBN:{isbn}"), "application/xml")?;
    let mut item = super::records(l, "LIBRIS", &body).first()?.translate().ok()?;
    item.base_done();
    item.tags.retain(|t| t != "Bok");
    item.search_done();
    Some(item)
}
