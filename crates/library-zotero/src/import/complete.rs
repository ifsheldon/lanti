//! Adding what an earlier import missed to an item it made. Everything is copied beside the
//! item's files first; then, with the item held, moved in. Nothing there is replaced: a name that
//! is another file's by now stays that file's.

use super::fill::Run;
use super::{Outcome, Status};
use crate::marks;
use crate::plan::MoreJob;
use lanti_library::fsio::read_opt;
use lanti_library::ingest::refuse_symlinks;
use lanti_library::item::{self, ASSETS_DIR, BIB_FILE};
use lanti_library::{Error, Result, annotate, guard, lock};
use reader_core::Document;
use std::mem::DropGuard;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A hidden folder in `dir`, taken away again when this is dropped.
fn hidden(dir: &Path) -> Result<DropGuard<PathBuf, fn(PathBuf)>> {
    static N: AtomicU64 = AtomicU64::new(0);
    let path = dir.join(format!(".completing-{}-{}.tmp", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    #[expect(clippy::create_dir, reason = "one folder, made fresh, in one that must be there")]
    std::fs::create_dir(&path).map_err(|e| Error::io(&path, e))?;
    // Left behind, it is hidden: no listing shows it.
    Ok(DropGuard::new(path, |p| std::fs::remove_dir_all(p).unwrap_or_default()))
}

fn is_there(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// Move `rel` from the folder `from` into the folder `to`, and count it; false when something has
/// the name.
fn move_in(from: &Path, to: &Path, rel: &str, out: &mut Outcome) -> Result<bool> {
    refuse_symlinks(to, rel)?;
    let dest = to.join(rel);
    if is_there(&dest) {
        return Ok(false);
    }
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p).map_err(|e| Error::io(p, e))?;
    }
    std::fs::rename(from.join(rel), &dest).map_err(|e| Error::io(&dest, e))?;
    out.files += 1;
    out.bytes += std::fs::metadata(&dest).map_or(0, |m| m.len());
    Ok(true)
}

/// `name` in `dir`, or with a number when that is taken since the plan was made.
fn free(dir: &Path, name: &str) -> String {
    let (stem, ext) = crate::names::split(name);
    let numbered = (2..).map(|n| format!("{stem} {n}.{ext}"));
    std::iter::once(name.to_string()).chain(numbered).find(|n| !is_there(&dir.join(n))).unwrap_or_else(|| name.to_string())
}

pub(super) fn complete(run: &Run, job: &MoreJob, out: &mut Outcome) -> Result<()> {
    let dir = &job.dir;
    let stage = hidden(dir)?;
    let mut came = run.files(&stage, &job.files, out)?;
    // Counted as they go in: one can be there already.
    (out.files, out.bytes) = (0, 0);

    let _held = guard::item(dir)?;
    // Read under the lock: the plan's view of it may be minutes old.
    let mut meta = item::read_metadata(dir)?;
    if meta.zotero() != Some(job.link.as_str()) {
        return Err(Error::new("no_such_item", "the item was moved or deleted meanwhile: importing again looks for it anew").at(dir));
    }
    let mut left = meta.zotero_left().unwrap_or_default();
    let mut lock = item::read_lock(dir)?;
    let was = lock.to_string();
    let mut track = meta.track();
    for c in &mut came {
        let name = &c.job.name;
        if let Some(h) = &c.hash
            && !move_in(&stage, dir, name, out)?
            && lock::hash_file(&dir.join(name)).ok().as_ref() != Some(h)
        {
            // Put there by the person since, who has the file they want.
            (c.hash, c.short) = (None, false);
        }
        if c.hash.is_some() {
            for rel in &c.job.rest {
                let rel = format!("{}/{}", c.job.rest_dir, rel.to_string_lossy().replace('\\', "/"));
                // One that didn't copy is said already.
                if is_there(&stage.join(&rel)) {
                    move_in(&stage, dir, &rel, out)?;
                }
            }
        }
        if let Some(mut e) = c.listed() {
            // What is listed of it stays, but for what is known now.
            let listed = lock.get(name);
            e.hash = e.hash.or_else(|| listed.as_ref()?.hash.clone());
            e.url = listed.and_then(|l| l.url).or(e.url);
            lock.upsert(&e);
        }
        track.extend(c.tracked().filter(|t| !track.contains(t)));
        if c.short { c.leave(&mut left) } else { drop(left.remove(&c.of.object.key)) }
    }
    for name in &job.replaced {
        lock.remove(name);
        track.retain(|t| name.strip_prefix(ASSETS_DIR).and_then(|n| n.strip_prefix('/')) != Some(t.as_str()));
    }

    let mut file = annotate::read(dir)?;
    let before = file.to_string();
    for c in &came {
        let path = c.hash.as_ref().map(|_| dir.join(&c.job.name));
        if c.job.marks {
            run.marks(&mut file, c.job, path.as_deref(), out);
        } else if let Some(doc) = path.filter(|_| c.job.has_places()).and_then(|p| Document::open(p).ok()) {
            marks::anchor(&mut file, &c.job.name, &doc);
        }
    }
    let assets = dir.join(ASSETS_DIR);
    for t in &job.texts {
        run.text(&assets, &free(&assets, &t.name), t, out)?;
    }
    for n in &job.notes {
        left.extend(run.note(&assets, &free(&assets, &n.name), n, "", &mut out.problems)?);
        out.notes += 1;
    }
    if file.to_string() != before {
        item::write_annotations(dir, &file)?;
    }
    if lock.to_string() != was {
        item::write_lock(dir, &lock)?;
    }
    let mut filled = false;
    if let Some((there, made)) = &job.entry
        && read_opt(&dir.join(BIB_FILE))?.is_some_and(|t| t == there.to_canonical())
    {
        item::write_bib(dir, made)?;
        filled = true;
    }
    // Last: stopped before it, the next import does this again and finds the files there.
    if track != meta.track() {
        meta.set_track(&track);
    }
    meta.set_zotero_left(&left);
    item::write_metadata(dir, &meta)?;
    out.pages = Run::pages(&came, &meta.added().unwrap_or_default());
    out.status = if filled || out.files + out.notes + out.annotations > 0 { Status::Completed } else { Status::Already };
    Ok(())
}
