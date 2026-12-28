//! Locks between writers: the app, its windows' worker threads, the browser connector, commands
//! and agents all write the same projects. What each guards is read again under the lock.
//!
//! - [`projects`]: whatever makes, moves, renames or removes a folder in a project (an item, a
//!   link, a collection). Held for the folder work alone, never while the network is waited for.
//!   After it, [`Library::catch_up`](crate::Library::catch_up) says what others did since the
//!   scan: without the two, six `lib add` of one DOI at once made six items.
//! - [`item`]: whatever reads, changes and writes one item's files.
//! - [`beside`]: one file outside any project, by the folder it is in (the project registry).
//! - [`bib`]: a `.bib` changed where it is, wherever that is (spec 7.6).
//!
//! Each gives a guard of its own type, and what may only be done under one takes the guard as its
//! first argument: there is no other way to say that it is held.
//!
//! In this order when more than one is held: projects, then an item; never two items. All are
//! advisory: they order this crate's writers, not an editor saving a file by hand. A file system
//! without locks (some network ones) refuses them, and then the write goes ahead unlocked rather
//! than not at all.

use crate::item::BIB_FILE;
use crate::{Error, ErrorKind, Result};
use std::cell::{Cell, RefCell};
use std::fs::{File, TryLockError};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::SyncView;
use std::time::{Duration, Instant};

/// How long another writer is waited for. Each holds a project for the folder work of one batch
/// and an item for one write, well under a second, but an item moved to another disk is held
/// while it is copied. Past this something is stuck, and saying so is better than hanging.
const PATIENCE: Duration = Duration::from_secs(20);

/// How long a thread that can't wait ([`hurry`]) waits for an item. A write takes milliseconds,
/// the longest seen (200 quotes found again in a 10 MB PDF) 70.
const HURRIED: Duration = Duration::from_millis(500);

/// An item's folder held ([`item`]), until this is dropped (closing the file lets the lock go).
#[derive(Debug)]
#[must_use = "the lock is let go when this is dropped"]
pub struct ItemFolder {
    dir: PathBuf,
    _file: Option<File>,
}

impl ItemFolder {
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The folder was renamed to `dir`, and is held there now.
    pub(crate) fn moved(self, dir: &Path) -> ItemFolder {
        ItemFolder { dir: dir.to_path_buf(), ..self }
    }
}

/// A `.bib` held ([`bib`]), until this is dropped.
#[derive(Debug)]
#[must_use = "the lock is let go when this is dropped"]
pub struct BibFile {
    path: PathBuf,
    _file: Option<File>,
}

