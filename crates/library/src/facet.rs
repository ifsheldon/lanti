//! What a list of items can be filtered by besides dates: the values one thing (a [`Facet`]) has
//! among the items, how many items have each, and which are picked. The app's table and
//! `lib list` both go by this, through [`Filter`](crate::search::Filter).
//!
//! Nothing is kept between two calls: with 10,000 items and 5,000 authors, the values and their
//! counts take 5 ms, from what each row has ready ([`Listing`]).

use crate::FileKind;
use crate::columns::Column;
use crate::item::Item;
use crate::item_type::ItemType;
use crate::key::fold_search;
use crate::listing::{Attached, Listing};
use crate::names::{self, is_han};
use crate::reading::ReadingStatus;
use crate::search::{Hay, Query};
use std::cmp::Reverse;
use std::collections::HashMap;

/// A thing to filter by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Facet {
    Tags,
    /// The people the authors column shows: the editors where there are no authors. Each spelling
    /// of a name is its own value: two people can share initials, and one merged wrongly can't be
    /// told from the list.
    Authors,
    Venue,
    /// What the items are ([`ItemType`]); a text picked of it is a BibTeX entry type.
    ItemType,
    Status,
    Pdf,
    Annotations,
    Language,
    Publisher,
}

impl Facet {
    /// All of them, in the order a menu offers them.
    pub const ALL: [Facet; 9] = [Facet::Tags, Facet::Authors, Facet::Venue, Facet::ItemType, Facet::Status, Facet::Pdf, Facet::Annotations, Facet::Language, Facet::Publisher];

    /// The column that shows it; the reading status has none.
    pub fn column(self) -> Option<Column> {
        Some(match self {
            Facet::Tags => Column::Tags,
            Facet::Authors => Column::Authors,
            Facet::Venue => Column::Venue,
            Facet::ItemType => Column::ItemType,
            Facet::Status => return None,
            Facet::Pdf => Column::Attachment,
            Facet::Annotations => Column::Annotations,
            Facet::Language => Column::Language,
            Facet::Publisher => Column::Publisher,
        })
    }

    /// The values it can have, in their own order, when they are the same few in every project;
    /// empty for one whose values are what the items say.
    pub fn fixed(self) -> &'static [Value] {
        match self {
            Facet::Status => &[Value::Status(ReadingStatus::Unread), Value::Status(ReadingStatus::Reading), Value::Status(ReadingStatus::Read)],
            Facet::Pdf => &[Value::Pdf(Attached::OnDisk), Value::Pdf(Attached::None), Value::Pdf(Attached::Missing)],
            Facet::Annotations => &[Value::Annotated(true), Value::Annotated(false)],
            Facet::Tags | Facet::Authors | Facet::Venue | Facet::ItemType | Facet::Language | Facet::Publisher => &[],
        }
    }

    /// What `item` says of it: none for one with fixed values. `row` is asked for only when the
    /// item itself doesn't have it ready.
    fn texts<'a>(self, item: &'a Item, row: impl Fn() -> &'a Listing) -> impl Iterator<Item = &'a str> {
        let (many, lines): (&[String], &str) = match self {
            Facet::Tags => (&item.tags, ""),
            Facet::Authors => (&[], &row().people),
            Facet::Venue => (&[], &row().venue),
            Facet::ItemType => (&[], item.bib.as_ref().map_or("", |e| &e.kind)),
            Facet::Language => (&[], &row().language),
            Facet::Publisher => (&[], &row().publisher),
            Facet::Status | Facet::Pdf | Facet::Annotations => (&[], ""),
        };
        many.iter().map(String::as_str).chain(lines.split('\n')).filter(|t| !t.is_empty())
    }

    /// Whether `item` says nothing of it.
    pub(crate) fn is_empty<'a>(self, item: &'a Item, row: impl Fn() -> &'a Listing) -> bool {
        self.texts(item, row).next().is_none()
    }
}

/// One value of a [`Facet`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// The item has none: no tags, nobody, no venue.
    Empty,
    /// What the item says; the same in any case (`NLP` and `nlp`).
    Text(String),
    Type(ItemType),
    /// Whether it has a PDF ([`Attached::Missing`]: `lock.toml` lists one that isn't there).
    Pdf(Attached),
    /// Whether it has annotations.
    Annotated(bool),
    Status(ReadingStatus),
}

