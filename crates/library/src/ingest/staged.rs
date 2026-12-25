//! Files on their way into a project: hidden temporary names, and an item's folder built in the
//! reference directory it goes to.

use crate::item::{self, LOCK_FILE};
use crate::lock;
use crate::link::taken;
use crate::project::Project;
use crate::{Error, Result};
use std::collections::BTreeSet;
use std::io::Read;
use std::mem::DropGuard;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static TEMP: AtomicU64 = AtomicU64::new(0);

/// The folders [`sweep`] has been through.
static SWEPT: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// What a hidden name of ours starts with, for what is only ever a copy or half a download.
/// `.moving-` (`transfer`) isn't among them: it may be the only copy. Each is a folder made for it,
/// so its time says when: on macOS and Windows a file's copy has the file's own, and one just
/// copied would look years old.
const OURS: &[&str] = &[".adding-", ".copying-"];

/// Take away what a killed program left in `dir` more than a day ago: nobody comes back for it, and
/// a staging folder can hold a whole PDF. Once for each folder in a run.
fn sweep(dir: &Path) {
    if !SWEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(dir.to_path_buf()) {
        return;
    }
    let old = |e: &std::fs::DirEntry| e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a > Duration::from_hours(24)));
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name();
        if let Some(n) = name.to_str()
            && n.ends_with(".tmp")
            && OURS.iter().any(|p| n.starts_with(p))
            && old(&e)
        {
            remove_path(e.path());
        }
    }
}

/// The project an item's folder is in, which for an item that is here by a link is another one.
pub(super) struct Home {
    /// The project's root: what is held ([`crate::guard::projects`]) to write into the item.
    pub(super) root: PathBuf,
    /// The reference directory: where a file waits until it goes into the item. Waiting in the
    /// item's folder or its collection's, it would go with that when it is renamed meanwhile.
    pub(super) refs: PathBuf,
}

/// The [`Home`] of the item folder `dir`, seen from `project`.
pub(super) fn home(project: &Project, dir: &Path) -> Home {
    let of = |p: &Project| p.refs_dirs().into_iter().find(|(_, r)| dir.starts_with(r)).map(|(_, refs)| Home { root: p.root.clone(), refs });
    of(project).or_else(|| of(&Project::find(dir, &project.marker).ok()?)).unwrap_or_else(|| Home { root: project.root.clone(), refs: dir.to_path_buf() })
}

/// A hidden name in `dir` no one else uses: a scan never takes it for an item or a file.
pub(crate) fn temp_in(dir: &Path, what: &str) -> PathBuf {
    dir.join(format!(".{what}-{}-{}.tmp", std::process::id(), TEMP.fetch_add(1, Ordering::Relaxed)))
}

/// Make `path` an empty file of ours before a download is written to it: the name is
/// guessable (this process's id and a counter), and a symlink planted there would take the
/// download wherever it points; `create_new` refuses to follow one.
pub(super) fn reserve(path: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new().write(true).create_new(true).open(path).map(drop)
}

/// Refuse a path under `dir` (`/`-separated, already relative and without `..`) that passes
/// through a symlink: a shared project can carry one (`assets -> /elsewhere`), and the folders
/// made, the temporary file and the rename would all follow it out of the project.
pub fn refuse_symlinks(dir: &Path, rel: &str) -> Result<()> {
    let mut p = dir.to_path_buf();
    for part in rel.split('/') {
        p.push(part);
        match std::fs::symlink_metadata(&p) {
            Ok(m) if m.file_type().is_symlink() => return Err(Error::new("invalid_argument", format!("{} is a symlink: nothing is written through one", p.display())).at(&p)),
            Ok(_) => {}
            // Missing: nothing below it exists either.
            Err(_) => break,
        }
    }
    Ok(())
}

/// Remove a file or folder: what a [`DropGuard`] over a staging folder or a temporary file runs
/// on every way out of an add, unless the add kept it (it isn't there any more then).
fn remove_path(p: PathBuf) {
    // Undoing an add that failed, whose error is what's reported. What a failure here leaves is
    // a staging folder or a partial file that `sweep` takes away another day; this crate has no
    // log to put it in.
    let removed = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
    removed.unwrap_or_default();
}

/// A PDF's header in its first kilobyte (where readers accept it). An error when it can't be read:
/// what the system says of it, not that it is no PDF, is then what to tell.
pub fn looks_like_pdf(path: &Path) -> Result<bool> {
    let mut head = Vec::with_capacity(1024);
    // `read_to_end` reads on after a short read and an interrupted one.
    std::fs::File::open(path).and_then(|f| f.take(1024).read_to_end(&mut head)).map_err(|e| Error::io(path, e))?;
    Ok(head.windows(5).any(|w| w == b"%PDF-"))
}

/// Copy `src` to a new file `dst` (a clone where the file system makes one: `crate::clone`) and
/// hash the copy, read back: the hash is of the bytes the item has, whatever happened to `src`
/// meanwhile. Synced before the item's folder is renamed into place, as before: a crash then
/// never leaves a listed attachment without its bytes.
pub fn copy_hashing(src: &Path, dst: &Path) -> std::io::Result<String> {
    crate::clone::copy_file(src, dst)?;
    crate::fsio::sync(dst)?;
    lock::hash_file(dst)
}

