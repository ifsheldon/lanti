//! What the library tab needs from the machine, in one place: the PDF engine and the network
//! ingest works through, and a watcher on folders. The browser build has no watcher (no paths, no
//! threads to watch with): nothing is watched there.

use lanti_library::ingest::PaperReader;
use lanti_library::net::Net;
use std::path::{Path, PathBuf};

/// The network ingest goes through: canned replies under `LANTI_NET_FAKE`, else the real one.
pub fn net() -> Net {
    Net::from_env()
}

/// What the recogniser is sent, read with the PDF engine (`lanti-library-pdf`).
pub fn reader() -> &'static dyn PaperReader {
    &lanti_library_pdf::Engine
}

/// A watcher on `dirs` (recursively; one that isn't there, on it appearing) and on the one
/// file `file`, calling `changed` with the paths each change touched, or none when the system lost track
/// and everything must be read again. Dropping it stops it.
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

pub fn watch(dirs: &[PathBuf], file: Option<&Path>, changed: impl Fn(Option<Vec<PathBuf>>) + Send + 'static) -> Result<Watcher, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use rune_fs_watch::{RecursiveMode, Watcher as W};
        // The file's folder is the project's, where a build may write at any moment: what else is
        // in it doesn't wake the app, but for what `dirs` are in, or are to be.
        let (these, this) = (dirs.to_vec(), file.map(Path::to_path_buf));
        let ours = move |p: &PathBuf| this.as_ref().is_none_or(|f| p == f || p.parent() != f.parent()) || these.iter().any(|d| d.starts_with(p));
        let handler = move |e: rune_fs_watch::Result<rune_fs_watch::WatchEvent>| match e {
            Ok(ev) if ev.rescan || ev.paths.is_empty() => changed(None),
            Ok(mut ev) => {
                ev.paths.retain(&ours);
                if !ev.paths.is_empty() {
                    changed(Some(ev.paths));
                }
            }
            Err(_) => changed(None),
        };
        let native = cfg!(any(target_os = "linux", target_os = "windows", target_os = "macos"));
        let mut w = if native { W::new(handler) } else { W::new_polling(handler, POLL) }.map_err(|e| e.to_string())?;
        let mut watched = Vec::new();
        for d in dirs {
            if let Some((d, whole)) = to_watch(d) {
                let mode = if whole { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
                w.watch(d, mode).map_err(|e| e.to_string())?;
                watched.push(d);
            }
        }
        if let Some(d) = file.and_then(Path::parent).filter(|d| !watched.contains(d)) {
            w.watch(d, RecursiveMode::NonRecursive).map_err(|e| e.to_string())?;
        }
        Ok(Watcher(w))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (dirs, file, changed);
        Err("no watcher here".into())
    }
}

