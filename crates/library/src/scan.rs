//! Reading a whole project: every reference directory walked for items (a folder with
//! `ref.bib`; never searched below), each item read. Folders and items are read on several
//! threads: a 5000-item project is about 25 000 small files, and one thread spends most of its
//! time waiting on each `open`.
//!
//! A folder holding `link.toml` is a link to an item that is elsewhere ([`crate::link`]): the item
//! is listed once, and says every collection it is in.
//!
//! Hidden folders (`.git`) are skipped, and symbolic links to folders aren't followed (a link
//! back up would loop).

use crate::item::{BIB_FILE, Item};
use crate::key;
use crate::link::{self, LINK_FILE, Link, State};
use crate::project::Project;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Debug)]
pub struct Library {
    pub project: Project,
    /// By key, then by folder.
    pub items: Vec<Item>,
    /// Folders that couldn't be read, and reference directories that aren't there.
    pub problems: Vec<ScanProblem>,
    /// Every collection folder, empty ones too, as the parts between its reference directory
    /// and it, by path: a collection tree shows those with no items yet.
    pub collections: Vec<Vec<String>>,
    /// Every link, by folder, those that lead nowhere too.
    pub links: Vec<Link>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanProblem {
    /// `refs_missing`, `refs_nested` or `unreadable`.
    pub code: &'static str,
    pub path: PathBuf,
    pub message: String,
    /// The system's own number for it, when the system said no.
    pub os_error: Option<i32>,
    /// `refs_missing` where adding a paper makes the folder: the first reference directory, with
    /// nothing at its path. A clone of a project with no items yet is like this (git keeps no
    /// empty folder). A link whose target is away (a drive not connected) isn't.
    pub made_by_adding: bool,
}

impl ScanProblem {
    /// Items may be there that the scan doesn't list: a library that shows without them must say
    /// so, or it looks as if they were gone. (One reference directory inside another hides
    /// nothing.)
    pub fn hides_items(&self) -> bool {
        self.code != "refs_nested"
    }

    /// For what can't be told without the items it hides.
    fn error(&self) -> crate::Error {
        crate::Error { os_error: self.os_error, ..crate::Error::new("io", self.message.clone()).at(&self.path) }
    }
}

/// `f` over `items` on up to `threads` threads, results in order.
pub fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZero::get).min(16).min(items.len().div_ceil(32));
    // Small batches: cheap to hand out, and the last thread isn't left with a long tail.
    spread(items, threads, 16, f)
}

/// `f` over `items` on `threads` threads, each taking `batch` of them at a time; results in order.
pub(crate) fn spread<T: Sync, R: Send>(items: &[T], threads: usize, batch: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    if threads <= 1 {
        return items.iter().map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let mut out: Vec<Option<R>> = Vec::from_fn(items.len(), |_| None);
    let chunks: Vec<Vec<(usize, R)>> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut got = Vec::new();
                    loop {
                        let start = next.fetch_add(batch, Ordering::Relaxed);
                        if start >= items.len() {
                            break;
                        }
                        for (i, it) in items.iter().enumerate().skip(start).take(batch) {
                            got.push((i, f(it)));
                        }
                    }
                    got
                })
            })
            .collect();
        // A worker's panic goes on here: its results missing, the list would be out of step.
        handles.into_iter().map(|h| h.join().unwrap_or_else(|p| std::panic::resume_unwind(p))).collect()
    });
    for (i, r) in chunks.into_iter().flatten() {
        out[i] = Some(r);
    }
    // Every index was handed to a worker, and every worker finished: none is left `None`.
    out.into_iter().flatten().collect()
}

enum Child {
    Item(PathBuf),
    Link(PathBuf),
    Collection(PathBuf, String),
}

