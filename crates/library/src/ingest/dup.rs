//! Duplicates (spec 7.2), within one project, in order: the same content hash, DOI, arXiv id
//! (without its version), ISBN — the same paper, not added again; then the same normalised
//! title, first author's family name and year — possibly the same, said but not stopped.

use crate::bibtex::Entry;
use crate::ids::{self, EntryIds};
use crate::item::Item;
use crate::key::fold_search;
use crate::scan::Library;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Hash,
    Doi,
    Arxiv,
    Isbn,
}

impl Rule {
    /// The plain word reports use.
    pub fn code(self) -> &'static str {
        match self {
            Rule::Hash => "hash",
            Rule::Doi => "doi",
            Rule::Arxiv => "arxiv",
            Rule::Isbn => "isbn",
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            Rule::Hash => "the same file (content hash)",
            Rule::Doi => "the same DOI",
            Rule::Arxiv => "the same arXiv id",
            Rule::Isbn => "the same ISBN",
        }
    }
}

/// The item holding an attachment with this content hash. Only `lock.toml`'s hashes are
/// compared: hashing every attachment of a large project on each add would take seconds.
pub fn by_hash<'a>(lib: &'a Library, hash: &str) -> Option<&'a Item> {
    lib.items.iter().find(|i| i.lock.iter().any(|e| !e.is_asset() && e.hash.as_deref() == Some(hash)))
}

/// An item's identifiers: its `ref.bib`'s, and an arXiv id (with version) from an attachment's
/// URL in `lock.toml` when the entry has none or names no version.
pub fn item_ids(i: &Item) -> EntryIds {
    let mut ids = i.bib.as_ref().map(ids::of_entry).unwrap_or_default();
    for e in i.lock.iter().filter(|e| !e.is_asset()) {
        if let Some((a, v)) = e.url.as_deref().and_then(ids::arxiv_of_url) {
            match &mut ids.arxiv {
                None => ids.arxiv = Some((a, v)),
                Some((have, hv)) if *have == a => *hv = (*hv).max(v),
                Some(_) => {}
            }
        }
    }
    ids
}

/// The first item that is the same paper by DOI, arXiv id or ISBN, in that order.
pub fn by_ids<'a>(lib: &'a Library, new: &EntryIds) -> Option<(Rule, &'a Item)> {
    by_ids_except(lib, new, std::path::Path::new(""))
}

/// [`by_ids`] among the items other than the one in `dir` (completing an item compares it with
/// the rest, not with itself).
pub fn by_ids_except<'a>(lib: &'a Library, new: &EntryIds, dir: &std::path::Path) -> Option<(Rule, &'a Item)> {
    if new.is_empty() {
        return None;
    }
    let all: Vec<(EntryIds, &Item)> = lib.items.iter().filter(|i| i.dir != dir).map(|i| (item_ids(i), i)).collect();
    if let Some(d) = &new.doi
        && let Some((_, i)) = all.iter().find(|(x, _)| x.doi.as_ref() == Some(d))
    {
        return Some((Rule::Doi, i));
    }
    if let Some((a, _)) = &new.arxiv
        && let Some((_, i)) = all.iter().find(|(x, _)| x.arxiv.as_ref().is_some_and(|(b, _)| b == a))
    {
        return Some((Rule::Arxiv, i));
    }
    for n in &new.isbns {
        if let Some((_, i)) = all.iter().find(|(x, _)| x.isbns.contains(n)) {
            return Some((Rule::Isbn, i));
        }
    }
    None
}

/// When the new one names a version of the same arXiv paper and the item has others but not
/// that one (its entry's, and every attachment's in `lock.toml`): (the item's highest, the new
/// one's). The same version among them is an ordinary duplicate, as is an item that names none.
pub fn other_version(item: &Item, new: &EntryIds) -> Option<(u32, u32)> {
    let (a, Some(nv)) = new.arxiv.as_ref()? else { return None };
    let mut have: Vec<u32> = Vec::new();
    if let Some((b, v)) = item.bib.as_ref().map(ids::of_entry).and_then(|i| i.arxiv)
        && b == *a
    {
        have.extend(v);
    }
    for e in item.lock.iter().filter(|e| !e.is_asset()) {
        if let Some((b, Some(v))) = e.url.as_deref().and_then(ids::arxiv_of_url)
            && b == *a
        {
            have.push(v);
        }
    }
    let highest = *have.iter().max()?;
    (!have.contains(nv)).then_some((highest, *nv))
}

fn letters(s: &str) -> String {
    fold_search(s).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// What the hint compares: the title's letters and digits (case, accents, spaces and punctuation
/// ignored), the first author's (else editor's) family name, the year. `None` without a title.
fn hint_key(e: &Entry) -> Option<(String, String, String)> {
    let title = letters(&e.title()?);
    if title.is_empty() {
        return None;
    }
    let people = {
        let a = e.authors();
        if a.is_empty() { e.editors() } else { a }
    };
    let family = people.first().map(|p| letters(&p.family)).unwrap_or_default();
    Some((title, family, e.year().unwrap_or_default()))
}

/// Items that may be the same paper: the same normalised title, first author and year.
pub fn possible<'a>(lib: &'a Library, e: &Entry) -> Vec<&'a Item> {
    let Some(k) = hint_key(e) else { return Vec::new() };
    lib.items.iter().filter(|i| i.bib.as_ref().and_then(hint_key).as_ref() == Some(&k)).collect()
}
