//! Reading and writing project files. Every write is atomic: the bytes go to a new file beside
//! the target, are synced, and the file is renamed over the target, so git, a sync service or
//! the app watching the folder sees the old file or the new one, never half of one.

use crate::{Error, Result};
use std::fs::{File, Metadata, Permissions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The file's text, `None` when it doesn't exist.
pub fn read_opt(path: &Path) -> Result<Option<String>> {
    Ok(read_with_time(path)?.map(|(text, _)| text))
}

/// The most a text file is read of: far more than any reference file or annotation file comes to,
/// and what a machine still holds.
const MAX_TEXT: u64 = 256 << 20;

/// The file at `path`, opened to be read, with what `fstat` says of it. Only a regular file: a
/// project can be someone else's, and in it a link to `/dev/zero` has no end.
pub(crate) fn open(path: &Path) -> std::io::Result<(File, Metadata)> {
    let f = File::open(path)?;
    let meta = f.metadata()?;
    // Not `is_dir`: devices, pipes and sockets are what this is for.
    #[expect(clippy::filetype_is_file, reason = "whatever isn't a plain file is refused, links having been followed")]
    let plain = meta.file_type().is_file();
    if plain { Ok((f, meta)) } else { Err(std::io::Error::new(ErrorKind::InvalidInput, "isn't a regular file")) }
}

/// The file's text and when it last changed (Unix seconds), `None` when it doesn't exist. The
/// time is the open file's, from the one `fstat` `std::fs::read` makes for the size anyway: a
/// scan gets it for nothing.
pub(crate) fn read_with_time(path: &Path) -> Result<Option<(String, Option<i64>)>> {
    let read = || -> std::io::Result<(Vec<u8>, Option<i64>)> {
        let (f, meta) = open(path)?;
        let at = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).and_then(|d| i64::try_from(d.as_secs()).ok());
        let mut b = Vec::with_capacity(usize::try_from(meta.len().min(MAX_TEXT)).unwrap_or(0));
        // One past the most, to see that there is more.
        if f.take(MAX_TEXT + 1).read_to_end(&mut b)? as u64 > MAX_TEXT {
            return Err(std::io::Error::new(ErrorKind::FileTooLarge, format!("is larger than {} MB", MAX_TEXT >> 20)));
        }
        Ok((b, at))
    };
    match read() {
        Ok((b, at)) => String::from_utf8(b).map(|s| Some((s, at))).map_err(|e| Error::new("unparseable", format!("not UTF-8 text (from byte {})", e.utf8_error().valid_up_to())).at(path)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) if matches!(e.kind(), ErrorKind::InvalidInput | ErrorKind::FileTooLarge) => Err(Error::new("unparseable", e.to_string()).at(path)),
        Err(e) => Err(Error::io(path, e)),
    }
}

/// Write one of a project's files atomically (a temporary file in the same directory, renamed over
/// it). Who may read and write it stays; a read-only file is an error, as for any other program.
///
/// A symbolic link is written through, to a file of the same name only (a `ref.bib` two projects
/// share): a project can be someone else's, and its `metadata.toml` leading to a configuration
/// file of the person's, TOML too, would put a tag in there.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    write(path, bytes, false)
}

/// Write a file of the person's own (one they named, the project list), as [`write_atomic`] does
/// but through a link to whatever file it leads to, and into a file with other names (hard links)
/// itself: one renamed over this name would leave them the old text.
pub fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    match std::fs::metadata(path) {
        Ok(m) if has_other_names(&m) => write_in_place(&target(path, true)?.0, bytes),
        _ => write(path, bytes, true),
    }
}

/// Where a link leads whose file isn't there (yet): it is made there, not in the link's place.
fn led_to(path: &Path) -> PathBuf {
    let mut at = path.to_path_buf();
    // As many as a system follows.
    for _ in 0..40 {
        let Ok(to) = std::fs::read_link(&at) else { break };
        // An absolute one replaces the folder.
        at = at.with_file_name("").join(to);
    }
    at
}

#[cfg(unix)]
fn has_other_names(m: &Metadata) -> bool {
    std::os::unix::fs::MetadataExt::nlink(m) > 1
}

/// The standard library doesn't say, on Windows.
#[cfg(not(unix))]
fn has_other_names(_: &Metadata) -> bool {
    false
}

/// Write over the file itself. What it had is beside it until the new text is on disk, so a stop
/// halfway loses nothing.
fn write_in_place(path: &Path, bytes: &[u8]) -> Result<()> {
    let name = path.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    let kept = path.with_file_name(format!(".{name}.{}.before", std::process::id()));
    // A copy is readable by whom the file is.
    std::fs::copy(path, &kept).and_then(|_| sync(&kept)).map_err(|e| Error::io(path, e))?;
    let written = std::fs::OpenOptions::new().write(true).truncate(true).open(path).and_then(|mut f| {
        f.write_all(bytes)?;
        f.sync_all()
    });
    written.map_err(|e| Error::io(path, e).also(format!("what it had is in {}", kept.display())))?;
    std::fs::remove_file(&kept).map_err(|e| Error::io(&kept, e))
}

