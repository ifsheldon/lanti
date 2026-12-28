//! Folders and files taken from one place to another whole: renamed without replacing anything, and
//! where a rename can't go, to another disk, copied and checked.

use crate::hidden;
use crate::{Error, ErrorKind, Result, lock};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use unicode_normalization::UnicodeNormalization;

/// Something is at `dir` already.
pub(crate) fn taken(dir: &Path) -> Error {
    Error::new(ErrorKind::KeyExists, format!("{} exists", dir.display())).at(dir)
}

/// `name` as macOS and Windows compare it: without case, an accent one character or two.
pub(crate) fn folded(name: &str) -> String {
    name.nfd().flat_map(char::to_lowercase).collect()
}

/// Whether `path`'s folder lists that very name. Asked of the path itself, macOS and Windows say
/// yes to the name in another case.
pub(crate) fn listed(path: &Path) -> bool {
    path.parent().and_then(|d| std::fs::read_dir(d).ok()).is_some_and(|rd| rd.flatten().any(|e| Some(e.file_name().as_os_str()) == path.file_name()))
}

/// Rename the file or folder `from` to `to`, never over something else (`KeyExists`). A change
/// of the name's case alone goes through a hidden name, as the two are one on macOS and Windows,
/// and back again when the second step fails: `from` is there still after any error, or the error
/// says where it is.
pub(crate) fn rename_fresh(from: &Path, to: &Path) -> Result<()> {
    let name = |p: &Path| p.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    if from.parent() != to.parent() || folded(&name(from)) != folded(&name(to)) {
        if std::fs::symlink_metadata(to).is_ok() {
            return Err(taken(to));
        }
        return std::fs::rename(from, to).map_err(|e| Error::io(from, e));
    }
    if listed(to) {
        return Err(taken(to));
    }
    let via = hidden::renaming(to);
    if std::fs::symlink_metadata(&via).is_ok() {
        return Err(taken(&via));
    }
    std::fs::rename(from, &via).map_err(|e| Error::io(from, e))?;
    std::fs::rename(&via, to).map_err(|e| {
        let e = Error::io(to, e);
        match std::fs::rename(&via, from) {
            Ok(()) => e,
            Err(back) => e.also(format!("and it couldn't be put back: it is at {} ({back})", via.display())),
        }
    })
}

/// How [`rename_or`] went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Renamed {
    Done,
    /// The two are on different file systems: nothing was done, and it takes a copy.
    OtherDisk,
}

/// Rename `from` to `to`, or say that only a copy gets there.
pub(crate) fn rename_or(from: &Path, to: &Path) -> std::io::Result<Renamed> {
    match std::fs::rename(from, to) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => Ok(Renamed::OtherDisk),
        r => r.map(|()| Renamed::Done),
    }
}

/// What was `from` is `to` now: a folder that moved, a file with another name, an item that was
/// another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move<T = PathBuf> {
    pub from: T,
    pub to: T,
}

/// Folders that one operation moved, looked up by where they were.
pub struct Moves<'a>(HashMap<&'a Path, &'a Path>);

impl<'a> Moves<'a> {
    pub fn of(moved: &'a [Move]) -> Moves<'a> {
        Moves(moved.iter().map(|m| (m.from.as_path(), m.to.as_path())).collect())
    }

    /// Where `path` is now, as the innermost of them that it is or is in says; none: where it was.
    pub fn follow(&self, path: &Path) -> Option<PathBuf> {
        let (to, rest) = path.ancestors().find_map(|a| Some((self.0.get(a)?, path.strip_prefix(a).ok()?)))?;
        // Joined with nothing, a path gains a slash at its end.
        Some(if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) })
    }
}

/// Refuse a path under `dir` (`/`-separated, already relative and without `..`) that passes
/// through a symlink: a shared project can carry one (`assets -> /elsewhere`), and the folders
/// made, the temporary file and the rename would all follow it out of the project.
pub fn refuse_symlinks(dir: &Path, rel: &str) -> Result<()> {
    let mut p = dir.to_path_buf();
    for part in rel.split('/') {
        p.push(part);
        match std::fs::symlink_metadata(&p) {
            Ok(m) if m.file_type().is_symlink() => return Err(Error::new(ErrorKind::InvalidArgument, format!("{} is a symlink: nothing is written through one", p.display())).at(&p)),
            Ok(_) => {}
            // Missing: nothing below it exists either.
            Err(_) => break,
        }
    }
    Ok(())
}

