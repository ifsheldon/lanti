//! Staying in step with the disk (spec 12): the current project's reference directories are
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

use super::{Data, platform};
use crate::app::App;
use lanti_library::scan::{Changed, Places};
use std::collections::HashSet;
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
    rx: std::sync::mpsc::Receiver<Vec<super::ReadItem>>,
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

/// Watch the project just read (its reference directories), replacing any watcher before.
pub fn start(s: &mut App) {
    let st = &mut s.library;
    let Some(d) = &st.data else { return };
    let there = |p: &Path| !d.lib.problems.iter().any(|x| x.code == "refs_missing" && x.path == p);
    let dirs: Vec<(PathBuf, bool)> = d.lib.project.refs_dirs().into_iter().map(|(_, p)| { let t = there(&p); (p, t) }).collect();
    if st.watch.watcher.is_some() && st.watch.dirs == dirs {
        return;
    }
    stop(s);
    let w = &mut s.library.watch;
    w.dirs.clone_from(&dirs);
    let dirs: Vec<PathBuf> = dirs.into_iter().map(|(p, _)| p).collect();
    let generation = {
        let mut c = w.changes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        c.generation += 1;
        c.paths.clear();
        c.all = false;
        c.last = None;
        c.generation
    };
    let changes = std::sync::Arc::clone(&w.changes);
    let (tx, rx) = std::sync::mpsc::channel();
    w.starting = Some(rx);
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

pub fn stop(s: &mut App) {
    let w = &mut s.library.watch;
    w.watcher = None;
    w.starting = None;
    w.dirs.clear();
    w.own.clear();
    w.reading = None;
    w.changes.lock().unwrap_or_else(std::sync::PoisonError::into_inner).generation += 1;
}

/// Once a frame: a watcher made, and changes that have been quiet long enough handled.
pub fn poll(s: &mut App, tx: &mut rune::Tx) -> bool {
    let w = &mut s.library.watch;
    if let Some(rx) = &w.starting
        && let Ok(made) = rx.try_recv()
    {
        w.starting = None;
        match made {
            Ok(m) => w.watcher = Some(m),
            // The table no longer follows the disk: said (interaction.md: an error never only in the
            // log), with what to do.
            #[cfg(not(target_arch = "wasm32"))]
            Err(why) => s.library.failed = Some(super::Failed { title: reader_i18n::t::library_couldnt_watch().to_string(), details: Some(why), shown: false }),
            #[cfg(target_arch = "wasm32")]
            Err(_) => {}
        }
    }
    let mut read = false;
    if let Some(items) = w.reading.as_ref().and_then(|r| r.rx.try_recv().ok())
        && let Some(r) = w.reading.take()
    {
        if s.library.data_rev == r.rev {
            super::apply_read(s, items);
            if s.library.trace {
                let since = r.first.map_or(0.0, |f| f.elapsed().as_secs_f64() * 1000.0);
                super::trace(format_args!("library: {} changes on disk, {} items read again in {:.2} ms on a thread, {since:.1} ms after the first change", r.changes, r.dirs.len(), r.began.elapsed().as_secs_f64() * 1000.0));
            }
        } else {
            let mut c = s.library.watch.changes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            c.paths.extend(r.dirs);
            // Handled below, now: they were quiet already.
            c.last.get_or_insert_with(|| Instant::now().checked_sub(QUIET).unwrap_or_else(Instant::now));
            c.first = c.first.or(r.first);
        }
        read = true;
    }
    let w = &mut s.library.watch;
    let (paths, all, first) = {
        let mut c = w.changes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(last) = c.last else { return read };
        let since = last.elapsed();
        if since < QUIET {
            tx.wake_after(QUIET.saturating_sub(since));
            return read;
        }
        c.last = None;
        (std::mem::take(&mut c.paths), std::mem::take(&mut c.all), c.first.take())
    };
    // A rescan already on its way reads everything, and a read on its way may be older than
    // these: they go after it.
    if s.library.rescanning() || s.library.watch.reading.is_some() {
        let mut c = s.library.watch.changes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        c.paths.extend(paths);
        c.all |= all;
        c.last = Some(Instant::now());
        c.first = first;
        drop(c);
        tx.wake_after(QUIET);
        return read;
    }
    let Some(d) = &s.library.data else { return read };
    let w = &mut s.library.watch;
    w.own.retain(|(_, at)| at.elapsed() < OWN);
    match affected(d, &w.own, &paths) {
        Some(dirs) if !all && dirs.len() <= IN_PLACE => {
            if dirs.is_empty() {
                return read;
            }
            let (tx, rx) = std::sync::mpsc::channel();
            let (project, todo) = (d.lib.project.clone(), dirs.clone());
            let spawned = crate::background::spawn("library-reread", move || {
                // Not sent: a rescan or a stop took its place.
                if tx.send(super::read_items(&project, &todo)).is_ok() {
                    super::wake();
                }
            });
            if spawned.is_ok() {
                s.library.watch.reading = Some(Reading { rx, rev: s.library.data_rev, dirs, changes: paths.len(), first, began: Instant::now() });
                return read;
            }
            // No thread for a few items: the whole project read again, which says if it fails.
            s.library.rescan();
        }
        _ => {
            if s.library.trace {
                let since = first.map_or(0.0, |f| f.elapsed().as_secs_f64() * 1000.0);
                super::trace(format_args!("library: {} changes on disk{}, {since:.1} ms after the first: rescanning", paths.len(), if all { " (lost count)" } else { "" }));
            }
            s.library.rescan();
        }
    }
    true
}

/// The item folders `paths` touched, or `None` when the change is the collections' own (a
/// folder that isn't an item made or removed) or a reference directory came or went: then the
/// tree must be read again. Which folder is
/// an item is the scan's rule (`lanti_library::scan::Places`).
fn affected(d: &Data, own: &[(PathBuf, Instant)], paths: &[PathBuf]) -> Option<Vec<PathBuf>> {
    let known: HashSet<&Path> = d.lib.items.iter().map(|i| i.dir.as_path()).collect();
    let places = Places::new(&d.lib.project);
    if places.refs_changed(&d.lib) {
        return None;
    }
    let mut out: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    for p in paths {
        // In a folder the app moved: that item, read again (gone, it leaves the table).
        let dir = match own.iter().find(|(o, _)| p.starts_with(o)) {
            Some((dir, _)) => dir.clone(),
            None => match places.changed(p, |dir| known.contains(dir)) {
                Changed::Item(dir) => dir,
                Changed::Collection => return None,
                Changed::Ignored => continue,
            },
        };
        if seen.insert(dir.clone()) {
            out.push(dir);
        }
    }
    Some(out)
}
