//! Files on their way into a project: hidden temporary names, and an item's folder built beside
//! where it goes.

use crate::lock;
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
/// `.moving-` and `.copying-` (`transfer`) aren't among them: a move may hold the only copy.
const OURS: &[&str] = &[".adding-", ".attach-", ".fetch-"];

/// Take away what a killed program left in `dir` more than a day ago: nobody comes back for it, and
/// a staging folder can hold a whole PDF. Once for each folder in a run.
pub(super) fn sweep(dir: &Path) {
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
/// on every way out of an add, unless the add kept it (`DropGuard::dismiss`).
pub(crate) fn remove_path(p: PathBuf) {
    // Undoing an add that failed, whose error is what's reported. What a failure here leaves is
    // a staging folder or a partial file that `sweep` takes away another day; this crate has no
    // log to put it in.
    let removed = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
    removed.unwrap_or_default();
}

/// A PDF's header in its first kilobyte (where readers accept it).
pub fn looks_like_pdf(path: &Path) -> bool {
    let mut head = Vec::with_capacity(1024);
    // `read_to_end` reads on after a short read and an interrupted one.
    std::fs::File::open(path).and_then(|f| f.take(1024).read_to_end(&mut head)).is_ok() && head.windows(5).any(|w| w == b"%PDF-")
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

fn taken(dir: &Path) -> Error {
    Error::new("key_exists", format!("{} exists", dir.display())).at(dir)
}

/// A new hidden folder in `there` for files on their way in, taken away again when this is dropped.
pub fn hidden(there: &Path) -> Result<DropGuard<PathBuf, fn(PathBuf)>> {
    sweep(there);
    let stage = temp_in(there, "adding");
    // Not create_dir_all: a folder already there is someone else's to keep.
    #[expect(clippy::create_dir, reason = "one folder, made fresh: one already there must be an error")]
    std::fs::create_dir(&stage).map_err(|e| Error::io(&stage, e))?;
    Ok(DropGuard::new(stage, remove_path))
}

/// A new item's folder while its files are put into it: hidden, beside where it goes, and taken
/// away again unless it is put in place, so an item is there whole or not at all.
pub struct Staged {
    stage: DropGuard<PathBuf, fn(PathBuf)>,
    dir: PathBuf,
}

impl Staged {
    /// For the item `key` in the folder `parent`, made if it isn't there. `key_exists` when a
    /// folder has the name.
    pub fn new(parent: &Path, key: &str) -> Result<Staged> {
        let dir = parent.join(key);
        if dir.exists() {
            return Err(taken(&dir));
        }
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        Staged::made_in(parent, dir)
    }

    /// For an item whose folder will be `dir` or beside it: in the nearest folder that is there,
    /// so that a collection still to be made is made only when something goes into it.
    pub(super) fn near(dir: &Path) -> Result<Staged> {
        let there = dir.ancestors().skip(1).find(|d| d.is_dir()).ok_or_else(|| Error::new("io", format!("no folder to make {} in", dir.display())).at(dir))?;
        Staged::made_in(there, dir.to_path_buf())
    }

    fn made_in(there: &Path, dir: PathBuf) -> Result<Staged> {
        Ok(Staged { stage: hidden(there)?, dir })
    }

    /// Where the files go for now.
    pub fn path(&self) -> &Path {
        &self.stage
    }

    /// The folder in its place, with every file in it: its path.
    pub fn place(self) -> Result<PathBuf> {
        if self.dir.exists() {
            return Err(taken(&self.dir));
        }
        std::fs::rename(&*self.stage, &self.dir).map_err(|e| Error::io(&self.dir, e))?;
        DropGuard::dismiss(self.stage);
        Ok(self.dir)
    }

    /// [`Staged::place`] as `dir`, named only now; the collection is made with it.
    pub(super) fn place_as(self, dir: &Path) -> Result<()> {
        if let Some(parent) = dir.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        Staged { dir: dir.to_path_buf(), ..self }.place().map(drop)
    }
}
