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
//! Nothing is left half done. A copy is built under a hidden name in the target's reference
//! directory and renamed into place: a collection renamed meanwhile doesn't take it along, and one
//! renamed or deleted isn't made again. A move is a rename; across file systems it is a copy, checked byte for
//! byte and synced, and only then is the original removed.
//!
//! Others write the same projects, so keys and duplicates are decided while the projects are held
//! ([`crate::guard::projects`]) and as they are then. Copying files can take minutes, so it is done
//! without holding them: what was copied in the last quarter of a second is put in place
//! together, and the app's own folder work waits for that alone. Files are copied by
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
use crate::ingest::{Hidden, hidden, into_place, refuse_symlinks, temp_in};
use crate::item::{ANNOTATION_FILE, BIB_FILE, Item, LOCK_FILE, METADATA_FILE};
use crate::link::{self, Link, State, Unlinked};
use crate::rename;
use crate::scan::{self, Library};
use crate::{Error, Result, collection, guard, key, lock};
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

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
    /// It was copied, in a move: a link to it was in a collection that went to another project.
    pub copied: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    /// Source and target are one project.
    pub same_project: bool,
    /// The collection it all went into, spelled as its folders are ([`collection::target`]).
    pub into: Vec<String>,
    pub items: Vec<ItemResult>,
    /// The collections named: each folder, where it went and how that was (never a duplicate). One
    /// something stayed in is in `left` alone.
    pub named: Vec<(PathBuf, PathBuf, Status)>,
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
    /// Files of the collections themselves (beside the items) that couldn't be copied or moved.
    pub bad_files: Vec<(PathBuf, Error)>,
}

impl Report {
    /// Items copied, moved or linked.
    pub fn done(&self) -> usize {
        self.items.iter().filter(|r| matches!(r.status, Status::Done)).count()
    }

    /// The items copied or moved, links to them aside, and whether each left where it was: a
    /// collection moved to another project takes copies of what it only links to.
    pub fn landed(&self, mode: Mode) -> impl Iterator<Item = (&ItemResult, bool)> {
        let themselves = self.items.iter().filter(move |r| mode != Mode::Link && !r.link && matches!(r.status, Status::Done));
        themselves.map(move |r| (r, mode == Mode::Move && !r.copied))
    }

    /// Those of [`Report::landed`] that what the state store keeps of an item is to follow: its
    /// key or its project is another now.
    pub fn carried(&self, mode: Mode) -> impl Iterator<Item = (&ItemResult, bool)> {
        self.landed(mode).filter(|(_, moved)| !(*moved && self.same_project))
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

/// Whether the folder `dir` is an item now (holds `ref.bib`).
pub(crate) fn is_item(dir: &Path) -> bool {
    dir.join(BIB_FILE).is_file()
}

/// The collection `parts` in `lib`'s project: its folder in every reference directory that has
/// it. A folder reached through a link, or one that is an item, is refused.
fn find_collection(lib: &Library, parts: &[String]) -> Result<Source> {
    let rel = parts.join("/");
    let mut roots = Vec::new();
    for (_, refs) in lib.project.refs_dirs() {
        let Some(dir) = collection::at(&refs, parts) else { continue };
        refuse_symlinks(&refs, &rel)?;
        if link::is_leaf(&dir) {
            return Err(collection::not_one(&dir));
        }
        if dir.is_dir() {
            roots.push(dir);
        }
    }
    if roots.is_empty() {
        return Err(collection::missing(&lib.project, parts));
    }
    Ok(Source { parts: parts.to_vec(), roots })
}

/// The item `k` names (case ignored): one, else `no_such_item`, or `duplicate_key` when two
/// folders hold it.
pub fn find_item<'a>(lib: &'a Library, k: &str) -> Result<&'a Item> {
    scan::only(&lib.project, k, lib.items.iter().filter(|i| key::same(&i.key, k)).collect(), &lib.problems)
}

/// Below a collection being copied or moved to `dst`: every folder that would be merged into
/// one at the target is a real folder and not an item there. Checked before the first change.
fn check_merge(src: &Path, dst: &Path) -> Result<()> {
    if !collection::enterable(dst)? {
        return Ok(());
    }
    for e in entries_of(src)? {
        let name = e.file_name();
        if name.as_encoded_bytes().starts_with(b".") || !e.file_type().is_ok_and(|t| t.is_dir()) || link::is_leaf(&e.path()) {
            continue;
        }
        check_merge(&e.path(), &dst.join(spelled(dst, &name)))?;
    }
    Ok(())
}

/// The folder `name` of a collection as the target `dir` spells it, where it is there already.
fn spelled(dir: &Path, name: &OsStr) -> OsString {
    name.to_str().and_then(|n| collection::spelled(dir, n)).map_or_else(|| name.to_os_string(), OsString::from)
}

/// What is in the folder `dir`, all of it or an error: what a list cut short leaves out would be
/// neither copied nor missed.
pub(crate) fn entries_of(dir: &Path) -> Result<Vec<std::fs::DirEntry>> {
    std::fs::read_dir(dir).and_then(Iterator::collect).map_err(|e| Error::io(dir, e))
}

/// What a copy of an item folder is made of: paths relative to it, a folder before what is in it.
#[derive(Default)]
struct Survey {
    folders: Vec<PathBuf>,
    files: Vec<PathBuf>,
    /// Links and what else isn't a file or a folder: never copied.
    skipped: Vec<String>,
}

/// The folder `src` looked through for a copy, each file opened to see that it can be read.
fn survey(src: &Path) -> Result<Survey> {
    fn look(src: &Path, rel: &Path, out: &mut Survey) -> Result<()> {
        let mut entries = entries_of(&src.join(rel))?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for e in entries {
            let (from, rel) = (e.path(), rel.join(e.file_name()));
            let t = e.file_type().map_err(|err| Error::io(&from, err))?;
            if t.is_dir() {
                out.folders.push(rel.clone());
                look(src, &rel, out)?;
            } else if regular(t) {
                std::fs::File::open(&from).map_err(|err| Error::io(&from, err))?;
                out.files.push(rel);
            } else {
                out.skipped.push(crate::project::rel(src, &from));
            }
        }
        Ok(())
    }
    let mut out = Survey::default();
    look(src, Path::new(""), &mut out)?;
    Ok(out)
}

