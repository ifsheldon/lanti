//! Tags of several items at once (spec 3): given to them, taken off them, or renamed or removed in
//! the whole project. A tag is nowhere but in its items' `metadata.toml`, so each item is changed by
//! itself, under its lock and as it is on disk then. What each came to is given back, only what
//! wasn't so before: undoing it leaves alone those that had the tag already.

use crate::item::Item;
use crate::scan::Library;
use crate::{Error, ErrorKind, Result, edit};
use std::path::PathBuf;

/// Tags put on an item, and taken off it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub add: Vec<String>,
    pub remove: Vec<String>,
}

impl Change {
    /// `tag` put on.
    pub fn add(tag: &str) -> Result<Change> {
        Ok(Change { add: vec![name(tag)?], remove: Vec::new() })
    }

    /// `tag` taken off.
    pub fn remove(tag: &str) -> Change {
        Change { add: Vec::new(), remove: vec![tag.to_string()] }
    }

    /// `old` called `new`: one tag, when an item has both.
    pub fn rename(old: &str, new: &str) -> Result<Change> {
        let new = name(new)?;
        if new == old {
            return Ok(Change::default());
        }
        Ok(Change { add: vec![new], remove: vec![old.to_string()] })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.add.is_empty() && self.remove.is_empty()
    }

    /// What takes it back.
    pub fn back(self) -> Change {
        Change { add: self.remove, remove: self.add }
    }

    /// What of it isn't so already for an item tagged `tags`, and the tags it has then. An item that
    /// has none of those taken off gets none of those put on instead: the change isn't its.
    pub(crate) fn on(&self, tags: &[String]) -> (Change, Vec<String>) {
        let remove: Vec<String> = self.remove.iter().filter(|t| tags.contains(t)).cloned().collect();
        if remove.is_empty() && !self.remove.is_empty() {
            return (Change::default(), tags.to_vec());
        }
        let add: Vec<String> = self.add.iter().filter(|t| !tags.contains(t)).cloned().collect();
        let after = tags.iter().filter(|t| !remove.contains(t)).chain(&add).cloned().collect();
        (Change { add, remove }, after)
    }
}

/// `typed` as a tag: trimmed, and something.
pub fn name(typed: &str) -> Result<String> {
    let tag = typed.trim();
    if tag.is_empty() {
        return Err(Error::new(ErrorKind::InvalidArgument, "a tag can't be empty"));
    }
    Ok(tag.to_string())
}

/// What [`change`] came to, each by its item's folder. One it changed nothing in is in neither.
#[derive(Debug, Default)]
pub struct Changed {
    pub done: Vec<(PathBuf, Change)>,
    pub failed: Vec<(PathBuf, Error)>,
}

/// `change` for each of `items` it changes something in, as they were read.
pub fn planned(items: &[&Item], change: &Change) -> Vec<(PathBuf, Change)> {
    items.iter().map(|i| (i.dir.clone(), change.on(&i.tags).0)).filter(|(_, c)| !c.is_empty()).collect()
}

/// Each item changed as it says.
pub fn change(items: &[(PathBuf, Change)]) -> Changed {
    let mut out = Changed::default();
    for (dir, wanted) in items {
        match edit::retag(dir, wanted) {
            Ok(done) if done.is_empty() => {}
            Ok(done) => out.done.push((dir.clone(), done)),
            Err(e) => out.failed.push((dir.clone(), e)),
        }
    }
    out
}

/// The items that have a tag ([`Library::tagged`]).
#[derive(Clone, Debug, Default)]
pub struct Tagged<'a> {
    /// The project's.
    pub own: Vec<&'a Item>,
    /// Those linked here from another project, which are that one's to change when a tag is renamed
    /// or removed everywhere.
    pub outside: Vec<&'a Item>,
}

impl Library {
    pub fn tagged(&self, tag: &str) -> Tagged<'_> {
        let (own, outside) = self.items.iter().filter(|i| i.tags.iter().any(|t| t == tag)).partition(|i| !i.outside);
        Tagged { own, outside }
    }
}
