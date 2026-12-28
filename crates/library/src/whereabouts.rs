//! Where an attachment went when its file isn't in place any more: its item's folder renamed or
//! moved outside the app (spec 10). Only its bytes are left to know it by, and one paper can be in
//! a project twice, so what the project had before counts too. And which items and collections of
//! a project read again are elsewhere now ([`Elsewhere`]), for whoever remembers them by place.

use crate::index::{Index, ReadItem};
use crate::tree::Move;
use crate::{Collection, Item, Library};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The attachments in the project with these bytes (`hash`, as `lock.toml` records it) that are on
/// disk, by their paths from its root. The items it only links to are another project's.
pub fn copies(lib: &Library, hash: &str) -> Vec<PathBuf> {
    let root = &lib.project.root;
    let held = lib.items.iter().filter(|it| !it.outside).flat_map(|it| it.lock.iter().filter(|e| !e.is_asset() && e.hash.as_deref() == Some(hash)).map(|e| it.dir.join(&e.name)));
    held.filter(|p| p.is_file()).filter_map(|p| p.strip_prefix(root).ok().map(Path::to_path_buf)).collect()
}

/// Where the attachment went, given the [`copies`] there were while it was in place: the one copy
/// that is new since. `None` when none is, and when several are, as nothing tells them apart.
pub fn went(lib: &Library, hash: &str, before: &[PathBuf]) -> Option<PathBuf> {
    let mut new = copies(lib, hash).into_iter().filter(|p| !before.contains(p));
    let found = new.next()?;
    new.next().is_none().then_some(found)
}

/// An item as one reading of its project had it: where it was, and what it is known again by.
#[derive(Clone, Debug)]
pub struct Seen {
    pub dir: PathBuf,
    pub key: String,
    collection: Collection,
    /// Its attachments'.
    hashes: Vec<String>,
    /// Its entry, but for the key.
    entry: Option<String>,
}

impl Seen {
    fn of(it: &Item) -> Seen {
        Seen {
            dir: it.dir.clone(),
            key: it.key.clone(),
            collection: it.collection.clone(),
            hashes: it.hashes().map(str::to_string).collect(),
            entry: it.bib.as_ref().map(|b| b.to_canonical_as("")),
        }
    }

    /// Both have attachments, and none is the same: not one paper, whatever else is alike.
    fn strangers(&self, other: &Seen) -> bool {
        !self.hashes.is_empty() && !other.hashes.is_empty() && !self.hashes.iter().any(|h| other.hashes.contains(h))
    }
}

/// What is elsewhere in a project read again: renamed or moved from outside the app,
/// where nothing says so.
#[derive(Debug, Default)]
pub struct Elsewhere {
    pub items: Vec<Move<Seen>>,
    /// The deepest first: one renamed inside one renamed is under its own new name.
    pub collections: Vec<Move<Collection>>,
}

impl Elsewhere {
    /// Between two readings of the whole project.
    pub fn between(before: &Index, after: &Index) -> Elsewhere {
        let only = |a: &Index, b: &Index| a.lib.items.iter().zip(&a.ids).filter(|(it, id)| !it.outside && !b.by_id.contains_key(*id)).map(|(it, _)| Seen::of(it)).collect();
        let items = pairs(only(before, after), only(after, before));
        let collections = collections(&before.lib.collections, &after.lib.collections, &items);
        Elsewhere { items, collections }
    }

    /// Of the items `read` again, before they are put into `before`.
    pub fn read(before: &Index, read: &[ReadItem]) -> Elsewhere {
        let was = |dir: &Path| before.at(dir).and_then(|i| before.lib.items.get(i)).filter(|it| !it.outside);
        let gone = read.iter().filter(|(_, now)| now.is_none()).filter_map(|(dir, _)| was(dir)).map(Seen::of).collect();
        let fresh = read.iter().filter(|(dir, _)| was(dir).is_none()).filter_map(|(_, now)| now.as_ref()).map(|(it, _)| Seen::of(it)).collect();
        Elsewhere { items: pairs(gone, fresh), collections: Vec::new() }
    }
}