impl BibFile {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// A file outside any project held ([`beside`]), until this is dropped.
#[derive(Debug)]
#[must_use = "the lock is let go when this is dropped"]
pub struct Beside {
    _file: Option<File>,
}

/// Projects held ([`projects`]), until this is dropped.
///
/// One this thread holds already is held on: asked for again further down (a move that renames), its
/// lock on another handle would wait for itself.
#[derive(Debug)]
#[must_use = "the locks are let go when this is dropped"]
pub struct Projects {
    /// As they were asked for.
    roots: Vec<PathBuf>,
    /// By their real folders, those that weren't held before.
    mine: Vec<PathBuf>,
    _files: Vec<File>,
    /// Let go on the thread that took them, for [`HELD`] is that thread's (a pointer isn't `Send`);
    /// those it has work for it may see them (`Sync` all the same).
    _here: PhantomData<SyncView<*const ()>>,
}

impl Projects {
    /// `path` is to be in one of these: holding another project says nothing of it. One that isn't is
    /// a slip of the caller's, found by the first test that comes this way.
    pub(crate) fn must_cover(&self, path: &Path) {
        debug_assert!(self.roots.iter().any(|r| path.starts_with(r)), "{} is in none of the projects held", path.display());
    }
}

thread_local! {
    /// The projects this thread holds, by their real folders.
    static HELD: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    static ITEM_PATIENCE: Cell<Duration> = const { Cell::new(PATIENCE) };
}

/// From here on this thread waits for an item half a second at most: said once by the thread that
/// draws a window, which writes a field, a tag or an annotation at once and stands still meanwhile.
pub fn hurry() {
    ITEM_PATIENCE.set(HURRIED);
}

impl Drop for Projects {
    fn drop(&mut self) {
        HELD.with_borrow_mut(|h| h.retain(|r| !self.mine.contains(r)));
    }
}

/// The folder itself, opened: a file in it is replaced by a rename on every write, so a lock on
/// one would be on a file no longer there, and a lock file would be a new file among the
/// person's. `flock` on a directory works on Linux and macOS.
#[cfg(not(windows))]
fn open(dir: &Path, _what: &str, _digits: usize) -> Option<File> {
    File::open(dir).ok()
}

/// Windows locks files alone, not folders, so there it is a file in the person's temporary
/// folder, named by the folder's path; `digits` of its hash, so that they don't pile up. Two
/// folders that share one wait for each other for a write's milliseconds. Items and projects have
/// names of their own, for a writer may hold one of each.
#[cfg(windows)]
fn open(dir: &Path, what: &str, digits: usize) -> Option<File> {
    let dir = std::fs::canonicalize(dir).ok()?;
    let locks = std::env::temp_dir().join("lanti-locks");
    std::fs::create_dir_all(&locks).ok()?;
    let hash = blake3::hash(dir.as_os_str().as_encoded_bytes()).to_hex();
    let name = format!("{what}{}", hash.get(..digits)?);
    std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(locks.join(name)).ok()
}

/// `f`, opened for `at`, locked: once another writer lets go, or `ProjectBusy` when it doesn't
/// within `patience`. `None` where there are no locks (some network file systems).
fn wait(f: Option<File>, at: &Path, patience: Duration) -> Result<Option<File>> {
    let Some(f) = f else { return Ok(None) };
    // Asked only once there is something to wait for: a browser has no locks, and no such clock.
    let mut since = None;
    loop {
        match f.try_lock() {
            Ok(()) => return Ok(Some(f)),
            Err(TryLockError::WouldBlock) if since.get_or_insert_with(Instant::now).elapsed() < patience => std::thread::sleep(Duration::from_millis(3)),
            Err(TryLockError::WouldBlock) => return Err(Error::new(ErrorKind::ProjectBusy, "another program is changing this; try again in a moment").at(at)),
            Err(TryLockError::Error(_)) => return Ok(None),
        }
    }
}

/// The item folder `dir`, for as long as the guard is held. Never held twice by one thread.
/// `ProjectBusy` when another writer doesn't let go in time ([`hurry`]).
pub fn item(dir: &Path) -> Result<ItemFolder> {
    Ok(ItemFolder { dir: dir.to_path_buf(), _file: wait(open(dir, "", 2), dir, ITEM_PATIENCE.get())? })
}

/// The file at `path`, by the folder it is in, which is made when it isn't there.
pub fn beside(path: &Path) -> Result<Beside> {
    Ok(Beside { _file: file_beside(path)? })
}

fn file_beside(path: &Path) -> Result<Option<File>> {
    let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) else { return Ok(None) };
    std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    wait(open(dir, "f", 16), path, PATIENCE)
}

/// The `.bib` at `path`, changed where it is: by the app's reference file tabs and by commands, which
/// have to ask for the same lock. By where it really is, for `path` may be a link; an item's own
/// (`ref.bib`) by its item.
pub fn bib(path: &Path) -> Result<BibFile> {
    // Where that can't be said (Windows, while another command replaces the file), by the path given
    // made whole: a bare `a.bib` names no folder, and went unlocked. Eight commands at once on one
    // lost a change in 5 rounds of 2267, without a word.
    let real = crate::fsio::real(path).or_else(|_| std::path::absolute(path)).unwrap_or_else(|_| path.to_path_buf());
    let file = match real.parent() {
        Some(dir) if real.file_name().is_some_and(|n| n == BIB_FILE) => item(dir)?._file,
        _ => file_beside(&real)?,
    };
    Ok(BibFile { path: path.to_path_buf(), _file: file })
}

/// The projects at `roots`, for making, moving, renaming or removing folders in them. In one
/// order whoever asks, so two writers with the same two projects never wait for each other; all
/// that will be needed are asked for at once. One this thread holds already is held on.
/// `ProjectBusy` when another writer doesn't let go in time.
pub fn projects<'a>(roots: impl IntoIterator<Item = &'a Path>) -> Result<Projects> {
    let roots: Vec<PathBuf> = roots.into_iter().map(Path::to_path_buf).collect();
    let mut wanted: Vec<PathBuf> = roots.iter().map(|r| r.canonicalize().unwrap_or_else(|_| r.clone())).collect();
    wanted.sort();
    wanted.dedup();
    wanted.retain(|r| HELD.with_borrow(|h| !h.contains(r)));
    let mut files = Vec::with_capacity(wanted.len());
    for root in &wanted {
        files.extend(wait(open(root, "p", 32), root, PATIENCE)?);
    }
    HELD.with_borrow_mut(|h| h.extend(wanted.iter().cloned()));
    Ok(Projects { roots, mine: wanted, _files: files, _here: PhantomData })
}

/// The same for what has to be finished whoever has them: links to what has moved, which would lead
/// nowhere. When another writer doesn't let go in time, these are taken for held.
pub(crate) fn projects_to_finish<'a>(roots: impl IntoIterator<Item = &'a Path> + Clone) -> Projects {
    projects(roots.clone()).unwrap_or_else(|_| Projects { roots: roots.into_iter().map(Path::to_path_buf).collect(), mine: Vec::new(), _files: Vec::new(), _here: PhantomData })
}
