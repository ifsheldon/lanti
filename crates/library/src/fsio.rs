//! Reading and writing project files. Every write is atomic: the bytes go to a new file beside
//! the target, are synced, and the file is renamed over the target, so git, a sync service or
//! the app watching the folder sees the old file or the new one, never half of one.

use crate::{Error, ErrorKind, Result};
use std::fs::{File, Metadata, Permissions};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// The file's text, `None` when it doesn't exist.
pub fn read_opt(path: &Path) -> Result<Option<String>> {
    Ok(read_with_time(path)?.map(|(text, _)| text))
}

/// A reference file's text, `None` when it doesn't exist: from outside the project, so in any
/// coding `ref_formats::decode` knows.
pub(crate) fn read_foreign(path: &Path) -> Result<Option<String>> {
    let Some((b, _)) = read_bytes(path)? else { return Ok(None) };
    ref_formats::decode(&b).map(|t| Some(t.into_owned())).ok_or_else(|| Error::new(ErrorKind::Unparseable, "it isn't UTF-8 text: save it as UTF-8 and add it again").at(path))
}

/// The most a text file is read of: far more than any reference file or annotation file comes to,
/// and what a machine still holds.
const MAX_TEXT: u64 = 256 << 20;

/// The file at `path`, opened to be read, with what `fstat` says of it. Only a regular file: a
/// project can be someone else's, and in it a link to `/dev/zero` has no end.
pub(crate) fn open(path: &Path) -> std::io::Result<(File, Metadata)> {
    let plain = |meta: Metadata| {
        // Not `is_dir`: devices, pipes and sockets are what this is for.
        #[expect(clippy::filetype_is_file, reason = "whatever isn't a plain file is refused, links having been followed")]
        let is = meta.file_type().is_file();
        is.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "isn't a regular file")).map(|()| meta)
    };
    // Before it is opened too: opening a pipe waits until someone writes to it.
    #[cfg(unix)]
    plain(std::fs::metadata(path)?)?;
    let f = File::open(path)?;
    let meta = plain(f.metadata()?)?;
    Ok((f, meta))
}

/// The file's text and when it last changed (Unix seconds), `None` when it doesn't exist.
pub(crate) fn read_with_time(path: &Path) -> Result<Option<(String, Option<i64>)>> {
    let Some((b, at)) = read_bytes(path)? else { return Ok(None) };
    String::from_utf8(b).map(|s| Some((s, at))).map_err(|e| Error::new(ErrorKind::Unparseable, format!("not UTF-8 text (from byte {})", e.utf8_error().valid_up_to())).at(path))
}

