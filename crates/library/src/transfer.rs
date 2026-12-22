//! Copying, moving and linking items and collections, in one project or into another (spec 3, 9):
//! what cut and paste does in the app, and `lib copy`, `lib move` and `lib link`.
//!
//! - A copy is a second item, its own from then on, wherever it goes: in the same project under
//!   a suffixed key, as two items can't have one.
//! - A link ([`crate::link`]) shows the one item in another collection too.
//! - A move out of a collection the item is only linked in ([`Options::from`]) moves the link;
//!   another project's item is only ever moved as its link, never out of its own project.
//! - Every link to what moved, and those that moved themselves, are made right after. An item
//!   that goes to another project stays linked where it was linked here.
//! - A collection copied or moved to another project takes what it shows: for a link whose item
//!   isn't in the collection, the item is copied there (the original stays).
//! - Into another project an item is copied or moved whole: `ref.bib`, the attachments, the
//!   annotation file, `assets/`, the OCR files. The same paper there already, by the duplicate
//!   rules of spec 7.2 (content hash, DOI, arXiv id, ISBN), is refused and reported; its key taken
//!   there by another paper gets a suffix by the key rules (spec 4.1), and the files named after
//!   it, `ref.bib`'s key, `lock.toml` and the annotations' `file` follow, as a rename does.
//! - A collection takes its whole subtree; a collection of the same name at the target is merged
//!   into. A collection is never moved into itself or below itself.
//! - Reading state is kept by the attachment's content hash (spec 8), so it follows by itself.
//!
//! Nothing is left half done. A copy is built under a hidden name beside where it goes and
//! renamed into place. A move is a rename; across file systems it is a copy, checked byte for
//! byte and synced, and only then is the original removed. Files are copied by
//! [`crate::clone::copy_file`] (a clone where the file system makes one). Links are never
//! followed: a link inside an item is not copied (it could point out of the project), and an item
//! holding one isn't moved across file systems; a collection or target reached through a link is
//! refused, as ingest refuses one (spec 7).
//!
//! Everything a source names is checked before the first change (unknown keys and collections,
//! a target that is an item or a link, a collection into itself); after that each item has its
//! own outcome, and one failing doesn't stop the rest (spec 7.2: each input's result reported).

use crate::fsio::{is_safe_relative, write_atomic};
use crate::ingest::dup::{self, Rule};
use crate::ingest::{refuse_symlinks, remove_path, temp_in};
use crate::item::{BIB_FILE, Item};
use crate::link::{self, Link, State, Unlinked};
use crate::rename::{self, RenamePlan};
use crate::scan::Library;
use crate::{Error, Result, key, lock};
use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::mem::DropGuard;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Copy,
    Move,
    Link,
}

/// What to copy or move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// An item, by key (case ignored, spec 4.1).
    Item(String),
    /// A collection, as the folders below a reference directory (`transformers/vision`).
    Collection(Vec<String>),
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The collection at the target it all goes into (folders below a reference directory);
    /// empty: the top.
    pub collection: Vec<String>,
    /// For a move of items: the collection they are taken from, as shown (it and those below).
    /// An item that is there by a link has the link moved, not itself. `None`: the item itself.
    pub from: Option<Vec<String>>,
    /// Check and report everything, but change nothing.
    pub dry_run: bool,
}

/// How one item went.
#[derive(Clone, Debug)]
pub enum Status {
    /// Copied, moved or linked.
    Done,
    /// Moving it would leave it where it is.
    Unchanged,
    /// The target project has the same paper (spec 7.2): nothing was done.
    Duplicate { rule: Rule, key: String, dir: PathBuf },
    Failed(Error),
}

#[derive(Clone, Debug)]
pub struct ItemResult {
    /// Its key and folder where it was.
    pub key: String,
    pub from: PathBuf,
    /// Its key and folder at the target: the same key unless it was taken there.
    pub new_key: String,
    pub to: PathBuf,
    pub status: Status,
    /// Items at the target that may be the same paper (title, first author, year): done anyway.
    pub possible_duplicates: Vec<String>,
    /// Symbolic links inside it that weren't copied, relative to the item folder.
    pub skipped: Vec<String>,
    /// What moved is a link to it (from and to are the link's folders).
    pub link: bool,
    /// What was made leads into another project.
    pub outside: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    /// Source and target are one project.
    pub same_project: bool,
    pub items: Vec<ItemResult>,
    /// Collection folders made at the target.
    pub collections: Vec<PathBuf>,
    /// After a move: source collection folders removed (emptied), and those left because
    /// something stayed in them (a duplicate, a link, a file whose name was taken at the target).
    pub removed: Vec<PathBuf>,
    pub left: Vec<PathBuf>,
    /// Links in the source project that lead into another one now: their item moved there.
    pub now_outside: Vec<PathBuf>,
    /// Links that couldn't be copied, moved or made right after a move.
    pub bad_links: Vec<Unlinked>,
}

