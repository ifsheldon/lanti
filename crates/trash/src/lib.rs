//! The system's trash, where what is deleted from the library goes (`lanti_library::delete`): the
//! app's Delete and the command line's `lib delete` share it. A browser has none: there Delete says
//! it couldn't.

use lanti_library::{Error, ErrorKind};
use std::path::Path;

/// The system's trash, for `lanti_library::delete`.
pub struct Trash;

impl lanti_library::delete::Trash for Trash {
    fn put(&self, dir: &Path) -> Result<(), Error> {
        to_trash(dir)
    }
}

/// Move a file or folder to the system's trash (the Recycle Bin, the freedesktop trash), where
/// the person can take it back: `trash` uses each system's own call (IFileOperation, the
/// freedesktop.org trash spec).
#[cfg(not(any(target_arch = "wasm32", target_os = "macos")))]
fn to_trash(path: &Path) -> Result<(), Error> {
    trash::TrashContext::new().delete(path).map_err(|e| match e {
        #[cfg(unix)]
        trash::Error::FileSystem { path, source } => Error::io(&path, source),
        e => Error::new(ErrorKind::Trash, e.to_string()).at(path),
    })
}

/// The Trash, through NSFileManager: `trash` calls the same, but keeps only the text of its
/// error, and the number under it is what says why in the person's words. (The crate's default,
/// asking Finder through `osascript`, needs the person's leave to control Finder, plays its
/// sound, and took 6 s for one small folder.)
#[cfg(target_os = "macos")]
fn to_trash(path: &Path) -> Result<(), Error> {
    use objc2_foundation::{NSError, NSFileManager, NSURL};
    // A symlink to a folder is a file here: it goes, not what it points to.
    let is_dir = path.symlink_metadata().map_err(|e| Error::io(path, e))?.is_dir();
    let url = if is_dir { NSURL::from_directory_path(path) } else { NSURL::from_file_path(path) };
    // Only when the URL names this very file: a name that isn't UTF-8 may come out as another.
    let url = url.filter(|u| u.to_file_path().is_some_and(|p| p == path)).ok_or_else(|| Error::new(ErrorKind::Trash, format!("no file URL for {}", path.display())).at(path))?;
    /// The system's number for `e`, which Foundation wraps in errors of its own.
    fn os_error(e: &NSError) -> Option<i32> {
        // The text of `NSPOSIXErrorDomain`, itself an extern static that takes `unsafe` to read.
        if e.domain().to_string() == "NSPOSIXErrorDomain" {
            return i32::try_from(e.code()).ok();
        }
        if let Some(n) = e.underlyingErrors().iter().find_map(|u| os_error(&u)) {
            return Some(n);
        }
        // Refused, it often gives only Cocoa's own number (NSFileWriteNoPermissionError…).
        match (e.domain().to_string().as_str(), e.code()) {
            ("NSCocoaErrorDomain", 513) => Some(libc::EACCES),
            ("NSCocoaErrorDomain", 640) => Some(libc::ENOSPC),
            ("NSCocoaErrorDomain", 642) => Some(libc::EROFS),
            ("NSCocoaErrorDomain", 4) => Some(libc::ENOENT),
            _ => None,
        }
    }
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|e| os_error(&e).map_or_else(|| Error::new(ErrorKind::Trash, e.localizedDescription().to_string()).at(path), |n| Error::io(path, std::io::Error::from_raw_os_error(n))))
}

#[cfg(target_arch = "wasm32")]
fn to_trash(_: &Path) -> Result<(), Error> {
    Err(Error::new(ErrorKind::Trash, "no trash here"))
}
