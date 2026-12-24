//! `fetch`: the files `lock.toml` lists that aren't on disk, downloaded from their URL and
//! checked against their hash (spec 4.6): how a project shared without its PDFs gets them back.
//! A file whose bytes don't match is not kept. The URLs come from files other people write, so
//! only `https://` is followed.

use super::Services;
use super::staged::{home, remove_path, reserve, sweep, temp_in};
use super::version::{is_there, pinned};
use crate::lock::LockEntry;
use crate::net::DownloadOptions;
use crate::{Error, Item, Project, Result, guard, item};
use std::mem::DropGuard;
use std::path::{Path, PathBuf};

/// The largest tracked asset fetched (a talk's video); an attachment, a PDF, is capped at
/// [`super::MAX_PDF_BYTES`] as when it was downloaded at ingest.
pub const MAX_FETCH_BYTES: u64 = 2 << 30;

/// A file `lock.toml` lists that isn't on disk.
#[derive(Clone, Debug)]
pub struct Missing {
    pub key: String,
    pub dir: PathBuf,
    pub entry: LockEntry,
}

impl Missing {
    pub fn path(&self) -> PathBuf {
        self.dir.join(&self.entry.name)
    }
}

/// The missing files of these items, in their order then by name.
pub fn missing<'a>(items: impl IntoIterator<Item = &'a Item>) -> Vec<Missing> {
    let mut out = Vec::new();
    for i in items {
        for e in &i.lock {
            if !i.dir.join(&e.name).exists() {
                out.push(Missing { key: i.key.clone(), dir: i.dir.clone(), entry: e.clone() });
            }
        }
    }
    out
}

/// What fetching one file did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetched {
    pub bytes: u64,
    /// `blake3:…` of what was written.
    pub hash: String,
    /// The lock had no hash for it: this one was written there.
    pub hash_recorded: bool,
}

/// Download one missing file, check it, and put it in place whole. `hash_mismatch` when the bytes
/// aren't the locked ones, `not_a_pdf` when nothing says what they should be and a PDF is wanted;
/// `no_url` when the lock says nowhere to get it; `no_such_item` when the item isn't where it was
/// any more.
pub fn fetch(project: &Project, m: &Missing, services: &Services<'_>) -> Result<Fetched> {
    let target = m.path();
    let url = m.entry.url.as_deref().ok_or_else(|| Error::new("no_url", format!("lock.toml gives no URL for {}", m.entry.name)).at(&target))?;
    if !url.to_ascii_lowercase().starts_with("https://") {
        return Err(Error::new("invalid_argument", format!("{url}: only https URLs are fetched")).at(&target));
    }
    // The lock and the folders come from other people: `assets -> /elsewhere` would take the
    // folders made and the file out of the project.
    super::refuse_symlinks(&m.dir, &m.entry.name)?;
    let wait = home(project, &m.dir).refs;
    sweep(&wait);
    let tmp: DropGuard<PathBuf, fn(PathBuf)> = DropGuard::new(temp_in(&wait, "fetch"), remove_path);
    reserve(&tmp).map_err(|e| Error::io(&*tmp, e))?;
    let got = services.downloader.download(url, &DownloadOptions { max_bytes: if m.entry.is_asset() { MAX_FETCH_BYTES } else { super::MAX_PDF_BYTES }, https_only: true }, &tmp).map_err(|e| Error::new(e.kind.code(), e.message).at(&target))?;
    let hash = got.hash;
    // As the item is now: the download took its time.
    let _item = guard::item(&m.dir)?;
    if !is_there(&m.dir) {
        return Err(Error::new("no_such_item", format!("{} was moved, renamed or removed meanwhile", m.key)).at(&m.dir));
    }
    let mut l = item::read_lock(&m.dir)?;
    let mut hash_recorded = false;
    match l.get(&m.entry.name).as_ref().unwrap_or(&m.entry).hash.as_ref() {
        Some(want) if *want != hash => {
            return Err(Error::new("hash_mismatch", format!("{url} gave other bytes than lock.toml lists for {} ({hash}, not {want})", m.entry.name)).at(&target));
        }
        Some(_) => {}
        // The first fetch of a file ingest couldn't download: from now on these bytes are it.
        // A page to sign in at, taken for the paper, would have the paper refused for ever.
        None if Path::new(&m.entry.name).extension().is_some_and(|e| e.eq_ignore_ascii_case(super::PDF)) && !super::looks_like_pdf(&tmp) => {
            return Err(Error::new("not_a_pdf", format!("{url} didn't give a PDF")).at(&target));
        }
        None => {
            // An arXiv address without a version gives other bytes once there is a newer one.
            let url = pinned(services.pdf, url.to_string(), &tmp, got.file_name.as_deref());
            l.upsert(&LockEntry { hash: Some(hash.clone()), url: Some(url), ..m.entry.clone() });
            hash_recorded = true;
        }
    }
    if target.exists() {
        return Err(Error::new("key_exists", format!("{} appeared meanwhile", target.display())).at(&target));
    }
    let parent = target.parent().unwrap_or(&m.dir);
    std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    super::refuse_symlinks(&m.dir, &m.entry.name)?;
    if !matches!((parent.canonicalize(), m.dir.canonicalize()), (Ok(p), Ok(d)) if p.starts_with(&d)) {
        return Err(Error::new("invalid_argument", format!("{} isn't inside its item's folder (a symlink?)", m.entry.name)).at(&target));
    }
    std::fs::rename(&*tmp, &target).map_err(|e| Error::io(&target, e))?;
    if hash_recorded {
        item::write_lock(&m.dir, &l)?;
    }
    Ok(Fetched { bytes: got.bytes, hash, hash_recorded })
}