/// The file to write for `path`, links followed, and its permissions when it is there.
fn target(path: &Path, any_link: bool) -> Result<(PathBuf, Option<Permissions>)> {
    // Not there, or not to be looked at: making the temporary file says what is wrong. The same
    // goes for a link that leads nowhere, which is replaced.
    let Ok(mut meta) = std::fs::symlink_metadata(path) else { return Ok((path.to_path_buf(), None)) };
    let mut real = path.to_path_buf();
    if meta.is_symlink() {
        let (Ok(led), Ok(there)) = (std::fs::canonicalize(path), std::fs::metadata(path)) else {
            return Ok((if any_link { led_to(path) } else { real }, None));
        };
        if !any_link && led.file_name() != path.file_name() {
            return Err(Error::new("io", format!("is a link to a file of another name ({}), and isn't written through", led.display())).at(path));
        }
        (real, meta) = (led, there);
    }
    if meta.permissions().readonly() {
        return Err(Error::new("io", "the file is read-only").at(path));
    }
    Ok((real, Some(meta.permissions())))
}

fn write(path: &Path, bytes: &[u8], any_link: bool) -> Result<()> {
    static N: AtomicU64 = AtomicU64::new(0);
    let (real, permissions) = target(path, any_link)?;
    let dir = real.parent().filter(|p| !p.is_empty()).unwrap_or_else(|| Path::new("."));
    let name = real.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    // Hidden, so a scan running meanwhile never takes it for an item's file.
    let tmp = dir.join(format!(".{name}.{}-{}.tmp", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let result = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        // Before the bytes: a file only its owner may read is never there for others.
        if let Some(p) = permissions {
            f.set_permissions(p)?;
        }
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, &real)
    })();
    result.map_err(|e| {
        // The write's own error is the one to report; a temporary file left behind is hidden
        // (a dot name) and skipped by every listing.
        match std::fs::remove_file(&tmp) {
            Err(rm) if rm.kind() != ErrorKind::NotFound => Error::io(path, e).also(format!("and {} was left behind ({rm})", tmp.display())),
            _ => Error::io(path, e),
        }
    })
}

/// How many files are written at once. A write is a wait for the disk to say it has it, not work
/// for a core, so more of them than there are cores: 3,000 small files took 10 s one after
/// another and 1.2 s sixteen at a time (NVMe).
const AT_ONCE: usize = 16;

/// `f` over `items`, up to [`AT_ONCE`] at a time, results in order: for work that waits for the
/// disk (each writes and syncs files of its own). For work that computes, `scan::par_map`.
pub fn at_once<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    crate::scan::spread(items, AT_ONCE.min(items.len()), 1, f)
}

/// Write each of `files` (a path and its bytes) as [`write_atomic`] does, several at a time. All
/// are tried; the error is the first in their order. Each file is whole or as it was, but the
/// files together aren't: what must appear as one goes into a folder of its own that is renamed
/// into place after.
pub fn write_all<P: AsRef<Path> + Sync, B: AsRef<[u8]> + Sync>(files: &[(P, B)]) -> Result<()> {
    at_once(files, |(path, bytes)| write_atomic(path.as_ref(), bytes.as_ref())).into_iter().collect()
}

/// Sync a file that is already written to disk.
#[cfg(not(windows))]
pub fn sync(path: &Path) -> std::io::Result<()> {
    File::open(path)?.sync_all()
}

/// Windows syncs only through a handle that may write ("Access is denied" otherwise), and a copy
/// of a read-only file is read-only: that is lifted for the moment.
#[cfg(windows)]
pub fn sync(path: &Path) -> std::io::Result<()> {
    let sync = || std::fs::OpenOptions::new().write(true).open(path)?.sync_all();
    let was = std::fs::metadata(path)?.permissions();
    if !was.readonly() {
        return sync();
    }
    let mut writable = was.clone();
    #[expect(clippy::permissions_set_readonly_false, reason = "the attribute, on Windows: it opens the file to nobody else")]
    writable.set_readonly(false);
    std::fs::set_permissions(path, writable)?;
    let synced = sync();
    std::fs::set_permissions(path, was)?;
    synced
}

/// Whether `name` is safe to join to a folder: relative, `/`-separated, no `..`, `.` or empty
/// parts, no backslash or drive. Names come from files others write (lock.toml, the
/// annotation file) and later commands write where they point.
pub fn is_safe_relative(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('/') && !name.contains('\\') && !name.contains(':') && name.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
}
