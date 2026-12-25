//! Staying in step with the disk (spec 12): the reference directories of a project a window shows are
//! watched, and what changes there (an agent's `lib add`, a hand edit of `ref.bib`, a `git
//! checkout`) shows in the table without a reload by hand. What a change comes to is `follow`'s;
//! here are the watcher and the threads: a few items are read again on one (each is five small
//! files; 300 of them took about 50 ms, a stall when it was the UI thread's) and changed in place,
//! anything bigger is one rescan, swapped in with the selection, the scroll and any field being
//! edited kept.

use super::follow::{self, Burst, Due, Follow};
use super::jobs::Job;
use super::{platform, why};
use lanti_library::index::{Index, ReadItem, read_items};
use rune::time::Instant;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A file's size and modified time; `None` when there is none. What the open files' watchers go
/// by (`annotations::watch`, `reffile::watch`), which look at each file instead.
pub(super) type Stamp = Option<(u64, SystemTime)>;

pub(super) fn stamp(path: &Path) -> Stamp {
    std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
}

#[derive(Default)]
pub struct Watch {
    watcher: Option<platform::Watcher>,
    follow: Follow,
    /// A watcher being made on a thread (registering thousands of folders takes a while).
    starting: Option<Job<Result<platform::Watcher, String>>>,
    /// The folders watched (`follow::dirs`), for the project being shown.
    dirs: Vec<(PathBuf, bool)>,
    /// Items being read again on a thread.
    reading: Option<Reading>,
}

struct Reading {
    job: Job<Vec<ReadItem>>,
    /// The items' revision when the read began: changed since (the app wrote, a rescan landed),
    /// what was read may be older than the table, so those folders are read again instead.
    rev: u64,
    dirs: Vec<PathBuf>,
    burst: Burst,
    began: Instant,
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
    /// Item folders the app is about to rename or send to the trash (`Follow::own`).
    pub fn own(&mut self, dirs: impl IntoIterator<Item = PathBuf>) {
        self.follow.own(dirs);
    }

    /// What changed so far is let go of: the whole project is about to be read again.
    pub(super) fn forget(&mut self) {
        self.follow.forget();
    }

    /// Watch the project just read (its reference directories), replacing any watcher before.
    pub(super) fn start(&mut self, d: &Index) {
        let dirs = follow::dirs(d);
        if self.watcher.is_some() && self.dirs == dirs {
            return;
        }
        (self.watcher, self.reading) = (None, None);
        self.dirs.clone_from(&dirs);
        let dirs: Vec<PathBuf> = dirs.into_iter().map(|(p, _)| p).collect();
        let gather = self.follow.begin();
        self.starting = Some(Job::spawn("library-watch", move || {
            let made = platform::watch(&dirs, move |paths| {
                if gather.add(paths) {
                    super::wake();
                }
            });
            if let Err(e) = &made {
                tracing::warn!("the library's folders can't be watched: {e}");
            }
            made
        }));
    }

    /// A watcher made, and changes that have been quiet long enough handled. `d` and `rev`: the
    /// project's items now; `scanning`: it is being read again.
    pub(super) fn poll(&mut self, d: Option<&Index>, rev: u64, scanning: bool, trace: bool) -> Act {
        if let Some(made) = self.starting.as_ref().and_then(Job::poll) {
            self.starting = None;
            match made.unwrap_or_else(|e| Err(why::why(&e))) {
                Ok(m) => {
                    self.watcher = Some(m);
                    self.follow.begun();
                }
                // The table no longer follows the disk: said (interaction.md: an error never only
                // in the log), with what to do. A page has no disk to follow.
                Err(why) if cfg!(not(target_arch = "wasm32")) => return Act::Failed(why),
                Err(_) => {}
            }
        }
        if let Some(items) = self.reading.as_ref().and_then(|r| r.job.poll())
            && let Some(r) = self.reading.take()
        {
            // These few couldn't be read: the whole project again, which says if it fails.
            let Ok(items) = items else { return Act::Rescan };
            if rev == r.rev {
                if trace {
                    super::trace(format_args!("library: {} changes on disk, {} items read again in {:.2} ms on a thread, {:.1} ms after the first change", r.burst.changes, r.dirs.len(), r.began.elapsed().as_secs_f64() * 1000.0, r.burst.ms()));
                }
                // What came in meanwhile, at the next look.
                super::wake();
                return Act::Read(items);
            }
            self.follow.again(r.dirs, r.burst.first);
        }
        match self.follow.look(d, scanning || self.reading.is_some()) {
            Due::Nothing => Act::Nothing,
            Due::Wait(d) => Act::Wait(d),
            Due::All(burst) => {
                if trace {
                    super::trace(format_args!("library: {} changes on disk, {:.1} ms after the first: rescanning", burst.changes, burst.ms()));
                }
                Act::Rescan
            }
            Due::Items(dirs, burst) => {
                let Some(project) = d.map(|d| d.lib.project.clone()) else { return Act::Nothing };
                let todo = dirs.clone();
                let job = Job::spawn("library-reread", move || read_items(&project, &todo));
                self.reading = Some(Reading { job, rev, dirs, burst, began: Instant::now() });
                Act::Nothing
            }
        }
    }
}
