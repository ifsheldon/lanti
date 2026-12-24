//! Watching the annotation files and attachments that tabs show, for what other programs do to them.

use crate::windows;
use lanti_library::item::ANNOTATION_FILE;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime};

/// A file's size and modified time; `None` when there is none.
type Stamp = Option<(u64, SystemTime)>;

/// The files open tabs show (each attachment and its item's annotation file), as last seen, and
/// which of them each window shows.
#[derive(Default)]
struct Watched {
    /// `None` until the watcher has looked since a tab began to show it: its first look counts as a
    /// change, so nothing written between the tab reading the file and that look is missed.
    files: HashMap<PathBuf, Option<Stamp>>,
    shown: HashMap<windows::Id, Vec<PathBuf>>,
    running: bool,
}

static WATCHED: LazyLock<Mutex<Watched>> = LazyLock::new(Mutex::default);

/// The folders whose file changed: each window reads again what it shows.
pub(super) static CHANGED: windows::Post<PathBuf> = windows::Post::new();

/// How often the watcher looks: a change an agent makes shows within this. A `stat` a file, a
/// few microseconds, so polling costs nothing measurable and needs no platform watcher.
const EVERY: Duration = Duration::from_millis(250);

fn stamp(path: &Path) -> Stamp {
    std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
}

/// What a window's tabs were last looked at for.
#[derive(Default)]
pub struct Followed {
    /// The attachments they show.
    pub(super) attachments: Vec<PathBuf>,
    /// The revision of the open projects' items (`Back::revision`) at the last `check_moved`.
    pub(super) rev: Option<u64>,
}

/// Window `id` shows these attachments: they and their annotation files are watched, and only what
/// some window shows is. The attachment is for its going, renamed or moved from outside
/// (`check_moved`).
pub(super) fn shows(id: windows::Id, attachments: &[PathBuf]) {
    let files: Vec<PathBuf> = attachments.iter().flat_map(|a| [a.with_file_name(ANNOTATION_FILE), a.clone()]).collect();
    let mut w = WATCHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Watched { files: all, shown, running } = &mut *w;
    let before = shown.remove(&id).unwrap_or_default();
    for f in files.iter().filter(|f| !before.contains(f)) {
        all.insert(f.clone(), None);
    }
    if !files.is_empty() {
        shown.insert(id, files);
    }
    all.retain(|f, _| shown.values().any(|of| of.contains(f)));
    if all.is_empty() || std::mem::replace(running, true) {
        return;
    }
    drop(w);
    // It runs as long as the app: stopping it would cost a check every 250 ms for nothing.
    #[expect(clippy::infinite_loop, reason = "the watcher lives as long as the app does; the process ending stops it")]
    let spawned = crate::background::spawn("annotation-watch", || {
        loop {
            std::thread::sleep(EVERY);
            // The files are stat'ed with the lock let go: the UI takes it every frame, and a
            // stat on a slow or network file system can take long.
            let files: Vec<(PathBuf, Option<Stamp>)> = {
                let w = WATCHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                let files = w.files.iter().map(|(f, seen)| (f.clone(), *seen)).collect();
                drop(w);
                files
            };
            let now: Vec<(PathBuf, Stamp)> = files.into_iter().filter_map(|(f, seen)| {
                let now = stamp(&f);
                (seen != Some(now)).then_some((f, now))
            }).collect();
            if now.is_empty() {
                continue;
            }
            let mut w = WATCHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            for (file, stamp) in now {
                // Still watched (the tab may have closed meanwhile).
                let Some(seen) = w.files.get_mut(&file) else { continue };
                *seen = Some(stamp);
                if let Some(dir) = file.parent() {
                    CHANGED.send(dir.to_path_buf());
                }
            }
            // Woken with the lock let go: the UI takes it as soon as it wakes.
            drop(w);
            windows::wake();
        }
    });
    // No thread: changes made from outside show at the next open instead of live, and the next
    // open tries again. Nothing the person did failed, so it isn't put in front of them.
    if let Err(e) = spawned {
        tracing::warn!("couldn't start watching annotation files for outside changes: {e}");
        WATCHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).running = false;
    }
}

pub fn window_closed(id: windows::Id) {
    shows(id, &[]);
}