/// What is in `dir`. A folder `known` to be an item isn't looked into again: 5,000 of them take
/// 25 ms, their names alone 3 ms.
fn list_dir(dir: &Path, known: &HashSet<&Path>) -> std::io::Result<Vec<Child>> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir)? {
        // Cut short (a network disk), the list isn't the folder's: what is missing would seem gone.
        let e = e?;
        let name = e.file_name();
        if name.as_encoded_bytes().starts_with(b".") || !e.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let path = e.path();
        if known.contains(path.as_path()) || path.join(BIB_FILE).is_file() {
            out.push(Child::Item(path));
        } else if path.join(LINK_FILE).is_file() {
            out.push(Child::Link(path));
        } else {
            out.push(Child::Collection(path, name.to_string_lossy().into_owned()));
        }
    }
    Ok(out)
}

/// An item folder found: its reference directory, collection and path.
type ItemDir = (String, Vec<String>, PathBuf);

/// The reference directories a scan walks, as the project names them and where they are. One
/// inside another (`refs/sub` beside `refs`, or a second name for one through a link) adds
/// nothing: its items are found from the outer one, and walking it too would list them twice
/// (and call every key a duplicate); it is left out with a `refs_nested` problem. One that
/// isn't there is left out with `refs_missing`, one the system keeps us out of with `unreadable`.
fn walked_refs(project: &Project, problems: &mut Vec<ScanProblem>) -> Vec<(String, PathBuf)> {
    let dirs = project.refs_dirs();
    let real: Vec<PathBuf> = dirs.iter().map(|(_, p)| p.canonicalize().unwrap_or_else(|_| p.clone())).collect();
    let mut out = Vec::new();
    for ((n, (name, path)), mine) in dirs.into_iter().enumerate().zip(&real) {
        let outer = real.iter().enumerate().find(|&(o, r)| o != n && mine.starts_with(r) && (mine != r || o < n)).map(|(o, _)| o);
        if let Some(within) = outer.and_then(|o| project.config.refs.get(o)) {
            problems.push(ScanProblem { code: "refs_nested", message: format!("the reference directory {name} is inside {within}, which lists its items already; take it out of the project file"), path, os_error: None, made_by_adding: false });
            continue;
        }
        let there = std::fs::metadata(&path);
        let os_error = there.as_ref().err().and_then(std::io::Error::raw_os_error);
        match there {
            Ok(m) if m.is_dir() => out.push((name, path)),
            // There, but the system doesn't let us look: not the same as gone.
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => problems.push(ScanProblem { code: "unreadable", message: e.to_string(), path, os_error, made_by_adding: false }),
            _ => {
                let made_by_adding = n == 0 && std::fs::symlink_metadata(&path).is_err();
                problems.push(ScanProblem { code: "refs_missing", message: format!("the reference directory {name} isn't there"), path, os_error, made_by_adding });
            }
        }
    }
    out
}

/// What a walk of the reference directories finds.
struct Found {
    items: Vec<ItemDir>,
    links: Vec<ItemDir>,
    /// `Library::collections`.
    collections: Vec<Vec<String>>,
}

fn find_all(project: &Project, problems: &mut Vec<ScanProblem>, known: &HashSet<&Path>) -> Found {
    let mut found = Vec::new();
    let mut links = Vec::new();
    let mut collections = Vec::new();
    // One level of folders at a time, each level's folders listed in parallel.
    let mut level: Vec<(String, Vec<String>, PathBuf)> = walked_refs(project, problems).into_iter().map(|(name, path)| (name, Vec::new(), path)).collect();
    while !level.is_empty() {
        let listed = par_map(&level, |(_, _, dir)| list_dir(dir, known));
        let mut next = Vec::new();
        for ((refs, coll, dir), children) in level.into_iter().zip(listed) {
            match children {
                Ok(children) => {
                    for c in children {
                        match c {
                            Child::Item(p) => found.push((refs.clone(), coll.clone(), p)),
                            Child::Link(p) => links.push((refs.clone(), coll.clone(), p)),
                            Child::Collection(p, name) => {
                                let mut c2 = coll.clone();
                                c2.push(name);
                                collections.push(c2.clone());
                                next.push((refs.clone(), c2, p));
                            }
                        }
                    }
                }
                Err(e) => problems.push(ScanProblem { code: "unreadable", message: e.to_string(), path: dir, os_error: e.raw_os_error(), made_by_adding: false }),
            }
        }
        level = next;
    }
    collections.sort();
    collections.dedup();
    links.sort_by(|a, b| a.2.cmp(&b.2));
    Found { items: found, links, collections }
}

