//! What goes where in the folder of the one item, worked out before anything is written: which
//! files are copied under what name, and the text of its own files.

use super::{Choice, Source, Stamps, collections_of, same_key};
use crate::annotation::{Annotation, AnnotationFile, Json};
use crate::item::{self, ANNOTATION_FILE, BIB_FILE, LOCK_FILE, METADATA_FILE, OCR_SUFFIX};
use crate::lock::{self, LockEntry};
use crate::incoming::{Index, same};
use crate::project::Project;
use crate::tree::{self, folded, survey};
use crate::{Collection, Entry, Error, ErrorKind, FileKind, Result, annotate, fsio, link, rename, scan, time};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// What kind of file this is, when it is what `metadata.toml`'s `zotero-left` calls an item's own PDF or
/// book, whatever its key is by then.
fn main_of(name: &str) -> Option<FileKind> {
    FileKind::ALL.into_iter().find(|k| name.strip_prefix("<key>.") == Some(k.ext()))
}

/// A merge still to be done.
#[derive(Clone, Debug)]
pub struct Plan {
    pub(super) project: Project,
    /// The items: folder, key, and the files as they were when they were read.
    pub(super) of: Vec<(PathBuf, String, Stamps)>,
    /// The place in that list of the one whose collection it is in.
    pub(super) base: usize,
    /// The one's key and folder, and the reference directory that is in.
    pub key: String,
    pub dir: PathBuf,
    pub(super) refs: PathBuf,
    /// Its bibliographic data.
    pub entry: Entry,
    /// Every collection it is in, the one its folder is in first.
    pub collections: Vec<Collection>,
    /// The files that are copied: from where, and what each is called in its folder.
    pub(super) copies: Vec<(PathBuf, String)>,
    /// Its own files: name and text.
    pub(super) writes: Vec<(&'static str, String)>,
    /// The books that marks waited for and have now.
    pub(super) waiting: Vec<String>,
    /// What each item's files are called in the one's folder. Two items' copies of one file are one.
    pub files: Vec<PlannedFile>,
    /// What isn't copied, only in the originals: links and what else isn't a file.
    pub skipped: Vec<PathBuf>,
    /// The items' main PDFs: the one has been read as far as any of them was.
    pub read: Vec<MainPdf>,
    /// The hash of the one's.
    pub pdf: Option<String>,
}

/// A file of one of the items, and what it is called in the one's folder.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlannedFile {
    /// The item's place in the list.
    pub of: usize,
    pub from: String,
    pub to: String,
}

/// An item's main PDF, by which how far the item has been read is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MainPdf {
    pub hash: String,
    /// When the item came in, in Unix seconds.
    pub added: Option<i64>,
}

/// The names in the folder being made, compared without case, as macOS and Windows do.
#[derive(Default)]
struct Names(HashSet<String>);

impl Names {
    fn take(&mut self, name: &str) -> bool {
        self.0.insert(folded(name))
    }

    /// The first of `wanted` that is free, or the last of them with a number.
    fn free(&mut self, wanted: &[&str]) -> String {
        for w in wanted {
            if !item::is_item_file(w) && self.take(w) {
                return (*w).to_string();
            }
        }
        let last = wanted.last().copied().unwrap_or("file");
        let (stem, ext) = last.rsplit_once('.').filter(|(s, _)| !s.is_empty()).map_or((last, String::new()), |(s, e)| (s, format!(".{e}")));
        let mut n = 2;
        loop {
            let name = format!("{stem}-{n}{ext}");
            if self.take(&name) {
                return name;
            }
            n += 1;
        }
    }
}

/// A file of the one.
struct Kept {
    name: String,
    /// The item it is from first.
    of: usize,
    /// Of the bytes on disk, where they are; else as the item lists it.
    hash: Option<String>,
    on_disk: bool,
}

/// An attachment of one of the items, on its way.
struct Coming {
    main: bool,
    /// The item's own PDF or book, listed with its address alone: it was never downloaded.
    waited_for: bool,
    /// What the one's own of its kind is called; nothing for a file of another kind.
    own: Option<String>,
    of: usize,
    path: PathBuf,
    name: String,
    hash: Option<String>,
    on_disk: bool,
}

