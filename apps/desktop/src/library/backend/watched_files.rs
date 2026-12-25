//! Watching files that tabs show, for what other programs do to them: a thread looks at each one's
//! size and time every so often. The folders of a project have a watcher from the system
//! (`watch`); these files may be in a huge folder, or on a network drive, and looking at one takes
//! a few microseconds.

use crate::library::jobs::guarded;
use crate::windows::{self, Post};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// A file's size and modified time; `None` when there is none.
pub type Stamp = Option<(u64, SystemTime)>;

pub fn stamp(path: &Path) -> Stamp {
    std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
}

pub struct WatchedFiles {
    /// The thread's name.
    name: &'static str,
    every: Duration,
    /// A change is one once two looks agree on it: the file isn't read while half written.
    settles: bool,
    watched: Mutex<Watched>,
    /// The files that changed, as they are now: every window hears of each.
    changed: Post<(PathBuf, Stamp)>,
}

struct Watched {
    files: BTreeMap<PathBuf, Looks>,
    /// Which of them each window shows.
    shown: BTreeMap<windows::Id, Vec<PathBuf>>,
    running: bool,
}

/// What was last told of a file, and what the last look saw.
#[derive(Clone, Copy, Default)]
struct Looks {
    /// `None` until something was: the first look counts as a change, so nothing written between
    /// the tab reading the file and that look is missed.
    told: Option<Stamp>,
    last: Option<Stamp>,
}

impl WatchedFiles {
    pub const fn new(name: &'static str, every: Duration, settles: bool) -> WatchedFiles {
        let watched = Watched { files: BTreeMap::new(), shown: BTreeMap::new(), running: false };
        WatchedFiles { name, every, settles, watched: Mutex::new(watched), changed: Post::new() }
    }

    fn watched(&self) -> MutexGuard<'_, Watched> {
        self.watched.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Window `id` shows these now: only what some window shows is watched.
    pub fn show(&'static self, id: windows::Id, files: Vec<PathBuf>) {
        let mut w = self.watched();
        let Watched { files: all, shown, running } = &mut *w;
        let before = shown.remove(&id).unwrap_or_default();
        for f in files.iter().filter(|f| !before.contains(f)) {
            all.insert(f.clone(), Looks::default());
        }
        if !files.is_empty() {
            shown.insert(id, files);
        }
        all.retain(|f, _| shown.values().any(|of| of.contains(f)));
        if all.is_empty() || std::mem::replace(running, true) {
            return;
        }
        drop(w);
        // A look that panicked ends it, and the next file shown starts it again.
        let spawned = crate::background::spawn(self.name, || {
            if guarded(|| while self.look() {}).is_err() {
                self.watched().running = false;
            }
        });
        // Changes made from outside show when the file is opened again, and the next one shown
        // tries again. Nothing the person did failed, so it isn't put in front of them.
        if let Err(e) = spawned {
            tracing::warn!("couldn't start watching open files for outside changes ({}): {e}", self.name);
            self.watched().running = false;
        }
    }

    /// Those that changed since the window polling last asked, and what they are now.
    pub fn changed(&self) -> Vec<(PathBuf, Stamp)> {
        self.changed.take()
    }

    /// One look, `every` after the last: false once there is nothing to look at.
    fn look(&self) -> bool {
        std::thread::sleep(self.every);
        let files: Vec<PathBuf> = {
            let mut w = self.watched();
            w.running = !w.files.is_empty();
            if !w.running {
                return false;
            }
            w.files.keys().cloned().collect()
        };
        // With the lock let go: the windows take it, and a look at a network drive can take long.
        let now: Vec<(PathBuf, Stamp)> = files
            .into_iter()
            .map(|f| {
                let now = stamp(&f);
                (f, now)
            })
            .collect();
        let mut any = false;
        let mut w = self.watched();
        for (file, now) in now {
            // Still watched (the tab may have closed meanwhile).
            let Some(looks) = w.files.get_mut(&file) else { continue };
            let settled = looks.last.replace(now) == Some(now) || !self.settles;
            if settled && looks.told != Some(now) {
                looks.told = Some(now);
                self.changed.send((file, now));
                any = true;
            }
        }
        // Woken with the lock let go: a window takes it as soon as it wakes.
        drop(w);
        if any {
            windows::wake();
        }
        true
    }
}
