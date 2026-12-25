//! The open reference files' changes on disk (another editor's save, a `git checkout`, an agent's
//! `lib file rekey`): one thread looks at each file's size and time every second, and says which
//! changed once two looks agree, so one being written isn't read halfway. The folders aren't
//! watched: a file someone else made may be in a huge one, or on a network drive.

use crate::library::jobs::guarded;
use crate::library::watch::{Stamp, stamp};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(1);

struct File {
    id: u64,
    path: PathBuf,
    seen: Stamp,
    pending: Stamp,
}

#[derive(Default)]
struct Shared {
    files: Vec<File>,
    changed: Vec<u64>,
    running: bool,
}

#[derive(Default)]
pub struct Watch(Arc<Mutex<Shared>>);

impl Watch {
    /// Look after these files, by their tabs' ids.
    pub fn follow(&mut self, files: Vec<(u64, PathBuf)>) {
        let mut sh = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let was = std::mem::take(&mut sh.files);
        let known = |id: u64, path: &Path| was.iter().find(|f| f.id == id && f.path == path);
        sh.files = files
            .into_iter()
            .map(|(id, path)| {
                let seen = known(id, &path).map_or_else(|| stamp(&path), |f| f.seen);
                File { id, path, seen, pending: seen }
            })
            .collect();
        if sh.running || sh.files.is_empty() {
            return;
        }
        let shared = Arc::downgrade(&self.0);
        match crate::background::spawn("watch-reference-files", move || {
            // It panicked: the next file opened starts it again.
            if guarded(|| run(&shared)).is_err()
                && let Some(sh) = shared.upgrade()
            {
                sh.lock().unwrap_or_else(PoisonError::into_inner).running = false;
            }
        }) {
            Ok(_) => sh.running = true,
            Err(e) => tracing::warn!("can't watch the open reference files: {e}"),
        }
    }

    /// The files that changed since last asked.
    pub fn changed(&self) -> Vec<u64> {
        std::mem::take(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner).changed)
    }
}

fn run(shared: &Weak<Mutex<Shared>>) {
    loop {
        std::thread::sleep(EVERY);
        // The window closed, or no file is open.
        let Some(shared) = shared.upgrade() else { return };
        let paths: Vec<(u64, PathBuf)> = {
            let mut sh = shared.lock().unwrap_or_else(PoisonError::into_inner);
            if sh.files.is_empty() {
                sh.running = false;
                return;
            }
            sh.files.iter().map(|f| (f.id, f.path.clone())).collect()
        };
        // Outside the lock: a network drive can take its time.
        let now: Vec<(u64, Stamp)> = paths.iter().map(|(id, p)| (*id, stamp(p))).collect();
        let mut any = false;
        let mut sh = shared.lock().unwrap_or_else(PoisonError::into_inner);
        for (id, now) in now {
            let Some(f) = sh.files.iter_mut().find(|f| f.id == id) else { continue };
            if now == f.seen || now.is_none() {
                f.pending = f.seen;
            } else if now == f.pending {
                f.seen = now;
                sh.changed.push(id);
                any = true;
            } else {
                f.pending = now;
            }
        }
        drop(sh);
        if any {
            super::super::wake();
        }
    }
}