/// What each item's files are called in the one.
#[derive(Default)]
struct Named {
    /// By the item's place in the list, then the name in its folder.
    now: HashMap<usize, BTreeMap<String, String>>,
}

impl Named {
    fn put(&mut self, of: usize, from: &str, to: &str) {
        self.now.entry(of).or_default().insert(from.to_string(), to.to_string());
    }

    fn get(&self, of: usize, name: &str) -> Option<&String> {
        self.now.get(&of)?.get(name)
    }

    /// The same, of a file that may not be there: by the folder all of the item's `assets/` went into.
    fn now(&self, of: usize, name: &str) -> Option<String> {
        self.get(of, name).cloned().or_else(|| {
            let (top, rest) = name.split_once('/')?;
            Some(format!("{}{rest}", self.get(of, &format!("{top}/"))?))
        })
    }

    /// What all of an item's files are called.
    fn of(&self, of: usize) -> impl Iterator<Item = &String> {
        self.now.get(&of).into_iter().flat_map(BTreeMap::values)
    }
}

struct Making<'a> {
    sources: &'a [Source],
    /// The items' places in the list, the one it is made from first.
    order: Vec<usize>,
    key: String,
    names: Names,
    named: Named,
    copies: Vec<(PathBuf, String)>,
}

impl<'a> Making<'a> {
    fn in_order(&self) -> impl Iterator<Item = (usize, &'a Source)> + use<'a> {
        let sources = self.sources;
        self.order.clone().into_iter().filter_map(move |i| Some((i, sources.get(i)?)))
    }

    /// The items' attachments: the main one as `<key>.pdf` (or `.epub`), the others under their names.
    /// One that two items have, byte for byte, is there once.
    fn attachments(&mut self, pdf: Option<usize>) -> Result<Vec<Kept>> {
        let mut all: Vec<Coming> = Vec::new();
        for (of, s) in self.in_order() {
            for a in s.item.attachments() {
                // As it is now: what `lock.toml` says of it may be out of date.
                let path = s.item.dir.join(&a.name);
                let on_disk = a.on_disk && !path.is_symlink();
                let hash = if on_disk { Some(hash_of(&path)?) } else { a.hash };
                let kind = FileKind::of_name(&a.name);
                let is_own = kind.is_some_and(|k| s.item.main_of(k) == Some(a.name.as_str()));
                let own = kind.map(|k| format!("{}.{}", self.key, k.ext()));
                all.push(Coming { main: pdf == Some(of) && a.primary, waited_for: hash.is_none() && is_own, own, of, path, name: a.name, hash, on_disk });
            }
        }
        // The main one's name is taken first, and one waited for comes when it is clear whether another is it.
        all.sort_by_key(|c| (!c.main, c.waited_for));
        let mut out: Vec<Kept> = Vec::new();
        for c in all {
            let twin = |k: &Kept| k.of != c.of && if c.waited_for { Some(&k.name) == c.own.as_ref() && k.hash.is_some() } else { c.hash.is_some() && k.hash == c.hash };
            if let Some(k) = out.iter_mut().find(|k| twin(k)) {
                if c.on_disk && !k.on_disk {
                    k.on_disk = true;
                    self.copies.push((c.path, k.name.clone()));
                }
                self.named.put(c.of, &c.name, &k.name);
                continue;
            }
            let by_key = rename::renamed(&c.name, self.sources.get(c.of).map_or_default(Source::key), &self.key);
            let wanted: Vec<&str> = if let Some(own) = c.own.as_deref().filter(|_| c.main) { vec![own] } else { by_key.iter().map(String::as_str).chain([c.name.as_str()]).collect() };
            let name = self.names.free(&wanted);
            self.named.put(c.of, &c.name, &name);
            if c.on_disk {
                self.copies.push((c.path, name.clone()));
            }
            out.push(Kept { name, of: c.of, hash: c.hash, on_disk: c.on_disk });
        }
        // What was read of a scan goes with it.
        for (i, s) in self.in_order() {
            for a in s.item.attachments() {
                let from = s.item.dir.join(format!("{}{OCR_SUFFIX}", a.name));
                if let Some(to) = self.named.get(i, &a.name).map(|n| format!("{n}{OCR_SUFFIX}"))
                    && from.is_file()
                    && self.names.take(&to)
                {
                    self.copies.push((from, to));
                }
            }
        }
        Ok(out)
    }

    /// The files in the items' folders (`assets/`): each where it is. Where an item has another file
    /// of the same name as one before it, all it has goes into a folder named by its key, so that a
    /// note still finds the picture beside it. What isn't copied is given back.
    fn nested(&mut self) -> Result<Vec<PathBuf>> {
        let mut skipped = Vec::new();
        let mut there = There::default();
        for (i, s) in self.in_order() {
            let found = survey(&s.item.dir)?;
            skipped.extend(found.skipped.iter().map(|p| s.item.dir.join(p)));
            // By the folder at the top: the path in it, and the hash of one that is only listed.
            let mut by_folder: BTreeMap<String, Vec<(String, Option<String>, bool)>> = BTreeMap::new();
            for f in &found.files {
                let rel = crate::project::rel(&s.item.dir, &s.item.dir.join(f));
                if let Some((top, rest)) = rel.split_once('/').filter(|(top, rest)| !top.starts_with('.') && !rest.ends_with(link::DS_STORE)) {
                    by_folder.entry(top.to_string()).or_default().push((rest.to_string(), None, true));
                }
            }
            for e in s.item.lock.iter().filter(|e| e.is_asset()) {
                if let Some((top, rest)) = e.name.split_once('/')
                    && let files = by_folder.entry(top.to_string()).or_default()
                    && !files.iter().any(|(f, ..)| f == rest)
                {
                    files.push((rest.to_string(), e.hash.clone(), false));
                }
            }
            for (top, files) in by_folder {
                let mut into = top.clone();
                for (f, hash, on_disk) in &files {
                    if there.clashes(&format!("{top}/{f}"), &s.item.dir.join(&top).join(f), hash.as_deref(), *on_disk)? {
                        into = there.free_folder(&format!("{top}/{}", s.key()));
                        break;
                    }
                }
                for (f, hash, on_disk) in files {
                    let (from, to) = (s.item.dir.join(&top).join(&f), format!("{into}/{f}"));
                    if there.put(&to, &from, hash, on_disk) {
                        self.copies.push((from, to.clone()));
                    }
                    self.named.put(i, &format!("{top}/{f}"), &to);
                }
                self.named.put(i, &format!("{top}/"), &format!("{into}/"));
            }
        }
        Ok(skipped)
    }

    /// `lock.toml` of the one: the first item's, the others' entries added.
    fn lock(&self) -> Result<Option<String>> {
        let mut out: Option<lock::Lock> = None;
        for (i, s) in self.in_order() {
            if !s.item.dir.join(LOCK_FILE).is_file() {
                continue;
            }
            let mut theirs = item::read_lock(&s.item.dir).map_err(Error::fix_first)?;
            let mut entries = theirs.entries();
            let all = out.get_or_insert_with(|| {
                let mut names = HashSet::new();
                entries.retain(|e| {
                    let now = self.named.now(i, &e.name).unwrap_or_else(|| e.name.clone());
                    // One waited for that another item has is that one's entry.
                    let anothers = e.hash.is_none() && self.is_anothers(i, &now);
                    let stays = !anothers && names.insert(now);
                    if !stays {
                        theirs.remove(&e.name);
                    }
                    // Two of its own that are one now have one entry, and what both say.
                    !stays && !anothers
                });
                theirs.rename(|n| self.named.now(i, n));
                theirs
            });
            for e in entries {
                let e = LockEntry { name: self.named.now(i, &e.name).unwrap_or(e.name), ..e };
                match all.get(&e.name) {
                    Some(had) if had.hash.is_some() => {
                        // An address is of the bytes it gave.
                        if had.url.is_none() && had.hash == e.hash {
                            all.upsert(&LockEntry { url: e.url, ..had });
                        }
                    }
                    _ => all.upsert(&e),
                }
            }
        }
        Ok(out.map(|l| l.to_string()))
    }

    /// Whether the file `name` of the one is the copy of another item's than `of`.
    fn is_anothers(&self, of: usize, name: &str) -> bool {
        self.named.now.iter().any(|(i, names)| *i != of && names.values().any(|n| n == name))
    }

    /// `metadata.toml` of the one: the first item's, and what the others add.
    fn metadata(&mut self, kept: &[Kept]) -> Result<String> {
        let all: Vec<_> = self.in_order().map(|(i, s)| Ok((i, s, item::read_metadata(&s.item.dir).map_err(Error::fix_first)?))).collect::<Result<_>>()?;
        let mut m = all.first().map(|(.., m)| m.clone()).unwrap_or_default();
        let tags: Vec<String> = all.iter().flat_map(|(.., m)| m.tags()).collect();
        if !tags.is_empty() {
            m.set_tags(&tags);
        }
        let mut track: Vec<String> = Vec::new();
        for (i, _, theirs) in &all {
            let moved = self.named.get(*i, "assets/").and_then(|n| n.strip_prefix("assets/")).unwrap_or_default();
            for t in theirs.track() {
                let t = match self.named.get(*i, &format!("assets/{t}")).and_then(|n| n.strip_prefix("assets/")) {
                    Some(now) => now.to_string(),
                    None if moved.is_empty() => t,
                    // A path is matched as an expression too, whole: a `^` of its own says nothing more.
                    None if t.contains(|c| "\\^$|?*+()[]{}".contains(c)) => format!("{moved}(?:{})", t.trim_start_matches('^')),
                    None => format!("{moved}{t}"),
                };
                if !track.contains(&t) {
                    track.push(t);
                }
            }
        }
        if track != m.track() {
            m.set_track(&track);
        }
        // The first of them that came in: the work has been here since. By the instant, as it is
        // written; without one, as it stands.
        let added = all.iter().filter_map(|(.., m)| m.added()).filter_map(|a| Some((time::parse_utc(&a)?, a))).min();
        if let Some((at, a)) = added
            && m.added().and_then(|now| time::parse_utc(&now)) != Some(at)
        {
            m.set_added(&a);
        }
        if m.incomplete() && all.iter().any(|(.., m)| !m.incomplete()) {
            m.set_incomplete(false);
        }
        // The person chose the key.
        if m.provisional_key() {
            m.set_provisional_key(false);
        }
        let mut links: Vec<&str> = Vec::new();
        let mut left = BTreeMap::new();
        for (i, s, theirs) in &all {
            links.extend(theirs.zotero());
            for (k, name) in theirs.zotero_left() {
                let name = if let Some(kind) = main_of(&name) {
                    let (was, own) = (format!("{}.{}", s.key(), kind.ext()), format!("{}.{}", self.key, kind.ext()));
                    match self.named.now(*i, &was).filter(|n| kept.iter().any(|k| k.name == *n && k.hash.is_none())) {
                        // Listed, for its annotations are there: it comes under the name they are on.
                        Some(n) if n != own => n,
                        // It is one beside another now.
                        None if kept.iter().any(|k| k.name == own) || left.values().any(|n| *n == name) => self.names.free(&[&was]),
                        _ => name,
                    }
                } else if let Some(now) = self.named.now(*i, &name) {
                    now
                } else {
                    // Another's file by that name isn't the one that is still to come.
                    if self.is_anothers(*i, &name) {
                        self.names.take(&name);
                    }
                    self.names.free(&[&name])
                };
                left.entry(k).or_insert(name);
            }
        }
        let mut seen = HashSet::new();
        links.retain(|l| seen.insert(*l));
        if links != m.zotero() {
            m.set_zotero(&links);
        }
        if left != m.zotero_left() {
            m.set_zotero_left(&left);
        }
        Ok(m.to_string())
    }

    /// `annotation.jsonc` of the one: every item's marks, on what their files are called now. A mark
    /// that is there already, drawn alike with the same words, isn't there twice.
    fn annotations(&self) -> Result<Option<AnnotationFile>> {
        let mut out: Option<AnnotationFile> = None;
        let seed = annotate::id_seed();
        let mut n = 0;
        for (i, s) in self.in_order() {
            let Some(mut theirs) = item::read_annotations(&s.item.dir).map_err(Error::fix_first)? else { continue };
            theirs.rename_file(|f| self.named.get(i, f).cloned());
            let Some(all) = &mut out else {
                out = Some(theirs);
                continue;
            };
            let mut ids: HashSet<String> = all.annotations.iter().filter_map(|a| a.id().map(str::to_string)).collect();
            // Only among those of the items before it: two of its own are two.
            let had = Index::of(&all.annotations);
            let mut add: Vec<Annotation> = Vec::new();
            for mut a in std::mem::take(&mut theirs.annotations) {
                let mut bare = a.clone();
                bare.unset("id");
                bare.unset("name");
                // The words under a mark that has no place yet are all there is of it.
                let words = |b: &Annotation| !a.unlocated() && !b.unlocated() || ["quote", "before", "after"].iter().all(|k| a.get(k) == b.get(k));
                let twin = |at: &usize| all.annotations.get(*at).is_some_and(|b| b.file() == a.file() && words(b) && same(b, &a));
                if had.find(&bare).iter().any(twin) {
                    continue;
                }
                if a.id().is_none_or(|id| ids.contains(id)) {
                    n += 1;
                    a.set("id", Json::Str(annotate::free_id(seed.wrapping_add(n), |id| ids.contains(id))));
                }
                ids.extend(a.id().map(str::to_string));
                add.push(a);
            }
            add.into_iter().for_each(|a| all.insert(a));
            for now in self.named.of(i) {
                let hidden: Vec<String> = theirs.hidden(now).into_iter().map(str::to_string).collect();
                all.hide(now, &hidden);
            }
        }
        Ok(out)
    }
}

fn hash_of(path: &Path) -> Result<String> {
    lock::hash_file(path).map_err(|e| Error::io(path, e))
}

/// The files in the one's folders so far, by their paths without case: where each is copied from, and
/// the hash of one that is only listed.
#[derive(Default)]
struct There {
    files: HashMap<String, (PathBuf, Option<String>, bool)>,
    folders: HashSet<String>,
}

impl There {
    /// Whether another file, or a folder, has the path.
    fn clashes(&self, to: &str, from: &Path, hash: Option<&str>, on_disk: bool) -> Result<bool> {
        let to = folded(to);
        if self.folders.contains(&to) || to.match_indices('/').any(|(i, _)| to.get(..i).is_some_and(|f| self.files.contains_key(f))) {
            return Ok(true);
        }
        let Some((other, listed, there)) = self.files.get(&to) else { return Ok(false) };
        let size = |p: &Path| std::fs::metadata(p).map(|m| m.len()).map_err(|e| Error::io(p, e));
        if *there && on_disk && size(other)? != size(from)? {
            return Ok(true);
        }
        let of = |p: &Path, on_disk: bool, listed: Option<&str>| if on_disk { hash_of(p).map(Some) } else { Ok(listed.map(str::to_string)) };
        let (a, b) = (of(other, *there, listed.as_deref())?, of(from, on_disk, hash)?);
        Ok(a.is_none() || a != b)
    }