impl Report {
    /// Items copied, moved or linked.
    pub fn done(&self) -> usize {
        self.items.iter().filter(|r| matches!(r.status, Status::Done)).count()
    }
}

/// A collection named on the command line or picked in the sidebar: its folder in each reference
/// directory that has it.
struct Source {
    parts: Vec<String>,
    roots: Vec<PathBuf>,
}

fn invalid(msg: String) -> Error {
    Error::new("invalid_argument", msg)
}

/// Collection folders as given (`a/b`) checked: relative, no `..`, nothing hidden.
pub fn parse_collection(path: &str) -> Result<Vec<String>> {
    let p = path.trim_matches('/');
    if p.is_empty() {
        return Ok(Vec::new());
    }
    if !is_safe_relative(p) || p.split('/').any(|x| x.starts_with('.')) {
        return Err(invalid(format!("{path:?} isn't a collection path (folders under the reference directory, `/`-separated)")));
    }
    Ok(p.split('/').map(str::to_string).collect())
}

/// A regular file: not a link, and not a pipe or device, which a copy would read forever or
/// not at all.
#[expect(clippy::filetype_is_file, reason = "regular files only is the point: a link or a pipe is never copied")]
fn regular(t: std::fs::FileType) -> bool {
    t.is_file()
}

/// Whether the folder `dir` is an item (holds `ref.bib`).
fn is_item(dir: &Path) -> bool {
    dir.join(BIB_FILE).is_file()
}

/// The collection `parts` in `lib`'s project: its folder in every reference directory that has
/// it. A folder reached through a link, or one that is an item, is refused.
fn find_collection(lib: &Library, parts: &[String]) -> Result<Source> {
    let rel = parts.join("/");
    let mut roots = Vec::new();
    for (_, refs) in lib.project.refs_dirs() {
        let dir = refs.join(&rel);
        if !dir.exists() && std::fs::symlink_metadata(&dir).is_err() {
            continue;
        }
        refuse_symlinks(&refs, &rel)?;
        if link::is_leaf(&dir) {
            return Err(invalid(format!("{} is an item, not a collection", dir.display())).at(&dir));
        }
        if dir.is_dir() {
            roots.push(dir);
        }
    }
    if roots.is_empty() {
        return Err(Error::new("no_such_collection", format!("no collection {rel} in the project at {}", lib.project.root.display())));
    }
    Ok(Source { parts: parts.to_vec(), roots })
}

/// The item `k` names (case ignored): one, else `no_such_item`, or `duplicate_key` when two
/// folders hold it.
pub(crate) fn find_item<'a>(lib: &'a Library, k: &str) -> Result<&'a Item> {
    let mut found = lib.items.iter().filter(|i| key::same(&i.key, k));
    let first = found.next().ok_or_else(|| Error::new("no_such_item", format!("no item {k} in the project at {}", lib.project.root.display())))?;
    if found.next().is_some() {
        return Err(Error::new("duplicate_key", format!("more than one folder holds the key {k}; `lib check` lists them")));
    }
    Ok(first)
}

/// Where the target collection `parts` is in `lib`'s project: in the first reference directory
/// that has it, else the first (where ingest puts new items); with that directory's name. Refused
/// when a folder on the way is a link or an item.
fn target_dir(lib: &Library, parts: &[String]) -> Result<(PathBuf, String)> {
    let dirs = lib.project.refs_dirs();
    let rel = parts.join("/");
    let (name, refs) = dirs.iter().find(|(_, r)| !parts.is_empty() && r.join(&rel).is_dir()).or_else(|| dirs.first()).cloned().ok_or_else(|| Error::new("invalid_project", "the project has no reference directory"))?;
    if parts.is_empty() {
        return Ok((refs, name));
    }
    refuse_symlinks(&refs, &rel)?;
    let mut dir = refs;
    for p in parts {
        dir.push(p);
        if link::is_leaf(&dir) {
            return Err(invalid(format!("{} is an item, not a collection", dir.display())).at(&dir));
        }
        if dir.exists() && !dir.is_dir() {
            return Err(invalid(format!("{} isn't a folder", dir.display())).at(&dir));
        }
    }
    Ok((dir, name))
}

