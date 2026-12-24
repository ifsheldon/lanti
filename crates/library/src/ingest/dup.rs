//! Duplicates (spec 7.2), within one project, in order: the same content hash, DOI, arXiv id
//! (without its version), a book's ISBN — the same paper, not added again; then the same normalised
//! title, first author's family name and year — possibly the same, said but not stopped.

use crate::bibtex::Entry;
use crate::ids::{self, EntryIds};
use crate::item::Item;
use crate::key::fold_search;
use crate::scan::Library;
use std::collections::HashMap;
use std::path::PathBuf;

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

/// Whether an entry is a whole book, which alone its ISBN names.
fn is_book(e: &Entry) -> bool {
    e.kind.eq_ignore_ascii_case("book")
}

/// What an entry is compared by: its identifiers, the ISBN only when it is a book. A chapter and
/// a paper of a proceedings carry their volume's ISBN, as every other in it does: by that, the
/// second paper of a volume was refused as the first.
pub fn entry_ids(e: &Entry) -> EntryIds {
    let mut ids = ids::of_entry(e);
    if !is_book(e) {
        ids.isbns.clear();
    }
    ids
}

/// An item's identifiers: its `ref.bib`'s ([`entry_ids`]), and an arXiv id (with version) from an
/// attachment's URL in `lock.toml` when the entry has none or names no version. An item left to be
/// completed is the book its ISBN names: the ISBN is all that is known of it.
pub fn item_ids(i: &Item) -> EntryIds {
    let mut ids = i.bib.as_ref().map_or_default(|e| if i.incomplete { ids::of_entry(e) } else { entry_ids(e) });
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

type HintKey = (String, String, String);

/// What one item is found by.
#[derive(Default)]
struct Keys {
    /// Which item these are of, and when it had changed last as it was read.
    dir: PathBuf,
    modified: Option<i64>,
    doi: Option<String>,
    arxiv: Option<String>,
    isbns: Vec<String>,
    hint: Option<HintKey>,
    hashes: Vec<String>,
    /// The citation key, ASCII-lowercased (`key::same`).
    key: String,
}

/// The project's items by what the duplicate checks compare (content hash, DOI, arXiv id, ISBN,
/// title key), each to the items' places in the library in order, so the first match is the
/// one a walk over the items would find. Built once per ingest and kept up to date as items are
/// made or change: working the keys out again for every item on every add (regexes over each
/// entry) made importing a `.bib` quadratic, 9.8 s of CPU for 3,000 entries.
#[derive(Default)]
pub struct Index {
    items: Vec<Keys>,
    doi: HashMap<String, Vec<usize>>,
    arxiv: HashMap<String, Vec<usize>>,
    isbn: HashMap<String, Vec<usize>>,
    hint: HashMap<HintKey, Vec<usize>>,
    hash: HashMap<String, Vec<usize>>,
    /// Citation keys, ASCII-lowercased: whether one is taken is a lookup, not a comparison with
    /// every item's key for each candidate a new key tries (60 adds of one base key into 5,000
    /// items spent 18-35 ms making their keys that way, 2-3 ms this way).
    keys: HashMap<String, Vec<usize>>,
}

/// The content hashes of an item's attachments, as `lock.toml` lists them.
fn hashes(i: &Item) -> impl Iterator<Item = &str> {
    i.lock.iter().filter(|e| !e.is_asset()).filter_map(|e| e.hash.as_deref())
}

fn add_to<K: std::hash::Hash + Eq>(map: &mut HashMap<K, Vec<usize>>, k: K, pos: usize) {
    let v = map.entry(k).or_default();
    if let Err(at) = v.binary_search(&pos) {
        v.insert(at, pos);
    }
}

fn remove_from<K: std::hash::Hash + Eq>(map: &mut HashMap<K, Vec<usize>>, k: &K, pos: usize) {
    if let Some(v) = map.get_mut(k) {
        v.retain(|&p| p != pos);
        if v.is_empty() {
            map.remove(k);
        }
    }
}

impl Index {
    pub fn new(lib: &Library) -> Self {
        let mut ix = Index::default();
        ix.follow(lib);
        ix
    }

    /// In step with `lib` after its items were read again or changed places: what each is found
    /// by is worked out anew only for those that are new or have changed.
    pub fn follow(&mut self, lib: &Library) {
        let same = |k: &Keys, i: &Item| k.modified == i.modified && k.dir == i.dir && k.hashes.iter().map(String::as_str).eq(hashes(i));
        if self.items.len() == lib.items.len() && self.items.iter().zip(&lib.items).all(|(k, i)| same(k, i)) {
            return;
        }
        let mut old: HashMap<PathBuf, Keys> = std::mem::take(self).items.into_iter().map(|k| (k.dir.clone(), k)).collect();
        for (pos, item) in lib.items.iter().enumerate() {
            match old.remove(&item.dir).filter(|k| same(k, item)) {
                Some(keys) => self.put(pos, keys),
                None => self.set(pos, item),
            }
        }
    }

    /// The item at `pos` is new (the next place) or has changed: index it as it is now.
    pub fn set(&mut self, pos: usize, item: &Item) {
        let ids = item_ids(item);
        self.put(
            pos,
            Keys {
                dir: item.dir.clone(),
                modified: item.modified,
                doi: ids.doi,
                arxiv: ids.arxiv.map(|(a, _)| a),
                isbns: ids.isbns,
                hint: item.bib.as_ref().and_then(hint_key),
                hashes: hashes(item).map(str::to_string).collect(),
                key: item.key.to_ascii_lowercase(),
            },
        );
    }

    fn put(&mut self, pos: usize, keys: Keys) {
        if pos < self.items.len() {
            let old = std::mem::take(&mut self.items[pos]);
            if let Some(k) = &old.doi {
                remove_from(&mut self.doi, k, pos);
            }
            if let Some(k) = &old.arxiv {
                remove_from(&mut self.arxiv, k, pos);
            }
            for k in &old.isbns {
                remove_from(&mut self.isbn, k, pos);
            }
            if let Some(k) = &old.hint {
                remove_from(&mut self.hint, k, pos);
            }
            for k in &old.hashes {
                remove_from(&mut self.hash, k, pos);
            }
            remove_from(&mut self.keys, &old.key, pos);
        }
        add_to(&mut self.keys, keys.key.clone(), pos);
        if let Some(k) = &keys.doi {
            add_to(&mut self.doi, k.clone(), pos);
        }
        if let Some(k) = &keys.arxiv {
            add_to(&mut self.arxiv, k.clone(), pos);
        }
        for k in &keys.isbns {
            add_to(&mut self.isbn, k.clone(), pos);
        }
        if let Some(k) = &keys.hint {
            add_to(&mut self.hint, k.clone(), pos);
        }
        for k in &keys.hashes {
            add_to(&mut self.hash, k.clone(), pos);
        }
        if pos >= self.items.len() {
            self.items.resize_with(pos + 1, Keys::default);
        }
        self.items[pos] = keys;
    }

    /// Whether an item holds the key `k`, without case ([`crate::key::same`]): what
    /// `Library::is_taken` answers, for the library as indexed.
    pub fn is_taken(&self, k: &str) -> bool {
        self.keys.contains_key(&k.to_ascii_lowercase())
    }

    /// The places of the items holding an attachment with this content hash, in order. Only
    /// `lock.toml`'s hashes are compared: hashing every attachment of a large project on each
    /// add would take seconds.
    pub fn by_hash(&self, hash: &str) -> &[usize] {
        self.hash.get(hash).map_or(&[], Vec::as_slice)
    }

    /// The first item that is the same paper by DOI, arXiv id or ISBN, in that order, other than
    /// the one at `except` (completing an item compares it with the rest, not with itself).
    pub fn by_ids(&self, new: &EntryIds, except: Option<usize>) -> Option<(Rule, usize)> {
        let first = |v: Option<&Vec<usize>>| v.and_then(|v| v.iter().copied().find(|&p| Some(p) != except));
        if let Some(p) = new.doi.as_ref().and_then(|d| first(self.doi.get(d))) {
            return Some((Rule::Doi, p));
        }
        if let Some(p) = new.arxiv.as_ref().and_then(|(a, _)| first(self.arxiv.get(a))) {
            return Some((Rule::Arxiv, p));
        }
        new.isbns.iter().find_map(|n| first(self.isbn.get(n))).map(|p| (Rule::Isbn, p))
    }

    /// The places of items that may be the same paper: the same normalised title, first author
    /// and year.
    pub fn possible(&self, e: &Entry) -> &[usize] {
        hint_key(e).and_then(|k| self.hint.get(&k)).map_or(&[], Vec::as_slice)
    }
}

/// Entries that are the same paper, by the first two or more of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Same {
    /// Their places, in order.
    pub entries: Vec<usize>,
    /// What says so of the second; `None` when only its title, first author and year do.
    pub rule: Option<Rule>,
}

