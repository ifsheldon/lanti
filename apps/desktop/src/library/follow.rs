//! What a change on disk means for the project that is read: nothing, a few items to read again,
//! or the whole of it. Paths come in from a watcher's thread ([`Gather`]); [`Changes::look`] says
//! what they come to once there is something to do. It knows no window and starts no thread.
//!
//! Changes are handled once they have been quiet for [`QUIET`]: a burst is one pass, not one per
//! file. Someone who never stops writing (a long `lib add`) is followed every [`LONGEST`].
//!
//! The app's own writes come back too. They aren't filtered: reading an item again gives the same
//! row, so nothing on screen moves. A folder the app itself renamed or sent to the trash
//! ([`Changes::own`]) is read again as the item it was, instead of being taken for a collection
//! removed: that was a rescan of the whole project (about 50 ms on a thread for 5,000 items)
//! after every key rename and Delete.

use lanti_library::index::Index;
use rune::time::Instant;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How long changes must stop before they're handled: a `git checkout` writes its files within a
/// few milliseconds of each other, an editor's save is two or three events.
const QUIET: Duration = Duration::from_millis(100);
/// How long a change waits at most while others keep coming.
const LONGEST: Duration = Duration::from_secs(1);
/// Up to this many items are read again in place; more is a rescan (a 5000-item rescan is about
/// 50 ms on a thread; reading 300 items about the same).
const IN_PLACE: usize = 300;
/// How long a folder the app moved is still taken as its own when the watcher reports it: the
/// events come within milliseconds, the trash on some systems a while later.
const OWN: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct Changes {
    changes: Arc<Mutex<Gathered>>,
    /// Item folders the app itself just renamed or trashed, and when.
    own: Vec<(PathBuf, Instant)>,
}

#[derive(Default)]
struct Gathered {
    /// Each path once: a file written over and over is one change.
    paths: BTreeSet<PathBuf>,
    /// Something may have been missed: read everything again.
    all: bool,
    last: Option<Instant>,
    /// The first of those waiting.
    first: Option<Instant>,
    /// Bumped per watcher, so a stopped one's late events are dropped.
    generation: u64,
}

impl Gathered {
    fn came(&mut self) {
        let now = Instant::now();
        self.last = Some(now);
        self.first.get_or_insert(now);
    }
}

/// What a look comes to.
pub enum Due {
    Nothing,
    /// Changes still coming in: look again after this.
    Wait(Duration),
    /// These items' folders, to be read again.
    Items(Vec<PathBuf>, Burst),
    /// Too much changed, or the collections did: the project to be read again.
    All(Burst),
}

/// The changes a look took, for `READER_TRACE`.
pub struct Burst {
    pub changes: usize,
    pub first: Option<Instant>,
}

impl Burst {
    pub fn ms(&self) -> f64 {
        self.first.map_or(0.0, |f| f.elapsed().as_secs_f64() * 1000.0)
    }
}

/// Where a watcher's thread puts what it sees.
pub struct Gather {
    changes: Arc<Mutex<Gathered>>,
    generation: u64,
}

impl Gather {
    /// `paths` changed; `None`: the system lost count. False when nobody follows them any more.
    pub fn add(&self, paths: Option<Vec<PathBuf>>) -> bool {
        let mut c = lock(&self.changes);
        if c.generation != self.generation {
            return false;
        }
        match paths {
            Some(p) => c.paths.extend(p),
            None => c.all = true,
        }
        c.came();
        true
    }
}

fn lock(c: &Mutex<Gathered>) -> MutexGuard<'_, Gathered> {
    c.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Changes {
    /// A new watcher is being made: what an older one still says is dropped.
    pub fn begin(&mut self) -> Gather {
        self.own.clear();
        let generation = self.clear(1);
        Gather { changes: Arc::clone(&self.changes), generation }
    }

    /// The watcher sees changes from now on. The project was read before that, and what changed
    /// in between nobody saw: it is read once more. (Until it did, of 200 files written while the
    /// app started, about 10 stayed as they had been.)
    pub fn begun(&self) {
        let mut c = lock(&self.changes);
        c.all = true;
        // Now, not after the quiet time.
        c.first = Instant::now().checked_sub(LONGEST).or(c.first);
        c.last.get_or_insert_with(Instant::now);
    }

    /// What changed so far is let go of: the whole project is about to be read again.
    pub fn forget(&self) {
        self.clear(0);
    }

    fn clear(&self, bump: u64) -> u64 {
        let mut c = lock(&self.changes);
        let generation = c.generation + bump;
        *c = Gathered { generation, ..Gathered::default() };
        generation
    }

    /// Item folders the app is about to rename or send to the trash: their changes are read as
    /// those items, never as a collection removed.
    pub fn own(&mut self, dirs: impl IntoIterator<Item = PathBuf>) {
        let now = Instant::now();
        self.own.retain(|(_, at)| now.duration_since(*at) < OWN);
        self.own.extend(dirs.into_iter().map(|d| (d, now)));
    }

    /// `dirs` were read for a project that has changed since: again, at the next look.
    pub fn again(&self, dirs: Vec<PathBuf>, first: Option<Instant>) {
        let mut c = lock(&self.changes);
        c.paths.extend(dirs);
        c.last.get_or_insert_with(Instant::now);
        c.first = first.or(c.first);
    }

    /// What there is to do for the project `d`. `busy`: it, or some of it, is being read; that
    /// may be older than what came since, which goes after it.
    pub fn look(&mut self, d: Option<&Index>, busy: bool) -> Due {
        let (paths, all, burst) = {
            let mut c = lock(&self.changes);
            let Some(last) = c.last else { return Due::Nothing };
            let since = last.elapsed();
            let waited = c.first.map_or(Duration::ZERO, |f| f.elapsed());
            if since < QUIET && waited < LONGEST {
                return Due::Wait(QUIET.saturating_sub(since).min(LONGEST.saturating_sub(waited)));
            }
            if busy {
                return Due::Wait(QUIET);
            }
            c.last = None;
            let burst = Burst { changes: c.paths.len(), first: c.first.take() };
            let paths: Vec<PathBuf> = std::mem::take(&mut c.paths).into_iter().collect();
            (paths, std::mem::take(&mut c.all), burst)
        };
        let Some(d) = d else { return Due::Nothing };
        self.own.retain(|(_, at)| at.elapsed() < OWN);
        match d.affected(self.own.iter().map(|(p, _)| p.as_path()), &paths).filter(|dirs| !all && dirs.len() <= IN_PLACE) {
            Some(dirs) if dirs.is_empty() => Due::Nothing,
            Some(dirs) => Due::Items(dirs, burst),
            None => Due::All(burst),
        }
    }
}

/// The reference directories of the project `d`, and whether each was there: one that wasn't is
/// watched for, and in full once it is.
pub fn dirs(d: &Index) -> Vec<(PathBuf, bool)> {
    let there = |p: &Path| !d.lib.problems.iter().any(|x| x.why == lanti_library::scan::Passed::RefsMissing && x.path == p);
    d.lib.project.refs_dirs().into_iter().map(|(_, p)| (p.clone(), there(&p))).collect()
}