    /// Whether it is to be copied: it is there, and wasn't yet.
    fn put(&mut self, to: &str, from: &Path, hash: Option<String>, on_disk: bool) -> bool {
        let to = folded(to);
        self.folders.extend(to.match_indices('/').filter_map(|(i, _)| to.get(..i).map(str::to_string)));
        let new = on_disk && !self.files.get(&to).is_some_and(|(.., there)| *there);
        if new || !self.files.contains_key(&to) {
            self.files.insert(to, (from.to_path_buf(), hash, on_disk));
        }
        new
    }

    fn free_folder(&self, name: &str) -> String {
        let free = |n: &str| !self.folders.contains(&folded(n)) && !self.files.contains_key(&folded(n));
        std::iter::once(name.to_string()).chain((2..).map(|n| format!("{name}-{n}"))).find(|n| free(n)).unwrap_or_default()
    }
}

pub(super) fn plan(project: &Project, sources: &[Source], choice: &Choice) -> Result<Plan> {
    let none = || Error::new(ErrorKind::InvalidArgument, "there is no such item among those to merge");
    let base = sources.get(choice.base).ok_or_else(none)?;
    let key = sources.get(choice.key).ok_or_else(none)?.key().to_string();
    let order = std::iter::once(choice.base).chain((0..sources.len()).filter(|i| *i != choice.base)).collect();
    let mut making = Making { sources, order, key: key.clone(), names: Names::default(), named: Named::default(), copies: Vec::new() };
    let entry = choice.entry(sources)?;
    let kept = making.attachments(choice.pdf)?;
    let skipped = making.nested()?;
    let mut writes = vec![(BIB_FILE, item::bib_text(&base.text, &entry)), (METADATA_FILE, making.metadata(&kept)?)];
    writes.extend(making.lock()?.map(|t| (LOCK_FILE, t)));
    let marks = making.annotations()?;
    let waiting = marks.iter().flat_map(|m| kept.iter().filter(|k| k.on_disk && annotate::wait_for(m, &k.name))).map(|k| k.name.clone()).collect();
    writes.extend(marks.map(|m| (ANNOTATION_FILE, m.to_string())));
    let refs = project.refs_dirs().into_iter().map(|(_, r)| r).find(|r| base.item.dir.starts_with(r)).unwrap_or_else(|| base.item.dir.clone());
    let dirs: Vec<&Path> = sources.iter().map(|s| s.item.dir.as_path()).collect();
    let links = scan::folders(project).links;
    let to_them = links_to(&links, &dirs);
    let mut files: Vec<PlannedFile> = making.named.now.iter().flat_map(|(i, m)| m.iter().filter(|(f, _)| !f.ends_with('/')).map(|(f, t)| PlannedFile { of: *i, from: f.clone(), to: t.clone() })).collect();
    files.sort();
    Ok(Plan {
        project: project.clone(),
        of: sources.iter().map(|s| (s.item.dir.clone(), s.key().to_string(), s.stamps.clone())).collect(),
        base: choice.base,
        dir: base.item.dir.with_file_name(&key),
        refs,
        entry,
        collections: collections_of(sources, &to_them, choice.base),
        copies: making.copies,
        writes,
        waiting,
        files,
        skipped,
        read: sources.iter().filter_map(|s| Some(MainPdf { hash: s.item.main_hash()?.to_string(), added: s.item.added.as_deref().and_then(time::parse_utc) })).collect(),
        pdf: main_of_these(&kept, &key).and_then(|k| k.hash.clone()),
        key,
    })
}

/// What opens of an item with these attachments and this key, as [`item::Item::main_attachment`] has it:
/// not always the chosen one, for a PDF is before a book.
fn main_of_these<'a>(kept: &'a [Kept], key: &str) -> Option<&'a Kept> {
    let of = |kind: FileKind| kept.iter().filter(move |k| FileKind::of_name(&k.name) == Some(kind));
    let here = FileKind::ALL.into_iter().filter(|k| of(*k).any(|f| f.on_disk));
    here.chain(FileKind::ALL).find_map(|kind| of(kind).min_by_key(|k| (k.name != format!("{key}.{}", kind.ext()), &k.name)))
}

