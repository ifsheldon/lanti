//! Staying in step with the disk (spec 12): the reference directories of a project a window shows are
//! watched, and what changes there (an agent's `lib add`, a hand edit of `ref.bib`, a `git
//! checkout`) shows in the table without a reload by hand.
//!
//! Changes are gathered on the watcher's thread and handled once they have been quiet for
//! [`QUIET`]: a burst is one pass, not one per file. Each changed path is taken to its item's
//! folder; a few items are read again on a thread (each is five small files; 300 of them took
//! about 50 ms, a stall when it was the UI thread's) and changed in place, and anything bigger (more than [`IN_PLACE`] items, a collection made or removed, or the system
//! losing count) is one rescan on a thread, swapped in with the selection, the scroll and any
//! field being edited kept.
//!
//! The app's own writes come back through the watcher too. They aren't filtered: reading an item
//! again gives the same row, so nothing on screen moves. A folder the app itself renamed or sent
//! to the trash ([`Watch::own`]) is read again as the item it was, instead of being taken for a
//! collection removed: that was a rescan of the whole project (about 50 ms on a thread for 5,000
//! items) after every key rename and Delete.

use super::platform;
use lanti_library::index::{Index, ReadItem, read_items};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use rune::time::Instant;
use std::time::Duration;

/// How long changes must stop before they're handled: a `git checkout` writes its files within a
/// few milliseconds of each other, an editor's save is two or three events.
const QUIET: Duration = Duration::from_millis(100);
/// Up to this many items are read again in place; more is a rescan (a 5000-item rescan is about
/// 50 ms on a thread; reading 300 items on the UI thread is about the same, and blocks).
const IN_PLACE: usize = 300;

#[derive(Default)]
pub struct Watch {
    watcher: Option<platform::Watcher>,
    /// What the watcher's thread gathered.
    changes: Arc<Mutex<Changes>>,
    /// A watcher being made on a thread (registering thousands of folders takes a while).
    starting: Option<std::sync::mpsc::Receiver<Result<platform::Watcher, String>>>,
    /// The reference directories watched, for the project being shown, and whether each was
    /// there: one that wasn't is watched for (`platform::watch`), and in full once it is.
    dirs: Vec<(PathBuf, bool)>,
    /// Item folders the app itself just renamed or trashed, and when.
    own: Vec<(PathBuf, Instant)>,
    /// Items being read again on a thread.
    reading: Option<Reading>,
}

struct Reading {
    rx: std::sync::mpsc::Receiver<Vec<ReadItem>>,
    /// The items' revision when the read began: changed since (the app wrote, a rescan landed),
    /// what was read may be older than the table, so those folders are read again instead.
    rev: u64,
    dirs: Vec<PathBuf>,
    /// For `READER_TRACE`: changes, when the first came, when reading began.
    changes: usize,
    first: Option<Instant>,
    began: Instant,
}

/// How long a folder the app moved is still taken as its own when the watcher reports it: the
/// events come within milliseconds, the trash on some systems a while later.
const OWN: Duration = Duration::from_secs(5);

impl Watch {
    /// Item folders the app is about to rename or send to the trash: their changes are read as
    /// those items, never as a collection removed.
    pub fn own(&mut self, dirs: impl IntoIterator<Item = PathBuf>) {
        let now = Instant::now();
        self.own.retain(|(_, at)| now.duration_since(*at) < OWN);
        self.own.extend(dirs.into_iter().map(|d| (d, now)));
    }

    /// What changed so far is let go of: the whole project is about to be read again.
    pub(super) fn forget(&mut self) {
        let mut c = self.changes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let generation = c.generation;
        *c = Changes { generation, ..Changes::default() };
    }
}

#[derive(Default)]
struct Changes {
    paths: Vec<PathBuf>,
    /// The system lost count: read everything again.
    all: bool,
    last: Option<Instant>,
    /// The burst's first change, for `READER_TRACE`'s disk-to-row time.
    first: Option<Instant>,
    /// Bumped per watcher, so a stopped one's late events are dropped.
    generation: u64,
}

/// What a look at the watcher comes to: `Back::pump_watch` does it.
pub(super) enum Act {
    Nothing,
    /// Changes still coming in: look again after this.
    Wait(Duration),
    /// Items read again, for the table.
    Read(Vec<ReadItem>),
    /// Too much changed, or the collections did: the project read again.
    Rescan,
    /// The folders can't be watched, and why.
    Failed(String),
}

