//! Deleting items and collections (spec 3.1, 12): their folders go to the system's trash, where
//! the person can take them back. The trash itself is the caller's ([`Trash`]).
//!
//! In two steps, so that a caller can show what goes, and offer to take it back for a while,
//! before anything does: [`plan`] makes a [`Plan`] of all that is named and changes nothing,
//! [`Plan::apply`] does it, on the project as it is by then. A plan dropped is a delete undone.
//!
//! - An item takes its links with it. Another project's item, here by a link, is never deleted
//!   from here: its link is ([`links`]).
//! - A collection goes whole, its folder in every reference directory that has one, so the trash
//!   puts it back as it was. An item in it that is in another collection too, which isn't being
//!   deleted, is moved there first unless it is named itself; when one can't be, no collection goes.

use crate::kept::{Kept, Of};
use crate::link::{self, Unlinked};
use crate::project::Project;
use crate::scan::{self, Library};
use crate::takeout;
use crate::tree::Moves;
use crate::{Collection, Error, ErrorKind, Item, Result, collection, guard, related};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Where deleted folders go.
pub trait Trash {
    /// Move the folder `dir` to the trash, whole. After an error it is where it was.
    fn put(&self, dir: &Path) -> Result<()>;
}

/// A delete that is still to be done.
#[derive(Clone, Debug)]
pub struct Plan {
    project: Project,
    /// The items named themselves, folder and key: they go wherever else they are.
    named: Vec<(PathBuf, String)>,
    /// The items that go, those in the collections among them: folder and key.
    pub items: Vec<(PathBuf, String)>,
    /// Those in the collections, themselves or by a link, that stay, as they are in another one
    /// too: folder and key.
    pub staying: Vec<(PathBuf, String)>,
    /// Those of them whose own folder is in a collection that goes: it moves (from, to).
    moving: Vec<(PathBuf, PathBuf)>,
    /// The first of those that can't, as things are, and why: none after it does then, and no
    /// collection goes.
    stopped: Option<(usize, Error)>,
    /// Other projects' items that leave this one with the collections, their only links here
    /// being in them: their folders, which stay.
    pub outside: Vec<PathBuf>,
    /// The collections' folders, each with all in it.
    pub folders: Vec<PathBuf>,
}

/// What [`Plan::apply`] did.
#[derive(Debug, Default)]
pub struct Deleted {
    /// Each item: its folder, its key, and whether it went. Of a collection, those in it by then.
    pub items: Vec<(PathBuf, String, Result<()>)>,
    /// Each of the collections' folders, and whether it went.
    pub folders: Vec<(PathBuf, Result<()>)>,
    /// Items moved out of the collections before they went (from, to).
    pub rescued: Vec<(PathBuf, PathBuf)>,
    /// Links that lead nowhere now: to an item that went or moved. The project's file too, when what
    /// an item was related to couldn't be taken out of it.
    pub unlinked: Vec<Unlinked>,
    pub kept: Vec<Kept>,
}

/// Only the project's own items are deleted from it.
pub fn check_own(i: &Item) -> Result<()> {
    (!i.outside).ok_or_else(|| Error::new(ErrorKind::OutsideProject, format!("{} is another project's, here by a link: delete it in its own", i.key)).at(&i.dir))
}

/// To delete the items in the folders `dirs` (a key may be two folders' by mistake) and the
/// `collections` with all in them, as one: what is in two of them goes. `NoSuchItem` when a
/// folder isn't an item of the project, `OutsideProject` for another's, `NoSuchCollection`.
pub fn plan(lib: &Library, dirs: &[PathBuf], collections: &[Collection]) -> Result<Plan> {
    let wanted: HashSet<&Path> = dirs.iter().map(PathBuf::as_path).collect();
    let found: Vec<&Item> = lib.items.iter().filter(|i| wanted.contains(i.dir.as_path())).collect();
    found.iter().try_for_each(|i| check_own(i))?;
    if found.len() < wanted.len() {
        let not = dirs.iter().find(|d| !found.iter().any(|i| i.dir == **d));
        return Err(Error::new(ErrorKind::NoSuchItem, format!("no item is in {}", not.map_or_default(|d| d.display().to_string()))));
    }
    let mut folders = Vec::new();
    for c in collections {
        let of = collection::folders(&lib.project, c);
        if c.is_empty() || of.is_empty() {
            return Err(collection::missing(&lib.project, c));
        }
        folders.extend(of);
    }
    // One inside another goes with that one, which sorts right before what is in it.
    folders.sort();
    folders.dedup_by(|f, before| f.starts_with(before));
    let named = |i: &Item| (i.dir.clone(), i.key.clone());
    let goes = |c: &Collection| collections.iter().any(|o| c.starts_with(o));
    let mut plan = Plan { project: lib.project.clone(), named: found.into_iter().map(named).collect(), items: Vec::new(), staying: Vec::new(), moving: Vec::new(), stopped: None, outside: Vec::new(), folders };
    for i in &lib.items {
        let all = i.collections().all(goes);
        if wanted.contains(i.dir.as_path()) || (all && !i.outside) {
            plan.items.push(named(i));
        } else if all {
            plan.outside.push(i.dir.clone());
        } else if i.collections().any(goes) {
            plan.staying.push(named(i));
        }
    }
    let may_stay = lib.items.iter().map(|i| i.dir.as_path()).filter(|d| !wanted.contains(d));
    let moving = takeout::elsewhere(may_stay, &lib.links, &plan.folders);
    plan.stopped = moving.iter().enumerate().find_map(|(n, (_, l, to))| Some((n, takeout::check_free(to, Some(&l.dir)).err()?)));
    plan.moving = moving.into_iter().map(|(dir, _, to)| (dir.to_path_buf(), to)).collect();
    Ok(plan)
}

