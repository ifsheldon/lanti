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

/// Indexes into the items it was made from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shelf {
    /// Being read, the last opened first.
    pub reading: Vec<usize>,
    /// Not opened yet, the last added first.
    pub next: Vec<usize>,
}

/// The most papers each part holds: a shelf is what's at hand, the table has the rest.
pub const READING: usize = 10;
pub const NEXT: usize = 6;

/// The shelf of `items`: only those whose paper is on disk, as the others can't be opened.
/// `stage` is asked only for those; one it can't say is left out.
pub fn shelf(items: &[Item], stage: impl Fn(&Item) -> Option<Stage>, last_read: impl Fn(&Item) -> Option<i64>) -> Shelf {
    let mut reading = Vec::new();
    let mut next = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if item.main_attachment().is_none_or(|main| !item.files.iter().any(|f| f == main)) {
            continue;
        }
        match stage(item) {
            Some(Stage::Reading) => reading.push((last_read(item), i)),
            // An RFC 3339 time sorts as text.
            Some(Stage::Unread) => next.push((item.added.as_deref(), i)),
            Some(Stage::Read) | None => {}
        }
    }
    Shelf { reading: latest(reading, READING), next: latest(next, NEXT) }
}

/// The `n` latest, those with no time last, ties in the items' order.
fn latest<T: Ord>(mut found: Vec<(Option<T>, usize)>, n: usize) -> Vec<usize> {
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.truncate(n);
    found.into_iter().map(|(_, i)| i).collect()
}