/// A regular file: not a link, and not a pipe or device, which a copy would read forever or
/// not at all.
#[expect(clippy::filetype_is_file, reason = "regular files only is the point: a link or a pipe is never copied")]
pub(crate) fn regular(t: std::fs::FileType) -> bool {
    t.is_file()
}

/// What is in the folder `dir`, all of it or an error: what a list cut short leaves out would be
/// neither copied nor missed.
pub(crate) fn entries_of(dir: &Path) -> Result<Vec<std::fs::DirEntry>> {
    std::fs::read_dir(dir).and_then(Iterator::collect).map_err(|e| Error::io(dir, e))
}

/// What a copy of an item folder is made of: paths relative to it, a folder before what is in it.
#[derive(Default)]
pub(crate) struct Survey {
    pub folders: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
    /// Links and what else isn't a file or a folder: never copied.
    pub skipped: Vec<String>,
}

/// The folder `src` looked through for a copy, each file opened to see that it can be read.
pub(crate) fn survey(src: &Path) -> Result<Survey> {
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
/// ([`lanti_files::clone::copy_file`]). What isn't copied is given back ([`Survey::skipped`]); when
/// `moving` it is an error instead, as the original would be removed without it.
pub(crate) fn copy_tree(src: &Path, dst: &Path, moving: bool) -> Result<Vec<String>> {
    let s = survey(src)?;
    if let Some(odd) = s.skipped.first().filter(|_| moving) {
        let odd = src.join(odd);
        return Err(Error::new(ErrorKind::InvalidArgument, format!("{} is a symlink or a special file: it can't go to another disk without following it, so nothing was moved", odd.display())).at(&odd));
    }
    for f in &s.folders {
        let to = dst.join(f);
        #[expect(clippy::create_dir, reason = "inside a folder this copy made: nothing else can be there")]
        std::fs::create_dir(&to).map_err(|e| Error::io(&to, e))?;
    }
    for f in &s.files {
        let from = src.join(f);
        lanti_files::clone::copy_file(&from, &dst.join(f)).map_err(|e| Error::io(&from, e))?;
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
            return Err(Error::new(ErrorKind::Io, format!("the copy of {} doesn't have its bytes ({b}, not {a}); the original stays", from.display())).at(&to));
        }
    }
    Ok(())
}

/// The folder `src` copied into the new folder `dst`, checked byte for byte: what is there of `src`
/// goes next.
pub(crate) fn copy_checked(src: &Path, dst: &Path) -> Result<()> {
    copy_tree(src, dst, true)?;
    verify_tree(src, dst)
}

/// The file or folder `from`, in a [`hidden::folder`] folder or one itself, to its place `to`, whose folder
/// is there: whole or not at all. On another file system than the reference directory (a collection
/// can be a disk of its own) it is copied once more, beside its place, and `from` stays for its
/// folder to take away. Into a project, with that held ([`crate::guard`]), so nothing is renamed
/// meanwhile.
pub fn into_place(from: &Path, to: &Path) -> Result<()> {
    let io = |e| Error::io(to, e);
    if rename_or(from, to).map_err(io)? == Renamed::Done {
        return Ok(());
    }
    let parent = to.parent().unwrap_or(to);
    let near = hidden::folder(parent, parent)?;
    if from.is_dir() {
        copy_checked(from, &near)?;
        return std::fs::rename(&*near, to).map_err(io);
    }
    let copy = near.join("copy");
    lanti_files::clone::copy_file(from, &copy).and_then(|_| crate::fsio::sync(&copy)).and_then(|()| std::fs::rename(&copy, to)).map_err(io)
}

/// Every file and folder in the tree `dir`, with its size and time: whether a copy of it is still
/// a copy of what is there.
pub(crate) fn stamps(dir: &Path) -> std::io::Result<Vec<(PathBuf, u64, Option<SystemTime>)>> {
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
pub(crate) fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if rename_or(from, to)? == Renamed::Done {
        return Ok(());
    }
    // Leaves nothing when it fails; what is at `to` after it is ours to take away.
    lanti_files::clone::copy_file(from, to)?;
    crate::fsio::sync(to)
        .and_then(|()| (lock::hash_file(from)? == lock::hash_file(to)?).ok_or_else(|| io::Error::other("its copy on the other disk doesn't have its bytes")))
        .and_then(|()| std::fs::remove_file(from))
        .inspect_err(|_| std::fs::remove_file(to).unwrap_or_default())
}
