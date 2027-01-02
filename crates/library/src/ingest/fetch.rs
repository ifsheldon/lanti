//! `fetch`: the files `lock.toml` lists that aren't on disk, downloaded from their URL and
//! checked against their hash (spec 4.6): how a project shared without its PDFs gets them back.
//! A file whose bytes don't match is not kept. The URLs come from files other people write, so
//! only `https://` is followed, and nothing on this computer or its network.

use super::Ingest;
use super::staged::{home, put_listed};
use super::version::pinned;
use crate::hidden;
use crate::lock::{self, LockEntry};
use crate::net::{Address, DownloadOptions};
use crate::{Error, ErrorKind, FileKind, Item, Result, annotate, item, tree};
use std::path::PathBuf;

/// The largest tracked asset fetched (a talk's video); an attachment is capped at
/// [`super::MAX_PAPER_BYTES`] as when it was downloaded at ingest.
const MAX_FETCH_BYTES: u64 = 2 << 30;

/// A file `lock.toml` lists that isn't on disk.
#[derive(Clone, Copy, Debug)]
pub struct Missing<'a> {
    pub item: &'a Item,
    pub entry: &'a LockEntry,
}

impl Missing<'_> {
    pub fn path(&self) -> PathBuf {
        self.item.dir.join(&self.entry.name)
    }
}

/// The missing files of these items, in their order then by name.
pub fn missing<'a>(items: impl IntoIterator<Item = &'a Item>) -> Vec<Missing<'a>> {
    items.into_iter().flat_map(|item| item.lock.iter().map(move |entry| Missing { item, entry })).filter(|m| !m.path().exists()).collect()
}

/// What fetching one file did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetched {
    /// Where it is: in the item's folder as it is now, which may have moved meanwhile.
    pub path: PathBuf,
    pub bytes: u64,
    /// `blake3:…` of what was written.
    pub hash: String,
    /// The lock had no hash for it: this one was written there.
    pub hash_recorded: bool,
}

impl Ingest<'_> {
    /// Download one missing file, check it, and put it in place whole. `HashMismatch` when the
    /// bytes aren't the locked ones, `NotAPdf` when nothing says what they should be and a PDF or a
    /// book is wanted; `NoUrl` when the lock says nowhere to get it; `NoSuchItem` when the item was
    /// renamed or removed meanwhile (one moved to another collection is followed).
    pub fn fetch(&mut self, m: &Missing<'_>) -> Result<Fetched> {
        let (name, target) = (&m.entry.name, m.path());
        let url = m.entry.url.as_deref().ok_or_else(|| Error::new(ErrorKind::NoUrl, format!("lock.toml gives no URL for {name}")).at(&target))?;
        if !url.to_ascii_lowercase().starts_with("https://") {
            return Err(Error::new(ErrorKind::InvalidArgument, format!("{url}: only https URLs are fetched")).at(&target));
        }
        // The lock and the folders come from other people: `assets -> /elsewhere` would take the
        // folders made and the file out of the project.
        tree::refuse_symlinks(&m.item.dir, name)?;
        let wait = hidden::folder(&home(&self.lib.project, &m.item.dir).refs, &m.item.dir)?;
        let tmp = wait.join("fetch");
        let got = self.services.downloader.download(url, &DownloadOptions { max_bytes: if m.entry.is_asset() { MAX_FETCH_BYTES } else { super::MAX_PAPER_BYTES }, from: Address::Listed }, &tmp).map_err(|e| Error::from(e).at(&target))?;
        let hash = lock::hash_text(&got.hash);
        // As the item is now, and where: the download took its time.
        let held = self.hold(m.item)?;
        let dir = held.item.dir();
        let target = dir.join(name);
        let mut l = item::read_lock(dir)?;
        let mut hash_recorded = false;
        match l.get(name).as_ref().unwrap_or(m.entry).hash.as_ref() {
            Some(want) if *want != hash => {
                return Err(Error::new(ErrorKind::HashMismatch, format!("{url} gave other bytes than lock.toml lists for {name} ({hash}, not {want})")).at(&target));
            }
            Some(_) => {}
            // The first fetch of a file ingest couldn't download: from now on these bytes are it.
            // A page to sign in at, taken for the paper, would have the paper refused for ever.
            None if let Some(kind) = FileKind::of_name(name) && FileKind::of_file(&tmp)? != Some(kind) => {
                return Err(Error::new(ErrorKind::NotAPdf, format!("{url} didn't give {}", match kind {
                    FileKind::Pdf => "a PDF",
                    FileKind::Epub => "an EPUB",
                })).at(&target));
            }
            None => {
                // An arXiv address without a version gives other bytes once there is a newer one.
                let url = pinned(self.services.reader, url.to_string(), &tmp, got.file_name.as_deref());
                l.upsert(&LockEntry { hash: Some(hash.clone()), url: Some(url), ..m.entry.clone() });
                hash_recorded = true;
            }
        }
        if target.exists() {
            return Err(Error::new(ErrorKind::KeyExists, format!("{} appeared meanwhile", target.display())).at(&target));
        }
        let parent = target.parent().unwrap_or(dir);
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        tree::refuse_symlinks(dir, name)?;
        if !matches!((parent.canonicalize(), dir.canonicalize()), (Ok(p), Ok(d)) if p.starts_with(&d)) {
            return Err(Error::new(ErrorKind::InvalidArgument, format!("{name} isn't inside its item's folder (a symlink?)")).at(&target));
        }
        if hash_recorded { put_listed(&held.item, &tmp, name, &l) } else { tree::into_place(&tmp, &target) }?;
        let (dir, pos) = (dir.to_path_buf(), held.pos);
        // Finding them takes the item for itself.
        drop(held);
        if item::read_annotations(&dir).is_ok_and(|f| f.is_some_and(|f| annotate::wait_for(&f, name))) {
            // One that isn't found keeps what is needed to look for it again; the file is there.
            let _not_found = self.services.reader.place_in_book(&dir, name);
        }
        self.read_again(pos);
        Ok(Fetched { path: target, bytes: got.bytes, hash, hash_recorded })
    }
}