/// The links read, and each told where it leads: to one of the items `here` (their folders), to
/// an item of another project, or nowhere. A link to a link is one that leads nowhere: links are
/// followed once, so none can go round.
fn read_links(project: &Project, found: &[ItemDir], here: impl Fn(&Path) -> bool + Sync) -> Vec<Link> {
    par_map(found, |(refs, coll, dir)| {
        let mut l = Link::load(dir.clone(), refs.clone(), coll.clone());
        let item = |t: &Path| is_real_dir(t) && t.join(BIB_FILE).is_file();
        if l.target.as_deref().is_some_and(|t| !here(t) && !item(t))
            && let Some(t) = l.real_target().filter(|t| here(t) || item(t))
        {
            l.target = Some(t);
        }
        if l.target.as_deref().is_some_and(&here) {
            l.state = State::Here;
        } else if l.target.as_deref().is_some_and(item) && l.leads_out(project) {
            l.state = State::Outside;
        }
        l
    })
}

/// The other projects' items that `links` lead to, each once, at its first link's place.
fn outside_items(links: &[Link]) -> Vec<Item> {
    let mut seen = HashMap::new();
    for l in links.iter().filter(|l| l.state == State::Outside) {
        if let Some(t) = &l.target {
            seen.entry(t.as_path()).or_insert(l);
        }
    }
    let mut first: Vec<(&Path, &Link)> = seen.into_iter().collect();
    first.sort_by_key(|(t, _)| *t);
    par_map(&first, |(t, l)| Item { outside: true, ..Item::load(t, &l.refs, l.collection.clone()) })
}

/// Each of `items` told the collections its `links` are in.
fn tell_links(items: &mut [Item], links: &[Link]) {
    if links.is_empty() {
        return;
    }
    let by = link::by_item(links);
    for i in items {
        i.links.clear();
        if let Some(ls) = by.get(i.dir.as_path()) {
            i.links = ls.iter().map(|l| l.collection.clone()).filter(|c| *c != i.collection).collect();
            i.links.sort();
            i.links.dedup();
        }
    }
}

/// The item `k` of `project`, found by walking the reference directories' folders without
/// reading any other item, comparing without case as every lookup by key does ([`key::same`]),
/// and read as a scan reads it; another project's that a link here leads to is found too.
/// `no_such_item` when there is none (`io` when a folder couldn't be read, as it may be in there);
/// `duplicate_key`, naming every folder, when more than one
/// holds the key without case (`lib check`'s duplicates), so a command never picks one of them
/// silently.
pub fn find_item(project: &Project, k: &str) -> crate::Result<Item> {
    let mut problems = Vec::new();
    let found = find_all(project, &mut problems, &HashSet::new());
    let named = |d: &Path| d.file_name().is_some_and(|n| key::same(&n.to_string_lossy(), k));
    let links = found.read_links(project);
    let mut items: Vec<Item> = found.items.iter().filter(|(_, _, d)| named(d)).map(|(refs, coll, d)| Item::load(d, refs, coll.clone())).collect();
    items.extend(outside_items(&links).into_iter().filter(|i| named(&i.dir)));
    tell_links(&mut items, &links);
    only(project, k, items, &problems)
}

/// The one of `items`, all those of `project` with the key `k` that a scan with these `problems`
/// found; else the error [`find_item`] gives.
pub(crate) fn only<I: std::borrow::Borrow<Item>>(project: &Project, k: &str, mut items: Vec<I>, problems: &[ScanProblem]) -> crate::Result<I> {
    if items.len() > 1 {
        let mut rel: Vec<String> = items.iter().map(|i| i.borrow().rel_dir()).collect();
        rel.sort();
        return Err(crate::Error::new("duplicate_key", format!("the key {k} is held by {} folders: {}; `lib check` lists them", items.len(), rel.join(", "))));
    }
    items.pop().ok_or_else(|| match problems.iter().find(|p| p.hides_items() && !p.made_by_adding) {
        // It may be in there.
        Some(p) => p.error(),
        None => crate::Error::new("no_such_item", format!("no item {k} in the project at {}", project.root.display())),
    })
}