impl Value {
    fn same(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Text(a), Value::Text(b)) => same_text(a, b),
            _ => self == other,
        }
    }
}

/// `s` without case, as two spellings of one value are compared.
fn lower(s: &str) -> impl Iterator<Item = char> {
    s.chars().flat_map(char::to_lowercase)
}

fn same_text(a: &str, b: &str) -> bool {
    // 40 authors picked in a list of 10,000 items are 2 million pairs, nearly all told apart by
    // their first letter: 6 ms this way, 36 with `lower` for every letter.
    let plain = |c: char| c.is_ascii() || is_han(c);
    let (mut x, mut y) = (a.chars(), b.chars());
    loop {
        let (left_a, left_b) = (x.as_str(), y.as_str());
        match (x.next(), y.next()) {
            (Some(p), Some(q)) if p.eq_ignore_ascii_case(&q) => {}
            (Some(p), Some(q)) if !(plain(p) && plain(q)) => return lower(left_a).eq(lower(left_b)),
            (p, q) => return p == q,
        }
    }
}

/// Whether the item has a PDF or a book: [`Listing::attached`] counts any attachment.
fn pdf(item: &Item) -> Attached {
    if item.files.iter().any(|f| FileKind::of_name(f).is_some()) {
        Attached::OnDisk
    } else if item.lock.iter().any(|e| !e.is_asset() && FileKind::of_name(&e.name).is_some()) {
        Attached::Missing
    } else {
        Attached::None
    }
}

/// What is picked of one facet: an item with any of the values passes, or with every one of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picked {
    pub facet: Facet,
    /// None picked: every item passes.
    pub values: Vec<Value>,
    /// Every value, not any (for tags: an item can have several).
    pub every: bool,
}

impl Picked {
    pub fn any(facet: Facet, values: Vec<Value>) -> Picked {
        Picked { facet, values, every: false }
    }

    /// Pick `value`, or let it go when it is picked.
    pub fn toggle(&mut self, value: &Value) {
        let before = self.values.len();
        self.values.retain(|v| !v.same(value));
        if self.values.len() == before {
            self.values.push(value.clone());
        }
    }

    /// `row` and `status` are asked for only by a value that needs them.
    pub(crate) fn passes<'a>(&self, item: &'a Item, row: impl Fn() -> &'a Listing, status: impl Fn(&Item) -> Option<ReadingStatus>) -> bool {
        if self.values.is_empty() {
            return true;
        }
        let said: Vec<&str> = self.facet.texts(item, &row).collect();
        let has = |v: &Value| match v {
            Value::Empty => said.is_empty(),
            Value::Text(t) => said.iter().any(|s| same_text(s, t)),
            Value::Type(t) => row().item_type == Some(*t),
            Value::Pdf(p) => pdf(item) == *p,
            Value::Annotated(yes) => (item.annotation_count > 0) == *yes,
            Value::Status(s) => status(item) == Some(*s),
        };
        if self.every { self.values.iter().all(has) } else { self.values.iter().any(has) }
    }
}

/// A value in the list to pick from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counted {
    pub value: Value,
    /// How many of the items counted have it.
    pub count: usize,
    pub picked: bool,
}

/// `facet`'s values among `items` (`rows` theirs, in their order), each with how many of the
/// `counted` ones have it; one that none has is left out unless it is `picked`. "Empty" comes
/// first, then the picked ones, then the rest, the most common first; fixed values keep their
/// own order.
pub(crate) fn values(facet: Facet, items: &[Item], rows: &[Listing], picked: &[Value], counted: impl Fn(usize) -> bool, status: impl Fn(&Item) -> Option<ReadingStatus>) -> Vec<Counted> {
    let is_picked = |v: &Value| picked.iter().any(|p| p.same(v));
    let mut out: Vec<Counted> = if facet == Facet::ItemType {
        types(rows, counted)
    } else if facet.fixed().is_empty() {
        texts(facet, items, rows, picked, counted)
    } else {
        let items: Vec<&Item> = items.iter().enumerate().filter(|(i, _)| counted(*i)).map(|(_, item)| item).collect();
        let count = |v: &Value| match v {
            Value::Pdf(p) => items.iter().filter(|i| pdf(i) == *p).count(),
            Value::Annotated(yes) => items.iter().filter(|i| (i.annotation_count > 0) == *yes).count(),
            Value::Status(s) => items.iter().filter(|i| status(i) == Some(*s)).count(),
            Value::Empty | Value::Text(_) | Value::Type(_) => 0,
        };
        facet.fixed().iter().map(|v| Counted { value: v.clone(), count: count(v), picked: false }).collect()
    };
    for v in &mut out {
        v.picked = is_picked(&v.value);
    }
    out.retain(|v| v.count > 0 || v.picked);
    if facet.fixed().is_empty() {
        out.sort_by_cached_key(|v| {
            let text = match &v.value {
                Value::Text(t) => fold_search(t),
                Value::Type(t) => fold_search(t.id()),
                _ => String::new(),
            };
            (v.value != Value::Empty, !v.picked, Reverse(v.count), text)
        });
    }
    out
}

