//! An ISBN through the catalogues Zotero's search asks, in Zotero's order, each only for the
//! ISBNs it takes, until one has a record.
//!
//! Zotero runs every search translator whose `detectSearch` accepts the ISBN, sorted by
//! `priority` (lower first) and, on equal priority, by label (`Zotero.Translators` sorts its
//! cache so, and the search's own sort is stable), and moves to the next while one returns no
//! item. [`SOURCES`] is that list for ISBNs; the ones left out are named there, with why.
//!
//! Here: the Library of Congress and K10plus (the union catalogue of German libraries), both
//! over SRU with MARCXML answers. A port of Zotero's "Library of Congress ISBN" translator
//! (`Library of Congress ISBN.js`, by Sebastian Karcher; the file states no copyright line)
//! and "K10plus ISBN" translator (`K10plus ISBN.js`), Copyright © 2015 Philipp Zumstein.
//! Licensed under the GNU Affero General Public License, version 3 or later. Left out:
//! K10plus's table-of-contents PDF attachment.

mod bnf;
mod libris;
mod poland;
mod sbn;
mod who;

use super::Lookup;
use lanti_ref_formats::ids::{clean_isbn, to_isbn13};
use lanti_ref_formats::item::Item;
use lanti_ref_formats::marc;
use lanti_ref_formats::marcxml;
use regex::Regex;
use std::sync::OnceLock;

/// One catalogue: the ISBNs it takes (`detectSearch`, given the ISBN as `ZU.cleanISBN` leaves
/// it: ten or thirteen characters, as written) and its search.
struct Source {
    accepts: fn(&str) -> bool,
    search: fn(&mut Lookup, &str) -> Option<Item>,
}

fn any(_: &str) -> bool {
    true
}

/// Zotero's ISBN search translators in the order it tries them (priority, then label):
///
/// - 96 WHO: the WHO's own ISBNs (978-92-4).
/// - 97 Library of Congress ISBN: every ISBN.
/// - 98 BnF ISBN: every ISBN.
/// - 98 Câmara Brasileira do Livro ISBN (Brazilian ISBNs): left out. Its search service needs
///   an API key, sent with the Origin and Referer of the CBL's own web site.
/// - 98 LIBRIS ISBN: Swedish ISBNs (group 91).
/// - 98 National Library of Poland ISBN: Polish ISBNs (group 83).
/// - 98 OPAC SBN: Italian ISBNs (group 88, 979-12).
/// - 99 Gemeinsamer Bibliotheksverbund ISBN: a placeholder that takes nothing.
/// - 99 K10plus ISBN: every ISBN.
/// - 100 Open WorldCat: left out. It scrapes a session token from WorldCat's web page (falling
///   back to the Internet Archive's copy of it), sends it as a cookie with a forged Referer,
///   and decrypts the obfuscated answers.
///
/// No other search translator takes an ISBN (Lulu's is disabled).
const SOURCES: &[Source] = &[
    Source { accepts: who::accepts, search: who::search },
    Source { accepts: any, search: loc },
    Source { accepts: any, search: bnf::search },
    Source { accepts: libris::accepts, search: libris::search },
    Source { accepts: poland::accepts, search: poland::search },
    Source { accepts: sbn::accepts, search: sbn::search },
    Source { accepts: any, search: k10plus },
];

pub fn search(l: &mut Lookup, isbn: &str) -> Option<Item> {
    let Some(clean) = clean_isbn(isbn, false) else {
        l.note_rejected(format!("{isbn} isn't a valid ISBN"));
        return None;
    };
    let mut item = SOURCES.iter().filter(|s| (s.accepts)(&clean)).find_map(|s| (s.search)(l, &clean))?;
    // The MARC port now reads a record's 5xx notes (a file's MARC records keep them). Zotero
    // saves them as child notes, and the entries the lookups were matched against (Zotero's
    // BibTeX export of the looked-up items, spec 7) have none: a lookup's entry stays as it was.
    item.notes.clear();
    Some(item)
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
    let place_tail = lanti_ref_formats::pattern::re(&PLACE_TAIL, r"\[?u\.[\s\u{a0}]?a\.\]?\s*$");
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