/// Below a collection being copied or moved to `dst`: every folder that would be merged into
/// one at the target is a real folder and not an item there. Checked before the first change.
fn check_merge(src: &Path, dst: &Path) -> Result<()> {
    match std::fs::symlink_metadata(dst) {
        Err(_) => return Ok(()),
        Ok(m) if m.file_type().is_symlink() => return Err(invalid(format!("{} is a symlink: nothing is written through one", dst.display())).at(dst)),
        Ok(m) if !m.is_dir() => return Err(invalid(format!("{} isn't a folder", dst.display())).at(dst)),
        Ok(_) if link::is_leaf(dst) => return Err(invalid(format!("{} is an item, not a collection", dst.display())).at(dst)),
        Ok(_) => {}
    }
    for e in std::fs::read_dir(src).map_err(|e| Error::io(src, e))?.flatten() {
        let name = e.file_name();
        if name.as_encoded_bytes().starts_with(b".") || !e.file_type().is_ok_and(|t| t.is_dir()) || link::is_leaf(&e.path()) {
            continue;
        }
        check_merge(&e.path(), &dst.join(&name))?;
    }
    Ok(())
}

/// Copy the folder `src` into the new folder `dst` (made already), file by file
/// ([`crate::clone::copy_file`]). A link or anything that isn't a file or folder isn't copied: its
/// path relative to the item goes in `skipped`; when `moving` it is an error instead (the
/// original would be removed without it).
fn copy_tree(src: &Path, dst: &Path, rel: &str, moving: bool, skipped: &mut Vec<String>) -> Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(src).map_err(|e| Error::io(src, e))?.collect::<std::io::Result<_>>().map_err(|e| Error::io(src, e))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for e in entries {
        let name = e.file_name();
        let here = if rel.is_empty() { name.to_string_lossy().into_owned() } else { format!("{rel}/{}", name.to_string_lossy()) };
        let (from, to) = (e.path(), dst.join(&name));
        let t = e.file_type().map_err(|err| Error::io(&from, err))?;
        if t.is_dir() {
            #[expect(clippy::create_dir, reason = "inside a folder this copy made: nothing else can be there")]
            std::fs::create_dir(&to).map_err(|err| Error::io(&to, err))?;
            copy_tree(&from, &to, &here, moving, skipped)?;
        } else if regular(t) {
            crate::clone::copy_file(&from, &to).map_err(|err| Error::io(&from, err))?;
        } else if moving {
            return Err(invalid(format!("{} is a symlink or a special file: it can't go to another disk without following it, so nothing was moved", from.display())).at(&from));
        } else {
            skipped.push(here);
        }
    }
    Ok(())
}

/// Before an original is removed: every file under `src` has a copy under `dst` with the same
/// bytes, synced to disk.
fn verify_tree(src: &Path, dst: &Path) -> Result<()> {
    for e in std::fs::read_dir(src).map_err(|e| Error::io(src, e))?.flatten() {
        let (from, to) = (e.path(), dst.join(e.file_name()));
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            verify_tree(&from, &to)?;
            continue;
        }
        let copy = std::fs::File::open(&to).map_err(|err| Error::io(&to, err))?;
        copy.sync_all().map_err(|err| Error::io(&to, err))?;
        let (a, b) = (lock::hash_file(&from).map_err(|err| Error::io(&from, err))?, lock::hash_file(&to).map_err(|err| Error::io(&to, err))?);
        if a != b {
            return Err(Error::new("io", format!("the copy of {} doesn't have its bytes ({b}, not {a}); the original stays", from.display())).at(&to));
        }
    }
    Ok(())
}

/// The files of an item folder renamed and rewritten in place for its new key (in a folder
/// being built: a failure throws the folder away).
fn rekey_in(dir: &Path, old: &str, new: &str) -> Result<()> {
    let (moves, writes) = rename::rewrites(dir, old, new)?;
    for (a, b) in moves {
        std::fs::rename(dir.join(&a), dir.join(&b)).map_err(|e| Error::io(dir.join(&a), e))?;
    }
    for (name, text) in writes {
        write_atomic(&dir.join(name), text.as_bytes())?;
    }
    Ok(())
}