/// Copy the folder `src` into the new folder `dst` (made already), file by file
/// ([`crate::clone::copy_file`]). What isn't copied is given back ([`Survey::skipped`]); when
/// `moving` it is an error instead, as the original would be removed without it.
fn copy_tree(src: &Path, dst: &Path, moving: bool) -> Result<Vec<String>> {
    let s = survey(src)?;
    if let Some(odd) = s.skipped.first().filter(|_| moving) {
        let odd = src.join(odd);
        return Err(invalid(format!("{} is a symlink or a special file: it can't go to another disk without following it, so nothing was moved", odd.display())).at(&odd));
    }
    for f in &s.folders {
        let to = dst.join(f);
        #[expect(clippy::create_dir, reason = "inside a folder this copy made: nothing else can be there")]
        std::fs::create_dir(&to).map_err(|e| Error::io(&to, e))?;
    }
    for f in &s.files {
        let from = src.join(f);
        crate::clone::copy_file(&from, &dst.join(f)).map_err(|e| Error::io(&from, e))?;
    }
    Ok(s.skipped)
}

/// Before an original is removed: every file under `src` has a copy under `dst` with the same
/// bytes, synced to disk.
fn verify_tree(src: &Path, dst: &Path) -> Result<()> {
    for e in entries_of(src)? {
        let (from, to) = (e.path(), dst.join(e.file_name()));
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            verify_tree(&from, &to)?;
            continue;
        }
        crate::fsio::sync(&to).map_err(|err| Error::io(&to, err))?;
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
        rename::rename_fresh(&dir.join(&a), &dir.join(&b))?;
    }
    for (name, text) in writes {
        write_atomic(&dir.join(name), text.as_bytes())?;
    }
    Ok(())
}

/// The folder `src` copied into the new folder `dst`, checked byte for byte: what is there of `src`
/// goes next.
pub(crate) fn copy_checked(src: &Path, dst: &Path) -> Result<()> {
    copy_tree(src, dst, true)?;
    verify_tree(src, dst)
}

/// The item folder `src` copied into the hidden folder `stage`, and the links not copied. With
/// `moving`, checked (the original is removed next).
fn copy_to_stage(src: &Path, stage: Hidden, moving: bool) -> Result<(Hidden, Vec<String>)> {
    if moving {
        copy_checked(src, &stage)?;
        return Ok((stage, Vec::new()));
    }
    let skipped = copy_tree(src, &stage, false)?;
    for name in [BIB_FILE, METADATA_FILE, LOCK_FILE, ANNOTATION_FILE] {
        let file = stage.join(name);
        make_writable(&file).map_err(|e| Error::io(&file, e))?;
    }
    Ok((stage, skipped))
}

/// `file`, when it is there, made one its owner may write. A file's copy is as read-only as it is,
/// but an item copied out of a project one can only read is the person's own: its key, tags and
/// annotations are theirs to change. (Folders are made anew, so they are writable already.)
fn make_writable(file: &Path) -> std::io::Result<()> {
    let mut p = match std::fs::metadata(file) {
        Ok(m) if m.permissions().readonly() => m.permissions(),
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => return Ok(()),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        p.set_mode(p.mode() | 0o200);
    }
    #[cfg(not(unix))]
    #[expect(clippy::permissions_set_readonly_false, reason = "the attribute, on Windows: it opens the file to nobody else")]
    p.set_readonly(false);
    std::fs::set_permissions(file, p)
}

/// The copy of the item folder `src` in `stage` to its place `fin`, its key changed on the way
/// when it is called otherwise there. Whole or not at all: the folder appears with every file in it.
fn put_in_place(stage: &Hidden, fin: &Path, src: &Path) -> Result<()> {
    let key = |dir: &Path| dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    let (old, new) = (key(src), key(fin));
    if !key::same(&old, &new) {
        // A file that doesn't read is to be put right in the original: the copy goes.
        let there = |p: PathBuf| p.strip_prefix(&**stage).map(|rest| src.join(rest)).unwrap_or(p);
        rekey_in(stage, &old, &new).map_err(|e| Error { path: e.path.clone().map(there), ..e })?;
    }
    if fin.exists() {
        return Err(link::taken(fin));
    }
    into_place(stage, fin)
}

/// Every file and folder in the tree `dir`, with its size and time: whether a copy of it is still
/// a copy of what is there.
fn stamps(dir: &Path) -> std::io::Result<Vec<(PathBuf, u64, Option<SystemTime>)>> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d)? {
            let e = e?;
            let m = e.metadata()?;
            if m.is_dir() {
                todo.push(e.path());
            }
            out.push((e.path(), m.len(), m.modified().ok()));
        }
    }
    out.sort();
    Ok(out)
}

/// A loose file of a collection moved to `to`, where nothing is: to another file system as an item
/// goes there, copied and checked before the original is removed. After an error it is where it was.
fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    match std::fs::rename(from, to) {
        Err(e) if e.kind() == ErrorKind::CrossesDevices => {}
        r => return r,
    }
    // Leaves nothing when it fails; what is at `to` after it is ours to take away.
    crate::clone::copy_file(from, to)?;
    crate::fsio::sync(to)
        .and_then(|()| (lock::hash_file(from)? == lock::hash_file(to)?).ok_or_else(|| std::io::Error::other("its copy on the other disk doesn't have its bytes")))
        .and_then(|()| std::fs::remove_file(from))
        .inspect_err(|_| std::fs::remove_file(to).unwrap_or_default())
}

/// How the hidden name an item has on its way starts.
pub(crate) const MOVING: &str = ".moving-";

/// The original `src` removed, its copy being at `fin`: out of sight first, in one step, as half of
/// it would still be an item, with the key of the whole one.
fn remove_original(src: &Path, fin: &Path) -> Result<()> {
    let name = src.file_name().map_or_default(|n| n.to_string_lossy());
    let hidden = temp_in(src.parent().unwrap_or(src), &format!("{}{name}", MOVING.trim_prefix('.')));
    std::fs::rename(src, &hidden).map_err(|e| Error::new("io", format!("copied to {}, but the original couldn't be removed ({e}); the item is in both places now", fin.display())).at(src))?;
    // The item has moved, whatever stays of this: `lib check` shows it.
    std::fs::remove_dir_all(&hidden).unwrap_or_default();
    Ok(())
}

/// The code of [`rename_to`]'s error when `src` and `fin` are on different file systems.
const OTHER_DISK: &str = "other_disk";

