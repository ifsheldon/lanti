//! What a list of items shows of each one (the app's table): its columns as clean text, the keys
//! it sorts by and the folded text metadata search looks in, worked out once per item. Sorting
//! and filtering a 5000-item project on each keystroke is then comparisons only: building the
//! haystack is most of `search::matches`'s cost, and doing it per keystroke for 5000 items
//! would not fit in a frame. The columns shown only when picked aren't kept here
//! ([`Column::text`]), but for the two a list is also filtered by ([`crate::facet`]).

use crate::Collection;
use crate::bibtex::{Entry, VENUES};
use crate::columns::Date;
pub use crate::columns::Column;
use crate::item::Item;
use crate::item_type::ItemType;
use crate::key::fold_search;
use crate::names::{Person, is_han};
use crate::search;
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Whether the item has its attachment, as a list marks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attached {
    /// No attachment at all (an item that records a book, say).
    None,
    /// An attachment is on disk.
    OnDisk,
    /// `lock.toml` lists one, but none is on disk (a project shared without its PDFs).
    Missing,
}

/// One item's row.
#[derive(Clone, Debug)]
pub struct Listing {
    /// The clean title; the citation key when there is none.
    pub title: String,
    /// Family names, comma-separated (a Chinese name whole), the first six.
    pub authors: String,
    pub year: String,
    pub venue: String,
    pub tags: String,
    /// The day it came in on this computer's clock (`2026-12-20`), from `metadata.toml`'s `added`.
    pub added: String,
    /// What it is; `None` without a `ref.bib` that reads.
    pub item_type: Option<ItemType>,
    pub attached: Attached,
    /// Ingest left it to be completed (`Item::incomplete`).
    pub incomplete: bool,
    /// [`search::haystack`]: what metadata search looks in, folded, and its Chinese as pinyin.
    pub hay: search::Hay,
    /// Everybody `authors` is made from, by their whole names, a line each.
    pub(crate) people: String,
    pub(crate) language: String,
    pub(crate) publisher: String,
    title_key: String,
    author_key: String,
    venue_key: String,
    tags_key: String,
    year_num: Option<u32>,
    /// `added` whole (an RFC 3339 time sorts as text), so items added the same day keep their order.
    added_key: String,
}

/// How a list names a person: a Chinese name whole (张三), any other by its family name.
fn short_name(p: &Person) -> String {
    if p.family.is_empty() || p.family.chars().next().is_some_and(is_han) {
        p.display()
    } else if p.von.is_empty() {
        p.family.clone()
    } else {
        format!("{} {}", p.von, p.family)
    }
}

/// A person's whole name, as a list by family name has it: "Vaswani, Ashish", 张三.
fn whole_name(p: &Person) -> String {
    if p.family.chars().next().is_some_and(is_han) { p.display() } else { p.family_first() }
}

/// Whose work an entry is, as a line of text names it: "Vaswani", "Hinton and Salakhutdinov",
/// "Vaswani et al.".
pub fn short_people(e: &Entry) -> String {
    match e.people().as_slice() {
        [] => String::new(),
        [one] => short_name(one),
        [one, two] => format!("{} and {}", short_name(one), short_name(two)),
        [one, ..] => format!("{} et al.", short_name(one)),
    }
}

