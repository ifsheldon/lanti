//! The library behind every window: the projects read in and watched, papers coming in, Deletes
//! waiting for their Undo, what is remembered outside the projects. There is one of it however
//! many windows are open (spec 10); a window keeps only what it shows of it (which
//! project, the selection, the search) and an `Rc` of the project's items as they are now.
//!
//! It knows no `App`, no selection and no dialog. A window asks (`look`, `rescan`, an add, a
//! Delete); [`Backend::pump`], which any window runs once a frame, takes in what the threads
//! finished; and what a window has to say or do about it waits in that window's [`News`]. A
//! project's items carry a revision, so a window that finds another one than it shows takes the
//! new ones (`library::take_in`): every window is in step by its next frame.
//!
//! All of it is on the UI thread, one change after another, so nothing here can race. Borrows
//! are kept inside a function each: none is held while another part is asked.

pub mod changes;
#[cfg(not(target_arch = "wasm32"))]
pub mod connector;
pub mod jobs;
pub mod merges;
pub mod moved;
pub mod moves;
pub mod platform;
pub mod remember;
#[cfg(not(target_arch = "wasm32"))]
pub mod resident;
pub mod trash;
pub mod undo;
pub mod watch;
pub mod watched_files;

use jobs::{Asked, Job};
use moved::Moved;
use super::annotations::exchange;
use super::ingest::{self, complete, zotero};
use super::sidebar::projects;
use super::{Failed, KnownProject, Load, clip, errors, export, notice, shelf, trace};
use crate::windows::{Id, Windows};
use lanti_library::cited::Cited;
use lanti_library::combine::Source;
use lanti_library::index::{Index, ReadItem, read_items};
use lanti_library::listing::Listing;
use lanti_library::whereabouts::Elsewhere;
use lanti_library::{Error, Project};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Something a window has to say, or to do with its tabs.
pub enum News {
    Failed(Failed),
    Notice(String, Option<notice::Action>),
    /// An input this window added is in, or why it isn't.
    Added(Box<ingest::Done>),
    /// Files this window was given that aren't being added.
    Left(Box<ingest::Left>),
    /// An input this window added, the same as a paper that was on its way to the trash: again.
    Again(Box<ingest::ToAdd>),
    /// The key this window gave an item is its own now, at this folder; or why not.
    Keyed(moves::NewKey, Result<PathBuf, Error>),
    /// The collection this window named is there; or why not.
    Named(moves::NewName, Result<(), Error>),
    /// These items, which this window merged, are the one in this folder; or why not.
    Merged(Arc<[Source]>, Result<PathBuf, Error>),
    /// Items and collections are elsewhere now.
    Moved(Rc<Moved>),
    /// Item folders gone to the trash.
    Trashed(Vec<PathBuf>),
}

/// The projects the registry knows, the global one first.
#[derive(Clone, Default)]
pub struct Known {
    pub projects: Vec<KnownProject>,
    pub global: Option<PathBuf>,
    /// The registry is there and doesn't read: not a first start, though it looks like one.
    pub unread: bool,
}

/// A project some window shows.
struct Open {
    load: Load,
    /// Its items as they are now. Windows hold the same `Rc`: a change is made in place when
    /// none does (the one that asks lets go of its own first), else on a copy they take next.
    data: Option<Rc<Index>>,
    /// Another number whenever `data` or `load` is another, never one used before.
    rev: u64,
    scan: Option<Scan>,
    watch: watch::Watch,
}

struct Scan {
    job: Job<Loaded>,
    /// Item folders written while it ran, which it may have read before they were.
    touched: Vec<PathBuf>,
}

struct Loaded {
    result: Result<Index, Unread>,
    ms: f64,
}

/// Why a project wasn't read.
enum Unread {
    /// Its folder isn't there.
    Missing,
    Failed { why: String, settings: bool },
}

