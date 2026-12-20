//! Listing filters and metadata search, in memory (spec 15: no index engine for metadata).

use crate::item::Item;
use crate::key::fold_search;
use crate::names::Person;

/// `lib list`'s filters; every one given must hold.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    /// A collection and everything under it: `a/b` matches `a/b` and `a/b/c`, not `a/bc`.
    pub collection: Option<String>,
    /// Each of these tags, exactly.
    pub tags: Vec<String>,
    /// Part of an author's or editor's name, without case or diacritics.
    pub author: Option<String>,
    /// Years from..=to (either open).
    pub years: Option<(Option<u32>, Option<u32>)>,
}

/// `2017`, `2015-2018`, `2015-` or `-2018`.
pub fn parse_years(s: &str) -> Option<(Option<u32>, Option<u32>)> {
    let num = |t: &str| -> Option<Option<u32>> {
        let t = t.trim();
        if t.is_empty() { Some(None) } else { t.parse().ok().map(Some) }
    };
    match s.split_once('-') {
        Some((a, b)) => {
            let r = (num(a)?, num(b)?);
            (r != (None, None)).then_some(r)
        }
        None => {
            let y = num(s)??;
            Some((Some(y), Some(y)))
        }
    }
}

impl Filter {
    pub fn matches(&self, item: &Item) -> bool {
        if let Some(c) = &self.collection {
            let want: Vec<&str> = c.split('/').filter(|p| !p.is_empty()).collect();
            if item.collection.len() < want.len() || item.collection.iter().zip(&want).any(|(a, b)| a != b) {
                return false;
            }
        }
        if !self.tags.iter().all(|t| item.tags.contains(t)) {
            return false;
        }
        if let Some(a) = &self.author {
            let want = fold_search(a);
            let Some(e) = &item.bib else { return false };
            if !e.authors().iter().chain(e.editors().iter()).any(|p| fold_search(&p.search_text()).contains(&want)) {
                return false;
            }
        }
        if let Some((from, to)) = self.years {
            let Some(y) = item.bib.as_ref().and_then(super::bibtex::Entry::year).and_then(|y| y.parse::<u32>().ok()) else { return false };
            if from.is_some_and(|f| y < f) || to.is_some_and(|t| y > t) {
                return false;
            }
        }
        true
    }
}

/// What metadata search looks in: title, authors and editors, year, venue, tags and key, folded.
pub fn haystack(item: &Item) -> String {
    let e = item.bib.as_ref();
    let title = e.and_then(super::bibtex::Entry::title);
    let (authors, editors) = e.map(|e| (e.authors(), e.editors())).unwrap_or_default();
    let fields = e.map(hay_fields).unwrap_or_default();
    haystack_of(item, title.as_deref(), &fields, &authors, &editors)
}

/// The fields besides the title that search looks in, in this order (`hay_fields`).
pub(crate) const HAY_FIELDS: [&str; 9] = ["year", "journal", "journaltitle", "booktitle", "series", "publisher", "howpublished", "school", "institution"];

/// [`HAY_FIELDS`], each cleaned.
pub(crate) fn hay_fields(e: &crate::Entry) -> Vec<Option<String>> {
    HAY_FIELDS.iter().map(|f| e.clean(f)).collect()
}

/// [`haystack`] from what the caller has worked out already (the entry's clean title, its
/// [`hay_fields`], its authors and editors): parsing names is most of a row's cost, and
/// `listing` needs them too.
pub(crate) fn haystack_of(item: &Item, title: Option<&str>, fields: &[Option<String>], authors: &[Person], editors: &[Person]) -> String {
    let mut s = String::new();
    let mut add = |t: &str| {
        s.push_str(t);
        s.push('\n');
    };
    add(&item.key);
    for t in &item.tags {
        add(t);
    }
    if item.bib.is_some() {
        if let Some(t) = title {
            add(t);
        }
        for v in fields.iter().flatten() {
            add(v);
        }
        for p in authors.iter().chain(editors) {
            add(&p.search_text());
        }
    }
    fold_search(&s)
}

/// Whether every word is in the item's metadata (without case or diacritics).
pub fn matches(item: &Item, words: &[String]) -> bool {
    let words: Vec<String> = words.iter().map(|w| fold_search(w)).collect();
    hay_matches(&haystack(item), &words)
}

/// A query's words, folded as the haystack is: what `hay_matches` takes.
pub fn query_words(query: &str) -> Vec<String> {
    query.split_whitespace().map(fold_search).collect()
}

/// Whether every one of `words` (folded: `query_words`) is in `hay` (a `haystack`, kept from
/// before): `matches` for a list that searches the same items on every keystroke.
pub fn hay_matches(hay: &str, words: &[String]) -> bool {
    words.iter().all(|w| hay.contains(w.as_str()))
}
