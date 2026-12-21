//! The reading shelf: what is being read, and what waits to be. Reading status and when a paper
//! was last opened are the caller's to say (the app's state store keeps them, by content hash;
//! nothing about reading is in the project).

use crate::Item;

/// How far a paper has been read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Unread,
    Reading,
    Read,
}

/// What the shelf goes by of one paper that is on disk (one that isn't can't be opened, and
/// isn't given).
#[derive(Clone, Copy, Debug)]
pub struct Paper<'a> {
    /// Which item it is: what the shelf answers with.
    pub index: usize,
    /// `None` when it can't be said: the paper is left out.
    pub stage: Option<Stage>,
    /// When it was last opened (Unix seconds).
    pub last_read: Option<i64>,
    /// `metadata.toml`'s `added`.
    pub added: Option<&'a str>,
}

/// One project's shelf: indexes into its items.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shelf {
    /// Being read, the last opened first.
    pub reading: Vec<usize>,
    /// Not opened yet, the last added first.
    pub next: Vec<usize>,
    /// When any of the project's papers was last opened, one read to the end too.
    pub last_read: Option<i64>,
}

impl Shelf {
    pub fn is_empty(&self) -> bool {
        self.reading.is_empty() && self.next.is_empty()
    }
}

/// The most papers each part holds: a shelf is what's at hand, the table has the rest.
pub const READING: usize = 10;
pub const NEXT: usize = 6;

/// The shelf of `papers`.
pub fn shelf<'a>(papers: impl Iterator<Item = Paper<'a>>) -> Shelf {
    let mut reading = Vec::new();
    let mut next = Vec::new();
    let mut last = None;
    for p in papers {
        last = last.max(p.last_read);
        match p.stage {
            Some(Stage::Reading) => reading.push((p.last_read, p.index)),
            // An RFC 3339 time sorts as text.
            Some(Stage::Unread) => next.push((p.added, p.index)),
            Some(Stage::Read) | None => {}
        }
    }
    Shelf { reading: latest(reading, READING), next: latest(next, NEXT), last_read: last }
}

/// The `items` whose paper is on disk, by index.
pub fn on_disk(items: &[Item]) -> impl Iterator<Item = (usize, &Item)> {
    items.iter().enumerate().filter(|(_, item)| item.main_attachment().is_some_and(|main| item.files.iter().any(|f| f == main)))
}

/// Several projects' shelves in the order they stand: the one read in last first, those never
/// read in last, in the order given. An empty one isn't there.
pub fn stand<T>(mut shelves: Vec<(T, Shelf)>) -> Vec<(T, Shelf)> {
    shelves.retain(|(_, s)| !s.is_empty());
    shelves.sort_by_key(|(_, s)| std::cmp::Reverse(s.last_read));
    shelves
}

/// The `n` latest, those with no time last, ties in the items' order.
fn latest<T: Ord>(mut found: Vec<(Option<T>, usize)>, n: usize) -> Vec<usize> {
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.truncate(n);
    found.into_iter().map(|(_, i)| i).collect()
}