/// The file's bytes and when it last changed. The time is the open file's, from the one `fstat`
/// `std::fs::read` makes for the size anyway: a scan gets it for nothing.
fn read_bytes(path: &Path) -> Result<Option<(Vec<u8>, Option<i64>)>> {
    let read = || -> std::io::Result<(Vec<u8>, Option<i64>)> {
        let (f, meta) = open(path)?;
        let at = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).and_then(|d| i64::try_from(d.as_secs()).ok());
        let mut b = Vec::with_capacity(usize::try_from(meta.len().min(MAX_TEXT)).unwrap_or(0));
        // One past the most, to see that there is more.
        if f.take(MAX_TEXT + 1).read_to_end(&mut b)? as u64 > MAX_TEXT {
            return Err(io::Error::new(io::ErrorKind::FileTooLarge, format!("is larger than {} MB", MAX_TEXT >> 20)));
        }
        Ok((b, at))
    };
    match read() {
        Ok(read) => Ok(Some(read)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) if matches!(e.kind(), io::ErrorKind::InvalidInput | io::ErrorKind::FileTooLarge) => Err(Error::new(ErrorKind::Unparseable, e.to_string()).at(path)),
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
/// itself: one renamed over this name would leave them the old text. What isn't a file
/// (`/dev/null`, a pipe) is written to: there is nothing to put in its place.
pub fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    match std::fs::metadata(path) {
        Ok(m) if !m.is_file() && !m.is_dir() => std::fs::write(path, bytes).map_err(|e| Error::io(path, e)),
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
/// halfway loses nothing; when the new text doesn't go in whole (a full disk) it is put back.
fn write_in_place(path: &Path, bytes: &[u8]) -> Result<()> {
    // Opened first: a file that can't be written to is left alone, and nothing beside it.
    let mut f = std::fs::OpenOptions::new().write(true).open(path).map_err(|e| Error::io(path, e))?;
    let old = std::fs::read(path).map_err(|e| Error::io(path, e))?;
    let permissions = f.metadata().map_err(|e| Error::io(path, e))?.permissions();
    // Its bytes written out, not a clone: on a full disk this fails, before anything is lost, and
    // once it is there the old text fits where it was.
    let kept = beside(path, "before", Some(permissions), &old).map_err(|e| e.at(path))?;
    let mut put = |bytes: &[u8]| {
        f.set_len(0)?;
        f.rewind()?;
        f.write_all(bytes)?;
        sync_file(&f)
    };
    let written = put(bytes).map_err(|e| Error::io(path, e));
    if written.is_err()
        && let Err(back) = put(&old)
    {
        return written.map_err(|e| e.also(format!("it couldn't be put back as it was ({back}): what it had is in {}", kept.display())));
    }
    // One left behind is hidden, and no reason to call a file that was written not written.
    std::fs::remove_file(&kept).unwrap_or_default();
    written
}

/// A new file beside `path`, on disk with `bytes` in it: hidden, so a scan running meanwhile never
/// takes it for an item's, and under a name no other has, so it never takes the place of one a
/// stop left behind.
fn beside(path: &Path, ending: &str, permissions: Option<Permissions>, bytes: &[u8]) -> Result<PathBuf> {
    static N: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    let new = path.with_file_name(format!(".{name}.{}-{}.{ending}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    create(&new, permissions, bytes)?;
    Ok(new)
}

/// Write a new file, whole or not at all. An error where something has its name, if only a link that
/// leads nowhere: a project can be someone else's, and it would be made where that leads.
pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    create(path, None, bytes)
}

fn create(new: &Path, permissions: Option<Permissions>, bytes: &[u8]) -> Result<()> {
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(new).map_err(|e| Error::io(new, e))?;
    let written = (|| {
        // Before the bytes: a file only its owner may read is never there for others.
        if let Some(p) = permissions {
            f.set_permissions(p)?;
        }
        f.write_all(bytes)?;
        sync_file(&f)
    })();
    drop(f);
    written.map_err(|e| drop_beside(new, Error::io(new, e)))
}

/// `e`, which made `new` of no use, with the file gone; one left behind is hidden (a dot name) and
/// skipped by every listing.
fn drop_beside(new: &Path, e: Error) -> Error {
    match std::fs::remove_file(new) {
        Err(rm) if rm.kind() != io::ErrorKind::NotFound => e.also(format!("and {} was left behind ({rm})", new.display())),
        _ => e,
    }
}

/// The real path of the file at `path`, links followed. On Windows a file replaced by another
/// program after it was opened to be asked answers with where deleted ones wait
/// (`C:\$Extend\$Deleted\…`), or with an error though a file has the name: asked again, for the new
/// one is there by then. Eight commands changing one `.bib` met the first once in 400 changes, and
/// couldn't lock it. An error taken for an answer also makes an item's PDF look like any other.
pub fn real(path: &Path) -> std::io::Result<PathBuf> {
    let passing = |r: &std::io::Result<PathBuf>| {
        cfg!(windows)
            && match r {
                Ok(p) => p.components().any(|c| c.as_os_str() == "$Extend"),
                Err(_) => std::fs::symlink_metadata(path).is_ok(),
            }
    };
    let mut real = std::fs::canonicalize(path);
    for _ in 0..100 {
        if !passing(&real) {
            break;
        }
        real = std::fs::canonicalize(path);
    }
    real
}

/// The file to write for `path`, links followed, and its permissions when it is there.
fn target(path: &Path, any_link: bool) -> Result<(PathBuf, Option<Permissions>)> {
    // Not there, or not to be looked at: making the temporary file says what is wrong. The same
    // goes for a link that leads nowhere, which is replaced.
    let Ok(mut meta) = std::fs::symlink_metadata(path) else { return Ok((path.to_path_buf(), None)) };
    let mut to = path.to_path_buf();
    if meta.is_symlink() {
        let (Ok(led), Ok(there)) = (real(path), std::fs::metadata(path)) else {
            return Ok((if any_link { led_to(path) } else { to }, None));
        };
        if !any_link && led.file_name() != path.file_name() {
            return Err(Error::new(ErrorKind::Io, format!("is a link to a file of another name ({}), and isn't written through", led.display())).at(path));
        }
        (to, meta) = (led, there);
    }
    if meta.permissions().readonly() {
        return Err(Error::new(ErrorKind::ReadOnlyFile, "the file is read-only").at(path));
    }
    Ok((to, Some(meta.permissions())))
}

fn write(path: &Path, bytes: &[u8], any_link: bool) -> Result<()> {
    let (real, permissions) = target(path, any_link)?;
    let made = beside(&real, "tmp", permissions, bytes);
    made.and_then(|tmp| std::fs::rename(&tmp, &real).map_err(|e| drop_beside(&tmp, Error::io(&real, e)))).map_err(|e| e.at(path))?;
    sweep(&real);
    Ok(())
}

/// Take away what a program killed while it wrote `path` left beside it more than a day ago: nobody
/// comes back for it, and one of a long annotation file is as long.
fn sweep(path: &Path) {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) else { return };
    let ours = |n: &str| {
        let id = n.strip_prefix('.').and_then(|n| n.strip_prefix(name)).and_then(|n| n.strip_prefix('.')).and_then(|n| n.strip_suffix(".tmp"));
        id.and_then(|id| id.split_once('-')).is_some_and(|(pid, n)| pid.parse::<u32>().is_ok() && n.parse::<u64>().is_ok())
    };
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_name().to_str().is_some_and(ours) && e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a > Duration::from_hours(24))) {
            std::fs::remove_file(e.path()).unwrap_or_default();
        }
    }
}

/// `File::sync_all`, which on Apple's systems asks the drive to empty its cache too (`F_FULLFSYNC`).
/// Network shares (SMB, NFS, WebDAV) can't do that and fail with "not supported", so every save there
/// would: they get the plain `fsync`, as `reader_core::private::sync_file` does, which this crate
/// doesn't link. A disk that is full or gone is still an error.
#[cfg(target_vendor = "apple")]
pub(crate) fn sync_file(f: &File) -> std::io::Result<()> {
    use rustix::io::Errno;
    let unsupported = |e: &io::Error| {
        e.kind() == io::ErrorKind::Unsupported || matches!(Errno::from_io_error(e), Some(Errno::NOTSUP | Errno::OPNOTSUPP | Errno::NOTTY | Errno::INVAL | Errno::NODEV))
    };
    match f.sync_all() {
        Err(e) if unsupported(&e) => Ok(rustix::io::retry_on_intr(|| rustix::fs::fsync(f))?),
        r => r,
    }
}

#[cfg(not(target_vendor = "apple"))]
pub(crate) fn sync_file(f: &File) -> std::io::Result<()> {
    f.sync_all()
}

/// Sync a file that is already written to disk.
#[cfg(not(windows))]
pub fn sync(path: &Path) -> std::io::Result<()> {
    sync_file(&File::open(path)?)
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
