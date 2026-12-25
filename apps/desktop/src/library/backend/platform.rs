//! What the library tab needs from the machine, in one place: the PDF engine and the network
//! ingest works through, and a watcher on folders. The browser build has no watcher (no paths, no
//! threads to watch with): nothing is watched there.

use lanti_library::ingest::PdfReader;
use lanti_library::net::Net;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;

/// The network ingest goes through: canned replies under `LANTI_NET_FAKE`, else the real one.
pub fn net() -> Net {
    Net::from_env()
}

/// What the recogniser is sent, read with the PDF engine (`lanti-library-pdf`).
pub fn pdf() -> &'static dyn PdfReader {
    &lanti_library_pdf::PdfEngine
}

/// A watcher on `dirs` (recursively; one that isn't there, on it appearing), calling `changed` with the paths each change touched, or
/// none when the system lost track and everything must be read again. Dropping it stops it.
#[cfg(not(target_arch = "wasm32"))]
pub struct Watcher(#[expect(dead_code, reason = "held so that dropping the Watcher stops it")] rune_fs_watch::Watcher);

#[cfg(target_arch = "wasm32")]
pub struct Watcher;

/// Where `rune-fs-watch` has no event backend (not Linux, Windows or macOS) it falls back to
/// scanning the tree: every 2 s rather than its default 200 ms, since a 5000-item project is
/// about 30 000 entries to stat.
#[cfg(not(target_arch = "wasm32"))]
const POLL: std::time::Duration = std::time::Duration::from_secs(2);

/// What to watch for the folder `dir`: itself with all that is in it, or, when it isn't there, the
/// nearest folder above it, alone, where it (or the next one down to it) would appear: a first
/// paper added, a `git pull`.
#[cfg(not(target_arch = "wasm32"))]
fn to_watch(dir: &Path) -> Option<(&Path, bool)> {
    if dir.is_dir() { Some((dir, true)) } else { dir.ancestors().skip(1).find(|d| d.is_dir()).map(|d| (d, false)) }
}

pub fn watch(dirs: &[PathBuf], changed: impl Fn(Option<Vec<PathBuf>>) + Send + 'static) -> Result<Watcher, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use rune_fs_watch::{RecursiveMode, Watcher as W};
        let handler = move |e: rune_fs_watch::Result<rune_fs_watch::WatchEvent>| match e {
            Ok(ev) if ev.rescan || ev.paths.is_empty() => changed(None),
            Ok(ev) => changed(Some(ev.paths)),
            Err(_) => changed(None),
        };
        let native = cfg!(any(target_os = "linux", target_os = "windows", target_os = "macos"));
        let mut w = if native { W::new(handler) } else { W::new_polling(handler, POLL) }.map_err(|e| e.to_string())?;
        for d in dirs {
            if let Some((d, whole)) = to_watch(d) {
                let mode = if whole { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
                w.watch(d, mode).map_err(|e| e.to_string())?;
            }
        }
        Ok(Watcher(w))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (dirs, changed);
        Err("no watcher here".into())
    }
}