/// Copy the item folder `src` to `parent/new`: built under a hidden name in `parent` and renamed
/// into place, its key changed from `old` to `new` on the way. With `moving`, checked byte for
/// byte before it is put in place (the original is removed next). The links not copied.
fn copy_item(src: &Path, parent: &Path, old: &str, new: &str, moving: bool) -> Result<(PathBuf, Vec<String>)> {
    let fin = parent.join(new);
    std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    let stage = temp_in(parent, &format!("copying-{new}"));
    #[expect(clippy::create_dir, reason = "one folder, made fresh: one already there must be an error")]
    std::fs::create_dir(&stage).map_err(|e| Error::io(&stage, e))?;
    let guard = DropGuard::new(stage.clone(), remove_path);
    let mut skipped = Vec::new();
    copy_tree(src, &stage, "", moving, &mut skipped)?;
    if moving {
        verify_tree(src, &stage)?;
    }
    if !key::same(old, new) {
        rekey_in(&stage, old, new)?;
    }
    // Whole or not at all: the folder appears with every file in it.
    if fin.exists() {
        return Err(Error::new("key_exists", format!("{} exists", fin.display())).at(&fin));
    }
    std::fs::rename(&stage, &fin).map_err(|e| Error::io(&fin, e))?;
    DropGuard::dismiss(guard);
    Ok((fin, skipped))
}

/// Move the item folder `src` (key `old`) to `parent/new`: a rename (under a hidden name in
/// `parent` first, so a rename across file systems is found before anything changes), the files
/// named after the key following (`RenamePlan`, which undoes itself if a step fails). Across file
/// systems: a checked copy ([`copy_item`]), then the original removed.
fn move_item_as(src: &Path, parent: &Path, old: &str, new: &str) -> Result<PathBuf> {
    let fin = parent.join(new);
    if fin.exists() {
        return Err(Error::new("key_exists", format!("{} exists", fin.display())).at(&fin));
    }
    let (moves, writes) = if key::same(old, new) { (Vec::new(), Vec::new()) } else { rename::rewrites(src, old, new)? };
    std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    let stage = temp_in(parent, &format!("moving-{new}"));
    match std::fs::rename(src, &stage) {
        Ok(()) => {
            let plan = RenamePlan { old: old.to_string(), new: new.to_string(), from: stage.clone(), to: fin.clone(), moves, writes, links: Vec::new() };
            if let Err(e) = plan.apply() {
                // The plan put its own steps back: the folder is at `stage`, as it was.
                return Err(match std::fs::rename(&stage, src) {
                    Ok(()) => e,
                    Err(back) => e.also(format!("and it couldn't be put back: it is at {} ({back})", stage.display())),
                });
            }
            Ok(fin)
        }
        Err(e) if e.kind() == ErrorKind::CrossesDevices => {
            let (fin, _) = copy_item(src, parent, old, new, true)?;
            std::fs::remove_dir_all(src).map_err(|rm| Error::new("io", format!("copied to {}, but the original couldn't be removed ({rm}); the item is in both places now", fin.display())).at(src))?;
            Ok(fin)
        }
        Err(e) => Err(Error::io(src, e)),
    }
}

/// Move the item folder `from` to `to`, keeping its key.
pub(crate) fn move_item(from: &Path, to: &Path) -> Result<()> {
    let k = to.file_name().map_or_default(|n| n.to_string_lossy());
    move_item_as(from, to.parent().unwrap_or(to), &k, &k).map(drop)
}

/// Copying or moving: the libraries, what's known at the target, and the report so far.
struct Run<'a> {
    src: &'a Library,
    /// The target project when it isn't the source's: kept up to date with what lands there, so
    /// a later source sees an earlier one as a duplicate or its key as taken.
    dst: Option<&'a mut Library>,
    index: Option<dup::Index>,
    mode: Mode,
    dry: bool,
    /// [`Options::from`].
    out_of: Option<Vec<String>>,
    /// Item and link folders handled already (an item named and also in a collection named).
    seen: HashSet<PathBuf>,
    /// Keys given to what was copied, without case.
    given: HashSet<String>,
    /// Links in the collections copied or moved, and the folder and collection each goes into:
    /// made last, once it is known where their items are.
    links: Vec<(&'a Link, PathBuf, String, Vec<String>)>,
    /// Where the items handled are now (for one the target had already, that one).
    landed: HashMap<PathBuf, PathBuf>,
    /// Source collection folders, to be removed once empty; those inside one before it.
    emptied: Vec<PathBuf>,
    /// Folders that moved, for the links.
    moved: Vec<(PathBuf, PathBuf)>,
    report: Report,
}

/// Whether the folder `dir` is a link to the item folder `item`.
fn leads_to(dir: &Path, item: &Path) -> bool {
    if !link::is_link(dir) {
        return false;
    }
    let l = Link::load(dir.to_path_buf(), String::new(), Vec::new());
    l.target.as_deref().is_some_and(|t| link::same_dir(t, item)) || l.real_target().is_some_and(|t| link::same_dir(&t, item))
}

