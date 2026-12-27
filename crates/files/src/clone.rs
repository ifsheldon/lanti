//! Copying a file into the project (spec 9): the file system's clone where it can make one, so
//! the copy takes no space until one side changes; a plain copy elsewhere; never a hard link
//! (its two names would be one file, and an edit through one would show through the other).
//!
//! The standard library already does this, so there is no native code here: in Rust 1.100
//! (`library/std/src/sys/fs/unix.rs`, `sys/io/kernel_copy/linux.rs`, `sys/fs/windows.rs`),
//! `std::fs::copy` tries `fclonefileat` on macOS (a clone on APFS; `fcopyfile` when the volume
//! can't clone or the two are on different volumes), `copy_file_range` on Linux (which reflinks
//! on btrfs and XFS and copies in the kernel elsewhere, falling back to `sendfile` or a read and
//! write loop), and `CopyFileExW` on Windows (which clones on a ReFS Dev Drive and copies on NTFS).
//! A copy is never a link.
//!
//! macOS clones only into a name that doesn't exist yet (`fclonefileat` fails with `EEXIST` and
//! `std` then copies the bytes), and on Linux and Windows `std::fs::copy` opens the target without
//! refusing a symlink planted there. So the copy is made into a folder made fresh for it, which
//! no one else can have put anything in, and renamed onto the target: a rename replaces a name
//! and never follows a link.

use crate::temp::temp_in;
use std::io;
use std::path::Path;

/// What the name of the folder a copy is made in starts with. A killed program leaves it behind, for
/// the library's `hidden` to take away.
pub const COPYING: &str = ".copying-";

/// Copy the file `src` to `dst`, which must not exist yet (an existing one is an error, not
/// replaced), by a clone where the file system makes one. `src` is followed if it is a link (the
/// person's own file, given by name); callers that walk a folder skip links themselves. The bytes
/// copied.
pub fn copy_file(src: &Path, dst: &Path) -> io::Result<u64> {
    if std::fs::symlink_metadata(dst).is_ok() {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} exists", dst.display())));
    }
    let parent = dst.parent().filter(|p| !p.is_empty()).unwrap_or_else(|| Path::new("."));
    let name = dst.file_name().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, format!("{} has no file name", dst.display())))?;
    // Hidden, so a scan or the app's watcher running meanwhile never takes it for an item.
    let fresh = temp_in(parent, COPYING.trim_prefix('.').trim_suffix('-'));
    #[expect(clippy::create_dir, reason = "a folder made fresh: one already there is someone else's, and must be an error")]
    std::fs::create_dir(&fresh)?;
    let inside = fresh.join(name);
    let r = std::fs::copy(src, &inside).and_then(|n| std::fs::rename(&inside, dst).map(|()| n));
    // The copy's own result is what's reported; a hidden empty folder left behind is skipped by
    // every listing, and there is no log in this crate to put it in.
    if r.is_err() {
        std::fs::remove_file(&inside).unwrap_or_default();
    }
    std::fs::remove_dir(&fresh).unwrap_or_default();
    r
}