/// A project's item folders and links as they are now, no item read: what a writer that holds
/// the project looks at when it has no [`Library`] of its own to bring up to date.
pub(crate) struct Folders {
    pub items: Vec<PathBuf>,
    pub links: Vec<Link>,
}

pub(crate) fn folders(project: &Project) -> Folders {
    let found = find_all(project, &mut Vec::new(), &HashSet::new());
    let links = found.read_links(project);
    Folders { items: found.items.into_iter().map(|(_, _, d)| d).collect(), links }
}

impl Folders {
    /// The keys taken in the project: its items', and those of the other projects' items its
    /// links lead to.
    pub fn keys(&self) -> impl Iterator<Item = std::borrow::Cow<'_, str>> {
        let outside = self.links.iter().filter(|l| l.state == State::Outside).filter_map(|l| l.target.as_deref());
        self.items.iter().map(PathBuf::as_path).chain(outside).filter_map(Path::file_name).map(OsStr::to_string_lossy)
    }
}

impl Found {
    fn read_links(&self, project: &Project) -> Vec<Link> {
        if self.links.is_empty() {
            return Vec::new();
        }
        let here: HashSet<&Path> = self.items.iter().map(|(_, _, d)| d.as_path()).collect();
        read_links(project, &self.links, |t| here.contains(t))
    }
}

/// How many items a scan of `project` finds, none of its own read.
pub fn count(project: &Project) -> usize {
    let found = find_all(project, &mut Vec::new(), &HashSet::new());
    found.items.len() + outside_items(&found.read_links(project)).len()
}

/// Read the whole project.
pub fn scan(project: &Project) -> Library {
    let mut problems = Vec::new();
    let found = find_all(project, &mut problems, &HashSet::new());
    let links = found.read_links(project);
    read(project, found, links, problems, HashMap::new())
}

/// The library of what was `found`, each item folder in `known` taken as it was read before.
fn read(project: &Project, found: Found, links: Vec<Link>, problems: Vec<ScanProblem>, mut known: HashMap<PathBuf, Item>) -> Library {
    let Found { items: found, collections, .. } = found;
    let (old, new): (Vec<_>, Vec<_>) = found.iter().partition(|(_, _, dir)| known.contains_key(dir));
    let mut items = par_map(&new, |(refs, coll, dir)| Item::load(dir, refs, coll.clone()));
    items.extend(old.into_iter().filter_map(|(_, _, dir)| known.remove(dir)));
    if !links.is_empty() {
        items.extend(outside_items(&links));
        tell_links(&mut items, &links);
    }
    items.sort_by(|a, b| a.key.cmp(&b.key).then_with(|| a.dir.cmp(&b.dir)));
    Library { project: project.clone(), items, problems, collections, links }
}

/// What [`Library::export_bib`] gives.
#[derive(Debug, Default)]
pub struct Exported {
    pub text: String,
    pub entries: usize,
    /// The papers of the project that aren't in it, by their keys.
    pub left: Vec<(String, LeftOut)>,
}

/// Why a paper isn't in the exported `.bib`.
#[derive(Debug)]
pub enum LeftOut {
    /// Its `ref.bib` doesn't read: which, and what is wrong.
    Unread(String),
    /// Another project's, linked here, and it isn't there.
    Elsewhere,
}

impl Library {
    /// `project` with nothing of it read yet: [`Library::catch_up`] reads it.
    pub fn unread(project: Project) -> Library {
        Library { project, items: Vec::new(), problems: Vec::new(), collections: Vec::new(), links: Vec::new() }
    }