/// The report's line for `item`, going to `to`.
fn result(item: &Item, to: PathBuf) -> ItemResult {
    ItemResult { key: item.key.clone(), from: item.dir.clone(), new_key: item.key.clone(), to, status: Status::Done, possible_duplicates: Vec::new(), skipped: Vec::new(), link: false, outside: false }
}

impl<'a> Run<'a> {
    /// A link to `item` in the folder `parent`. When moving, `old` is the link it takes the
    /// place of.
    fn link(&mut self, item: &Item, parent: &Path, old: Option<&Link>) {
        let name = item.dir.file_name().unwrap_or_default();
        let mut r = result(item, parent.join(name));
        r.link = old.is_some();
        r.outside = self.dst.is_some() || item.outside;
        if let Some(l) = old {
            r.from.clone_from(&l.dir);
        }
        let there = |p: &Path| p == item.dir || leads_to(p, &item.dir);
        r.status = if there(&r.to) {
            // It shows there already; a link moved there is one too many, unless it's that one.
            match old.filter(|l| l.dir != r.to && !self.dry) {
                Some(l) => link::remove(&l.dir).map_or_else(Status::Failed, |()| Status::Done),
                None => Status::Unchanged,
            }
        } else if let Some((rule, have)) = self.already(item) {
            r.outside = false;
            Status::Duplicate { rule, key: have.key.clone(), dir: have.dir.clone() }
        } else if std::fs::symlink_metadata(&r.to).is_ok() || self.dst.as_ref().is_some_and(|d| d.is_taken(&item.key)) {
            Status::Failed(Error::new("key_exists", format!("another item or a collection is called {} there", item.key)).at(&r.to))
        } else if self.dry {
            Status::Done
        } else {
            let done = link::create(&r.to, &item.dir).and_then(|()| old.map_or(Ok(()), |l| link::remove(&l.dir)));
            done.map_or_else(Status::Failed, |()| Status::Done)
        };
        self.report.items.push(r);
    }

    /// The same paper at the target, in another project (spec 7.2), and by which rule. The very
    /// item, there by a link, isn't one.
    fn already(&mut self, item: &Item) -> Option<(Rule, &Item)> {
        let dst = self.dst.as_deref()?;
        let index = self.index.get_or_insert_with(|| dup::Index::new(dst));
        let by_hash = item.lock.iter().filter(|e| !e.is_asset()).filter_map(|e| e.hash.as_deref()).find_map(|h| index.by_hash(h).first().map(|&p| (Rule::Hash, p)));
        let (rule, pos) = by_hash.or_else(|| index.by_ids(&dup::item_ids(item), None))?;
        dst.items.get(pos).filter(|have| self.mode == Mode::Copy || !link::same_dir(&have.dir, &item.dir)).map(|have| (rule, have))
    }

    /// One item into the folder `parent` (the collection `coll` of the reference directory
    /// `refs` at the target).
    fn item(&mut self, item: &Item, parent: &Path, refs: &str, coll: &[String]) {
        if !self.seen.insert(item.dir.clone()) {
            return;
        }
        if self.mode == Mode::Link {
            self.link(item, parent, None);
            return;
        }
        if self.mode == Mode::Move {
            // What shows where it is taken from is a link: that is what moves.
            let within = self.out_of.clone().unwrap_or_default();
            if item.outside || (self.out_of.is_some() && item.is_linked_in(&within)) {
                let src = self.src;
                let old = src.links_to(item).find(|l| l.collection.starts_with(&within));
                self.link(item, parent, old);
                return;
            }
        }
        self.whole(item, parent, refs, coll, self.mode);
    }