pub fn listing(item: &Item) -> Listing {
    let e = item.bib.as_ref();
    // Each name list parsed and the title cleaned once, for the columns and the haystack alike.
    let credits = e.map_or_default(Entry::credits);
    let people = credits.people();
    let clean_title = e.and_then(Entry::title);
    let mut fields = e.map_or_default(search::hay_fields);
    let hay = search::haystack_of(item, clean_title.as_deref(), &fields, &credits);
    // `Entry::venue`'s order, from the fields cleaned for the haystack (taken: they aren't
    // used again).
    let mut field = |name: &str| search::HAY_FIELDS.iter().position(|f| *f == name).and_then(|i| fields.get_mut(i)?.take());
    let venue = VENUES.into_iter().find_map(&mut field).unwrap_or_default();
    let mut authors: Vec<String> = people.iter().take(6).map(short_name).collect();
    if people.len() > 6 {
        authors.push("…".into());
    }
    let authors = authors.join(", ");
    let title = clean_title.unwrap_or_else(|| item.key.clone());
    let year = e.and_then(Entry::year).unwrap_or_default();
    let tags = item.tags.join(", ");
    // What isn't a date is shown as it is.
    let added = Column::Added.date(item, None).map_or_else(|| item.added.clone().unwrap_or_default(), Date::text);
    // What `item.attachments()` would say, without building it: every file on disk is an
    // attachment, and without one the lock's entries outside `assets/` are the missing ones.
    let attached = if !item.files.is_empty() {
        Attached::OnDisk
    } else if item.lock.iter().all(crate::LockEntry::is_asset) {
        Attached::None
    } else {
        Attached::Missing
    };
    Listing {
        title_key: fold_search(&title),
        author_key: people.first().map_or_default(|p| fold_search(&format!("{} {}", p.family, p.given))),
        venue_key: fold_search(&venue),
        tags_key: fold_search(&tags),
        year_num: year.parse().ok(),
        added_key: item.added.clone().unwrap_or_default(),
        hay,
        people: people.iter().map(whole_name).collect::<Vec<_>>().join("\n"),
        language: Column::Language.text(item, None),
        publisher: Column::Publisher.text(item, None),
        title,
        authors,
        year,
        venue,
        tags,
        added,
        item_type: e.map(ItemType::of),
        attached,
        incomplete: item.incomplete,
    }
}

/// `a` against `b` by one of the columns a [`Listing`] keeps ready, ascending.
fn compare(a: &Listing, b: &Listing, column: Column) -> Ordering {
    match column {
        Column::Authors => a.author_key.cmp(&b.author_key),
        Column::Year => a.year_num.cmp(&b.year_num),
        Column::Venue => a.venue_key.cmp(&b.venue_key),
        Column::Tags => a.tags_key.cmp(&b.tags_key),
        Column::Added => a.added_key.cmp(&b.added_key),
        _ => a.title_key.cmp(&b.title_key),
    }
}

fn is_empty(l: &Listing, column: Column) -> bool {
    match column {
        Column::Authors => l.author_key.is_empty(),
        Column::Year => l.year_num.is_none(),
        Column::Venue => l.venue_key.is_empty(),
        Column::Tags => l.tags_key.is_empty(),
        Column::Added => l.added.is_empty(),
        _ => l.title_key.is_empty(),
    }
}

/// What an item sorts by in a column its [`Listing`] doesn't keep: a number (its own, a date's,
/// or the one its text starts with), then the folded text. `None` when it has nothing there.
fn key_of(item: &Item, row: &Listing, column: Column, last_read: Option<i64>) -> Option<(i64, String)> {
    match column {
        // To the second, so what was changed or opened the same day keeps its order.
        Column::Modified => item.modified.map(|t| (t, String::new())),
        Column::LastRead => last_read.map(|t| (t, String::new())),
        Column::Attachment => match row.attached {
            Attached::OnDisk => Some((0, String::new())),
            Attached::Missing => Some((1, String::new())),
            Attached::None => None,
        },
        c => {
            if let Some(d) = c.date(item, last_read) {
                return Some((i64::from(d.first()), String::new()));
            }
            let text = c.text(item, last_read);
            if text.is_empty() {
                return None;
            }
            let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
            let n = if c.is_number() { digits.parse().unwrap_or(i64::MAX) } else { 0 };
            Some((n, fold_search(&text)))
        }
    }
}

/// What a table is sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub column: Column,
    pub descending: bool,
}