impl Watch {
    /// Watch the project just read (its reference directories), replacing any watcher before.
    pub(super) fn start(&mut self, d: &Index) {
        let there = |p: &Path| !d.lib.problems.iter().any(|x| x.code == "refs_missing" && x.path == p);
        let dirs: Vec<(PathBuf, bool)> = d.lib.project.refs_dirs().into_iter().map(|(_, p)| { let t = there(&p); (p, t) }).collect();
        if self.watcher.is_some() && self.dirs == dirs {
            return;
        }
        (self.watcher, self.reading) = (None, None);
        self.own.clear();
        self.dirs.clone_from(&dirs);
        let dirs: Vec<PathBuf> = dirs.into_iter().map(|(p, _)| p).collect();
        let generation = {
            let mut c = self.changes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            c.generation += 1;
            c.paths.clear();
            c.all = false;
            c.last = None;
            c.generation
        };
        let changes = Arc::clone(&self.changes);
        let (tx, rx) = std::sync::mpsc::channel();
        self.starting = Some(rx);
        let failed = tx.clone();
        let spawned = crate::background::spawn("library-watch", move || {
            let made = platform::watch(&dirs, move |paths| {
                let mut c = changes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if c.generation != generation {
                    return;
                }
                match paths {
                    Some(p) => c.paths.extend(p),
                    None => c.all = true,
                }
                c.last = Some(Instant::now());
                c.first.get_or_insert_with(Instant::now);
                drop(c);
                super::wake();
            });
            if let Err(e) = &made {
                tracing::warn!("the library's folders can't be watched: {e}");
            }
            if tx.send(made).is_ok() {
                super::wake();
            }
        });
        // No thread: the folders aren't watched, said as a watcher that couldn't start.
        if let Err(e) = spawned {
            drop(failed.send(Err(e.to_string())));
        }
    }

    /// A watcher made, and changes that have been quiet long enough handled. `d` and `rev`: the
    /// project's items now; `scanning`: it is being read again.
    pub(super) fn poll(&mut self, d: Option<&Index>, rev: u64, scanning: bool, trace: bool) -> Act {
        if let Some(rx) = &self.starting
            && let Ok(made) = rx.try_recv()
        {
            self.starting = None;
            match made {
                Ok(m) => self.watcher = Some(m),
                // The table no longer follows the disk: said (interaction.md: an error never only
                // in the log), with what to do. A page has no disk to follow.
                Err(why) if cfg!(not(target_arch = "wasm32")) => return Act::Failed(why),
                Err(_) => {}
            }
        }
        if let Some(items) = self.reading.as_ref().and_then(|r| r.rx.try_recv().ok())
            && let Some(r) = self.reading.take()
        {
            if rev == r.rev {
                if trace {
                    let since = r.first.map_or(0.0, |f| f.elapsed().as_secs_f64() * 1000.0);
                    super::trace(format_args!("library: {} changes on disk, {} items read again in {:.2} ms on a thread, {since:.1} ms after the first change", r.changes, r.dirs.len(), r.began.elapsed().as_secs_f64() * 1000.0));
                }
                // What came in meanwhile, at the next look.
                super::wake();
                return Act::Read(items);
            }
            let mut c = self.changes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            c.paths.extend(r.dirs);
            // Handled below, now: they were quiet already.
            c.last.get_or_insert_with(|| Instant::now().checked_sub(QUIET).unwrap_or_else(Instant::now));
            c.first = c.first.or(r.first);
        }
        // A rescan already on its way reads everything, and a read on its way may be older than
        // what came since: that goes after it.
        let busy = scanning || self.reading.is_some();
        let (paths, all, first) = {
            let mut c = self.changes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(last) = c.last else { return Act::Nothing };
            let since = last.elapsed();
            if since < QUIET {
                return Act::Wait(QUIET.saturating_sub(since));
            }
            if busy {
                return Act::Wait(QUIET);
            }
            c.last = None;
            (std::mem::take(&mut c.paths), std::mem::take(&mut c.all), c.first.take())
        };
        let Some(d) = d else { return Act::Nothing };
        self.own.retain(|(_, at)| at.elapsed() < OWN);
        if let Some(dirs) = d.affected(self.own.iter().map(|(p, _)| p.as_path()), &paths)
            && !all
            && dirs.len() <= IN_PLACE
        {
            if dirs.is_empty() {
                return Act::Nothing;
            }
            let (tx, rx) = std::sync::mpsc::channel();
            let (project, todo) = (d.lib.project.clone(), dirs.clone());
            let spawned = crate::background::spawn("library-reread", move || {
                // Not sent: no window shows the project any more.
                if tx.send(read_items(&project, &todo)).is_ok() {
                    super::wake();
                }
            });
            if spawned.is_ok() {
                self.reading = Some(Reading { rx, rev, dirs, changes: paths.len(), first, began: Instant::now() });
                return Act::Nothing;
            }
            // No thread for a few items: the whole project read again, which says if it fails.
            return Act::Rescan;
        }
        if trace {
            let since = first.map_or(0.0, |f| f.elapsed().as_secs_f64() * 1000.0);
            super::trace(format_args!("library: {} changes on disk{}, {since:.1} ms after the first: rescanning", paths.len(), if all { " (lost count)" } else { "" }));
        }
        Act::Rescan
    }
}
