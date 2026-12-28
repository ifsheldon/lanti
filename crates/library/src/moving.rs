//! An item's folder taken to another place: renamed, or to another disk copied, checked and only
//! then removed, the files named after its key following a new one.

use crate::fsio::write_atomic;
use crate::guard::{self, ItemFolder, Projects};
use crate::hidden::{self, Hidden};
use crate::item::{ANNOTATION_FILE, BIB_FILE, LOCK_FILE, METADATA_FILE};
use crate::rename::{self, Rewrites};
use crate::tree::{Renamed, copy_checked, copy_tree, into_place, rename_fresh, rename_or, taken};
use crate::{Error, ErrorKind, Result, key, link};
use std::io;
use std::path::{Path, PathBuf};

/// The files of an item folder renamed and rewritten in place for its new key (in a folder
/// being built: a failure throws the folder away).
fn rekey_in(dir: &Path, old: &str, new: &str) -> Result<()> {
    let Rewrites { moves, writes } = rename::rewrites(dir, old, new)?;
    for m in moves {
        rename_fresh(&dir.join(&m.from), &dir.join(&m.to))?;
    }
    for w in writes {
        write_atomic(&dir.join(w.name), w.text.as_bytes())?;
    }
    Ok(())
}

/// The item folder `src` copied into the hidden folder `stage`, and the links not copied. With
/// `moving`, checked (the original is removed next).
pub(crate) fn copy_to_stage(src: &Path, stage: Hidden, moving: bool) -> Result<(Hidden, Vec<String>)> {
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
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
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
pub(crate) fn put_in_place(held: &Projects, stage: &Hidden, fin: &Path, src: &Path) -> Result<()> {
    held.must_cover(fin);
    let key = |dir: &Path| dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    let (old, new) = (key(src), key(fin));
    if !key::same(&old, &new) {
        // A file that doesn't read is to be put right in the original: the copy goes.
        let there = |p: PathBuf| p.strip_prefix(&**stage).map(|rest| src.join(rest)).unwrap_or(p);
        rekey_in(stage, &old, &new).map_err(|e| Error { path: e.path.clone().map(there), ..e })?;
    }
    if fin.exists() {
        return Err(taken(fin));
    }
    into_place(stage, fin)
}

/// The `original` removed, its copy being at `fin`: out of sight first, in one step, as half of
/// it would still be an item, with the key of the whole one.
pub(crate) fn remove_original(held: &Projects, original: &ItemFolder, fin: &Path) -> Result<()> {
    let src = original.dir();
    held.must_cover(src);
    let name = src.file_name().map_or_default(|n| n.to_string_lossy());
    let hidden = hidden::moving(src.parent().unwrap_or(src), &name);
    std::fs::rename(src, &hidden).map_err(|e| Error::new(ErrorKind::Io, format!("copied to {}, but the original couldn't be removed ({e}); the item is in both places now", fin.display())).at(src))?;
    // The item has moved, whatever stays of this: `lib check` shows it.
    std::fs::remove_dir_all(&hidden).unwrap_or_default();
    Ok(())
}

/// Move the item folder `src` (key `old`) to `fin` by renaming it, the files named after the key
/// following; the link in `there`, if any, makes room for it. Under a hidden name in the target
/// folder first, so that another file system is found out before anything changes. It is back where
/// it was after an error.
pub(crate) fn rename_to(held: &Projects, src: &Path, fin: &Path, old: &str, there: Option<&Path>) -> Result<Renamed> {
    let new = fin.file_name().map_or_default(|n| n.to_string_lossy());
    let parent = fin.parent().unwrap_or(fin);
    // An annotation or a field being written is waited for, and the next one finds it moved.
    let item = guard::item(src)?;
    let changes = if key::same(old, &new) { Rewrites::default() } else { rename::rewrites(src, old, &new)? };
    std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    let stage = hidden::moving(parent, &new);
    if let Renamed::OtherDisk = rename_or(src, &stage).map_err(|e| Error::io(src, e))? {
        return Ok(Renamed::OtherDisk);
    }
    let item = item.moved(&stage);
    let placed = link::in_place_of(held, there, || rename::rename_item(held, &item, fin, &changes));
    placed.map(|()| Renamed::Done).map_err(|e| match std::fs::rename(&stage, src) {
        Ok(()) => e,
        Err(back) => e.also(format!("and it couldn't be put back: it is at {} ({back})", stage.display())),
    })
}

/// Move the item folder `from` to `to`, keeping its key: a rename, or across file systems a
/// checked copy, then the original removed. The link in `there`, if any, makes room for it.
pub(crate) fn move_item(held: &Projects, from: &Path, to: &Path, there: Option<&Path>) -> Result<()> {
    let k = to.file_name().map_or_default(|n| n.to_string_lossy());
    match rename_to(held, from, to, &k, there)? {
        Renamed::Done => Ok(()),
        Renamed::OtherDisk => {
            let original = guard::item(from)?;
            let beside = to.parent().unwrap_or(to);
            let (copy, _) = copy_to_stage(from, hidden::folder(beside, beside)?, true)?;
            link::in_place_of(held, there, || put_in_place(held, &copy, to, from))?;
            remove_original(held, &original, to)
        }
    }
}