/// The rows' indices (`rows` made of `items`, in their order), sorted. The rows without a value in the
/// column are last the way it is sorted to start with ([`Column::starts_descending`]) and first the
/// other way, as Zotero has them: a list turned round is turned round whole. `last_read`: when an
/// item's paper was last opened (Unix seconds).
pub fn sorted(items: &[Item], rows: &[Listing], Sort { column, descending }: Sort, last_read: impl Fn(&Item) -> Option<i64>) -> Vec<usize> {
    let ready = matches!(column, Column::Title | Column::Authors | Column::Year | Column::Venue | Column::Tags | Column::Added);
    // The other columns' keys are worked out here, once per item.
    let keys: Vec<Option<(i64, String)>> = if ready { Vec::new() } else { items.iter().zip(rows).map(|(it, r)| key_of(it, r, column, last_read(it))).collect() };
    let turned = |o: Ordering, by: bool| if by { o.reverse() } else { o };
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&i, &j| {
        let (a, b) = (&rows[i], &rows[j]);
        let (none_a, none_b, o) = if ready { (is_empty(a, column), is_empty(b, column), compare(a, b, column)) } else { (keys[i].is_none(), keys[j].is_none(), keys[i].cmp(&keys[j])) };
        turned(none_a.cmp(&none_b), descending != column.starts_descending())
            .then_with(|| turned(o, descending))
            // Ties by title, A to Z either way.
            .then_with(|| a.title_key.cmp(&b.title_key))
    });
    order
}

/// Every tag in the items and how many items carry it, by tag.
pub(crate) fn tag_counts(items: &[Item]) -> Vec<(String, usize)> {
    let mut by: BTreeMap<&str, usize> = BTreeMap::new();
    for i in items {
        for t in &i.tags {
            *by.entry(t.as_str()).or_default() += 1;
        }
    }
    by.into_iter().map(|(t, n)| (t.to_string(), n)).collect()
}

/// One collection in a project's tree: its path (`/`-separated, as `search::Filter::collection`
/// takes it), its depth and name, and how many items are in it or below it (one there twice, by
/// links, is one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollectionNode {
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub count: usize,
    pub has_children: bool,
}

/// The collections `item` is in, by itself or its links, and those above them: each once.
pub fn above_all(item: &Item) -> Vec<&[String]> {
    let mut out: Vec<&[String]> = Vec::new();
    for c in item.collections() {
        for d in 1..=c.len() {
            if !out.contains(&&c[..d]) {
                out.push(&c[..d]);
            }
        }
    }
    out
}

/// A collection's path as the tree sorts it: each name without case, then as it is.
fn sort_key(parts: &[String]) -> Vec<String> {
    parts
        .iter()
        .map(|p| {
            let mut k = p.to_lowercase();
            k.push('\u{0}');
            k.push_str(p);
            k
        })
        .collect()
}

/// The collection tree, depth first, siblings by name (without case): every collection folder
/// the scan found (`Library::collections`, empty ones too) and every item's.
pub(crate) fn collection_tree(items: &[Item], folders: &[Collection]) -> Vec<CollectionNode> {
    // Path parts to (count); a BTreeMap over the parts walks the tree depth first.
    let mut by: BTreeMap<Vec<String>, usize> = BTreeMap::new();
    for f in folders {
        for d in 1..=f.len() {
            by.entry(sort_key(&f[..d])).or_default();
        }
    }
    for i in items {
        for c in above_all(i) {
            *by.entry(sort_key(c)).or_default() += 1;
        }
    }
    let keys: Vec<(Vec<String>, usize)> = by.into_iter().collect();
    keys.iter()
        .enumerate()
        .map(|(n, (parts, count))| {
            let real: Vec<&str> = parts.iter().map(|p| p.split_once('\u{0}').map_or(p.as_str(), |(_, r)| r)).collect();
            let has_children = keys.get(n + 1).is_some_and(|(next, _)| next.len() > parts.len() && next[..parts.len()] == parts[..]);
            CollectionNode { path: real.join("/"), name: real.last().map_or_default(std::string::ToString::to_string), depth: real.len() - 1, count: *count, has_children }
        })
        .collect()
}
