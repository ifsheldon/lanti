//! `fetch`: the files `lock.toml` lists that aren't on disk, downloaded from their URL and
//! checked against their hash (spec 4.6): how a project shared without its PDFs gets them back.
//! A file whose bytes don't match is not kept. The URLs come from files other people write, so
//! only `https://` is followed.

use crate::item::LOCK_FILE;
use crate::lock::{self, LockEntry};
use crate::net::{DownloadOptions, Downloader};
use crate::scan::Library;
use crate::{Error, Result, item};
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

/// The missing files of these items (all the project's own when `keys` is empty: another
/// project's, here by a link, only when named), by key then name.
pub fn missing(lib: &Library, keys: &[String]) -> Result<Vec<Missing>> {
    for k in keys {
        if lib.get(k).is_none() {
            return Err(Error::new("no_such_item", format!("no item {k} in the project")));
        }
    }
    let mut out = Vec::new();
    for i in lib.items.iter().filter(|i| (keys.is_empty() && !i.outside) || keys.iter().any(|k| crate::key::same(k, &i.key))) {
        for e in &i.lock {
            if !i.dir.join(&e.name).exists() {
                out.push(Missing { key: i.key.clone(), dir: i.dir.clone(), entry: e.clone() });
            }
        }
    }
    Ok(out)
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

/// Download one missing file, check it, and write it in place atomically (a hidden temporary
/// file beside it, renamed). `hash_mismatch` when the bytes aren't the locked ones; `no_url`
/// when the lock says nowhere to get it.
pub fn fetch(m: &Missing, d: &dyn Downloader) -> Result<Fetched> {
    let target = m.path();
    let url = m.entry.url.as_deref().ok_or_else(|| Error::new("no_url", format!("lock.toml gives no URL for {}", m.entry.name)).at(&target))?;
    if !url.to_ascii_lowercase().starts_with("https://") {
        return Err(Error::new("invalid_argument", format!("{url}: only https URLs are fetched")).at(&target));
    }
    // The lock and the folders come from other people: `assets -> /elsewhere` would take the
    // folders made, the temporary file and the rename out of the project.
    super::refuse_symlinks(&m.dir, &m.entry.name)?;
    let parent = target.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
    std::fs::create_dir_all(&parent).map_err(|e| Error::io(&parent, e))?;
    super::refuse_symlinks(&m.dir, &m.entry.name)?;
    let inside = match (parent.canonicalize(), m.dir.canonicalize()) {
        (Ok(p), Ok(d)) => p.starts_with(d),
        _ => false,
    };
    if !inside {
        return Err(Error::new("invalid_argument", format!("{} isn't inside its item's folder (a symlink?)", m.entry.name)).at(&target));
    }
    let tmp = parent.join(format!(".fetch-{}-{}.tmp", std::process::id(), m.entry.name.replace('/', "_")));
    super::reserve(&tmp).map_err(|e| Error::io(&tmp, e))?;
    let result = (|| {
        let got = d.download(url, &DownloadOptions { max_bytes: if m.entry.is_asset() { MAX_FETCH_BYTES } else { super::MAX_PDF_BYTES }, https_only: true }, &tmp).map_err(|e| Error::new(e.kind.code(), e.message).at(&target))?;
        let hash = got.hash;
        if let Some(want) = &m.entry.hash
            && *want != hash
        {
            return Err(Error::new("hash_mismatch", format!("{url} gave other bytes than lock.toml lists for {} ({hash}, not {want})", m.entry.name)).at(&target));
        }
        if target.exists() {
            return Err(Error::new("key_exists", format!("{} appeared meanwhile", target.display())).at(&target));
        }
        std::fs::rename(&tmp, &target).map_err(|e| Error::io(&target, e))?;
        Ok((got.bytes, hash))
    })();
    let (bytes, hash) = result.map_err(|e| match std::fs::remove_file(&tmp) {
        // Gone, or never made: the download's own error is the one to report.
        Ok(()) => e,
        Err(rm) if rm.kind() == std::io::ErrorKind::NotFound => e,
        Err(rm) => e.also(format!("and {} was left behind ({rm})", tmp.display())),
    })?;
    let mut hash_recorded = false;
    if m.entry.hash.is_none() {
        // The first fetch of a file ingest couldn't download: from now on these bytes are it.
        let path = m.dir.join(LOCK_FILE);
        let text = crate::fsio::read_opt(&path)?.unwrap_or_default();
        let mut l = lock::Lock::parse(&text).map_err(|e| Error::new("unparseable", e).at(&path))?;
        l.upsert(&LockEntry { hash: Some(hash.clone()), ..m.entry.clone() });
        item::write_lock(&m.dir, &l)?;
        hash_recorded = true;
    }
    Ok(Fetched { bytes, hash, hash_recorded })
}
