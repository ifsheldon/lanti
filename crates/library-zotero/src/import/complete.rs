//! Adding what an earlier import couldn't bring to an item it made. Everything is copied to a
//! hidden folder first; then, with the item held, moved in. Nothing there is replaced: a name that
//! is another file's by now stays that file's.

use super::fill::Run;
use super::{Outcome, Status};
use crate::marks::{self, Open};
use crate::plan::MoreJob;
use lanti_library::guard::{self, ItemFolder};
use lanti_library::hidden;
use lanti_library::tree::{into_place, refuse_symlinks};
use lanti_library::item::{self, ASSETS_DIR};
use lanti_library::{Error, ErrorKind, Result, annotate, lock};
use std::path::Path;

fn is_there(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// Move `rel` from the folder `from` into the item that is held, and count it; false when something
/// has the name.
fn move_in(item: &ItemFolder, from: &Path, rel: &str, out: &mut Outcome) -> Result<bool> {
    let to = item.dir();
    refuse_symlinks(to, rel)?;
    let dest = to.join(rel);
    if is_there(&dest) {
        return Ok(false);
    }
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p).map_err(|e| Error::io(p, e))?;
    }
    into_place(&from.join(rel), &dest)?;
    out.files += 1;
    out.bytes += std::fs::metadata(&dest).map_or(0, |m| m.len());
    Ok(true)
}

pub(super) fn complete(run: &Run, job: &MoreJob, out: &mut Outcome) -> Result<()> {
    let dir = &job.dir;
    let stage = hidden::folder(&run.waits(dir), dir)?;
    let mut came = run.files(&stage, &job.files, out)?;
    // Counted as they go in: one can be there already.
    (out.files, out.bytes) = (0, 0);

    let held = guard::item(dir)?;
    // Read under the lock: the plan's view of it may be minutes old.
    let mut meta = item::read_metadata(dir)?;
    if !meta.zotero().contains(&job.link.as_str()) {
        return Err(Error::new(ErrorKind::NoSuchItem, "the item was moved or deleted meanwhile: importing again looks for it anew").at(dir));
    }
    let mut left = meta.zotero_left();
    // Another import may have brought one since.
    came.retain(|c| c.hash.is_some() && left.contains_key(&c.job.key));
    let mut lock = item::read_lock(dir)?;
    let mut track = meta.track();
    for c in &came {
        if let Some(old) = left.get(&c.job.key).filter(|n| !c.job.main && **n != c.job.name) {
            // A page that has a folder now: it isn't what was listed.
            if lock.remove(old) {
                item::write_lock(dir, &lock)?;
            }
            track.retain(|t| old.strip_prefix(ASSETS_DIR).and_then(|n| n.strip_prefix('/')) != Some(t.as_str()));
            meta.set_track(&track);
        }
        left.extend(c.job.places());
    }
    if !came.is_empty() {
        // Before any is moved in: stopped on the way, the next import gives each the same place.
        meta.set_zotero_left(&left);
        item::write_metadata(dir, &meta)?;
    }
    let was = lock.to_string();
    for c in &mut came {
        let name = &c.job.name;
        // The item has it, byte for byte: it was merged with one that did.
        let had = c.job.places().count() == 1 && lock.entries().iter().any(|e| e.name != *name && e.hash == c.hash && dir.join(&e.name).is_file());
        if had {
            c.hash = None;
            c.left.clear();
        } else if !move_in(&held, &stage, name, out)? && lock::hash_file(&dir.join(name)).ok() != c.hash {
            // Put there by the person since, who has the file they want.
            c.hash = None;
            c.left.clear();
        } else {
            for (_, rel) in c.job.places().skip(1).filter(|(key, _)| !c.left.contains_key(key)) {
                move_in(&held, &stage, &rel, out)?;
            }
            if let Some(mut e) = c.listed() {
                e.url = lock.get(name).and_then(|l| l.url).or(e.url);
                lock.upsert(&e);
            }
            track.extend(c.tracked().filter(|t| !track.contains(t)));
        }
        for (key, _) in c.job.places().filter(|(key, _)| !c.left.contains_key(key)) {
            left.remove(&key);
        }
    }
    for (key, _) in &job.settled {
        left.remove(key);
    }

    let mut file = annotate::read(dir)?;
    let before = file.to_string();
    let added = meta.added().unwrap_or_default();
    for (_, name) in &job.settled {
        marks::anchor_given(&mut file, dir, name);
    }
    for c in &came {
        let on = c.hash.as_ref().filter(|_| c.job.has_places()).and_then(|_| Open::at(&dir.join(&c.job.name)));
        if let Some(on) = &on {
            on.anchor(&mut file, &c.job.name);
        }
        out.pages.extend(c.read_at(on.as_ref(), &added));
    }
    if file.to_string() != before {
        item::write_annotations(dir, &file)?;
    }
    if lock.to_string() != was {
        item::write_lock(dir, &lock)?;
    }
    // Last: stopped before it, the next import does this again and finds the files there.
    if track != meta.track() {
        meta.set_track(&track);
    }
    meta.set_zotero_left(&left);
    item::write_metadata(dir, &meta)?;
    if out.files == 0 {
        out.status = Status::Already;
    }
    Ok(())
}
