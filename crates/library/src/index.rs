//! A project as a list shows it: its items, each with its row ([`listing::Listing`]) and its id,
//! the tree of collections and the tags. Read once, then kept in step with the disk by reading
//! only the folders that changed ([`read_items`], [`Index::apply`]); which folders those are, and
//! when only a scan will do, is [`Index::affected`]'s to say.

use crate::listing::{self, CollectionNode, Listing};
use crate::scan::{Changed, Places};
use crate::{Item, Library, Project};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Index {
    pub lib: Library,
    /// Per item, in `lib.items`' order.
    pub rows: Vec<Listing>,
    /// Each item's folder relative to the project root ([`Item::rel_dir`]): unique, unlike a key
    /// two folders can share by mistake.
    pub ids: Vec<String>,
    pub by_id: HashMap<String, usize>,
    pub tree: Vec<CollectionNode>,
    pub tags: Vec<(String, usize)>,
}

/// An item folder read again: its item and row, or `None` when it isn't one (any more).
pub type ReadItem = (PathBuf, Option<(Item, Listing)>);

/// Item folders of `project` read from disk with the scan's rules ([`crate::scan::load_items`]).
pub fn read_items(project: &Project, dirs: &[PathBuf]) -> Vec<ReadItem> {
    crate::scan::load_items(project, dirs)
        .into_iter()
        .map(|(dir, item)| {
            let read = item.map(|item| {
                let row = listing::listing(&item);
                (item, row)
            });
            (dir, read)
        })
        .collect()
}

impl Index {
    pub fn new(lib: Library) -> Index {
        let rows: Vec<Listing> = crate::scan::par_map(&lib.items, listing::listing);
        let ids: Vec<String> = lib.items.iter().map(Item::rel_dir).collect();
        let by_id = ids.iter().enumerate().map(|(i, id)| (id.clone(), i)).collect();
        let tree = listing::collection_tree(&lib.items, &lib.collections);
        let tags = listing::tag_counts(&lib.items);
        Index { lib, rows, ids, by_id, tree, tags }
    }

    /// The item holding an attachment of these bytes (`hash`, as `lock.toml` records it), and
    /// the file's path, when it is on disk. How an item is known again after its folder was
    /// renamed outside the app (spec 10): a tab on its file follows it there, and so does the
    /// table's selection.
    pub fn attachment_by_hash(&self, hash: &str) -> Option<(usize, PathBuf)> {
        self.lib.items.iter().enumerate().find_map(|(i, it)| it.lock.iter().find(|e| !e.is_asset() && e.hash.as_deref() == Some(hash)).map(|e| (i, it.dir.join(&e.name))).filter(|(_, p)| p.is_file()))
    }

    /// Whether only a scan shows what changed in the item folders `dirs`: one is another
    /// project's (read by a link, its folder outside this one), or an item with links went or
    /// moved, and they with it.
    pub fn needs_scan(&self, dirs: &[PathBuf]) -> bool {
        self.lib.items.iter().filter(|i| i.outside || !i.links.is_empty()).any(|i| dirs.contains(&i.dir) && (i.outside || !i.dir.join(crate::item::BIB_FILE).is_file()))
    }

