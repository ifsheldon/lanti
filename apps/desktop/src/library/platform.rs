//! What the library tab needs from the machine, in one place: the PDF engine and the network
//! ingest works through, the system's trash, and a watcher on folders. The browser build has no
//! trash or watcher (no paths, no threads to watch with): nothing is watched there, and Delete
//! says it couldn't.

use reader_library::ingest::PdfReader;
use reader_library::net::Net;
use std::path::{Path, PathBuf};

/// The network ingest goes through: canned replies under `READER_NET_FAKE`, else the real one.
pub fn net() -> Net {
    Net::from_env()
}

/// What the recogniser is sent, read with the PDF engine (`reader-library-pdf`).
pub fn pdf() -> &'static dyn PdfReader {
    &reader_library_pdf::PdfEngine
}

/// Move a file or folder to the system's trash (the Trash, the Recycle Bin, the freedesktop
/// trash), where the person can put it back: `trash` uses each system's own call (NSFileManager,
/// IFileOperation, the freedesktop.org trash spec).
pub fn to_trash(path: &Path) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        trash::delete(path).map_err(|e| e.to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        Err("no trash here".into())
    }
}

/// A watcher on `dirs` (recursively), calling `changed` with the paths each change touched, or
/// none when the system lost track and everything must be read again. Dropping it stops it.
#[cfg(all(not(target_arch = "wasm32"), not(target_os = "macos")))]
pub struct Watcher(#[allow(dead_code)] rune_fs_watch::Watcher);

#[cfg(target_os = "macos")]
pub struct Watcher(#[allow(dead_code)] notify::RecommendedWatcher);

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

/// After a PDF was replaced by another version: the item's annotations on it found again in the
/// new one and written back (`reader-library-pdf`'s relocate, as `lib relocate` does). What
/// can't be found keeps its place and is marked unlocated by the library.
pub fn relocate(dir: &Path, name: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Ok(mut file) = reader_library::annotate::read(dir) else { return };
        if !file.annotations.iter().any(|a| a.file() == Some(name)) {
            return;
        }
        let doc = match reader_core::Document::open(dir.join(name)) {
            Ok(d) => d,
            Err(e) => return tracing::warn!("couldn't read {name} to find its annotations again: {}", e.message),
        };
        match reader_library_pdf::relocate::relocate(&doc, &mut file, name) {
            Ok(rs) if rs.iter().any(|r| r.changed) => {
                if let Err(e) = reader_library::item::write_annotations(dir, &file) {
                    tracing::warn!("couldn't write {}'s annotations: {e}", dir.display());
                }
            }
            Ok(_) => {}
            Err(e) => tracing::warn!("couldn't find {name}'s annotations again: {e}"),
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (dir, name);
}