    /// The item itself, copied or moved.
    fn whole(&mut self, item: &Item, parent: &Path, refs: &str, coll: &[String], mode: Mode) {
        let mut r = result(item, parent.join(&item.key));
        // Moving it where a link to it is: it takes the link's place.
        let mut place = None;
        if mode == Mode::Move && item.dir.parent() == Some(parent) {
            r.status = Status::Unchanged;
            self.landed.insert(item.dir.clone(), item.dir.clone());
            self.report.items.push(r);
            return;
        }
        if let Some((rule, have)) = self.already(item) {
            let dir = have.dir.clone();
            r.status = Status::Duplicate { rule, key: have.key.clone(), dir: dir.clone() };
            self.landed.insert(item.dir.clone(), dir);
            self.report.items.push(r);
            return;
        }
        let there = |k: &str| std::fs::symlink_metadata(parent.join(k)).is_ok();
        if mode == Mode::Move {
            place = leads_to(&r.to, &item.dir).then(|| r.to.clone());
        }
        match &self.dst {
            None if mode == Mode::Move => {
                if place.is_none() && there(&item.key) {
                    r.status = Status::Failed(Error::new("key_exists", format!("{} exists", r.to.display())).at(&r.to));
                    self.report.items.push(r);
                    return;
                }
            }
            // A copy in the same project: its key is the original's, so it always gets a suffix;
            // two of one paper is what was asked for.
            None => {
                let (lib, given) = (self.src, &self.given);
                r.new_key = key::with_suffix(&item.key, |k| lib.is_taken(k) || given.contains(&k.to_ascii_lowercase()) || there(k));
            }
            Some(dst) => {
                if let Some(ix) = &self.index {
                    r.possible_duplicates = item.bib.as_ref().map_or_default(|e| ix.possible(e).iter().map(|&p| &dst.items[p]).filter(|i| !link::same_dir(&i.dir, &item.dir)).map(|i| i.key.clone()).collect());
                }
                r.new_key = key::with_suffix(&item.key, |k| dst.items.iter().any(|i| key::same(&i.key, k) && !link::same_dir(&i.dir, &item.dir)) || (there(k) && place.is_none()));
            }
        }
        r.to = parent.join(&r.new_key);
        if !self.dry {
            let done = match mode {
                Mode::Move => {
                    let cleared = place.as_ref().map_or(Ok(()), |l| link::remove(l));
                    cleared.and_then(|()| move_item_as(&item.dir, parent, &item.key, &r.new_key).map(drop)).inspect_err(|_| {
                        if let Some(l) = &place {
                            link::create(l, &item.dir).unwrap_or_default();
                        }
                    })
                }
                Mode::Copy | Mode::Link => copy_item(&item.dir, parent, &item.key, &r.new_key, false).map(|(_, skipped)| r.skipped = skipped),
            };
            if let Err(e) = done {
                r.status = Status::Failed(e);
                self.report.items.push(r);
                return;
            }
        }
        self.given.insert(r.new_key.to_ascii_lowercase());
        self.landed.insert(item.dir.clone(), r.to.clone());
        if mode == Mode::Move {
            self.moved.push((item.dir.clone(), r.to.clone()));
        }
        if let Some(dst) = &mut self.dst {
            let landed = if self.dry {
                let mut it = item.clone();
                (it.key, it.dir, it.refs, it.collection) = (r.new_key.clone(), r.to.clone(), refs.to_string(), coll.to_vec());
                it
            } else {
                Item::load(&r.to, refs, coll.to_vec())
            };
            dst.items.push(landed);
            let pos = dst.items.len() - 1;
            if let Some(ix) = &mut self.index {
                ix.set(pos, &dst.items[pos]);
            }
        }
        self.report.items.push(r);
    }

    /// The links in the collections copied or moved, each made in its new place to where its
    /// item is now; the old one goes when moving.
    fn finish_links(&mut self) {
        for (l, parent, refs, coll) in std::mem::take(&mut self.links) {
            if let Err(e) = self.finish_link(l, &parent, &refs, &coll) {
                self.report.bad_links.push((l.dir.clone(), e));
            }
        }
    }

    fn finish_link(&mut self, l: &Link, parent: &Path, refs: &str, coll: &[String]) -> Result<()> {
        let Some(target) = &l.target else { return Err(Error::new("link_broken", format!("{} leads nowhere: it stays where it is", l.rel_dir()))) };
        if self.dst.is_some() && l.state == State::Broken {
            return Err(Error::new("link_broken", format!("{} leads nowhere: it stays where it is", l.rel_dir())));
        }
        // The other project gets the paper: its copy, unless one landed there already.
        if self.dst.is_some() && !self.landed.contains_key(target) {
            let src = self.src;
            if let Some(item) = src.items.iter().find(|i| i.dir == *target) {
                self.whole(item, parent, refs, coll, Mode::Copy);
            }
        }
        let to = self.landed.get(target).cloned().unwrap_or_else(|| target.clone());
        // As its item is called there; a folder the person named otherwise keeps its name.
        let own = l.dir.file_name().unwrap_or_default();
        let name = if l.dir.file_name() == target.file_name() { to.file_name().unwrap_or_default() } else { own };
        let at = parent.join(name);
        if self.dry {
            return Ok(());
        }
        let there = to.parent() == Some(parent) || leads_to(&at, &to);
        if !there {
            link::create(&at, &to)?;
        }
        if self.mode == Mode::Move && at != l.dir {
            link::remove(&l.dir)?;
        }
        Ok(())
    }

