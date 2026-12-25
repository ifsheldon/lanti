//! The hidden names files and folders have on their way to their places. A scan never takes one for
//! an item or a file, and what a killed program left under them is known by them.

use crate::{Error, Result};
use std::collections::BTreeSet;
use std::mem::DropGuard;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// What a name starts with that is only ever a copy or half a download's. Each is a folder made for
/// it, so its time says when: on macOS and Windows a file's copy has the file's own, and one just
/// copied would look years old.
const COPIES: &[&str] = &[".adding-", ".copying-"];
/// What the name of an item's folder starts with while it moves, and what a name ends in between
/// two that differ in case alone. It may be all there is of what has it, so nothing takes it away.
const MOVING: &str = ".moving-";
const RENAMING: &str = ".renaming";

/// Whether a move or a rename that stopped half way left something under `name`.
pub(crate) fn is_left_half_way(name: &str) -> bool {
    name.starts_with('.') && name.ends_with(RENAMING) || name.starts_with(MOVING) && name.ends_with(".tmp")
}

static TEMP: AtomicU64 = AtomicU64::new(0);

/// The folders [`sweep`] has been through.
static SWEPT: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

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
            && COPIES.iter().any(|p| n.starts_with(p))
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

/// The name in `dir` of the item folder `name` while it moves.
pub(crate) fn moving(dir: &Path, name: &str) -> PathBuf {
    temp_in(dir, &format!("{}{name}", MOVING.trim_prefix('.')))
}

/// What is called `path` in the end, between that name and one that differs from it in case alone.
pub(crate) fn renaming(path: &Path) -> PathBuf {
    path.with_file_name(format!(".{}{RENAMING}", path.file_name().unwrap_or_default().to_string_lossy()))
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

/// A hidden file or folder, taken away again when this is dropped.
pub type Hidden = DropGuard<PathBuf, fn(PathBuf)>;

/// A hidden name in `dir` for a file on its way into an item.
pub(crate) fn file(dir: &Path) -> Hidden {
    DropGuard::new(temp_in(dir, "attach"), remove_path)
}

/// A new hidden folder for files on their way to `to`, a collection's folder or an item's, below
/// the reference directory `refs`: in `refs` itself, which no one renames while files are copied or
/// downloaded, as they may the others. Where nothing can be made there (it is read-only, and the
/// collection isn't), in `to`. While either isn't there yet, in the nearest folder that is.
/// [`crate::ingest::into_place`] takes what was put in it from there.
pub fn folder(refs: &Path, to: &Path) -> Result<Hidden> {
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
