//! Files on their way into a project, and an item's folder built in the reference directory it goes
//! to.

use crate::guard::{ItemFolder, Projects};
use crate::hidden::{self, Hidden};
use crate::item::{self, LOCK_FILE};
use crate::lock;
use crate::project::Project;
use crate::tree::{into_place, taken};
use crate::{Error, Result};
use std::io::Read;
use std::mem::DropGuard;
use std::path::{Path, PathBuf};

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

/// Make `path` an empty file of ours before a download is written to it: the name is
/// guessable (this process's id and a counter), and a symlink planted there would take the
/// download wherever it points; `create_new` refuses to follow one.
pub(super) fn reserve(path: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new().write(true).create_new(true).open(path).map(drop)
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
    lanti_files::clone::copy_file(src, dst)?;
    crate::fsio::sync(dst)?;
    lock::hash_file(dst)
}

/// The file `from` to its place in the folder of `item`, as `name` ([`into_place`]), and `lock.toml`
/// there as `lock`, which lists it: both or neither. The list goes first: when it can't be
/// written, the file `to` was before is untouched, and a stop between the two loses nothing
/// (`lib check` says that the two don't match).
pub(super) fn put_listed(item: &ItemFolder, from: &Path, name: &str, lock: &lock::Lock) -> Result<()> {
    let dir = item.dir();
    let was = item::read_lock(dir)?;
    let had = dir.join(LOCK_FILE).exists();
    item::write_lock(dir, lock)?;
    let back = || if had { item::write_lock(dir, &was) } else { std::fs::remove_file(dir.join(LOCK_FILE)).map_err(|e| Error::io(dir.join(LOCK_FILE), e)) };
    into_place(from, &dir.join(name)).map_err(|e| match back() {
        Ok(()) => e,
        Err(b) => e.also(format!("and {} lists the new file all the same ({})", LOCK_FILE, b.message)),
    })
}

/// `f`, which leaves no use for the file `path`: that is gone after it, and back when `f` fails.
/// When it can't be taken away, `f` isn't done.
pub(super) fn without(path: &Path, f: impl FnOnce() -> Result<()>) -> Result<()> {
    let aside = hidden::file(path.parent().unwrap_or(path));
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
    /// For an item that goes into `collection`, below the reference directory `refs` ([`hidden::folder`]).
    pub fn within(refs: &Path, collection: &Path) -> Result<Staged> {
        hidden::folder(refs, collection).map(Staged)
    }

    /// Where the files go for now.
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The folder in its place, with every file in it, as `dir`; the collection is made with it.
    /// `KeyExists` when a folder has the name.
    pub fn place_as(self, held: &Projects, dir: &Path) -> Result<()> {
        held.must_cover(dir);
        if dir.exists() {
            return Err(taken(dir));
        }
        if let Some(parent) = dir.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        into_place(&self.0, dir)
    }
}