    /// The collection folder `dir` at the target is there (made when it isn't).
    fn make_dir(&mut self, dir: &Path) -> Result<()> {
        if dir.is_dir() || self.report.collections.iter().any(|c| c == dir) {
            return Ok(());
        }
        if !self.dry {
            std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        self.report.collections.push(dir.to_path_buf());
        Ok(())
    }

    /// The collection folder `src` into the folder `dst` (the collection `coll` at the target),
    /// merged into what's there: its items, the collections below it, and its loose files (each
    /// only where its name is free). After a move, `src` goes once nothing is left in it.
    fn collection(&mut self, src: &Path, dst: &Path, refs: &str, coll: &[String]) {
        if let Err(e) = self.make_dir(dst) {
            self.fail_all_under(src, &e);
            return;
        }
        let mut entries: Vec<_> = match std::fs::read_dir(src) {
            Ok(rd) => rd.flatten().collect(),
            Err(e) => {
                self.fail_all_under(src, &Error::io(src, e));
                return;
            }
        };
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for e in entries {
            let name = e.file_name();
            let (from, to) = (e.path(), dst.join(&name));
            let Ok(t) = e.file_type() else { continue };
            // Hidden folders (`.git`) and links stay: a scan doesn't go into them either.
            if t.is_dir() && !name.as_encoded_bytes().starts_with(b".") {
                if is_item(&from) {
                    let src_lib = self.src;
                    if let Some(item) = src_lib.items.iter().find(|i| i.dir == from)
                        && self.seen.insert(item.dir.clone())
                    {
                        self.whole(item, dst, refs, coll, self.mode);
                    }
                } else if link::is_link(&from) {
                    let src_lib = self.src;
                    if let Some(l) = src_lib.links.iter().find(|l| l.dir == from)
                        && self.seen.insert(from)
                    {
                        self.links.push((l, dst.to_path_buf(), refs.to_string(), coll.to_vec()));
                    }
                } else {
                    let mut c = coll.to_vec();
                    c.push(name.to_string_lossy().into_owned());
                    self.collection(&from, &to, refs, &c);
                }
            } else if regular(t) && std::fs::symlink_metadata(&to).is_err() && !self.dry {
                // A loose file (a README beside the items): the collection's own, so it goes too.
                // One whose name is taken at the target stays, and so does its folder.
                let moved = match self.mode {
                    Mode::Copy | Mode::Link => crate::clone::copy_file(&from, &to).map(drop),
                    Mode::Move => std::fs::rename(&from, &to).or_else(|e| if e.kind() == ErrorKind::CrossesDevices { crate::clone::copy_file(&from, &to).and_then(|_| std::fs::remove_file(&from)) } else { Err(e) }),
                };
                // What wasn't copied or moved is left where it was; the folder then stays and
                // the report says so.
                moved.unwrap_or_default();
            }
        }
        if self.mode == Mode::Move && !self.dry {
            self.emptied.push(src.to_path_buf());
        }
    }

    /// Once every item is where it goes: the links in what was copied or moved, those to what
    /// moved, and the source folders left empty.
    fn finish(mut self) -> Report {
        self.finish_links();
        if !self.dry && !self.moved.is_empty() {
            let theirs = self.dst.as_ref().map_or(&[][..], |d| &d.links);
            self.report.bad_links.extend(link::relink(self.src.links.iter().filter(|l| !self.seen.contains(&l.dir)).chain(theirs), &self.moved));
        }
        if self.dst.is_some() {
            let gone: HashMap<&PathBuf, &PathBuf> = self.moved.iter().map(|(from, to)| (from, to)).collect();
            // By the name the link has now: it followed its item's new key.
            let now = |l: &Link| {
                let to = gone.get(l.target.as_ref()?)?;
                let renamed = l.dir.with_file_name(to.file_name()?);
                Some(if !self.dry && link::is_link(&renamed) { renamed } else { l.dir.clone() })
            };
            self.report.now_outside = self.src.links.iter().filter(|l| !self.seen.contains(&l.dir)).filter_map(now).collect();
        }
        for dir in std::mem::take(&mut self.emptied) {
            if std::fs::remove_dir(&dir).is_ok() { &mut self.report.removed } else { &mut self.report.left }.push(dir);
        }
        self.report
    }

    /// The items under `dir` all failed with `e` (the collection's folder couldn't be made or read).
    fn fail_all_under(&mut self, dir: &Path, e: &Error) {
        let under: Vec<&Item> = self.src.items.iter().filter(|i| i.dir.starts_with(dir) && !self.seen.contains(&i.dir)).collect();
        for i in under {
            self.seen.insert(i.dir.clone());
            self.report.items.push(ItemResult { status: Status::Failed(e.clone()), ..result(i, i.dir.clone()) });
        }
    }
}

/// A name for a copy of the collection folders `roots` beside them: `name 2`, `name 3`…
fn free_name(roots: &[PathBuf], name: &str) -> String {
    let free = |n: &str| roots.iter().all(|r| std::fs::symlink_metadata(r.with_file_name(n)).is_err());
    (2_u32..).map(|n| format!("{name} {n}")).find(|n| free(n)).unwrap_or_else(|| name.to_string())
}

/// Copy, move or link `what` from the project `src` into the collection `opts.collection` of the
/// project `dst` (`None`: the same project). Checked whole first: an error here changes nothing.
/// `into_itself`: a collection into itself or below itself; `no_such_item`,
/// `no_such_collection`, `duplicate_key`; `invalid_argument` for a target that is an item or a
/// symbolic link, and for linking a collection, or at the top of the same project (where every
/// item shows anyway). Then each item's outcome is in the report.
pub fn transfer(src: &Library, dst: Option<&mut Library>, what: &[What], mode: Mode, opts: &Options) -> Result<Report> {
    let dst = dst.filter(|d| !link::same_dir(&d.project.root, &src.project.root));
    let same = dst.is_none();
    if mode == Mode::Link {
        if what.iter().any(|w| matches!(w, What::Collection(_))) {
            return Err(invalid("a collection can't be linked: name the items".to_string()));
        }
        if same && opts.collection.is_empty() {
            return Err(invalid("every item shows at the top of its project already: name the collection to link it into".to_string()));
        }
    }
    let target = dst.as_deref().unwrap_or(src);
    let (tdir, refs) = target_dir(target, &opts.collection)?;
    // Everything named, found and checked before the first change.
    enum Named<'a> {
        Item(&'a Item),
        Collection(Source),
    }
    let mut named = Vec::new();
    for w in what {
        match w {
            What::Item(k) => named.push(Named::Item(find_item(src, k)?)),
            What::Collection(parts) => {
                let s = find_collection(src, parts)?;
                let name = parts.last().cloned().unwrap_or_default();
                for root in &s.roots {
                    if same && (tdir.starts_with(root) || link::same_dir(&tdir, root)) {
                        return Err(Error::new("into_itself", format!("the collection {} can't go into itself or a collection inside it", parts.join("/"))));
                    }
                    // A copy beside the original goes under a name of its own: nothing to merge.
                    if !(mode == Mode::Copy && root.parent() == Some(tdir.as_path())) {
                        check_merge(root, &tdir.join(&name))?;
                    }
                }
                named.push(Named::Collection(s));
            }
        }
    }
    let mut run = Run {
        src,
        dst,
        index: None,
        mode,
        dry: opts.dry_run,
        out_of: opts.from.clone(),
        seen: HashSet::new(),
        given: HashSet::new(),
        links: Vec::new(),
        landed: HashMap::new(),
        emptied: Vec::new(),
        moved: Vec::new(),
        report: Report { same_project: same, ..Report::default() },
    };
    for n in named {
        match n {
            Named::Item(item) => run.item(item, &tdir, &refs, &opts.collection),
            Named::Collection(s) => {
                let mut name = s.parts.last().cloned().unwrap_or_default();
                if same && mode == Mode::Copy && s.roots.iter().any(|r| r.parent() == Some(tdir.as_path())) {
                    name = free_name(&s.roots, &name);
                }
                let mut coll = opts.collection.clone();
                coll.push(name.clone());
                let to = tdir.join(&name);
                for root in &s.roots {
                    if same && mode == Mode::Move && root.parent() == Some(tdir.as_path()) {
                        // Already there: every item in it stays as it is.
                        for i in src.items.iter().filter(|i| i.dir.starts_with(root)) {
                            run.item(i, i.dir.parent().unwrap_or(root), &refs, &i.collection);
                        }
                        continue;
                    }
                    // In one project, a collection not yet at the target goes in one rename.
                    if same && mode == Mode::Move && !opts.dry_run && !to.exists() && std::fs::create_dir_all(&tdir).is_ok() && std::fs::rename(root, &to).is_ok() {
                        for i in src.items.iter().filter(|i| i.dir.starts_with(root)) {
                            if !run.seen.insert(i.dir.clone()) {
                                continue;
                            }
                            let at = to.join(i.dir.trim_prefix(root));
                            run.report.items.push(result(i, at));
                        }
                        run.moved.push((root.clone(), to.clone()));
                        run.report.collections.push(to.clone());
                        run.report.removed.push(root.clone());
                        continue;
                    }
                    run.collection(root, &to, &refs, &coll);
                }
            }
        }
    }
    Ok(run.finish())
}
