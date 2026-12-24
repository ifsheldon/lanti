//! Zotero's collections as folders of the project.

use crate::names::{self, Taken};
use lanti_library::item::BIB_FILE;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::PathBuf;

/// The collections as folders: each one's path under the reference directory.
pub(super) struct Folders {
    pub(super) refs: PathBuf,
    /// By library: where its top is.
    pub(super) tops: HashMap<i64, Vec<String>>,
    pub(super) of: HashMap<i64, Vec<String>>,
    /// Names in each folder that are given out: collections, items, notes.
    pub(super) taken: HashMap<PathBuf, Taken>,
    pub(super) made: Vec<PathBuf>,
}

impl Folders {
    pub(super) fn dir(&self, path: &[String]) -> PathBuf {
        path.iter().fold(self.refs.clone(), |d, p| d.join(p))
    }

    /// The folder for a collection `name` in `parent`: the one there by that name (case apart)
    /// when it is a collection's and no sister of this one has it, else a new one.
    pub(super) fn place(&mut self, parent: &[String], name: &str) -> Vec<String> {
        let dir = self.dir(parent);
        let want = names::folder(name);
        let on_disk: Vec<String> = std::fs::read_dir(&dir).map_or_default(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect());
        let taken = self.taken.entry(dir.clone()).or_default();
        let mut n = 1;
        let name = loop {
            let try_ = if n == 1 { want.clone() } else { format!("{want} {n}") };
            n += 1;
            if taken.has(&try_) {
                continue;
            }
            match on_disk.iter().find(|d| d.to_lowercase() == try_.to_lowercase()) {
                Some(d) if std::fs::symlink_metadata(dir.join(d)).is_ok_and(|m| m.is_dir()) && !dir.join(d).join(BIB_FILE).exists() => break d.clone(),
                Some(_) => {}
                None => break try_,
            }
        };
        taken.add(&name);
        let mut path = parent.to_vec();
        path.push(name);
        self.made.push(self.dir(&path));
        path
    }
}

fn is_prefix(a: &[String], b: &[String]) -> bool {
    a.len() <= b.len() && a.iter().zip(b).all(|(x, y)| x == y)
}

/// The collection an item goes into, and the others, where it gets links: the deepest (it says
/// the most), the first by name among those; it shows in one above any of them anyway.
pub(super) fn choose(within: &[i64], library: i64, folders: &Folders) -> (Vec<String>, Vec<Vec<String>>) {
    let mut paths: Vec<&Vec<String>> = within.iter().filter_map(|c| folders.of.get(c)).collect();
    paths.sort_by_key(|p| (Reverse(p.len()), p.join("/").to_lowercase()));
    paths.dedup();
    let Some((home, others)) = paths.split_first() else { return (folders.tops.get(&library).cloned().unwrap_or_default(), Vec::new()) };
    let links = others.iter().filter(|o| !paths.iter().any(|p| p != *o && is_prefix(o, p))).map(|o| (*o).clone()).collect();
    ((*home).clone(), links)
}