/// Move the item folder `src` (key `old`) to `fin` by renaming it (under a hidden name in the
/// target folder first, so a rename across file systems is found before anything changes, and
/// said by [`OTHER_DISK`]), the files named after the key following. It is back where it was
/// after an error. For a caller that holds the project.
fn rename_to(src: &Path, fin: &Path, old: &str) -> Result<()> {
    let new = fin.file_name().map_or_default(|n| n.to_string_lossy());
    let parent = fin.parent().unwrap_or(fin);
    if fin.exists() {
        return Err(link::taken(fin));
    }
    // An annotation or a field being written is waited for, and the next one finds it moved.
    let _item = guard::item(src)?;
    let (moves, writes) = if key::same(old, &new) { (Vec::new(), Vec::new()) } else { rename::rewrites(src, old, &new)? };
    std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    let stage = temp_in(parent, &format!("{}{new}", MOVING.trim_prefix('.')));
    std::fs::rename(src, &stage).map_err(|e| if e.kind() == ErrorKind::CrossesDevices { Error::new(OTHER_DISK, e.to_string()).at(src) } else { Error::io(src, e) })?;
    rename::rename_item(&stage, fin, &moves, &writes).map_err(|e| match std::fs::rename(&stage, src) {
        Ok(()) => e,
        Err(back) => e.also(format!("and it couldn't be put back: it is at {} ({back})", stage.display())),
    })
}

/// Move the item folder `from` to `to`, keeping its key: a rename, or across file systems a
/// checked copy, then the original removed. For a caller that holds the project.
pub(crate) fn move_item(from: &Path, to: &Path) -> Result<()> {
    let k = to.file_name().map_or_default(|n| n.to_string_lossy());
    match rename_to(from, to, &k) {
        Err(e) if e.code == OTHER_DISK => {
            let _item = guard::item(from)?;
            let beside = to.parent().unwrap_or(to);
            put_in_place(&copy_to_stage(from, hidden(beside, beside)?, true)?.0, to, from)?;
            remove_original(from, to)
        }
        r => r,
    }
}

/// How long files are copied before those copied are put in place: often enough that others
/// don't wait for long, seldom enough that looking at what they did meanwhile (some 10 ms in a
/// project of 5,000 items) is a small part of it.
const BATCH: Duration = Duration::from_millis(250);

/// An item copied under a hidden name, its key and place still to be decided.
struct Copied<'a> {
    item: &'a Item,
    /// The target's folder, reference directory and collection.
    parent: PathBuf,
    refs: String,
    coll: Vec<String>,
    /// `None` when the original was written to while it was being copied, for a move: it is
    /// copied again once no one can.
    stage: Option<Hidden>,
    /// For a move to another file system: the original as it was before it was copied.
    was: Option<Vec<(PathBuf, u64, Option<SystemTime>)>>,
    /// Its line in the report.
    line: usize,
}

/// Copying or moving: the libraries, what's known at the target, and the report so far.
struct Run<'a> {
    src: &'a Library,
    /// The target project when it isn't the source's: kept up to date with what lands there, so
    /// a later source sees an earlier one as a duplicate or its key as taken.
    dst: Option<&'a mut Library>,
    index: Option<dup::Index>,
    /// The keys taken at the target, without case.
    keys: HashSet<String>,
    /// The items the target shows by links into other projects: their keys are taken too, but
    /// for the very item.
    theirs: Vec<(String, PathBuf)>,
    /// The source's items and links by folder, and its links by the item they lead to.
    items: HashMap<&'a Path, &'a Item>,
    links_at: HashMap<&'a Path, &'a Link>,
    links_to: HashMap<&'a Path, Vec<&'a Link>>,
    mode: Mode,
    dry: bool,
    /// [`Options::from`].
    out_of: Option<Vec<String>>,
    /// Item and link folders handled already (an item named and also in a collection named).
    seen: HashSet<PathBuf>,
    /// Links in the collections copied or moved, and the folder and collection each goes into:
    /// made last, once it is known where their items are.
    links: Vec<(&'a Link, PathBuf, String, Vec<String>)>,
    /// Where the items handled are now (for one the target had already, that one).
    landed: HashMap<PathBuf, PathBuf>,
    /// Source collection folders, to be removed once empty; those inside one before it.
    emptied: Vec<PathBuf>,
    /// What stays in them besides items and links: a file whose name is taken, a hidden folder.
    stay: Vec<PathBuf>,
    /// Folders that moved, for the links.
    moved: Vec<(PathBuf, PathBuf)>,
    /// Those of them that are collections, moved with all in them by one rename.
    renamed: Vec<(PathBuf, PathBuf)>,
    /// The links made for items by themselves ([`Options::from`]) and the item each leads to, which may
    /// still go somewhere itself, with a collection named after it.
    relinked: Vec<(PathBuf, PathBuf)>,
    /// In a dry run, where items, links and loose files would be by now.
    planned: HashSet<PathBuf>,
    /// The projects, while they are held; whether others could change them since they were last
    /// looked at.
    held: Option<guard::Projects>,
    stale: bool,
    /// Items copied and not in place yet, since when.
    copied: Vec<Copied<'a>>,
    since: Option<Instant>,
    /// The target is on another file system: moving there is copying.
    apart: bool,
    /// The target's reference directory, where copies wait.
    waits: PathBuf,
    /// The target's collections that are there or were: one renamed or deleted while files are
    /// copied isn't made again.
    there: HashSet<PathBuf>,
    report: Report,
}

/// The keys taken in `lib` by its own items, without case, and by other projects' items it links to.
fn keys_of(lib: &Library) -> (HashSet<String>, Vec<(String, PathBuf)>) {
    let (theirs, own): (Vec<&Item>, Vec<&Item>) = lib.items.iter().partition(|i| i.outside);
    (own.into_iter().map(|i| i.key.to_ascii_lowercase()).collect(), theirs.into_iter().map(|i| (i.key.clone(), i.dir.clone())).collect())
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
    ItemResult { key: item.key.clone(), from: item.dir.clone(), new_key: item.key.clone(), to, status: Status::Done, possible_duplicates: Vec::new(), skipped: Vec::new(), link: false, outside: false, copied: false }
}

impl<'a> Run<'a> {
    /// No one else changes the projects' folders from here on.
    fn hold(&mut self) -> Result<()> {
        if self.held.is_none() && !self.dry {
            self.held = Some(guard::projects(std::iter::once(self.src).chain(self.dst.as_deref()).map(|l| l.project.root.as_path()))?);
        }
        Ok(())
    }

    /// The projects held, and what others did at the target while they weren't known.
    fn fresh(&mut self) -> Result<()> {
        self.hold()?;
        if std::mem::take(&mut self.stale) {
            match &mut self.dst {
                Some(dst) => {
                    if dst.catch_up() {
                        self.index = None;
                        (self.keys, self.theirs) = keys_of(dst);
                    }
                }
                None => self.keys.extend(scan::folders(&self.src.project).keys().map(|k| k.to_ascii_lowercase())),
            }
        }
        Ok(())
    }