    /// In step with the folders on disk: items, links and collections others made, moved or took
    /// away since this was read. For a writer that holds the project ([`crate::guard::projects`]),
    /// before it picks a key or looks for a paper that is there already. Only folders are listed
    /// and only new items read; an item changed in place stays as it was read. Whether an item or
    /// a link came or went: when none did, `items` is in the order it was, and what was made of it
    /// (a duplicate index) still holds.
    pub fn catch_up(&mut self) -> bool {
        let project = self.project.clone();
        let mut problems = Vec::new();
        let had: HashSet<&Path> = self.items.iter().filter(|i| !i.outside).map(|i| i.dir.as_path()).collect();
        let mut found = find_all(&project, &mut problems, &had);
        let mut links = found.read_links(&project);
        if found.items.len() == had.len() && links == self.links && found.items.iter().all(|(_, _, d)| had.contains(d.as_path())) {
            (self.collections, self.problems) = (found.collections, problems);
            return false;
        }
        // An item that moved may have left a link where it was: now each folder is looked into.
        if !had.is_empty() {
            problems.clear();
            found = find_all(&project, &mut problems, &HashSet::new());
            links = found.read_links(&project);
        }
        let known = std::mem::take(&mut self.items).into_iter().filter(|i| !i.outside).map(|mut i| {
            i.links.clear();
            (i.dir.clone(), i)
        });
        *self = read(&project, found, links, problems, known.collect());
        true
    }

    /// The item with this key, without case ([`key::same`]): no two items may differ only in
    /// case, so this can't find the wrong one. Where two folders do hold it (`duplicates`), the
    /// one spelled exactly as asked comes first.
    pub fn get(&self, key: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.key == key).or_else(|| self.items.iter().find(|i| key::same(&i.key, key)))
    }

    /// Hidden folders and files that a move or a rename stopped half way left in the reference
    /// directories (the program ended, the disk went): no scan shows them, and one may be all
    /// there is of a paper or a collection.
    pub fn left_half_way(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = self.items.iter().filter(|i| !i.outside).map(|i| i.dir.clone()).collect();
        for (_, refs) in self.project.refs_dirs() {
            dirs.extend(self.collections.iter().map(|c| c.iter().fold(refs.clone(), |d, p| d.join(p))));
            dirs.push(refs);
        }
        let half = |n: &str| n.starts_with('.') && n.ends_with(crate::rename::RENAMING) || n.starts_with(crate::transfer::MOVING) && n.ends_with(".tmp");
        let mut found: Vec<PathBuf> = par_map(&dirs, |d| std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| half(&e.file_name().to_string_lossy())).map(|e| e.path()).collect::<Vec<_>>()).into_iter().flatten().collect();
        found.sort();
        found
    }

    /// The links to `item`, by folder.
    pub fn links_to<'a>(&'a self, item: &'a Item) -> impl Iterator<Item = &'a Link> {
        self.links.iter().filter(|l| l.state != State::Broken && l.target.as_ref() == Some(&item.dir))
    }

    /// The links that lead nowhere.
    pub fn broken_links(&self) -> impl Iterator<Item = &Link> {
        self.links.iter().filter(|l| l.state == State::Broken)
    }

    /// Keys missing from the project's `.bib` because the other project that had the item isn't
    /// there (or no longer has it): links out of this one that lead nowhere. A broken link
    /// within the project loses nothing: its item is listed where it is, or was deleted.
    fn lost_outside(&self) -> Vec<&str> {
        let mut keys: Vec<&str> = self.broken_links().filter(|l| l.leads_out(&self.project) && !self.is_taken(&l.item)).map(|l| l.item.as_str()).collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// The collection the person names by `path` (`a/b`), spelled as its folders are: a name in
    /// another case, or with its accents written another way, is that collection, as it is for what
    /// is put into one ([`crate::collection::target`]). As given when there is none. Everything
    /// that works on a collection there already takes it from here.
    pub fn collection(&self, path: &str) -> crate::Result<Vec<String>> {
        let given = crate::transfer::parse_collection(path)?;
        if self.collections.contains(&given) {
            return Ok(given);
        }
        let folded = |c: &[String]| c.iter().map(|p| crate::collection::folded(p)).collect::<Vec<_>>();
        let want = folded(&given);
        Ok(self.collections.iter().find(|c| c.len() == want.len() && folded(c) == want).cloned().unwrap_or(given))
    }

    /// Whether a key is taken anywhere in the project, without case ([`key::same`]).
    pub fn is_taken(&self, k: &str) -> bool {
        self.items.iter().any(|i| key::same(&i.key, k))
    }

    /// Keys held by more than one folder (without case): each such group, by key.
    pub fn duplicates(&self) -> Vec<Vec<&Item>> {
        let mut by: HashMap<String, Vec<&Item>> = HashMap::new();
        for i in &self.items {
            by.entry(i.key.to_ascii_lowercase()).or_default().push(i);
        }
        let mut d: Vec<Vec<&Item>> = by.into_values().filter(|v| v.len() > 1).collect();
        d.sort_by(|a, b| a[0].key.cmp(&b[0].key));
        d
    }

    /// The project's `.bib` (spec 4.4: an export): each item's entry in the canonical form, by key,
    /// a blank line between, under the folder's name (the key's one source). Refused when two
    /// folders hold one key (`duplicate_key`: the file can't have it twice) or a folder's name
    /// isn't a valid key (`invalid_key`: a space or a character BibTeX can't take in a key would
    /// break the file), naming the folders. Refused too when a folder couldn't be read or isn't
    /// there (`io`): a file written before may have the items in it, and would lose them.
    pub fn export_bib(&self) -> crate::Result<Exported> {
        if let Some(p) = self.problems.iter().find(|p| p.hides_items()) {
            return Err(p.error());
        }
        if let Some(d) = self.duplicates().first() {
            return Err(crate::Error::new("duplicate_key", format!("the key {} is held by {} folders; the .bib can't have it twice", d[0].key, d.len())));
        }
        let invalid: Vec<String> = self.items.iter().filter(|i| i.bib.is_some() && !key::is_valid(&i.key)).map(Item::rel_dir).collect();
        if !invalid.is_empty() {
            return Err(crate::Error::new("invalid_key", format!("{} isn't a valid citation key, which the .bib needs; `lib rename` gives it one", invalid.join(", "))));
        }
        let mut out = Exported::default();
        for i in &self.items {
            if let Some(e) = &i.bib {
                if !out.text.is_empty() {
                    out.text.push('\n');
                }
                out.text.push_str(&e.to_canonical_as(&i.key));
                out.entries += 1;
            } else {
                let why = i.errors.iter().find(|e| e.file == BIB_FILE).map_or("it doesn't read", |e| e.message.as_str());
                out.left.push((i.key.clone(), LeftOut::Unread(format!("{}/{BIB_FILE}: {why}", i.rel_dir()))));
            }
        }
        out.left.extend(self.lost_outside().into_iter().map(|k| (k.to_string(), LeftOut::Elsewhere)));
        Ok(out)
    }
}