pub struct Backend {
    pub(super) windows: Rc<Windows>,
    /// Load and keystroke timings for `READER_TRACE`.
    pub(super) trace: bool,
    known: RefCell<Known>,
    known_rev: Cell<u64>,
    open: RefCell<BTreeMap<PathBuf, Open>>,
    /// The project each window shows: one none does is dropped.
    viewing: RefCell<BTreeMap<Id, PathBuf>>,
    news: RefCell<BTreeMap<Id, VecDeque<News>>>,
    /// How many times something asked for couldn't be done: a quit that waited for it stops.
    refusals: Cell<u64>,
    rev: Cell<u64>,
    /// Bumped whenever something a window draws is another: it draws again.
    drawn: Cell<u64>,
    pub(super) remember: RefCell<remember::Remember>,
    pub(super) ingest: RefCell<ingest::Queue>,
    pub(super) trash: RefCell<trash::Pending>,
    /// What can be undone, for a moment.
    pub(super) undo: RefCell<undo::Undos>,
    pub(super) completing: RefCell<complete::Completing>,
    /// What Copy or Cut took.
    pub(super) clip: RefCell<clip::Clip>,
    /// Items being moved, copied or linked.
    pub(super) moves: RefCell<moves::Moves>,
    pub(super) shelf: RefCell<shelf::Shared>,
    /// Folders being made projects, or taken as the ones they are.
    pub(super) adding: RefCell<Asked<projects::Added>>,
    /// Projects' `.bib` files being written.
    pub(super) exporting: RefCell<Asked<export::Outcome>>,
    /// Lists of references being written to files.
    pub(super) citing: RefCell<Asked<Result<PathBuf, String>>>,
    /// Annotations being written to files, or brought in.
    pub(super) exchanging: RefCell<Asked<exchange::Done>>,
    /// The import from Zotero, or its dialog.
    pub(super) import: RefCell<Option<zotero::Import>>,
}

impl Backend {
    pub fn new(windows: Rc<Windows>) -> Backend {
        // This is the thread that draws.
        lanti_library::guard::hurry();
        let b = Backend {
            windows,
            trace: std::env::var_os(crate::brand::env_var("TRACE")).is_some(),
            known: RefCell::default(),
            known_rev: Cell::new(0),
            open: RefCell::default(),
            viewing: RefCell::default(),
            news: RefCell::default(),
            refusals: Cell::new(0),
            rev: Cell::new(0),
            drawn: Cell::new(0),
            remember: RefCell::default(),
            ingest: RefCell::default(),
            trash: RefCell::default(),
            undo: RefCell::default(),
            completing: RefCell::default(),
            clip: RefCell::default(),
            moves: RefCell::default(),
            shelf: RefCell::default(),
            adding: RefCell::default(),
            exporting: RefCell::default(),
            citing: RefCell::default(),
            exchanging: RefCell::default(),
            import: RefCell::default(),
        };
        b.read_registry();
        b
    }

    /// Something a window draws is another: every window looks.
    pub(super) fn redraw(&self) {
        self.drawn.set(self.drawn.get() + 1);
        // A window alone is the one asking, or the one looking: it draws anyway.
        if self.windows.count() > 1 {
            super::wake();
        }
    }

    pub(super) fn drawn(&self) -> u64 {
        self.drawn.get()
    }

    fn next_rev(&self) -> u64 {
        self.rev.set(self.rev.get() + 1);
        self.rev.get()
    }

    // ---- Windows ----

    /// For window `to`; when it has closed, for the one last used.
    pub(super) fn tell(&self, to: Id, n: News) {
        let to = if self.windows.is_open(to) { to } else { self.windows.last_used().unwrap_or(to) };
        if matches!(n, News::Failed(_) | News::Keyed(_, Err(_)) | News::Named(_, Err(_)) | News::Merged(_, Err(_))) {
            self.refuse();
        }
        self.news.borrow_mut().entry(to).or_default().push_back(n);
        self.redraw();
    }

    /// For every window but `me`, which did it.
    pub(super) fn tell_others(&self, me: Option<Id>, n: impl Fn() -> News) {
        for w in self.windows.all().into_iter().filter(|&w| Some(w) != me) {
            self.tell(w, n());
        }
    }

    pub(super) fn news(&self, me: Id) -> VecDeque<News> {
        self.news.borrow_mut().remove(&me).unwrap_or_default()
    }

    /// Of the news for window `me`, that of what is elsewhere now.
    pub(super) fn elsewhere(&self, me: Id) -> Vec<Rc<Moved>> {
        let mut news = self.news.borrow_mut();
        let mut out = Vec::new();
        if let Some(all) = news.get_mut(&me) {
            all.retain(|n| if let News::Moved(w) = n { out.push(Rc::clone(w)); false } else { true });
        }
        out
    }

    /// `f` of the news no window has heard yet.
    pub(super) fn each_news(&self, f: impl FnMut(&mut News)) {
        self.news.borrow_mut().values_mut().flatten().for_each(f);
    }