    /// Whether something is at `at`, or, in a dry run, would be by now.
    fn is_at(&self, at: &Path) -> bool {
        let there = |p: &Path| std::fs::symlink_metadata(p).is_ok();
        there(at) || (self.dry && (self.planned.contains(at) || self.report.collections.iter().any(|c| c == at) || self.renamed_from(at).is_some_and(|p| there(&p))))
    }

    /// Where what a collection's rename took to `at` was before it, and in a dry run still is.
    fn renamed_from(&self, at: &Path) -> Option<PathBuf> {
        self.renamed.iter().find_map(|(from, to)| Some(from.join(at.strip_prefix(to).ok()?)))
    }

    /// Whether what is at `at` is a link to the item folder `item`, or in a dry run would be.
    fn is_link_at(&self, at: &Path, item: &Path) -> bool {
        leads_to(at, item) || self.came_as_link(at, item)
    }

    /// Whether a link to `item` came to `at` with its collection's rename: read there, its path
    /// leads nowhere until all are made right ([`Run::finish`]).
    fn came_as_link(&self, at: &Path, item: &Path) -> bool {
        let there = |from: &Path| link::is_link(if self.dry { from } else { at });
        self.renamed_from(at).filter(|from| there(from)).and_then(|from| self.links_at.get(from.as_path())?.target.as_deref()).is_some_and(|t| link::same_dir(t, item) || self.landed.get(t).is_some_and(|now| now == item))
    }

    /// Whether a collection can go into the folder `dst`, asked right before it does: an item
    /// handled before it may be there by now, and what goes into an item's folder is lost to every
    /// list.
    fn enter(&mut self, dst: &Path) -> Result<()> {
        // One copied but not in place yet comes first, as it was named first.
        if self.copied.iter().any(|c| c.parent.join(&c.item.key) == dst) {
            self.put_copied();
        }
        collection::enterable(dst)?;
        let item = self.dry && (self.planned.contains(dst) || self.renamed_from(dst).is_some_and(|p| link::is_leaf(&p)));
        (!item).ok_or_else(|| collection::not_one(dst))
    }

    /// Whether `item` can't have the key `k` at the target.
    fn taken(&self, item: &Item, k: &str) -> bool {
        self.keys.contains(&k.to_ascii_lowercase()) || self.theirs.iter().any(|(t, dir)| key::same(t, k) && !link::same_dir(dir, &item.dir))
    }

    /// A link to `item` in the folder `parent`. When moving, `old` is the link it takes the
    /// place of.
    fn link(&mut self, item: &Item, parent: &Path, old: Option<&Link>) {
        let name = item.dir.file_name().unwrap_or_default();
        let mut r = result(item, parent.join(name));
        r.link = self.mode == Mode::Move;
        r.outside = self.dst.is_some() || item.outside;
        if let Some(l) = old {
            r.from.clone_from(&l.dir);
        }
        r.status = if let Err(e) = self.fresh() {
            Status::Failed(e)
        } else if r.to == item.dir || self.is_link_at(&r.to, &item.dir) {
            // It shows there already; a link moved there is one too many, unless it's that one.
            match old.filter(|l| l.dir != r.to) {
                Some(_) if self.dry => Status::Done,
                Some(l) => link::remove(&l.dir).map_or_else(Status::Failed, |()| Status::Done),
                None => Status::Unchanged,
            }
        } else if let Some((rule, have)) = self.already(item) {
            r.outside = false;
            Status::Duplicate { rule, key: have.key.clone(), dir: have.dir.clone() }
        } else if self.is_at(&r.to) || (self.dst.is_some() && self.taken(item, &item.key)) {
            Status::Failed(Error::new("key_exists", format!("another item or a collection is called {} there", item.key)).at(&r.to))
        } else if self.dry {
            Status::Done
        } else {
            let done = link::create(&r.to, &item.dir).and_then(|()| {
                self.relinked.push((r.to.clone(), item.dir.clone()));
                old.map_or(Ok(()), |l| link::remove(&l.dir))
            });
            done.map_or_else(Status::Failed, |()| Status::Done)
        };
        if matches!(r.status, Status::Done) {
            if self.dry {
                self.planned.insert(r.to.clone());
            }
        } else if let Some(l) = old {
            // Where it was: made right with the others if its item moves.
            self.seen.remove(&l.dir);
        }
        self.report.items.push(r);
    }

    /// The same paper at the target, in another project (spec 7.2), and by which rule. The very
    /// item, there by a link, isn't one.
    fn already(&mut self, item: &Item) -> Option<(Rule, &Item)> {
        let dst = self.dst.as_deref()?;
        let index = self.index.get_or_insert_with(|| dup::Index::new(dst));
        let by_hash = item.hashes().find_map(|h| index.by_hash(h).first().map(|&p| (Rule::Hash, p)));
        let (rule, pos) = by_hash.or_else(|| index.by_ids(&dup::item_ids(item), None))?;
        dst.items.get(pos).filter(|have| self.mode == Mode::Copy || !link::same_dir(&have.dir, &item.dir)).map(|have| (rule, have))
    }

    /// One item into the folder `parent` (the collection `coll` of the reference directory
    /// `refs` at the target).
    fn item(&mut self, item: &'a Item, parent: &Path, refs: &str, coll: &[String]) {
        if self.mode == Mode::Move {
            // What shows where it is taken from is a link: that is what moves, and the item itself
            // still may, with a collection.
            let within = self.out_of.clone().unwrap_or_default();
            if item.outside || (self.out_of.is_some() && item.is_linked_in(&within)) {
                let links = self.links_to.get(item.dir.as_path()).map_or(&[][..], Vec::as_slice).iter().copied().filter(|l| l.collection.starts_with(&within));
                let (went, here): (Vec<&Link>, Vec<&Link>) = links.partition(|l| self.seen.contains(&l.dir) || self.renamed.iter().any(|(from, _)| l.dir.starts_with(from)));
                // Gone already, by itself or with its collection.
                if here.is_empty() && !went.is_empty() {
                    return;
                }
                self.seen.extend(here.first().map(|l| l.dir.clone()));
                self.link(item, parent, here.first().copied());
                return;
            }
        }
        if !self.seen.insert(item.dir.clone()) {
            return;
        }
        if self.mode == Mode::Link {
            self.link(item, parent, None);
            return;
        }
        self.whole(item, parent, refs, coll, self.mode);
    }