/// The papers that are more than once among `entries`, by the rules adding goes by.
pub fn repeated<'a>(entries: impl Iterator<Item = &'a Entry>) -> Vec<Same> {
    let mut ix = Index::default();
    let mut out: Vec<Same> = Vec::new();
    // Which of `out` an entry is in.
    let mut group: Vec<Option<usize>> = Vec::new();
    for (pos, e) in entries.enumerate() {
        let ids = entry_ids(e);
        let found = ix.by_ids(&ids, None).map(|(rule, p)| (Some(rule), p)).or_else(|| ix.possible(e).first().map(|&p| (None, p)));
        ix.put(pos, Keys { doi: ids.doi, arxiv: ids.arxiv.map(|(a, _)| a), isbns: ids.isbns, hint: hint_key(e), ..Keys::default() });
        group.push(None);
        let Some((rule, first)) = found else { continue };
        let at = group[first].unwrap_or_else(|| {
            out.push(Same { entries: vec![first], rule });
            out.len() - 1
        });
        out[at].entries.push(pos);
        group[first] = Some(at);
        group[pos] = Some(at);
    }
    out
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
    let mut t = fold_search(s);
    t.retain(char::is_alphanumeric);
    t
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
    let family = people.first().map_or_default(|p| letters(&p.family));
    Some((title, family, e.year().unwrap_or_default()))
}