impl Plan {
    /// The item in `dir`, named among others, stays after all.
    pub fn keep(&mut self, dir: &Path) {
        for items in [&mut self.named, &mut self.items] {
            items.retain(|(d, _)| d != dir);
        }
    }

    /// Items' folders, or collections' whole, are elsewhere now (from, to): what goes goes from there.
    pub fn follow(&mut self, moves: &[(PathBuf, PathBuf)]) {
        let moves = Moves::of(moves);
        let follow = |dir: &mut PathBuf| {
            if let Some(now) = moves.follow(dir) {
                *dir = now;
            }
        };
        for (dir, key) in self.named.iter_mut().chain(&mut self.items).chain(&mut self.staying) {
            follow(dir);
            *key = dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
        }
        for (from, to) in &mut self.moving {
            follow(from);
            follow(to);
        }
        self.outside.iter_mut().chain(&mut self.folders).for_each(follow);
    }

    /// What [`Plan::apply`] will have done, as far as can be told: for a dry run.
    pub fn done(&self) -> Deleted {
        let (moved, stays) = self.moving.split_at(self.stopped.as_ref().map_or(self.moving.len(), |(n, _)| *n));
        let goes = |dir: &Path| self.stopped.as_ref().filter(|_| self.folders.iter().any(|f| dir.starts_with(f))).map_or(Ok(()), |(_, e)| Err(e.clone()));
        let stays = stays.iter().filter_map(|(from, _)| self.staying.iter().find(|(dir, _)| dir == from));
        Deleted {
            items: self.items.iter().chain(stays).map(|(dir, key)| (dir.clone(), key.clone(), goes(dir))).collect(),
            folders: self.folders.iter().map(|f| (f.clone(), goes(f))).collect(),
            rescued: moved.to_vec(),
            unlinked: Vec::new(),
            kept: Vec::new(),
        }
    }

    /// Do it. An error when none of it was done, the project being held by someone else for too
    /// long (`ProjectBusy`); after that each item and folder has its own outcome.
    pub fn apply(&self, trash: &impl Trash) -> Result<Deleted> {
        let held = guard::projects([self.project.root.as_path()])?;
        // As it is now: an item linked elsewhere since the plan was made stays, there.
        let now = scan::folders(&self.project);
        let put = |dir: &Path| {
            // An item being written is waited for, and goes with what was written. Not one in a
            // collection that goes whole: what is written to it then goes along or fails.
            let _item = guard::item(dir)?;
            trash.put(dir)
        };
        let named: HashSet<&Path> = self.named.iter().map(|(dir, _)| dir.as_path()).collect();
        let r = takeout::rescue(&held, now.items.iter().map(PathBuf::as_path).filter(|d| !named.contains(d)), &now.links, &self.folders);
        let mut out = Deleted::default();
        for f in &self.folders {
            out.folders.push((f.clone(), r.stopped.clone().map_or_else(|| put(f), Err)));
        }
        let moved: HashSet<&Path> = r.moved.iter().map(|(from, _)| from.as_path()).collect();
        for dir in now.items.iter().filter(|d| !moved.contains(d.as_path())) {
            if let Some((_, went)) = out.folders.iter().find(|(f, _)| dir.starts_with(f)) {
                out.items.push((dir.clone(), dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned()), went.clone()));
            }
        }
        let there: HashSet<&Path> = now.items.iter().map(PathBuf::as_path).collect();
        for (dir, key) in &self.named {
            if !there.contains(dir.as_path()) {
                out.items.push((dir.clone(), key.clone(), Err(Error::new(ErrorKind::NoSuchItem, format!("{key} moved or was removed meanwhile")).at(dir))));
            } else if !self.folders.iter().any(|f| dir.starts_with(f)) {
                out.items.push((dir.clone(), key.clone(), put(dir)));
            }
        }
        (out.rescued, out.unlinked) = (r.moved, r.unlinked);
        out.kept = out.items.iter().filter(|(_, _, went)| went.is_ok()).map(|(_, key, _)| Kept::Gone(Of::new(&self.project.root, key))).collect();
        // The links that led to what went, but for those that went with a collection.
        let links = link::by_item(&now.links);
        let gone = out.items.iter().filter(|(_, _, went)| went.is_ok()).filter_map(|(dir, ..)| links.get(dir.as_path()));
        out.unlinked.extend(gone.flatten().filter(|l| link::is_link(&l.dir)).filter_map(|l| Some((l.dir.clone(), link::remove(&held, &l.dir).err()?))));
        // And what it was related to; but for a key another folder has by mistake.
        let went: HashSet<&Path> = out.items.iter().filter(|(_, _, went)| went.is_ok()).map(|(dir, ..)| dir.as_path()).collect();
        let still: HashSet<_> = now.items.iter().filter(|d| !went.contains(d.as_path())).filter_map(|d| d.file_name()).collect();
        out.unlinked.extend(related::gone(&self.project, out.items.iter().filter(|(dir, _, went)| went.is_ok() && !dir.file_name().is_some_and(|n| still.contains(n))).map(|(_, key, _)| key)));
        Ok(out)
    }
}

/// Delete the links in the folders `dirs` of the project at `root`, at once: a link is a small
/// file that is easily made again ([`takeout::put_back`]), so it doesn't go to the trash. How each went.
pub fn links(root: &Path, dirs: &[PathBuf]) -> Result<Vec<(PathBuf, Result<()>)>> {
    let held = guard::projects([root])?;
    Ok(dirs.iter().map(|d| (d.clone(), link::remove(&held, d))).collect())
}
