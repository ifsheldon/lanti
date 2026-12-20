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

use lanti_ref_formats::item::{Item, clean_doi};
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
        match lanti_ref_formats::crossref::import(&body) {
            Ok(i) => i?,
            Err(e) => {
                l.note_rejected(format!("Crossref: {e}"));
                return None;
            }
        }
    } else if body.contains("http://datacite.org/schema") || body.contains("\"agency\": \"DataCite\"") || body.contains("\"providerId\": ") {
        let Some(i) = lanti_ref_formats::datacite::import(&body) else {
            l.note_rejected("DataCite: the answer isn't JSON".into());
            return None;
        };
        i
    } else {
        // Whatever else doi.org's agency sent (CSL-JSON is the last form asked for).
        let Some(mut i) = lanti_ref_formats::csl::import(&body) else {
            l.note_rejected("doi.org: the answer isn't DataCite, Crossref or CSL JSON".into());
            return None;
        };
        fix_control_characters(&mut i);
        i
    };
    // The import translator's completion, then (at the top) the search translator's.
    item.base_done();
    if !child {
        item.search_done();
    }
    Some(item)
}

/// The DOI Content Negotiation translator's repair for CSL-JSON (10.1057/9780230391116.0016:
/// an en dash sent as escaped bytes): a field with C1 control characters is read again as
/// UTF-8 bytes. Where Zotero's `decodeURIComponent` would throw, the field is left as it is.
fn fix_control_characters(item: &mut Item) {
    let bad: Vec<(String, String)> = item.fields().filter(|(_, v)| v.chars().any(|c| ('\u{7f}'..='\u{9f}').contains(&c))).map(|(k, v)| (k.to_string(), v.to_string())).collect();
    for (k, v) in bad {
        if let Some(fixed) = lanti_ref_formats::crossref::redecode(&v) {
            item.set(&k, Some(fixed));
        }
    }
}
