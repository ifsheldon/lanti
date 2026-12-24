//! Deleting items and collections (spec 3.1, 12): their folders go to the system's trash, where
//! the person can take them back. The trash itself is the caller's ([`Trash`]).
//!
//! In two steps, so that a caller can show what goes, and offer to take it back for a while,
//! before anything does: [`items`] or [`collection`] makes a [`Plan`] and changes nothing,
//! [`Plan::apply`] does it, on the project as it is by then. A plan dropped is a delete undone.
//!
//! - An item takes its links with it. Another project's item, here by a link, is never deleted
//!   from here: its link is ([`links`]).
//! - A collection goes whole, its folder in every reference directory that has one, so the trash
//!   puts it back as it was. An item in it that is in another collection too is moved there first
//!   ([`crate::link::rescue`]); when one can't be, the collection stays.

use crate::link::{self, Unlinked};
use crate::project::Project;
use crate::scan::{self, Library};
use crate::{Error, Item, Result, guard};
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
    /// The items that go: folder and key.
    pub items: Vec<(PathBuf, String)>,
    /// Those in the collection that stay, as they are in another one too: folder and key.
    pub staying: Vec<(PathBuf, String)>,
    /// Other projects' items that leave this one with the collection, their only links here
    /// being in it: their folders, which stay.
    pub outside: Vec<PathBuf>,
    /// The other collections the items leave: they are there by links.
    pub leaves: Vec<Vec<String>>,
    /// A collection's folders, which go in place of its items' own.
    pub folders: Vec<PathBuf>,
}

/// What [`Plan::apply`] did.
#[derive(Debug, Default)]
pub struct Deleted {
    /// Each item: its folder, its key, and whether it went. For a collection, those in it by then.
    pub items: Vec<(PathBuf, String, Result<()>)>,
    /// Each of a collection's folders, and whether it went.
    pub folders: Vec<(PathBuf, Result<()>)>,
    /// Items moved out of the collection before it went (from, to).
    pub rescued: Vec<(PathBuf, PathBuf)>,
    /// Links that lead nowhere now: to an item that went or moved.
    pub unlinked: Vec<Unlinked>,
}

/// To delete the items in the folders `dirs` (a key may be two folders' by mistake).
/// `no_such_item` when one isn't an item of the project, `outside_project` for another's.
pub fn items(lib: &Library, dirs: &[PathBuf]) -> Result<Plan> {
    let wanted: HashSet<&Path> = dirs.iter().map(PathBuf::as_path).collect();
    let found: Vec<&Item> = lib.items.iter().filter(|i| wanted.contains(i.dir.as_path())).collect();
    if let Some(i) = found.iter().find(|i| i.outside) {
        return Err(Error::new("outside_project", format!("{} is another project's, here by a link: delete it in its own", i.key)).at(&i.dir));
    }
    if found.len() < wanted.len() {
        let not = dirs.iter().find(|d| !found.iter().any(|i| i.dir == **d));
        return Err(Error::new("no_such_item", format!("no item is in {}", not.map_or_default(|d| d.display().to_string()))));
    }
    let mut leaves: Vec<Vec<String>> = found.iter().flat_map(|i| i.links.iter().cloned()).collect();
    leaves.sort();
    leaves.dedup();
    Ok(Plan { project: lib.project.clone(), items: found.into_iter().map(named).collect(), staying: Vec::new(), outside: Vec::new(), leaves, folders: Vec::new() })
}

fn named(i: &Item) -> (PathBuf, String) {
    (i.dir.clone(), i.key.clone())
}

/// To delete the collection `parts` and all in it. `no_such_collection` when it isn't there.
pub fn collection(lib: &Library, parts: &[String]) -> Result<Plan> {
    let folders = crate::collection::folders(&lib.project, parts);
    if parts.is_empty() || folders.is_empty() {
        return Err(Error::new("no_such_collection", format!("no collection {} in the project", parts.join("/"))));
    }
    let mut plan = Plan { project: lib.project.clone(), items: Vec::new(), staying: Vec::new(), outside: Vec::new(), leaves: Vec::new(), folders };
    for i in lib.items.iter().filter(|i| i.collections().any(|c| c.starts_with(parts))) {
        if !i.collections().all(|c| c.starts_with(parts)) {
            plan.staying.push(named(i));
        } else if i.outside {
            plan.outside.push(i.dir.clone());
        } else {
            plan.items.push(named(i));
        }
    }
    Ok(plan)
}

impl Plan {
    /// Do it. An error when none of it was done, the project being held by someone else for too
    /// long (`project_busy`); after that each item and folder has its own outcome.
    pub fn apply(&self, trash: &impl Trash) -> Result<Deleted> {
        let _held = guard::projects([self.project.root.as_path()])?;
        // As it is now: an item linked elsewhere since the plan was made stays, there.
        let now = scan::folders(&self.project);
        let put = |dir: &Path| {
            // One being written is waited for, and goes with what was written.
            let _item = guard::item(dir);
            trash.put(dir)
        };
        let mut out = Deleted::default();
        if self.folders.is_empty() {
            let there: HashSet<&Path> = now.items.iter().map(PathBuf::as_path).collect();
            let links = link::by_item(&now.links);
            for (dir, key) in &self.items {
                let went = if there.contains(dir.as_path()) { put(dir) } else { Err(Error::new("no_such_item", format!("{key} moved or was removed meanwhile")).at(dir)) };
                if went.is_ok() {
                    out.unlinked.extend(links.get(dir.as_path()).into_iter().flatten().filter_map(|l| Some((l.dir.clone(), link::remove(&l.dir).err()?))));
                }
                out.items.push((dir.clone(), key.clone(), went));
            }
            return Ok(out);
        }
        let r = link::rescue_from(now.items.iter().map(PathBuf::as_path), &now.links, &self.folders);
        for f in &self.folders {
            out.folders.push((f.clone(), r.stopped.clone().map_or_else(|| put(f), Err)));
        }
        let moved: HashSet<&Path> = r.moved.iter().map(|(from, _)| from.as_path()).collect();
        for dir in now.items.iter().filter(|d| !moved.contains(d.as_path())) {
            if let Some((_, went)) = out.folders.iter().find(|(f, _)| dir.starts_with(f)) {
                out.items.push((dir.clone(), dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned()), went.clone()));
            }
        }
        (out.rescued, out.unlinked) = (r.moved, r.unlinked);
        Ok(out)
    }
}

/// Delete the links in the folders `dirs` of the project at `root`, at once: a link is a small
/// file that is easily made again ([`link::put_back`]), so it doesn't go to the trash. How each went.
pub fn links(root: &Path, dirs: &[PathBuf]) -> Result<Vec<(PathBuf, Result<()>)>> {
    let _held = guard::projects([root])?;
    Ok(dirs.iter().map(|d| (d.clone(), link::remove(d))).collect())
}
