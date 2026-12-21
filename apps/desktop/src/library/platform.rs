//! What the library tab needs from the machine, in one place: the PDF engine and the network
//! ingest works through, the system's trash, and a watcher on folders. The browser build has no
//! trash or watcher (no paths, no threads to watch with): nothing is watched there, and Delete
//! says it couldn't.

use lanti_library::ingest::PdfReader;
use lanti_library::net::Net;
use std::path::{Path, PathBuf};

/// The network ingest goes through: canned replies under `LANTI_NET_FAKE`, else the real one.
pub fn net() -> Net {
    Net::from_env()
}

/// What the recogniser is sent, read with the PDF engine (`lanti-library-pdf`).
pub fn pdf() -> &'static dyn PdfReader {
    &lanti_library_pdf::PdfEngine
}

/// Move a file or folder to the system's trash (the Recycle Bin, the freedesktop trash), where
/// the person can take it back: `trash` uses each system's own call (IFileOperation, the
/// freedesktop.org trash spec). `Err` in the person's words (`why`).
#[cfg(not(any(target_arch = "wasm32", target_os = "macos")))]
pub fn to_trash(path: &Path) -> Result<(), String> {
    trash::TrashContext::new().delete(path).map_err(|e| match e {
        #[cfg(unix)]
        trash::Error::FileSystem { path, source } => super::why::why_io(&path, source),
        e => e.to_string(),
    })
}

/// The Trash, through NSFileManager: `trash` calls the same, but keeps only the text of its
/// error, and the number under it is what says why in the person's words. (The crate's default,
/// asking Finder through `osascript`, needs the person's leave to control Finder, plays its
/// sound, and took 6 s for one small folder.)
#[cfg(target_os = "macos")]
pub fn to_trash(path: &Path) -> Result<(), String> {
    use objc2_foundation::{NSError, NSFileManager, NSURL};
    // A symlink to a folder is a file here: it goes, not what it points to.
    let is_dir = path.symlink_metadata().map_err(|e| super::why::why_io(path, e))?.is_dir();
    let url = if is_dir { NSURL::from_directory_path(path) } else { NSURL::from_file_path(path) };
    // Only when the URL names this very file: a name that isn't UTF-8 may come out as another.
    let url = url.filter(|u| u.to_file_path().is_some_and(|p| p == path)).ok_or_else(|| format!("no file URL for {}", path.display()))?;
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
        .map_err(|e| os_error(&e).map_or_else(|| e.localizedDescription().to_string(), |n| super::why::why_io(path, std::io::Error::from_raw_os_error(n))))
}

#[cfg(target_arch = "wasm32")]
pub fn to_trash(_: &Path) -> Result<(), String> {
    Err("no trash here".into())
}

/// Open System Settings where the person can let the app at a folder it was refused: macOS asks
/// once, and never again after a no. (Not `open_url::open`: that is for a document's links, and
/// its list of schemes stays as narrow as it is.)
#[cfg(target_os = "macos")]
pub fn open_privacy_settings() {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSString, NSURL};
    const PANE: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders";
    let opened = NSURL::URLWithString(&NSString::from_str(PANE)).is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url));
    if !opened {
        tracing::warn!("couldn't open {PANE}");
    }
}

/// Nowhere to go: only macOS refuses a folder this way (`lanti_library::Error::is_privacy`).
#[cfg(not(target_os = "macos"))]
pub fn open_privacy_settings() {}

/// A watcher on `dirs` (recursively), calling `changed` with the paths each change touched, or
/// none when the system lost track and everything must be read again. Dropping it stops it.
#[cfg(all(not(target_arch = "wasm32"), not(target_os = "macos")))]
pub struct Watcher(#[expect(dead_code, reason = "held so that dropping the Watcher stops it")] rune_fs_watch::Watcher);

#[cfg(target_os = "macos")]
pub struct Watcher(#[expect(dead_code, reason = "held so that dropping the Watcher stops it")] notify::RecommendedWatcher);

#[cfg(target_arch = "wasm32")]
pub struct Watcher;

/// Where `rune-fs-watch` has no event backend (not Linux, Windows or macOS) it falls back to
/// scanning the tree: every 2 s rather than its default 200 ms, since a 5000-item project is
/// about 30 000 entries to stat.
#[cfg(all(not(target_arch = "wasm32"), not(target_os = "macos")))]
const POLL: std::time::Duration = std::time::Duration::from_secs(2);

pub fn watch(dirs: &[PathBuf], changed: impl Fn(Option<Vec<PathBuf>>) + Send + 'static) -> Result<Watcher, String> {
    // TODO: temporary. `rune-fs-watch` has no macOS backend, and its polling fallback rescans
    // the whole tree (80-100 ms a pass on a 5000-item project) and shows changes up to 2 s late,
    // so macOS watches through `notify`'s FSEvents backend. When `rune-fs-watch` gains a native
    // macOS backend, use it here as on Linux and Windows and drop the `notify` dependency.
    // FSEvents is asked for file-level events (each changed file's path, not only its folder)
    // with no latency of its own, so `watch.rs`'s 100 ms of quiet is the only wait; paths come
    // back under the path watched as given, not the canonical one (`/var`, not `/private/var`).
    #[cfg(target_os = "macos")]
    {
        use notify::{RecursiveMode, Watcher as W};
        let handler = move |e: notify::Result<notify::Event>| match e {
            Ok(ev) if ev.need_rescan() || ev.paths.is_empty() => changed(None),
            Ok(ev) => changed(Some(ev.paths)),
            Err(_) => changed(None),
        };
        let mut w = notify::RecommendedWatcher::new(handler, notify::Config::default()).map_err(|e| e.to_string())?;
        for d in dirs.iter().filter(|d| d.is_dir()) {
            w.watch(d, RecursiveMode::Recursive).map_err(|e| e.to_string())?;
        }
        Ok(Watcher(w))
    }
    #[cfg(all(not(target_arch = "wasm32"), not(target_os = "macos")))]
    {
        use rune_fs_watch::{RecursiveMode, Watcher as W};
        let handler = move |e: rune_fs_watch::Result<rune_fs_watch::WatchEvent>| match e {
            Ok(ev) if ev.rescan || ev.paths.is_empty() => changed(None),
            Ok(ev) => changed(Some(ev.paths)),
            Err(_) => changed(None),
        };
        let mut w = if cfg!(any(target_os = "linux", target_os = "windows")) { W::new(handler) } else { W::new_polling(handler, POLL) }.map_err(|e| e.to_string())?;
        for d in dirs.iter().filter(|d| d.is_dir()) {
            w.watch(d, RecursiveMode::Recursive).map_err(|e| e.to_string())?;
        }
        Ok(Watcher(w))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (dirs, changed);
        Err("no watcher here".into())
    }
}

/// After a PDF was replaced by another version: the item's annotations found again in every
/// attachment they point at and written back under the item's annotation lock
/// (`lanti_library_pdf::relocate::relocate_item`, as `lib relocate` and `lib add --new-version
/// replace` do). What can't be found keeps its place and is marked unlocated. `Err` says why the
/// annotations couldn't be placed at all (the annotation file or a PDF unreadable, the file not
/// written).
pub fn relocate(dir: &Path) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use lanti_library_pdf::relocate::{open_attachment, relocate_item};
        relocate_item(dir, false, |p| open_attachment(p, None)).map(drop).map_err(|e| e.to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = dir;
        Ok(())
    }
}
