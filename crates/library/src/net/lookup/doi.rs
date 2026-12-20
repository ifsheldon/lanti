//! A DOI through doi.org's content negotiation: one request that asks for DataCite JSON,
//! Crossref's UNIXREF XML or CSL-JSON, and the reply read by what it turns out to be.
//!
//! A port of Zotero's "DOI Content Negotiation" search translator (`DOI Content
//! Negotiation.js`), Copyright © 2019 Sebastian Karcher. Licensed under the GNU Affero General
//! Public License, version 3 or later.
//!
//! All three forms are needed (measured on Crossref, DataCite, mEDRA and JaLC DOIs): Crossref and
//! mEDRA answer UNIXREF, DataCite answers its JSON, and JaLC answers CSL-JSON only; asking every
//! agency for CSL-JSON alone would lose what UNIXREF and DataCite JSON carry and the translators
//! read (Crossref's abstracts, licences, ISBN lists and the posted-content type; DataCite's
//! subjects, which become keywords).

use super::item::Item;
use super::{Lookup, encode_uri_component};

/// What Zotero asks doi.org for, in its order of preference.
pub const ACCEPT: &str = "application/vnd.datacite.datacite+json, application/vnd.crossref.unixref+xml, application/vnd.citationstyles.csl+json";

/// The item for a DOI, before the search translator's clean-up; `None` when doi.org has none.
/// `child` is true when another translator asked (arXiv's, for a paper's published version):
/// the item then gets only a child's clean-up.
pub fn search(l: &mut Lookup, doi: &str, child: bool) -> Option<Item> {
    let doi = clean_doi(doi)?;
    let body = l.get(&format!("https://doi.org/{}", encode_uri_component(&doi)), ACCEPT)?;
    let mut item = if body.contains("<crossref") {
        match super::crossref::import(&body) {
            Ok(i) => i?,
            Err(e) => {
                l.note_rejected(format!("Crossref: {e}"));
                return None;
            }
        }
    } else if body.contains("http://datacite.org/schema") || body.contains("\"agency\": \"DataCite\"") || body.contains("\"providerId\": ") {
        let Some(i) = super::datacite::import(&body) else {
            l.note_rejected("DataCite: the answer isn't JSON".into());
            return None;
        };
        i
    } else {
        // Whatever else doi.org's agency sent (CSL-JSON is the last form asked for).
        let Some(i) = super::csl::import(&body) else {
            l.note_rejected("doi.org: the answer isn't DataCite, Crossref or CSL JSON".into());
            return None;
        };
        i
    };
    // The import translator's completion, then (at the top) the search translator's.
    item.base_done();
    if !child {
        item.search_done();
    }
    Some(item)
}

/// `ZU.cleanDOI`: the DOI in the string, without a trailing bracket that closes one before it.
pub fn clean_doi(s: &str) -> Option<String> {
    let s = if s.starts_with("http:") || s.starts_with("https:") { super::percent_decode(s).unwrap_or_else(|| s.to_string()) } else { s.to_string() };
    let s = match (s.find("%3C"), s.find("%3E")) {
        (Some(a), Some(b)) if a < b => s.replace("%3C", "<").replace("%3E", ">"),
        _ => s,
    };
    // `10(?:\.[0-9]{4,})?\/[^\s]*[^\s\.,]`
    let b = s.as_bytes();
    let mut start = 0;
    while let Some(i) = s.get(start..).and_then(|t| t.find("10")).map(|i| i + start) {
        let mut j = i + 2;
        if b.get(j) == Some(&b'.') {
            let k = b[j + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
            if k >= 4 {
                j += 1 + k;
            }
        }
        if b.get(j) == Some(&b'/') {
            let rest = s.get(j + 1..).unwrap_or_default();
            let run: &str = rest.split(char::is_whitespace).next().unwrap_or_default();
            let run = run.trim_end_matches(['.', ',']);
            if !run.is_empty() {
                let mut doi = format!("{}/{run}", s.get(i..j).unwrap_or_default());
                if let Some(close) = doi.chars().last().filter(|c| matches!(c, ']' | ')' | '}')) {
                    let open = match close {
                        ']' => '[',
                        ')' => '(',
                        _ => '{',
                    };
                    let before = s.get(..i).unwrap_or_default();
                    // `None` (not there) orders before any place, as -1 does in the translator.
                    if before.rfind(open) > before.rfind(close) {
                        doi.pop();
                    }
                }
                return Some(doi);
            }
        }
        start = i + 1;
    }
    None
}
