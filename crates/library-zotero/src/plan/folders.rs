//! Zotero's collections as folders of the project.

use crate::names::{self, Taken};
use crate::source::{Data, Library};
use lanti_library::Collection;
use lanti_library::item::BIB_FILE;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The collections as folders: each one's path under the reference directory.
pub(super) struct Folders {
    refs: PathBuf,
    /// By library: where its top is.
    tops: HashMap<i64, Collection>,
    of: HashMap<i64, Collection>,
    /// Names in each folder that are given out: collections, items, notes.
    taken: HashMap<PathBuf, Taken>,
    /// What each folder had, listed once: by lower-case name.
    disk: HashMap<PathBuf, HashMap<String, String>>,
    /// Each with its library, parents first.
    made: Vec<(i64, PathBuf)>,
}

/// What is in `dir`, by lower-case name.
fn listed(dir: &Path) -> HashMap<String, String> {
    std::fs::read_dir(dir).map_or_default(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).map(|n| (n.to_lowercase(), n)).collect())
}

impl Folders {
    /// The folders of `libraries`' collections, under `base` in the reference directory `refs`.
    pub(super) fn of(data: &Data, libraries: &[Library], refs: PathBuf, base: &Collection) -> Folders {
        let mut f = Folders { refs, tops: HashMap::new(), of: HashMap::new(), taken: HashMap::new(), disk: HashMap::new(), made: Vec::new() };
        for l in libraries {
            let top = match &l.group {
                Some((_, name)) => f.place(l.id, base, name),
                None => base.clone(),
            };
            f.tops.insert(l.id, top.clone());
            // The top itself may not be there yet, and items in no collection go straight into it.
            // A group's folder is made with those above it.
            if l.group.is_none() {
                for n in 1..=base.len() {
                    let dir = f.dir(base.get(..n).unwrap_or_default());
                    f.made.push((l.id, dir));
                }
            }
            // Parents before children, whatever order Zotero has them in.
            let mut left: Vec<_> = data.collections.iter().filter(|c| c.library == l.id).collect();
            while !left.is_empty() {
                let n = left.len();
                left.retain(|c| {
                    let parent = match c.parent {
                        None => Some(top.clone()),
                        Some(p) => f.of.get(&p).cloned(),
                    };
                    let Some(parent) = parent else { return true };
                    let path = f.place(l.id, &parent, &c.name);
                    f.of.insert(c.id, path);
                    false
                });
                if left.len() == n {
                    break;
                }
            }
        }
        f
    }

    pub(super) fn dir(&self, path: &[String]) -> PathBuf {
        path.iter().fold(self.refs.clone(), |d, p| d.join(p))
    }

    /// The folder for a collection `name` in `parent`: the one there by that name (case apart)
    /// when it is a collection's and no sister of this one has it, else a new one.
    fn place(&mut self, library: i64, parent: &Collection, name: &str) -> Collection {
        let dir = self.dir(parent);
        let want = names::folder(name);
        let on_disk = self.disk.entry(dir.clone()).or_insert_with(|| listed(&dir));
        let taken = self.taken.entry(dir.clone()).or_default();
        let mut n = 1;
        let name = loop {
            let try_ = if n == 1 { want.clone() } else { format!("{want} {n}") };
            n += 1;
            if taken.has(&try_) {
                continue;
            }
            match on_disk.get(&try_.to_lowercase()) {
                Some(d) if std::fs::symlink_metadata(dir.join(d)).is_ok_and(|m| m.is_dir()) && !dir.join(d).join(BIB_FILE).exists() => break d.clone(),
                Some(_) => {}
                None => break try_,
            }
        };
        taken.add(&name);
        let path = parent.child(name);
        self.made.push((library, self.dir(&path)));
        path
    }

    /// Whether `name` is given out in the folder `dir`.
    pub(super) fn has(&self, dir: &Path, name: &str) -> bool {
        self.taken.get(dir).is_some_and(|t| t.has(name))
    }

    /// The names of `dir`, those on the disk among them, to give files their own.
    pub(super) fn names(&mut self, dir: &Path) -> &mut Taken {
        let on_disk = self.disk.entry(dir.to_path_buf()).or_insert_with(|| listed(dir));
        let taken = self.taken.entry(dir.to_path_buf()).or_default();
        // Once: they are taken from then on, and `place` is done with the folder.
        on_disk.drain().for_each(|(_, n)| taken.add(&n));
        taken
    }

    /// The collection an item goes into, and the others, where it gets links: the deepest (it says
    /// the most), the first by name among those; it shows in one above any of them anyway.
    pub(super) fn choose(&self, within: &[i64], library: i64) -> (Collection, Vec<Collection>) {
        let mut paths: Vec<&Collection> = within.iter().filter_map(|c| self.of.get(c)).collect();
        paths.sort_by_key(|p| (Reverse(p.len()), p.join("/").to_lowercase()));
        paths.dedup();
        let Some((home, others)) = paths.split_first() else { return (self.tops.get(&library).cloned().unwrap_or_default(), Vec::new()) };
        let links = others.iter().filter(|o| !paths.iter().any(|p| p != *o && p.starts_with(o))).map(|o| (*o).clone()).collect();
        ((*home).clone(), links)
    }

    /// The folders to make, parents first. Of a library an earlier import brought in (`before`),
    /// those that something goes into now (`used`), and no others: a collection renamed or deleted
    /// here since doesn't come back empty.
    pub(super) fn missing(self, before: &HashSet<i64>, used: &[PathBuf]) -> Vec<PathBuf> {
        let used: HashSet<&Path> = used.iter().flat_map(|u| u.ancestors()).collect();
        self.made.into_iter().filter(|(l, d)| !before.contains(l) || used.contains(d.as_path())).map(|(_, d)| d).collect()
    }
}
