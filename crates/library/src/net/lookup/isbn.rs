//! An ISBN through the Library of Congress's catalogue, then K10plus (the union catalogue of
//! German libraries), both over SRU with MARCXML answers: the order Zotero's search tries them
//! in (by priority, 97 and 99), the second only when the first finds nothing.
//!
//! A port of Zotero's "Library of Congress ISBN" translator (`Library of Congress ISBN.js`, by
//! Sebastian Karcher; the file states no copyright line) and "K10plus ISBN" translator (`K10plus ISBN.js`), Copyright © 2015
//! Philipp Zumstein. Licensed under the GNU Affero General Public License, version 3 or later.
//! Left out: K10plus's table-of-contents PDF attachment.

use super::Lookup;
use lanti_ref_formats::item::{Item, clean_isbn, to_isbn13};
use lanti_ref_formats::marc;
use lanti_ref_formats::marcxml;
use regex::Regex;
use std::sync::OnceLock;

pub fn search(l: &mut Lookup, isbn: &str) -> Option<Item> {
    let Some(clean) = clean_isbn(isbn, false) else {
        l.note_rejected(format!("{isbn} isn't a valid ISBN"));
        return None;
    };
    loc(l, &clean).or_else(|| k10plus(l, &clean))
}

/// The Library of Congress: one record. Zotero reads the answer whatever its status (it uses
/// `doGet`), so a server error is an answer without records here too.
fn loc(l: &mut Lookup, isbn: &str) -> Option<Item> {
    let body = l.get_any_status(&format!("https://lx2.loc.gov/sru/lcdb?operation=searchRetrieve&version=1.1&query=bath.ISBN=^{isbn}&maximumRecords=1"), "application/xml")?;
    let mut item = records(l, "the Library of Congress", &body).first()?.translate().ok()?;
    item.base_done();
    item.search_done();
    Some(item)
}

/// K10plus: up to ten records, since its ISBN index also matches related editions; the first
/// that has the ISBN asked for, which goes first in its ISBN list; no call number, no tags
/// (they're German subject headings), and a trailing `[u.a.]` dropped from the place.
fn k10plus(l: &mut Lookup, isbn: &str) -> Option<Item> {
    let body = l.get(&format!("https://sru.k10plus.de/opac-de-627?version=1.1&operation=searchRetrieve&query=pica.isb={isbn}&maximumRecords=10"), "application/xml")?;
    let want = to_isbn13(isbn);
    static PLACE_TAIL: OnceLock<Regex> = OnceLock::new();
    let place_tail = crate::pattern::re(&PLACE_TAIL, r"\[?u\.[\s\u{a0}]?a\.\]?\s*$");
    for record in records(l, "K10plus", &body) {
        let Ok(mut item) = record.translate() else { continue };
        item.base_done();
        let has = item.get("ISBN").unwrap_or_default().split(' ').filter_map(|i| clean_isbn(i, false)).any(|i| to_isbn13(&i) == want);
        if !has {
            continue;
        }
        if let Some(p) = item.get("place") {
            let p = place_tail.replace(p, "").into_owned();
            item.set("place", Some(p));
        }
        item.set("callNumber", None::<String>);
        let list = format!("{isbn} {}", item.get("ISBN").unwrap_or("undefined"));
        item.set("ISBN", Some(list));
        item.tags.clear();
        item.search_done();
        return Some(item);
    }
    None
}

/// A catalogue's records; one whose answer doesn't parse has none, and that is noted.
fn records(l: &mut Lookup, who: &str, body: &str) -> Vec<marc::Record> {
    marcxml::parse(body).unwrap_or_else(|e| {
        l.note_rejected(format!("{who}: {e}"));
        Vec::new()
    })
}