/// Which of the items gone is which of the new ones: the one with its key, else with one of its
/// attachments, else with its entry. Where several have it nothing tells them apart, and none is.
fn pairs(gone: Vec<Seen>, fresh: Vec<Seen>) -> Vec<Move<Seen>> {
    let (mut from, mut to): (Vec<Option<Seen>>, Vec<Option<Seen>>) = (gone.into_iter().map(Some).collect(), fresh.into_iter().map(Some).collect());
    let rules: [fn(&Seen) -> Vec<&str>; 3] = [|s| vec![s.key.as_str()], |s| s.hashes.iter().map(String::as_str).collect(), |s| s.entry.as_deref().into_iter().collect()];
    let mut out = Vec::new();
    for marks in rules {
        let found: Vec<(usize, usize)> = {
            let (had, have) = (by_mark(&from, marks), by_mark(&to, marks));
            let one = |(i, s): (usize, &Seen)| {
                let mut there: Vec<usize> = marks(s).into_iter().filter(|m| had.get(m) == Some(&Some(i))).filter_map(|m| have.get(m).copied().flatten()).collect();
                there.sort_unstable();
                there.dedup();
                let [j] = there[..] else { return None };
                to.get(j)?.as_ref().filter(|t| !s.strangers(t)).map(|_| (i, j))
            };
            from.iter().enumerate().filter_map(|(i, s)| Some((i, s.as_ref()?))).filter_map(one).collect()
        };
        for (i, j) in found {
            // Two may have gone by different attachments to one: the first is it.
            if to.get(j).is_some_and(Option::is_some)
                && let (Some(a), Some(b)) = (from.get_mut(i).and_then(Option::take), to.get_mut(j).and_then(Option::take))
            {
                out.push(Move { from: a, to: b });
            }
        }
    }
    out
}

/// Which of `all` has each mark; none: several do.
fn by_mark(all: &[Option<Seen>], marks: fn(&Seen) -> Vec<&str>) -> HashMap<&str, Option<usize>> {
    let mut by: HashMap<&str, Option<usize>> = HashMap::new();
    for (i, s) in all.iter().enumerate().filter_map(|(i, s)| Some((i, s.as_ref()?))) {
        for m in marks(s) {
            by.entry(m).and_modify(|at| *at = at.filter(|a| *a == i)).or_insert(Some(i));
        }
    }
    by
}

/// The collections there were that aren't any more, and are one that wasn't there now: as the
/// items that went from one to the other say, all of them alike.
fn collections(before: &[Collection], after: &[Collection], items: &[Move<Seen>]) -> Vec<Move<Collection>> {
    let [was, now] = [before, after].map(|all| all.iter().map(|c| &**c).collect::<HashSet<&[String]>>());
    let gone = |c: &[String]| was.contains(c) && !now.contains(c);
    let new = |c: &[String]| now.contains(c) && !was.contains(c);
    let mut to: BTreeMap<&[String], Option<&[String]>> = BTreeMap::new();
    for m in items {
        let (mut f, mut t) = (&*m.from.collection, &*m.to.collection);
        // One above it was renamed, and it only went along.
        while let (Some((x, above)), Some((y, there))) = (f.split_last(), t.split_last())
            && x == y
            && gone(above)
            && new(there)
        {
            (f, t) = (above, there);
        }
        if gone(f) && new(t) {
            to.entry(f).and_modify(|at| *at = at.filter(|a| *a == t)).or_insert(Some(t));
        }
    }
    let mut out: Vec<Move<Collection>> = to.into_iter().filter_map(|(f, t)| Some(Move { from: f.iter().cloned().collect(), to: t?.iter().cloned().collect() })).collect();
    out.sort_by_key(|m| std::cmp::Reverse(m.from.len()));
    out
}
