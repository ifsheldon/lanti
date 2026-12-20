//! Reading and writing project files. Every write is atomic: the bytes go to a new file beside
//! the target, are synced, and the file is renamed over the target, so git, a sync service or
//! the app watching the folder sees the old file or the new one, never half of one.

use crate::{Error, Result};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// The file's text, `None` when it doesn't exist.
pub fn read_opt(path: &Path) -> Result<Option<String>> {
    match std::fs::read(path) {
        Ok(b) => String::from_utf8(b).map(Some).map_err(|e| Error::new("unparseable", format!("not UTF-8 text (from byte {})", e.utf8_error().valid_up_to())).at(path)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::io(path, e)),
    }
}

/// Write `bytes` to `path` atomically (a temporary file in the same directory, renamed over it).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // Hidden, so a scan running meanwhile never takes it for an item's file.
    let tmp = dir.join(format!(".{name}.{}-{}.tmp", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let result = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    result.map_err(|e| {
        // The write's own error is the one to report; a temporary file left behind is hidden
        // (a dot name) and skipped by every listing.
        if let Err(rm) = std::fs::remove_file(&tmp) {
            return Error::io(path, e).also(format!("and {} was left behind ({rm})", tmp.display()));
        }
        Error::io(path, e)
    })
}

/// Whether `name` is safe to join to a folder: relative, `/`-separated, no `..`, `.` or empty
/// parts, no backslash or drive. Names come from files others write (lock.toml, the
/// annotation file) and later commands write where they point.
pub fn is_safe_relative(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('/') && !name.contains('\\') && !name.contains(':') && name.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
}