    /// Something asked for couldn't be done.
    pub(super) fn refuse(&self) {
        self.refusals.set(self.refusals.get() + 1);
    }

    pub(super) fn refusals(&self) -> u64 {
        self.refusals.get()
    }

    /// Window `id` closed (after `Windows::closed`): what it was waiting for goes on for the one
    /// last used, and the project only it showed is let go of.
    pub(super) fn window_closed(&self, id: Id) {
        self.viewing.borrow_mut().remove(&id);
        self.drop_unseen();
        let Some(to) = self.windows.last_used() else { return };
        self.ingest.borrow_mut().hand_over(id, to);
        self.trash.borrow_mut().hand_over(id, to);
        self.undo.borrow_mut().hand_over(id, to);
        self.moves.borrow_mut().hand_over(id, to);
        self.hand_over_import(id, to);
        self.shelf.borrow_mut().closed(id);
        let left = self.news.borrow_mut().remove(&id).unwrap_or_default();
        for n in left {
            // The rest was about its own tabs.
            if matches!(n, News::Failed(_) | News::Notice(..) | News::Added(_) | News::Left(_) | News::Again(_) | News::Keyed(..) | News::Named(..) | News::Merged(..)) {
                self.tell(to, n);
            }
        }
        self.redraw();
    }

    // ---- The registry ----

    /// The registry again: the projects, global first.
    pub(super) fn read_registry(&self) {
        *self.known.borrow_mut() = projects::read_registry();
        self.known_rev.set(self.known_rev.get() + 1);
        self.redraw();
    }

    pub(super) fn known_rev(&self) -> u64 {
        self.known_rev.get()
    }

    pub(super) fn known(&self) -> Known {
        self.known.borrow().clone()
    }

    /// How a project is named: the registry's name for it, else its folder's.
    pub(super) fn name_of(&self, root: &Path) -> String {
        let known = self.known.borrow();
        known.projects.iter().find(|p| p.path == root).map_or_else(|| projects::project_name(&KnownProject { path: root.to_path_buf(), name: None }), projects::project_name)
    }

    // ---- Projects ----

    /// Window `me` shows the project at `root` from here on: read now, unless another window has
    /// it already.
    pub(super) fn look(&self, me: Id, root: &Path) {
        self.viewing.borrow_mut().insert(me, root.to_path_buf());
        self.drop_unseen();
        let ready = self.open.borrow().get(root).is_some_and(|o| matches!(o.load, Load::Ready) || o.scan.is_some());
        if !ready {
            self.scan(root);
        }
        super::wake();
    }

    fn drop_unseen(&self) {
        let viewing = self.viewing.borrow();
        self.open.borrow_mut().retain(|root, _| viewing.values().any(|v| v == root));
    }

    /// Read the project at `root` again on a thread, where it's open (the watcher saw more than
    /// a few items change): windows go on showing it as it was until then.
    pub(super) fn rescan(&self, root: &Path) {
        if self.open.borrow().get(root).is_some_and(|o| matches!(o.load, Load::Ready)) {
            self.scan(root);
        }
    }

    pub(super) fn scanning(&self, root: &Path) -> bool {
        self.open.borrow().get(root).is_some_and(|o| o.scan.is_some())
    }

    fn scan(&self, root: &Path) {
        let at = root.to_path_buf();
        let job = Job::spawn("library-scan", move || {
            let t0 = rune::time::now();
            let result = read_project(&at);
            Loaded { result, ms: t0.elapsed().as_secs_f64() * 1000.0 }
        });
        {
            let mut open = self.open.borrow_mut();
            let o = open.entry(root.to_path_buf()).or_insert_with(|| Open { load: Load::Loading, data: None, rev: 0, scan: None, watch: watch::Watch::default() });
            if !matches!(o.load, Load::Ready) {
                o.load = Load::Loading;
            }
            // One under way before it has no one listening any more.
            o.scan = Some(Scan { job, touched: Vec::new() });
        }
    }

    /// The project's items, how reading it went, and their revision: `None` while it's first
    /// being read.
    pub(super) fn shown(&self, root: &Path) -> Option<(Option<Rc<Index>>, Load, u64)> {
        let open = self.open.borrow();
        let o = open.get(root).filter(|o| !matches!(o.load, Load::Loading))?;
        Some((o.data.clone(), o.load.clone(), o.rev))
    }

    pub(super) fn rev_of(&self, root: &Path) -> Option<u64> {
        self.open.borrow().get(root).map(|o| o.rev)
    }