    /// The item itself, copied or moved.
    fn whole(&mut self, item: &'a Item, parent: &Path, refs: &str, coll: &[String], mode: Mode) {
        let r = ItemResult { copied: mode != self.mode, ..result(item, parent.join(&item.key)) };
        if mode == Mode::Move && item.dir.parent() == Some(parent) {
            self.landed.insert(item.dir.clone(), item.dir.clone());
            self.report.items.push(ItemResult { status: Status::Unchanged, ..r });
            return;
        }
        let line = self.report.items.len();
        self.report.items.push(r);
        // Said before its files are copied for nothing; looked at again when they were.
        if self.duplicate(item, line) {
            return;
        }
        let bib = item.dir.join(BIB_FILE);
        if mode == Mode::Copy && bib.is_symlink() {
            self.report.items[line].status = Status::Failed(invalid(format!("{BIB_FILE} is a link, which isn't copied, and without it the copy wouldn't be an item")).at(&bib));
            return;
        }
        if !self.dry && (mode == Mode::Copy || self.apart) {
            self.copy(item, parent, refs, coll, line, mode == Mode::Move);
            return;
        }
        if self.dry && mode == Mode::Copy {
            match survey(&item.dir) {
                Ok(s) => self.report.items[line].skipped = s.skipped,
                Err(e) => {
                    self.report.items[line].status = Status::Failed(e);
                    return;
                }
            }
        }
        let fin = match self.place(item, parent, line, mode) {
            Ok((fin, _)) if self.dry => self.can_have_key(item, line).map(|()| fin),
            Ok((fin, there)) => match link::in_place_of(there.as_deref(), || rename_to(&item.dir, &fin, &item.key)) {
                Err(e) if e.code == OTHER_DISK => {
                    self.apart = true;
                    self.copy(item, parent, refs, coll, line, true);
                    return;
                }
                r => r.map(|()| fin),
            },
            Err(e) => Err(e),
        };
        self.done(item, fin, refs, coll, line, mode);
    }

    /// For a dry run: whether the files of `item` can be changed for the key its `line` gives it. Not
    /// asked when one of them is a link that isn't copied: the copy goes without it.
    fn can_have_key(&self, item: &Item, line: usize) -> Result<()> {
        let r = &self.report.items[line];
        if key::same(&item.key, &r.new_key) || r.skipped.iter().any(|f| crate::item::is_item_file(f)) {
            return Ok(());
        }
        rename::rewrites(&item.dir, &item.key, &r.new_key).map(drop)
    }

    /// Whether another project it goes to has the paper of `item`: said in its `line`.
    fn duplicate(&mut self, item: &Item, line: usize) -> bool {
        let Some((rule, have)) = self.already(item) else { return false };
        let (key, dir) = (have.key.clone(), have.dir.clone());
        self.landed.insert(item.dir.clone(), dir.clone());
        self.report.items[line].status = Status::Duplicate { rule, key, dir };
        true
    }

    /// The folder `item` goes to in `parent`, under a key free there; and the link to it that is
    /// there, when moving, whose place it takes.
    fn place(&mut self, item: &Item, parent: &Path, line: usize, mode: Mode) -> Result<(PathBuf, Option<PathBuf>)> {
        self.fresh()?;
        let at = parent.join(&item.key);
        let link = (mode == Mode::Move && self.is_link_at(&at, &item.dir)).then(|| at.clone());
        let there = |k: &str| self.is_at(&parent.join(k));
        let r = &self.report.items[line];
        let (mut new, mut possible) = (r.new_key.clone(), Vec::new());
        match &self.dst {
            None if mode == Mode::Move => {
                if link.is_none() && there(&item.key) {
                    return Err(link::taken(&at));
                }
            }
            // A copy in the same project: its key is the original's, so it always gets a suffix;
            // two of one paper is what was asked for.
            None => new = key::with_suffix(&item.key, |k| self.taken(item, k) || self.theirs.iter().any(|(t, _)| key::same(t, k)) || there(k)),
            Some(dst) => {
                if let Some(ix) = &self.index {
                    possible = item.bib.as_ref().map_or_default(|e| ix.possible(e).iter().map(|&p| &dst.items[p]).filter(|i| !link::same_dir(&i.dir, &item.dir)).map(|i| i.key.clone()).collect());
                }
                // The links to it that stay behind are called as it is: free there as well.
                let linked = mode == Mode::Move && self.links_to.contains_key(item.dir.as_path());
                let behind = |k: &str| linked && !key::same(k, &item.key) && self.src.is_taken(k);
                new = key::with_suffix(&item.key, |k| self.taken(item, k) || behind(k) || (there(k) && link.is_none()));
            }
        }
        let fin = parent.join(&new);
        let r = &mut self.report.items[line];
        (r.new_key, r.possible_duplicates) = (new, possible);
        r.to.clone_from(&fin);
        Ok((fin, link))
    }

    /// `item` is at `fin`, or why it isn't.
    fn done(&mut self, item: &Item, fin: Result<PathBuf>, refs: &str, coll: &[String], line: usize, mode: Mode) {
        let fin = match fin {
            Ok(fin) => fin,
            Err(e) => {
                self.report.items[line].status = Status::Failed(e);
                return;
            }
        };
        if self.dry {
            self.planned.insert(fin.clone());
        }
        let new = &self.report.items[line].new_key;
        self.keys.insert(new.to_ascii_lowercase());
        self.landed.insert(item.dir.clone(), fin.clone());
        if mode == Mode::Move {
            self.moved.push((item.dir.clone(), fin.clone()));
        }
        if let Some(dst) = &mut self.dst {
            let landed = if self.dry {
                let mut it = item.clone();
                (it.key, it.dir, it.refs, it.collection) = (new.clone(), fin, refs.to_string(), coll.to_vec());
                it
            } else {
                Item::load(&fin, refs, coll.to_vec())
            };
            dst.items.push(landed);
            let pos = dst.items.len() - 1;
            if let Some(ix) = &mut self.index {
                ix.set(pos, &dst.items[pos]);
            }
        }
    }

    /// `item` copied under a hidden name, the projects let go meanwhile; put in place with those
    /// copied before it once that has taken a while ([`BATCH`]).
    fn copy(&mut self, item: &'a Item, parent: &Path, refs: &str, coll: &[String], line: usize, moving: bool) {
        let mut copy = || {
            self.room(parent)?;
            (self.held, self.stale) = (None, true);
            self.since.get_or_insert_with(Instant::now);
            let was = if moving { Some(stamps(&item.dir).map_err(|e| Error::io(&item.dir, e))?) } else { None };
            Ok(match copy_to_stage(&item.dir, hidden(&self.waits, parent)?, moving) {
                Ok((stage, skipped)) => (was, Some(stage), skipped),
                Err(_) if was.is_some() && was != stamps(&item.dir).ok() => (was, None, Vec::new()),
                Err(e) => return Err(e),
            })
        };
        match copy() {
            Ok((was, stage, skipped)) => {
                self.report.items[line].skipped = skipped;
                self.copied.push(Copied { item, parent: parent.to_path_buf(), refs: refs.to_string(), coll: coll.to_vec(), stage, was, line });
            }
            Err(e) => self.report.items[line].status = Status::Failed(e),
        }
        if self.since.is_some_and(|s| s.elapsed() > BATCH) {
            self.put_copied();
        }
    }