/// The scan's rules for what is an item and where, without walking the project: for reading
/// some folders again after they changed (the app's watcher, an edit made here), so that what
/// they give is exactly what a scan would. An item is a folder holding `ref.bib` below one of
/// the reference directories a scan walks (a nested one is not walked), reached through real
/// folders (no link, nothing hidden) none of which is an item itself (items are leaves).
pub struct Places {
    refs: Vec<(String, PathBuf)>,
    /// The reference directories that aren't there.
    missing: Vec<PathBuf>,
}

/// The reference directories `problems` says aren't there.
fn missing(problems: &[ScanProblem]) -> impl Iterator<Item = &PathBuf> {
    problems.iter().filter(|p| p.code == "refs_missing").map(|p| &p.path)
}

/// What a change at a path is, by the scan's rules ([`Places::changed`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changed {
    /// In this item folder, or the folder itself: read it again ([`Places::load`]).
    Item(PathBuf),
    /// A folder that isn't an item, or a link, made, removed or renamed: the collections changed,
    /// and only a scan finds what is in them now.
    Collection,
    /// Nothing the library shows: outside the reference directories, hidden, a reference
    /// directory itself, or a loose file in a collection.
    Ignored,
}

impl Places {
    pub fn new(project: &Project) -> Places {
        let mut problems = Vec::new();
        let refs = walked_refs(project, &mut problems);
        Places { refs, missing: missing(&problems).cloned().collect() }
    }