    /// The items of the project at `root`, when some window has it open and it is read.
    pub(super) fn data(&self, root: &Path) -> Option<Rc<Index>> {
        self.open.borrow().get(root)?.data.clone()
    }

    /// The projects some window has open that are read, by their roots.
    pub(super) fn projects(&self) -> Vec<(PathBuf, Rc<Index>)> {
        self.open.borrow().iter().filter_map(|(root, o)| Some((root.clone(), Rc::clone(o.data.as_ref()?)))).collect()
    }

    /// Another number whenever some open project's items are others.
    pub(super) fn revision(&self) -> u64 {
        self.rev.get()
    }

    /// `f` of the item in folder `dir` and its row, when its project is open and has it.
    pub fn paper<T>(&self, dir: &Path, f: impl FnOnce(&lanti_library::Item, &Listing) -> T) -> Option<T> {
        let open = self.open.borrow();
        let at = |o: &Open| o.data.as_ref().and_then(|d| Some((Rc::clone(d), d.at(dir)?)));
        // In its own project first: in another it may be shown by a link.
        let (d, i) = open.iter().filter(|(root, _)| dir.starts_with(root)).find_map(|(_, o)| at(o)).or_else(|| open.values().find_map(at))?;
        Some(f(&d.lib.items[i], &d.rows[i]))
    }

    /// The items of `root` whose folders changed read again and put in place.
    pub(super) fn reload(&self, root: &Path, dirs: &[PathBuf]) {
        let Some(project) = self.open.borrow().get(root).and_then(|o| o.data.as_ref()).map(|d| d.lib.project.clone()) else { return };
        if !dirs.is_empty() {
            // An item's new key, or its going, is in the project file too, where it is related:
            // with it, or the old key would be one that is missing until the watcher says.
            if !project.config.related.is_empty()
                && let Ok(now) = Project::open(root, &project.marker)
                && let Some(d) = self.open.borrow_mut().get_mut(root).and_then(|o| o.data.as_mut())
            {
                Rc::make_mut(d).lib.project.config = now.config;
            }
            self.apply(root, read_items(&project, dirs));
        }
    }

    /// Items read again put in place; or the project read whole, when one of them has more to it
    /// than its folder shows: another project's, or links to it that go with it.
    pub(super) fn apply(&self, root: &Path, read: Vec<ReadItem>) {
        let dirs: Vec<PathBuf> = read.iter().map(|(dir, _)| dir.clone()).collect();
        if self.data(root).is_some_and(|d| d.needs_scan(&dirs)) {
            self.rescan(root);
            return;
        }
        let rev = self.next_rev();
        {
            let mut open = self.open.borrow_mut();
            let Some(o) = open.get_mut(root) else { return };
            if let Some(s) = &mut o.scan {
                s.touched.extend(dirs);
            }
            let Some(d) = &mut o.data else { return };
            Rc::make_mut(d).apply(read);
            o.rev = rev;
        }
        self.redraw();
    }

    /// The file of the project at `root` says `cited` of its style now.
    fn cite_as(&self, root: &Path, cited: Cited) {
        let rev = self.next_rev();
        if let Some(o) = self.open.borrow_mut().get_mut(root)
            && let Some(d) = &mut o.data
        {
            Rc::make_mut(d).lib.project.config.cited = cited;
            o.rev = rev;
        }
        self.redraw();
    }

    /// Item folders the app is about to rename, move or send to the trash, wherever they are.
    pub(super) fn own(&self, dirs: impl IntoIterator<Item = PathBuf>) {
        let dirs: Vec<PathBuf> = dirs.into_iter().collect();
        for o in self.open.borrow_mut().values_mut() {
            o.watch.own(dirs.iter().cloned());
        }
    }

    /// `f` of the watcher on the project at `root`, where it's open.
    pub(super) fn with_watch(&self, root: &Path, f: impl FnOnce(&mut watch::Watch)) {
        if let Some(o) = self.open.borrow_mut().get_mut(root) {
            f(&mut o.watch);
        }
    }

    // ---- What the threads finished ----

    /// Once a frame, by any window: what the threads finished taken in, and what is due done.
    /// How long until something is due, when something is.
    pub(super) fn pump(&self) -> Option<Duration> {
        self.landed();
        let watch = self.pump_watch();
        self.pump_remember(Duration::ZERO);
        self.pump_complete();
        let ingest = self.pump_ingest();
        // The trash after the moves: a Delete waits for what is on its way.
        self.pump_moves();
        let trash = self.pump_trash(Duration::ZERO);
        self.pump_shelf();
        let import = self.pump_import();
        watch.into_iter().chain(ingest).chain(trash).chain(import).min()
    }