/// Those of `links` that lead to one of the items in the folders `dirs`.
pub(super) fn links_to<'a>(links: &'a [link::Link], dirs: &[&Path]) -> Vec<&'a link::Link> {
    links.iter().filter(|l| l.state != link::State::Broken && link::is_link(&l.dir) && l.target.as_deref().is_some_and(|t| dirs.contains(&t))).collect()
}

impl Plan {
    /// Something that isn't one of the items has the folder the one is to have.
    pub(super) fn check_free(&self, links: &[&link::Link]) -> Result<()> {
        let ours = self.of.iter().any(|(d, ..)| *d == self.dir) || links.iter().any(|l| l.dir == self.dir);
        // Without case: `A` where `a` is, is that one on macOS and Windows.
        let alike = || self.of.iter().map(|(d, ..)| d).chain(links.iter().map(|l| &l.dir)).any(|d| d.parent() == self.dir.parent() && same_key(d, &self.key));
        if !ours && !alike() && self.dir.exists() { Err(tree::taken(&self.dir)) } else { Ok(()) }
    }

    /// The one's files into the empty folder `to`.
    pub(super) fn build(&self, to: &Path) -> Result<()> {
        for (from, name) in &self.copies {
            let at = to.join(name);
            if let Some(p) = at.parent() {
                std::fs::create_dir_all(p).map_err(|e| Error::io(p, e))?;
            }
            // Before the original goes to the trash.
            lanti_files::clone::copy_file(from, &at).and_then(|_| fsio::sync(&at)).map_err(|e| Error::io(from, e))?;
        }
        self.writes.iter().try_for_each(|(name, text)| fsio::write_atomic(&to.join(name), text.as_bytes()))
    }
}
