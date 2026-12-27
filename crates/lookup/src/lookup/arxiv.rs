//! An arXiv id through arXiv's API (one Atom query), and, when arXiv knows the paper's
//! published DOI, the journal's volume, issue, pages and date from doi.org (a second request):
//! the search part of Zotero's "arXiv.org" translator, whose reading of the answer is
//! [`ref_formats::arxiv`].

use ref_formats::arxiv::{self, Answer};
use ref_formats::item::Item;
use super::{Lookup, encode_uri_component};

/// The item for an arXiv id (with or without its version), after the search translator's
/// clean-up; `None` when arXiv has no such paper.
pub fn search(l: &mut Lookup, id: &str) -> Option<Item> {
    let body = l.get(&format!("https://export.arxiv.org/api/query?id_list={}&max_results=1", encode_uri_component(id)), "application/atom+xml")?;
    let (mut item, published) = match arxiv::read(&body) {
        Ok(Answer::Paper { item, published }) => (item, published),
        Ok(Answer::Nothing) => return None,
        Ok(Answer::Refused(why)) => {
            l.note_rejected(format!("arXiv refused {id}: {why}"));
            return None;
        }
        Err(e) => {
            l.note_rejected(format!("arXiv: {e}"));
            return None;
        }
    };
    // The published version: its type and where it appeared (DOI Content Negotiation as a
    // child translator). If that fails the preprint is kept as it is.
    if let Some(p) = published.and_then(|doi| super::doi::search(l, &doi, true)) {
        item.item_type.clone_from(&p.item_type);
        for f in ["volume", "issue", "pages", "date", "ISSN"] {
            item.set(f, p.get(f));
        }
        if p.has("publicationTitle") {
            item.set("publicationTitle", p.get("publicationTitle"));
            item.set("journalAbbreviation", p.get("journalAbbreviation"));
        }
    }
    item.search_done();
    Some(item)
}
