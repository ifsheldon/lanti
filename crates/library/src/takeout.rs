//! An item taken out of a collection without deleting it: its link there goes, or, where the item
//! itself is there, it moves to where one of its links is, or to the top. The same for what a
//! deleted collection held that is in another one too.

use crate::guard::Projects;
use crate::item::is_item;
use crate::link::{self, DS_STORE, LINK_FILE, Link, Unlinked, same_dir};
use crate::moving::move_item;
use crate::scan::Library;
use crate::tree::{Move, taken};
use crate::{Collection, Error, ErrorKind, Item, Result, Run};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// What taking an item out of a collection did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taken {
    /// It was there by a link: the link is gone (its folder), the item is as it was.
    Link(PathBuf),
    /// The item itself was there: it moved to where one of its links was.
    ToLink { from: PathBuf, to: PathBuf, collection: Collection },
    /// The item itself was there and in no other collection: it moved to the project's top.
    ToTop { from: PathBuf, to: PathBuf },
}

/// What [`take_out`] did.
#[derive(Debug, Default)]
pub struct TookOut {
    /// Each item, by the key it was asked for with: its folder as it was, and how it was taken
    /// out; or why it wasn't.
    pub results: Vec<(String, Result<(PathBuf, Taken)>)>,
    /// The links that couldn't be made right after.
    pub unlinked: Vec<Unlinked>,
}

/// Take the items `keys` out of the collection `c` (exactly that one), without deleting any:
/// an item's link there is removed; the item itself moves to the place of its first link, or to
/// the top when it has none. One named twice is taken out once. `lib` is brought up to date first.
pub fn take_out(lib: &mut Library, keys: &[String], c: &Collection, run: Run) -> Result<TookOut> {
    if c.is_empty() {
        return Err(Error::new(ErrorKind::InvalidArgument, "every item is in the project: name a collection to take it out of"));
    }
    // None: a dry run.
    let held = run.is_real().then(|| lib.hold()).transpose()?;
    let lib = &*lib;
    let links = link::by_item(&lib.links);
    let mut out = TookOut::default();
    let (mut seen, mut gone, mut moved) = (HashSet::new(), HashSet::new(), Vec::new());
    for k in keys {
        let item = match lib.find(k) {
            Ok(i) if !seen.insert(&i.dir) => continue,
            Ok(i) => i,
            Err(e) => {
                out.results.push((k.clone(), Err(e)));
                continue;
            }
        };
        let mine = links.get(item.dir.as_path()).map_or(&[][..], Vec::as_slice);
        let r = take_one(held.as_ref(), lib, item, mine, c);
        if let Ok(Taken::ToLink { from, to, .. } | Taken::ToTop { from, to }) = &r {
            moved.push(Move { from: from.clone(), to: to.clone() });
            // The link whose place it took.
            gone.extend(mine.first().map(|l| &l.dir));
        }
        out.results.push((k.clone(), r.map(|t| (item.dir.clone(), t))));
    }
    if let Some(held) = &held {
        out.unlinked = link::relink(held, lib.links.iter().filter(|l| !gone.contains(&l.dir)), &moved);
    }
    Ok(out)
}

pub(crate) fn not_in(item: &Item, c: &Collection) -> Error {
    Error::new(ErrorKind::NotInCollection, format!("{} isn't in the collection {c}", item.key))
}

/// `item` out of the collection `c`; `mine` are its links. With nothing `held`, how it would go.
fn take_one(held: Option<&Projects>, lib: &Library, item: &Item, mine: &[&Link], c: &Collection) -> Result<Taken> {
    let not_there = || not_in(item, c);
    if item.outside || item.collection != *c {
        let l = mine.iter().find(|l| l.collection == *c).ok_or_else(not_there)?;
        if let Some(held) = held {
            link::remove(held, &l.dir)?;
        }
        return Ok(Taken::Link(l.dir.clone()));
    }
    let from = item.dir.clone();
    let name = from.file_name().unwrap_or_default();
    let next = mine.first();
    let to = match next {
        Some(l) => l.dir.with_file_name(name),
        None => lib.project.refs_dirs().into_iter().find(|(n, _)| *n == item.refs).map(|(_, r)| r.join(name)).ok_or_else(not_there)?,
    };
    check_free(&to, next.map(|l| l.dir.as_path()))?;
    if let Some(held) = held {
        move_item(held, &from, &to, next.map(|l| l.dir.as_path()))?;
    }
    Ok(match next {
        Some(l) => Taken::ToLink { from, to, collection: l.collection.clone() },
        None => Taken::ToTop { from, to },
    })
}