    /// What was copied, each to its place: its key decided, and whether the target has the paper,
    /// by the projects as they are now.
    fn put_copied(&mut self) {
        self.since = None;
        let held = if self.copied.is_empty() { Ok(()) } else { self.fresh() };
        for Copied { item, parent, refs, coll, stage, was, line } in std::mem::take(&mut self.copied) {
            if let Err(e) = &held {
                self.report.items[line].status = Status::Failed(e.clone());
                continue;
            }
            if self.duplicate(item, line) {
                continue;
            }
            let mode = if was.is_some() { Mode::Move } else { Mode::Copy };
            let fin = self.room(&parent).and_then(|()| self.place(item, &parent, line, mode)).and_then(|(fin, there)| {
                let _item = was.is_some().then(|| guard::item(&item.dir)).transpose()?;
                // Written to since it was copied (an annotation): copied again, now that no one can.
                let stage = match stage.filter(|_| was.is_none() || was == stamps(&item.dir).ok()) {
                    Some(stage) => stage,
                    None => copy_to_stage(&item.dir, hidden(&self.waits, &parent)?, true)?.0,
                };
                if was.is_none() {
                    return put_in_place(&stage, &fin, &item.dir).map(|()| fin);
                }
                link::in_place_of(there.as_deref(), || put_in_place(&stage, &fin, &item.dir))?;
                remove_original(&item.dir, &fin).map(|()| fin)
            });
            self.done(item, fin, &refs, &coll, line, mode);
        }
    }

    /// The links in the collections copied or moved, each made in its new place to where its
    /// item is now; the old one goes when moving.
    fn finish_links(&mut self) {
        let links = std::mem::take(&mut self.links);
        // The other project gets the papers too: a copy of each, unless one landed there already.
        if self.dst.is_some() {
            let mut asked = HashSet::new();
            for (l, parent, refs, coll) in &links {
                if let Some(t) = l.target.as_deref().filter(|t| l.state != State::Broken && !self.landed.contains_key(*t))
                    && let Some(&item) = self.items.get(t)
                    && asked.insert(t)
                {
                    self.whole(item, parent, refs, coll, Mode::Copy);
                }
            }
            self.put_copied();
        }
        let held = if links.is_empty() { Ok(()) } else { self.fresh() };
        let mut to_make = Vec::new();
        for (l, parent, _, _) in links {
            match held.clone().and_then(|()| self.link_there(l, &parent)) {
                Ok(m) => to_make.push(m),
                Err(e) => self.report.bad_links.push((l.dir.clone(), e)),
            }
        }
        if self.dry {
            let mut made = HashMap::new();
            for (l, at, to) in to_make {
                let leads = |t: &Path| self.is_link_at(&at, t);
                if at == l.dir || to.parent() == at.parent() || leads(&to) || l.target.as_deref().is_some_and(leads) || made.get(&at) == Some(&to) {
                    continue;
                }
                if self.is_at(&at) || made.contains_key(&at) {
                    self.report.bad_links.push((l.dir.clone(), link::taken(&at)));
                } else {
                    made.insert(at, to);
                }
            }
            return;
        }
        // Several at a time, as `link::relink` does: each is a small file synced, and the
        // projects are held. Two that come to one place (a collection in two reference
        // directories, merged) are made one after the other.
        let mut places = HashSet::new();
        let to_make = to_make.into_iter().map(|(l, at, to)| (self.came_as_link(&at, &to), l, at, to));
        let (first, again): (Vec<_>, Vec<_>) = to_make.partition(|(_, _, at, _)| places.insert(at.clone()));
        let moving = self.mode == Mode::Move;
        let make = |(there, l, at, to): &(bool, &Link, PathBuf, PathBuf)| {
            let made = if *there || to.parent() == at.parent() || leads_to(at, to) { Ok(()) } else { link::create(at, to) };
            made.and_then(|()| if moving && *at != l.dir { link::remove(&l.dir) } else { Ok(()) }).err().map(|e| (l.dir.clone(), e))
        };
        self.report.bad_links.extend(scan::par_map(&first, make).into_iter().flatten());
        self.report.bad_links.extend(again.iter().filter_map(make));
    }

