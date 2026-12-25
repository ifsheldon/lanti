//! The World Health Organization's repository (IRIS), for the WHO's own ISBNs, as RIS.
//!
//! A port of the search half of Zotero's "WHO" translator (`WHO.js`), by Mario Trojan, Philipp
//! Zumstein and Abe Jellinek, part of Zotero, licensed under the GNU Affero General Public
//! License, version 3 or later. Left out: the full-text PDF it looks for on the record's page.
//!
//! As of December 2026 the export address redirects to IRIS's new web application, which
//! answers its HTML page instead of RIS: no record comes back, here as in Zotero, and the
//! search moves on to the next catalogue.

use super::super::Lookup;
use lanti_ref_formats::item::Item;
use lanti_ref_formats::{Records, read};
use regex::Regex;
use std::sync::OnceLock;

/// `detectSearch`: the WHO's ISBN prefix, 978-92-4.
pub(super) fn accepts(isbn: &str) -> bool {
    isbn.starts_with("978924")
}

/// The first RIS record of the export (read whatever its status: `doGet`), its first `SE`
/// line made a start page (`SP`), as the translator does; no archive.
pub(super) fn search(l: &mut Lookup, isbn: &str) -> Option<Item> {
    let url = format!("https://apps.who.int/iris/discover/export?format=refman&list=discover&rpp=10&etal=0&query={isbn}&group_by=none&page=1&filtertype_0=identifier&filter_relational_operator_0=equals&filter_0={isbn}");
    let body = l.get_any_status(&url, "application/x-research-info-systems")?;
    static SE: OnceLock<Regex> = OnceLock::new();
    let ris = lanti_ref_formats::pattern::re(&SE, r"(?m)^SE(\s*-\s*[0-9]+).*$").replace(&body, "SP$1");
    let parsed = read(ris.as_bytes(), Some("ris")).ok().filter(|p| p.format.id == "ris")?;
    let Records::Items(items) = parsed.records else { return None };
    let mut item = items.into_iter().find_map(Result::ok)?;
    item.set("archive", None::<String>);
    item.base_done();
    item.search_done();
    Some(item)
}