/// Whether an item can be put at `to`: nothing is there, or only the link in `there`, which
/// [`link::in_place_of`] takes away.
pub(crate) fn check_free(to: &Path, there: Option<&Path>) -> Result<()> {
    let goes = |l: &Path| same_dir(l, to) && std::fs::read_dir(l).is_ok_and(|mut d| d.all(|e| e.is_ok_and(|e| e.file_name() == LINK_FILE || e.file_name() == DS_STORE)));
    if std::fs::symlink_metadata(to).is_err() || there.is_some_and(goes) { Ok(()) } else { Err(taken(to)) }
}

/// What [`put_back`] did.
#[derive(Debug, Default)]
pub struct PutBack {
    /// Item folders that moved back.
    pub moved: Vec<Move>,
    pub failed: Vec<Error>,
    /// The links that couldn't be made right after.
    pub unlinked: Vec<Unlinked>,
}

/// Undo [`take_out`]: each item's folder as it was then, and how it was taken out. The link is
/// made again, or the item moved back where it was, its link again where it is now. `lib` is
/// brought up to date first.
pub fn put_back(lib: &mut Library, took: &[(PathBuf, Taken)]) -> Result<PutBack> {
    let held = lib.hold()?;
    let mut out = PutBack::default();
    let mut again = Vec::new();
    for (item, t) in took {
        match t {
            Taken::Link(_) if !is_item(item) => {
                let key = item.file_name().unwrap_or_default().display();
                out.failed.push(Error::new(ErrorKind::NoSuchItem, format!("{key} was moved, renamed or removed meanwhile")).at(item));
            }
            Taken::Link(dir) => out.failed.extend(link::create(&held, dir, item).err()),
            Taken::ToLink { from, to, .. } | Taken::ToTop { from, to } => match move_item(&held, to, from, None) {
                Ok(()) => {
                    out.moved.push(Move { from: to.clone(), to: from.clone() });
                    if matches!(t, Taken::ToLink { .. }) {
                        again.push((to, from));
                    }
                }
                Err(e) => out.failed.push(e),
            },
        }
    }
    out.unlinked = link::relink(&held, &lib.links, &out.moved);
    out.unlinked.extend(again.into_iter().filter_map(|(link, item)| Some((link.clone(), link::create(&held, link, item).err()?))));
    Ok(out)
}

/// What [`rescue`] did: the folders that moved, the links that couldn't be made right
/// after, and the error that stopped it, if one did. The folders are then not to be deleted.
#[derive(Debug, Default)]
pub(crate) struct Rescued {
    pub moved: Vec<Move>,
    pub unlinked: Vec<Unlinked>,
    pub stopped: Option<Error>,
}

/// Of `items`, those in the collection folders `folders` that are in another collection too, by a
/// link outside them: each with that link and the folder it would have in its place.
pub(crate) fn elsewhere<'a>(items: impl Iterator<Item = &'a Path>, links: &'a [Link], folders: &[PathBuf]) -> Vec<(&'a Path, &'a Link, PathBuf)> {
    let within = |p: &Path| folders.iter().any(|f| p.starts_with(f));
    let by = link::by_item(links);
    items.filter(|d| within(d)).filter_map(|d| by.get(d)?.iter().find(|l| !within(&l.dir)).map(|l| (d, *l, l.dir.with_file_name(d.file_name().unwrap_or_default())))).collect()
}

/// Before the collection folders `folders` are deleted: those of `items` that are [`elsewhere`]
/// too moved there, so deleting a collection never takes a paper out of another. `items` and
/// `links` are the project's as they are now that it is `held`.
pub(crate) fn rescue<'a>(held: &Projects, items: impl Iterator<Item = &'a Path>, links: &'a [Link], folders: &[PathBuf]) -> Rescued {
    let mut r = Rescued::default();
    for (dir, l, to) in elsewhere(items, links, folders) {
        if let Err(e) = move_item(held, dir, &to, Some(&l.dir)) {
            r.stopped = Some(e);
            break;
        }
        r.moved.push(Move { from: dir.to_path_buf(), to });
    }
    // Those inside too when it stopped: they stay, and what they lead to may have moved.
    r.unlinked = link::relink(held, links.iter().filter(|l| r.stopped.is_some() || !folders.iter().any(|f| l.dir.starts_with(f))), &r.moved);
    r
}