/// A hidden file or folder, taken away again when this is dropped.
pub type Hidden = DropGuard<PathBuf, fn(PathBuf)>;

/// A hidden name in `dir` for a file on its way into an item.
pub(super) fn hidden_file(dir: &Path) -> Hidden {
    DropGuard::new(temp_in(dir, "attach"), remove_path)
}

/// A new hidden folder for files on their way to `to`, a collection's folder or an item's, below
/// the reference directory `refs`: in `refs` itself, which no one renames while files are copied or
/// downloaded, as they may the others. Where nothing can be made there (it is read-only, and the
/// collection isn't), in `to`. While either isn't there yet, in the nearest folder that is.
/// [`into_place`] takes what was put in it from there.
pub fn hidden(refs: &Path, to: &Path) -> Result<Hidden> {
    let made = |dir: &Path| {
        let there = dir.ancestors().find(|d| d.is_dir()).ok_or_else(|| Error::new("io", format!("no folder to make {} in", dir.display())).at(dir))?;
        sweep(there);
        let stage = temp_in(there, "adding");
        // Not create_dir_all: a folder already there is someone else's to keep.
        #[expect(clippy::create_dir, reason = "one folder, made fresh: one already there must be an error")]
        std::fs::create_dir(&stage).map_err(|e| Error::io(&stage, e))?;
        Ok(DropGuard::new(stage, remove_path as fn(PathBuf)))
    };
    made(refs).or_else(|e| made(to).or(Err(e)))
}

/// The file or folder `from`, in a [`hidden`] folder or one itself, to its place `to`, whose folder
/// is there: whole or not at all. On another file system than the reference directory (a collection
/// can be a disk of its own) it is copied once more, beside its place, and `from` stays for its
/// folder to take away. For a caller that holds the project, so nothing is renamed meanwhile.
pub fn into_place(from: &Path, to: &Path) -> Result<()> {
    let io = |e| Error::io(to, e);
    match std::fs::rename(from, to) {
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {}
        r => return r.map_err(io),
    }
    let parent = to.parent().unwrap_or(to);
    let near = hidden(parent, parent)?;
    if from.is_dir() {
        crate::transfer::copy_checked(from, &near)?;
        return std::fs::rename(&*near, to).map_err(io);
    }
    let copy = near.join("copy");
    crate::clone::copy_file(from, &copy).and_then(|_| crate::fsio::sync(&copy)).and_then(|()| std::fs::rename(&copy, to)).map_err(io)
}

/// The file `from` to its place `to` in the item folder `dir` ([`into_place`]), and `lock.toml`
/// there as `lock`, which lists it: both or neither. The list goes first: when it can't be
/// written, the file `to` was before is untouched, and a stop between the two loses nothing
/// (`lib check` says that the two don't match). For a caller that holds the item.
pub(super) fn put_listed(from: &Path, to: &Path, dir: &Path, lock: &lock::Lock) -> Result<()> {
    let was = item::read_lock(dir)?;
    let had = dir.join(LOCK_FILE).exists();
    item::write_lock(dir, lock)?;
    let back = || if had { item::write_lock(dir, &was) } else { std::fs::remove_file(dir.join(LOCK_FILE)).map_err(|e| Error::io(dir.join(LOCK_FILE), e)) };
    into_place(from, to).map_err(|e| match back() {
        Ok(()) => e,
        Err(b) => e.also(format!("and {} lists the new file all the same ({})", LOCK_FILE, b.message)),
    })
}

/// `f`, which leaves no use for the file `path`: that is gone after it, and back when `f` fails.
/// When it can't be taken away, `f` isn't done.
pub(super) fn without(path: &Path, f: impl FnOnce() -> Result<()>) -> Result<()> {
    let aside = hidden_file(path.parent().unwrap_or(path));
    match std::fs::rename(path, &*aside) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return f(),
        r => r.map_err(|e| Error::io(path, e))?,
    }
    f().map_err(|e| match std::fs::rename(&*aside, path) {
        Ok(()) => e,
        Err(back) => e.also(format!("and {} couldn't be put back: it is at {} ({back})", path.display(), DropGuard::dismiss(aside).display())),
    })
}

/// A new item's folder while its files are put into it: hidden, on the disk it goes to, and taken
/// away again unless it is put in place, so an item is there whole or not at all.
pub struct Staged(Hidden);

impl Staged {
    /// For an item that goes into `collection`, below the reference directory `refs` ([`hidden`]).
    pub fn within(refs: &Path, collection: &Path) -> Result<Staged> {
        hidden(refs, collection).map(Staged)
    }

    /// Where the files go for now.
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The folder in its place, with every file in it, as `dir`; the collection is made with it.
    /// `key_exists` when a folder has the name.
    pub fn place_as(self, dir: &Path) -> Result<()> {
        if dir.exists() {
            return Err(taken(dir));
        }
        if let Some(parent) = dir.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        into_place(&self.0, dir)
    }
}