    /// Projects read on their threads.
    fn landed(&self) {
        let ready: Vec<(PathBuf, Loaded, Vec<PathBuf>)> = {
            let mut open = self.open.borrow_mut();
            let done = |(root, o): (&PathBuf, &mut Open)| {
                // Not read at all: said as the project not opening, never a table that waits.
                let l = o.scan.as_ref()?.job.poll()?.unwrap_or_else(|e| Loaded { result: Err(Unread::Failed { why: errors::why(&e), settings: false }), ms: 0.0 });
                Some((root.clone(), l, o.scan.take()?.touched))
            };
            open.iter_mut().filter_map(done).collect()
        };
        for (root, l, touched) in ready {
            let rev = self.next_rev();
            let mut went = None;
            {
                let mut open = self.open.borrow_mut();
                let Some(o) = open.get_mut(&root) else { continue };
                o.rev = rev;
                match l.result {
                    Ok(d) => {
                        if self.trace {
                            trace(format_args!("{:>7.1} ms library {}: {} items in {:.1} ms", crate::app::process_ms(), if o.data.is_some() { "read again" } else { "scanned" }, d.rows.len(), l.ms));
                        }
                        o.watch.start(&d);
                        // What was renamed or moved since it was read before.
                        went = o.data.as_ref().map(|was| Moved::outside(&root, &d.lib.project.refs_dirs(), Elsewhere::between(was, &d)));
                        o.data = Some(Rc::new(d));
                        o.load = Load::Ready;
                    }
                    Err(e) => {
                        o.data = None;
                        o.watch = watch::Watch::default();
                        o.load = match e {
                            Unread::Missing => Load::Missing(root.clone()),
                            Unread::Failed { why, settings } => Load::Failed { path: root.clone(), why, settings },
                        };
                    }
                }
            }
            if let Some(w) = went {
                self.moved(w);
            }
            self.reload(&root, &touched);
            self.redraw();
        }
    }

    fn pump_watch(&self) -> Option<Duration> {
        let roots: Vec<PathBuf> = self.open.borrow().keys().cloned().collect();
        let mut due = None;
        for root in roots {
            // Hundreds of folders a second: read again once it's over (`pump_import`).
            if self.importing(&root) {
                self.with_watch(&root, watch::Watch::forget);
                continue;
            }
            let act = {
                let mut open = self.open.borrow_mut();
                let Some(o) = open.get_mut(&root) else { continue };
                let (scanning, rev) = (o.scan.is_some(), o.rev);
                o.watch.poll(o.data.as_deref(), rev, scanning, self.trace)
            };
            match act {
                watch::Act::Nothing => {}
                watch::Act::Wait(d) => due = Some(due.map_or(d, |x: Duration| x.min(d))),
                watch::Act::Read(items) => {
                    // Renamed or moved from outside the app (`lib rename`, a file manager).
                    if let Some(d) = self.data(&root) {
                        self.moved(Moved::outside(&root, &d.lib.project.refs_dirs(), Elsewhere::read(&d, &items)));
                    }
                    self.apply(&root, items);
                }
                watch::Act::Rescan => self.rescan(&root),
                watch::Act::Failed(why) => {
                    let to: Vec<Id> = self.viewing.borrow().iter().filter(|(_, r)| **r == root).map(|(w, _)| *w).collect();
                    for w in to {
                        self.tell(w, News::Failed(Failed { title: reader_i18n::t::library_couldnt_watch().to_string(), details: Some(why.clone()), shown: false }));
                    }
                }
            }
        }
        due
    }
}

/// The project at `path` read whole: on the scan's thread. A folder the system keeps the app out
/// of is said to be that, not missing.
fn read_project(path: &Path) -> Result<Index, Unread> {
    let there = match std::fs::metadata(path) {
        Ok(m) => m.is_dir(),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => true,
        Err(_) => false,
    };
    if !there {
        return Err(Unread::Missing);
    }
    let project = Project::open(path, crate::brand::PROJECT_FILE).map_err(|e| match projects::Refused::new(&e, path) {
        Some(r) => Unread::Failed { why: r.words, settings: r.settings },
        None => Unread::Failed { why: errors::why(&e), settings: false },
    })?;
    Ok(Index::new(lanti_library::scan::scan(&project)))
}