    /// Where the link `l` goes in `parent`, and the item folder it leads to there.
    fn link_there<'l>(&self, l: &'l Link, parent: &Path) -> Result<(&'l Link, PathBuf, PathBuf)> {
        let leads_nowhere = || Error::new("link_broken", format!("{} leads nowhere: it stays where it is", l.rel_dir()));
        let target = l.target.as_deref().ok_or_else(leads_nowhere)?;
        if self.dst.is_some() && l.state == State::Broken {
            return Err(leads_nowhere());
        }
        let to = match self.landed.get(target) {
            Some(to) => to.clone(),
            None if self.dst.is_some() => return Err(Error::new("link_failed", format!("{} couldn't be copied there: {} stays where it is", l.item, l.rel_dir()))),
            None => target.to_path_buf(),
        };
        // As its item is called there; a folder the person named otherwise keeps its name.
        let own = l.dir.file_name().unwrap_or_default();
        let name = if l.dir.file_name() == target.file_name() { to.file_name().unwrap_or_default() } else { own };
        Ok((l, parent.join(name), to))
    }

    /// The folder `dir` at the target is there: made when it isn't, but not when it, or a
    /// collection it is in, was there before.
    fn room(&mut self, dir: &Path) -> Result<()> {
        if !dir.is_dir() {
            // The outermost of them: those in it went with it.
            if let Some(was) = dir.ancestors().filter(|d| self.there.contains(*d) && !d.is_dir()).last() {
                return Err(Error::new("no_such_collection", format!("the collection {} was renamed or removed meanwhile", was.file_name().unwrap_or_default().display())).at(was));
            }
            self.hold()?;
            std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        if !self.there.contains(dir) {
            self.there.extend(dir.ancestors().take_while(|d| d.starts_with(&self.waits)).map(Path::to_path_buf));
        }
        Ok(())
    }

    /// The collection folder `dir` at the target is there (made when it isn't).
    fn make_dir(&mut self, dir: &Path) -> Result<()> {
        let is_new = !self.is_at(dir);
        if !self.dry {
            self.room(dir)?;
        }
        if is_new {
            self.report.collections.push(dir.to_path_buf());
        }
        Ok(())
    }

    /// The collection folder `src` into the folder `dst` (the collection `coll` at the target),
    /// merged into what's there: its items, the collections below it, and its loose files (each
    /// only where its name is free). After a move, `src` goes once nothing is left in it. An error
    /// when none of it was, which each item in it then has too.
    fn collection(&mut self, src: &Path, dst: &Path, refs: &str, coll: &[String]) -> Result<()> {
        let there = self.enter(dst).and_then(|()| self.make_dir(dst)).and_then(|()| entries_of(src));
        let mut entries = there.inspect_err(|e| self.fail_all_under(src, e))?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for e in entries {
            let name = e.file_name();
            let (from, to) = (e.path(), dst.join(&name));
            let Ok(t) = e.file_type() else { continue };
            // Hidden folders (`.git`) and links stay: a scan doesn't go into them either.
            if t.is_dir() && !name.as_encoded_bytes().starts_with(b".") {
                if is_item(&from) {
                    if let Some(&item) = self.items.get(from.as_path())
                        && self.seen.insert(item.dir.clone())
                    {
                        self.whole(item, dst, refs, coll, self.mode);
                    }
                } else if link::is_link(&from) {
                    if let Some(&l) = self.links_at.get(from.as_path())
                        && self.seen.insert(from)
                    {
                        self.links.push((l, dst.to_path_buf(), refs.to_string(), coll.to_vec()));
                    }
                } else {
                    let name = spelled(dst, &name);
                    let mut c = coll.to_vec();
                    c.push(name.to_string_lossy().into_owned());
                    let said = self.report.items.len() + self.report.bad_links.len();
                    if let Err(e) = self.collection(&from, &dst.join(name), refs, &c)
                        && said == self.report.items.len() + self.report.bad_links.len()
                    {
                        // With no item or link in it to say it.
                        self.report.bad_files.push((from, e));
                    }
                }
            } else if !regular(t) || self.is_at(&to) {
                // What the Finder leaves in every folder it showed goes with the folder.
                if name == link::DS_STORE {
                    continue;
                }
                if self.mode != Mode::Move {
                    // A move says that its folder is left; a copy of the folder would look whole.
                    let e = if regular(t) { link::taken(&to) } else { invalid(format!("{} is a link or a hidden folder: it isn't copied", from.display())).at(&from) };
                    self.report.bad_files.push((from.clone(), e));
                }
                self.stay.push(from);
            } else if self.dry {
                self.planned.insert(to);
            } else {
                // A loose file (a README beside the items): the collection's own, so it goes too.
                // One whose name is taken at the target stays, and so does its folder.
                // The items before it may have taken a while, the projects let go.
                let ready = self.room(dst).and_then(|()| if self.mode == Mode::Move { self.hold() } else { Ok(()) });
                let went = ready.and_then(|()| {
                    let went = match self.mode {
                        Mode::Copy | Mode::Link => crate::clone::copy_file(&from, &to).map(drop),
                        Mode::Move => move_file(&from, &to),
                    };
                    went.map_err(|e| Error::io(&from, e))
                });
                // It is left where it was, and after a move so is its folder.
                if let Err(e) = went {
                    self.report.bad_files.push((from, e));
                }
            }
        }
        if self.mode == Mode::Move {
            self.emptied.push(src.to_path_buf());
        }
        Ok(())
    }

    /// Whether something will stay in the collection folder `dir`, as far as a dry run can tell.
    fn stays_in(&self, dir: &Path) -> bool {
        // A link that couldn't go by itself may have gone with its collection.
        let items = self.report.items.iter().filter(|r| !matches!(r.status, Status::Done) && !(r.link && self.seen.contains(&r.from))).map(|r| &r.from);
        items.chain(self.report.bad_links.iter().map(|(l, _)| l)).chain(&self.stay).any(|p| p.starts_with(dir))
    }

    /// Once every item is where it goes: the links in what was copied or moved, those to what
    /// moved, and the source folders left empty.
    fn finish(mut self) -> Report {
        self.put_copied();
        self.finish_links();
        if !self.moved.is_empty() || !self.emptied.is_empty() {
            // Waited for in vain: the links to what moved would lead nowhere, so they are made
            // right all the same.
            self.hold().unwrap_or_default();
        }
        if !self.dry && !self.moved.is_empty() {
            let theirs = self.dst.as_ref().map_or(&[][..], |d| &d.links);
            self.report.bad_links.extend(link::relink(self.src.links.iter().filter(|l| !self.seen.contains(&l.dir)).chain(theirs), &self.moved));
            for (at, item) in &self.relinked {
                if let Some(now) = self.landed.get(item).filter(|now| *now != item) {
                    self.report.bad_links.extend(link::write(at, now).err().map(|e| (at.clone(), e)));
                }
            }
        }
        if self.dst.is_some() {
            let gone: HashMap<&PathBuf, &PathBuf> = self.moved.iter().map(|(from, to)| (from, to)).collect();
            // By the name the link has now: it followed its item's new key.
            let now = |l: &Link| {
                let to = gone.get(l.target.as_ref()?)?;
                let renamed = l.dir.with_file_name(to.file_name()?);
                let follows = if self.dry { l.dir.file_name() == l.target.as_ref()?.file_name() } else { link::is_link(&renamed) };
                Some(if follows { renamed } else { l.dir.clone() })
            };
            self.report.now_outside = self.src.links.iter().filter(|l| !self.seen.contains(&l.dir)).filter_map(now).collect();
        }
        for dir in std::mem::take(&mut self.emptied) {
            let gone = if self.dry { !self.stays_in(&dir) } else { link::remove_empty(&dir) };
            if gone { &mut self.report.removed } else { &mut self.report.left }.push(dir);
        }
        let left = &self.report.left;
        self.report.named.retain(|(from, ..)| !left.contains(from));
        self.report
    }

    /// The items and links under `dir` all failed with `e` (the collection's folder couldn't be made or read).
    fn fail_all_under(&mut self, dir: &Path, e: &Error) {
        let under: Vec<&Item> = self.src.items.iter().filter(|i| i.dir.starts_with(dir) && !self.seen.contains(&i.dir)).collect();
        for i in under {
            self.seen.insert(i.dir.clone());
            self.report.items.push(ItemResult { status: Status::Failed(e.clone()), ..result(i, i.dir.clone()) });
        }
        self.report.bad_links.extend(self.src.links.iter().filter(|l| l.dir.starts_with(dir) && !self.seen.contains(&l.dir)).map(|l| (l.dir.clone(), e.clone())));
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
///
/// Both libraries are brought up to date with the disk first (not for a dry run); after it they are
/// as they were before the change, and a caller that goes on with one reads it again.
pub fn transfer(src: &mut Library, dst: Option<&mut Library>, what: &[What], mode: Mode, opts: &Options) -> Result<Report> {
    let mut dst = dst.filter(|d| !link::same_dir(&d.project.root, &src.project.root));
    let same = dst.is_none();
    if mode == Mode::Link {
        if what.iter().any(|w| matches!(w, What::Collection(_))) {
            return Err(invalid("a collection can't be linked: name the items".to_string()));
        }
        if same && opts.collection.is_empty() {
            return Err(invalid("every item shows at the top of its project already: name the collection to link it into".to_string()));
        }
    }
    let held = if opts.dry_run { None } else { Some(guard::projects(std::iter::once(&*src).chain(dst.as_deref()).map(|l| l.project.root.as_path()))?) };
    if held.is_some() {
        src.catch_up();
        if let Some(dst) = &mut dst {
            dst.catch_up();
        }
    }
    let src: &Library = src;
    let target = dst.as_deref().unwrap_or(src);
    let to = collection::target(&target.project, &opts.collection)?;
    let waits = to.root().to_path_buf();
    let collection::Target { dir: tdir, refs, parts: into } = to;
    if let Some(c) = opts.from.as_ref().filter(|c| !c.is_empty() && !src.collections.contains(c)) {
        return Err(collection::missing(&src.project, c));
    }
    // Everything named, found and checked before the first change.
    enum Named<'a> {
        Item(&'a Item),
        Collection(Source),
    }
    let mut named = Vec::new();
    // A collection inside another that is named goes with that one.
    let inside = |parts: &[String]| what.iter().any(|w| matches!(w, What::Collection(p) if p.len() < parts.len() && parts.starts_with(p)));
    for w in what {
        match w {
            What::Item(k) => {
                let item = find_item(src, k)?;
                if let Some(c) = opts.from.as_deref().filter(|c| item.place_in(c).is_none()) {
                    return Err(link::not_in(item, c));
                }
                named.push(Named::Item(item));
            }
            What::Collection(parts) if parts.is_empty() => return Err(invalid("the top of a project isn't a collection: name the items and collections in it".to_string())),
            What::Collection(parts) if inside(parts) => drop(find_collection(src, parts)?),
            What::Collection(parts) => {
                let s = find_collection(src, parts)?;
                let name = parts.last().cloned().unwrap_or_default();
                for root in &s.roots {
                    if same && (tdir.starts_with(root) || link::same_dir(&tdir, root)) {
                        return Err(Error::new("into_itself", format!("the collection {} can't go into itself or a collection inside it", parts.join("/"))));
                    }
                    // A copy beside the original goes under a name of its own: nothing to merge.
                    if !(mode == Mode::Copy && root.parent() == Some(tdir.as_path())) {
                        check_merge(root, &tdir.join(spelled(&tdir, name.as_ref())))?;
                    }
                }
                named.push(Named::Collection(s));
            }
        }
    }
    let (keys, theirs) = keys_of(target);
    let mut run = Run {
        src,
        dst,
        index: None,
        keys,
        theirs,
        items: src.items.iter().map(|i| (i.dir.as_path(), i)).collect(),
        links_at: src.links.iter().map(|l| (l.dir.as_path(), l)).collect(),
        links_to: link::by_item(&src.links),
        mode,
        dry: opts.dry_run,
        out_of: opts.from.clone(),
        seen: HashSet::new(),
        links: Vec::new(),
        landed: HashMap::new(),
        emptied: Vec::new(),
        stay: Vec::new(),
        moved: Vec::new(),
        renamed: Vec::new(),
        relinked: Vec::new(),
        planned: HashSet::new(),
        held,
        stale: false,
        copied: Vec::new(),
        since: None,
        apart: false,
        waits,
        there: HashSet::new(),
        report: Report { same_project: same, into: into.clone(), ..Report::default() },
    };
    for n in named {
        match n {
            Named::Item(item) => run.item(item, &tdir, &refs, &into),
            Named::Collection(s) => {
                let mut name = s.parts.last().cloned().unwrap_or_default();
                if same && mode == Mode::Copy && s.roots.iter().any(|r| r.parent() == Some(tdir.as_path())) {
                    name = free_name(&s.roots, &name);
                } else {
                    name = spelled(&tdir, name.as_ref()).to_string_lossy().into_owned();
                }
                let mut coll = into.clone();
                coll.push(name.clone());
                let to = tdir.join(&name);
                for root in &s.roots {
                    if same && mode == Mode::Move && root.parent() == Some(tdir.as_path()) {
                        // Already there: every item in it stays as it is.
                        for i in src.items.iter().filter(|i| i.dir.starts_with(root)) {
                            run.item(i, i.dir.parent().unwrap_or(root), &refs, &i.collection);
                        }
                        run.report.named.push((root.clone(), root.clone(), Status::Unchanged));
                        continue;
                    }
                    // In one project, a collection not yet at the target goes in one rename. (A dry
                    // run has it there once the first of its folders was looked at.)
                    // An item in it that was named before it and couldn't go stays, so then neither.
                    let within = || src.items.iter().filter(|i| i.dir.starts_with(root));
                    let whole = same && mode == Mode::Move && !run.is_at(&to) && !within().any(|i| run.seen.contains(&i.dir) && !run.landed.contains_key(&i.dir));
                    if whole && (opts.dry_run || run.fresh().is_ok() && std::fs::create_dir_all(&tdir).is_ok() && std::fs::rename(root, &to).is_ok()) {
                        for i in within() {
                            if !run.seen.insert(i.dir.clone()) {
                                continue;
                            }
                            let at = to.join(i.dir.trim_prefix(root));
                            run.landed.insert(i.dir.clone(), at.clone());
                            run.report.items.push(result(i, at));
                        }
                        run.moved.push((root.clone(), to.clone()));
                        run.renamed.push((root.clone(), to.clone()));
                        run.report.collections.push(to.clone());
                        run.report.removed.push(root.clone());
                        run.report.named.push((root.clone(), to.clone(), Status::Done));
                        continue;
                    }
                    let went = run.collection(root, &to, &refs, &coll);
                    run.report.named.push((root.clone(), to.clone(), went.map_or_else(Status::Failed, |()| Status::Done)));
                }
            }
        }
    }
    Ok(run.finish())
}