    /// Items read again: changed in place, gone, or new (at the end).
    pub fn apply(&mut self, read: Vec<ReadItem>) {
        // Found by their row id rather than compared with every item's folder: 300 folders read
        // again took 24.9 ms on 5,000 items that way. Rows that go are marked and taken out
        // together after, so the indices `by_id` holds stay right meanwhile.
        let refs = self.lib.project.refs_dirs();
        let mut gone: Vec<bool> = Vec::new();
        // The tree and the tags are counted over every item, so only when these changed: most
        // changes are an item's own (a field, an annotation).
        let (mut tree, mut tags) = (false, false);
        for (dir, item) in read {
            match (self.row_of(&refs, &dir), item) {
                (Some(i), Some((mut item, row))) => {
                    tags |= item.tags != self.lib.items[i].tags;
                    // Its links are in other folders: as they were.
                    item.links = std::mem::take(&mut self.lib.items[i].links);
                    self.lib.items[i] = item;
                    self.rows[i] = row;
                    if let Some(g) = gone.get_mut(i) {
                        *g = false;
                    }
                }
                (Some(i), None) => {
                    if gone.is_empty() {
                        gone.resize(self.lib.items.len(), false);
                    }
                    if let Some(g) = gone.get_mut(i) {
                        *g = true;
                    }
                    (tree, tags) = (true, true);
                }
                (None, Some((item, row))) => {
                    (tree, tags) = (true, true);
                    if !item.collection.is_empty() && !self.lib.collections.contains(&item.collection) {
                        self.lib.collections.push(item.collection.clone());
                        self.lib.collections.sort();
                    }
                    let id = item.rel_dir();
                    self.by_id.insert(id.clone(), self.lib.items.len());
                    self.rows.push(row);
                    self.ids.push(id);
                    self.lib.items.push(item);
                }
                (None, None) => {}
            }
        }
        if gone.contains(&true) {
            drop_gone(&mut self.lib.items, &gone);
            drop_gone(&mut self.rows, &gone);
            drop_gone(&mut self.ids, &gone);
            self.by_id = self.ids.iter().enumerate().map(|(i, id)| (id.clone(), i)).collect();
        }
        if tree {
            self.tree = listing::collection_tree(&self.lib.items, &self.lib.collections);
        }
        if tags {
            self.tags = listing::tag_counts(&self.lib.items);
        }
    }

    /// The row of the item in the folder `dir`, by its row id ([`Item::rel_dir`]: the reference
    /// directory as the project names it, then the folders below it), checked against the item's
    /// folder. Every reference directory `dir` is below is tried: one may hold another.
    fn row_of(&self, refs: &[(String, PathBuf)], dir: &Path) -> Option<usize> {
        refs.iter().find_map(|(name, root)| {
            let rel = dir.strip_prefix(root).ok()?;
            let mut id = name.clone();
            for part in rel.components() {
                let std::path::Component::Normal(p) = part else { return None };
                id.push('/');
                id.push_str(&p.to_string_lossy());
            }
            self.by_id.get(&id).copied().filter(|&i| self.lib.items.get(i).is_some_and(|it| it.dir == dir))
        })
    }

    /// The item folders that changes at `paths` touched, or `None` when the change is the
    /// collections' own (a folder that isn't an item made or removed) or a reference directory
    /// came or went: then only a scan will do. A path in one of `own`, the folders the caller
    /// itself renamed or removed, is that item's, never a collection removed.
    pub fn affected<'a>(&self, own: impl Iterator<Item = &'a Path> + Clone, paths: &[PathBuf]) -> Option<Vec<PathBuf>> {
        let known: HashSet<&Path> = self.lib.items.iter().map(|i| i.dir.as_path()).collect();
        let places = Places::new(&self.lib.project);
        if places.refs_changed(&self.lib) {
            return None;
        }
        let mut out: Vec<PathBuf> = Vec::new();
        let mut seen: HashSet<PathBuf> = HashSet::new();
        for p in paths {
            let dir = match own.clone().find(|o| p.starts_with(o)) {
                Some(dir) => dir.to_path_buf(),
                None => match places.changed(p, |dir| known.contains(dir)) {
                    Changed::Item(dir) => dir,
                    Changed::Collection => return None,
                    Changed::Ignored => continue,
                },
            };
            if seen.insert(dir.clone()) {
                out.push(dir);
            }
        }
        Some(out)
    }
}

/// `v` without the entries `gone` marks (in order; those past its end stay).
fn drop_gone<T>(v: &mut Vec<T>, gone: &[bool]) {
    let mut at = 0;
    v.retain(|_| {
        at += 1;
        !gone.get(at - 1).copied().unwrap_or(false)
    });
}