/// [`values`] of the item type.
fn types(rows: &[Listing], counted: impl Fn(usize) -> bool) -> Vec<Counted> {
    let counted: Vec<Option<ItemType>> = rows.iter().enumerate().filter(|(i, _)| counted(*i)).map(|(_, r)| r.item_type).collect();
    let all = ItemType::ALL.into_iter().map(Some).chain([None]);
    all.map(|t| Counted { value: t.map_or(Value::Empty, Value::Type), count: counted.iter().filter(|c| **c == t).count(), picked: false }).collect()
}

/// [`values`] of a facet whose values are what the items say, in no order.
fn texts(facet: Facet, items: &[Item], rows: &[Listing], picked: &[Value], counted: impl Fn(usize) -> bool) -> Vec<Counted> {
    struct Text<'a> {
        /// The spelling used most, and by how many.
        shown: (&'a str, usize),
        count: usize,
        /// The last item counted: one that has it in two spellings counts once.
        last: Option<usize>,
    }
    let mut all: Vec<Text> = Vec::new();
    // Which text a spelling is one of, and how many use it. Most items say a value as others do,
    // so it is lowercased once per spelling, not per item.
    let mut spellings: Vec<(&str, usize, usize)> = Vec::new();
    let mut by_spelling: HashMap<&str, usize> = HashMap::new();
    let mut by_text: HashMap<String, usize> = HashMap::new();
    let mut empty = 0;
    for (i, (item, row)) in items.iter().zip(rows).enumerate() {
        let counts = counted(i);
        let mut none = true;
        for t in facet.texts(item, || row) {
            none = false;
            let s = *by_spelling.entry(t).or_insert_with(|| {
                let at = *by_text.entry(lower(t).collect()).or_insert_with(|| {
                    all.push(Text { shown: (t, 0), count: 0, last: None });
                    all.len() - 1
                });
                spellings.push((t, at, 0));
                spellings.len() - 1
            });
            let (_, at, uses) = &mut spellings[s];
            *uses += 1;
            let text = &mut all[*at];
            if counts && text.last != Some(i) {
                text.last = Some(i);
                text.count += 1;
            }
        }
        empty += usize::from(none && counts);
    }
    // Over every item, not only those counted: a value isn't renamed by what else is filtered.
    for (t, at, uses) in spellings {
        let shown = &mut all[at].shown;
        if uses > shown.1 || (uses == shown.1 && t < shown.0) {
            *shown = (t, uses);
        }
    }
    let gone = picked.iter().filter(|p| matches!(p, Value::Text(t) if !by_text.contains_key(&lower(t).collect::<String>())));
    let mut out = vec![Counted { value: Value::Empty, count: empty, picked: false }];
    out.extend(gone.map(|v| Counted { value: v.clone(), count: 0, picked: true }));
    out.extend(all.iter().map(|t| Counted { value: Value::Text(t.shown.0.to_string()), count: t.count, picked: false }));
    out
}

/// Whether what is typed over the list (`query`) finds the value it shows as `name`, as the search finds an item: any case, no accents, Chinese by pinyin.
pub fn finds(facet: Facet, name: &str, query: &Query) -> bool {
    if query.is_empty() {
        return true;
    }
    // A person's surname has a reading of its own (曾 is zeng).
    if facet == Facet::Authors && name.contains(is_han) {
        return names::parse(name).iter().any(|p| Hay::of_person(p).matches(query));
    }
    Hay::of_text(name).matches(query)
}