    /// A reference directory came or went since `lib` was scanned: only a scan finds what is (or
    /// isn't) in it now.
    pub(crate) fn refs_changed(&self, lib: &Library) -> bool {
        !self.missing.iter().eq(missing(&lib.problems))
    }

    /// The reference directory `path` is below (its name in the project file, and its path) and
    /// the folder names between them, `path`'s own last; `None` when it is below none of them or
    /// a name on the way is hidden (spec 2: a scan skips those).
    fn split<'a>(&'a self, path: &'a Path) -> Option<(&'a str, &'a Path, Vec<&'a OsStr>)> {
        let (name, root, rel) = self.refs.iter().find_map(|(n, r)| Some((n, r, path.strip_prefix(r).ok()?)))?;
        let mut parts = Vec::new();
        for c in rel.components() {
            let Component::Normal(n) = c else { return None };
            if n.as_encoded_bytes().starts_with(b".") {
                return None;
            }
            parts.push(n);
        }
        Some((name, root, parts))
    }

    /// The item in the folder `dir` as a scan reads it, or `None` where a scan finds none: no
    /// `ref.bib`, outside the reference directories walked, below a hidden folder or another
    /// item, or reached through a link.
    pub fn load(&self, dir: &Path) -> Option<Item> {
        let (refs, root, parts) = self.split(dir)?;
        let (_, between) = parts.split_last()?;
        let mut at = root.to_path_buf();
        for p in between {
            at.push(p);
            if !is_real_dir(&at) || link::is_leaf(&at) {
                return None;
            }
        }
        if !is_real_dir(dir) || !dir.join(BIB_FILE).is_file() || in_another_case(dir, parts.len()) {
            return None;
        }
        Some(Item::load(dir, refs, between.iter().map(|p| p.to_string_lossy().into_owned()).collect()))
    }

    /// What a change at `path` (a file or folder the system reported) is: the item folder it is
    /// in, found walking down from its reference directory to the first folder that holds
    /// `ref.bib` or that `was_item` says was an item (its `ref.bib` may be what went); else a
    /// collection made or removed, or nothing the library shows.
    pub fn changed(&self, path: &Path, was_item: impl Fn(&Path) -> bool) -> Changed {
        let Some((_, root, parts)) = self.split(path) else { return Changed::Ignored };
        let mut at = root.to_path_buf();
        for p in &parts {
            at.push(p);
            if was_item(&at) || at.join(BIB_FILE).is_file() {
                return Changed::Item(at);
            }
            // A link made or changed: which items are in which collections did.
            if link::is_link(&at) {
                return Changed::Collection;
            }
        }
        if !parts.is_empty() && (path.is_dir() || !path.exists()) { Changed::Collection } else { Changed::Ignored }
    }
}

/// A folder, not a link to one: a scan doesn't follow links (one back up would loop).
fn is_real_dir(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
}

/// Whether one of the last `n` names of `dir`, which is there, is spelled in another case on the disk.
/// macOS and Windows find a folder by either, so one renamed to another case is there under its old
/// name still: the table had the item twice.
fn in_another_case(dir: &Path, n: usize) -> bool {
    if cfg!(not(any(windows, target_vendor = "apple"))) {
        return false;
    }
    let Ok(real) = std::fs::canonicalize(dir) else { return false };
    real.components().rev().zip(dir.components().rev()).take(n).any(|(a, b)| a != b && a.as_os_str().eq_ignore_ascii_case(b.as_os_str()))
}

/// The item folders `dirs` of `project` read again, on several threads, each as a scan would
/// read it ([`Places::load`]): `None` for one that is no longer an item (gone, its `ref.bib`
/// removed, or no longer where a scan looks).
pub(crate) fn load_items(project: &Project, dirs: &[PathBuf]) -> Vec<(PathBuf, Option<Item>)> {
    let places = Places::new(project);
    par_map(dirs, |d| (d.clone(), places.load(d)))
}
