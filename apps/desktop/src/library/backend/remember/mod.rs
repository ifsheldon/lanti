//! What the library remembers outside every project (spec 8), through `lanti-state`: per
//! attachment, by its content hash, where it was read to, its zoom, when it was last opened and
//! its reading status; per item the BibTeX last fetched; the recent searches per project; when
//! each project was first seen.
//!
//! The store is opened once, on a thread of its own after the first frame (opening it takes
//! under a millisecond, making it about 13 ms), and stays on that thread: the UI sends it what to
//! write and never waits for it. What the UI reads (a table row's status, an opening tab's place)
//! comes from a copy of every attachment's row taken when it opened, kept up to date as the UI
//! writes (what a CLI command writes meanwhile shows at the next start). There is one of it for all
//! the windows ([`Remember`], in `backend::Backend`); what each window keeps is which of its tabs are
//! attachments and where they were last saved ([`Reading`]). A store
//! kept busy by another process past the wait (`locked`) or written by a newer build
//! (`newer_schema`) leaves the app without it: everything works, nothing is remembered, and the
//! library says so once. A corrupt file is moved aside and a new one made with what still reads
//! of it, whenever the damage shows: at the start, or when a statement comes upon it
//! (`Keeper::with`). The library says so too.
//!
//! The hash comes from the item's `lock.toml`, so a renamed key, an item moved to another
//! collection or copied into another project keeps its place. An attachment `lock.toml` doesn't
//! hash is hashed once, on the store's thread.
//!
//! An attachment the store has no row for was never opened here, or was in a project before the
//! app first saw it (a library brought from another machine, or built with the CLI): only the first
//! is unread. So its item's `added` decides, against when the store first saw the project.
//!
//! PDFs outside the library are left to the reader's own session, as upstream has it.

#[cfg(not(target_arch = "wasm32"))]
mod keeper;
mod places;
mod searches;

pub use lanti_library::reading::ReadingStatus as Status;
pub use places::{Open, arrived, closing, laying_out, leaving, moved, opening, reloaded, save_all, started_with, tab_hash};
pub use searches::{record_search, search_changed};

#[cfg(not(target_arch = "wasm32"))]
use super::jobs::guarded;
use super::{Backend, News, moved};
use crate::app::App;
use crate::tab::Fit;
use lanti_library::combine::MainPdf;
use lanti_library::reading::StatusChange;
use lanti_library::{kept, reading};
use reader_core::DocLocation;
use rune::Tx;
use rune::time::Instant;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::Duration;

/// How long quitting waits for the store's thread to write what's left.
const QUIT_WAIT: Duration = Duration::from_millis(500);
/// How long the first document waits to be laid out for where it was left: the store has that in a few
/// milliseconds, long before the window can show a page.
const ROWS_WAIT: Duration = Duration::from_millis(100);

/// Where a book is read to: at these words, and how many pages it had as its text was laid out then.
#[derive(Clone, Debug)]
struct InBook {
    at: DocLocation,
    pages: u32,
}

/// What is kept of one attachment.
#[derive(Clone, Debug, Default)]
struct Kept {
    /// The page (0-based) at the top of the view and how far down it the view starts (0..1).
    place: Option<(u32, f32)>,
    /// The same of a book, whose pages are others with the next size of its text.
    book: Option<InBook>,
    zoom: Option<(Fit, f32)>,
    status: Status,
    /// When it was last opened (Unix seconds).
    opened: Option<i64>,
}

impl Kept {
    /// Read to where `there` was, unless it has a place already.
    fn stand_at(&mut self, there: Kept) {
        if self.place.is_none() {
            (self.place, self.book) = (there.place, there.book);
        }
    }
}

#[cfg_attr(target_arch = "wasm32", expect(dead_code, reason = "the browser has no store to send it to"))]
enum Cmd {
    Place(String, u32, f32, Option<InBook>),
    Zoom(String, Fit, f32),
    Status(String, Status),
    Opened(String),
    Keep(Vec<kept::Kept>),
    /// The PDFs `of`, of the project at `root`, are one work's now, whose own is `to`
    /// (`Store::read_as_far`). What that did goes into `stored`.
    ReadAsFar { asked: u64, root: PathBuf, of: Vec<MainPdf>, to: String, stored: Stored },
    /// What went into `stored` is taken back (`Store::read_as_before`). Sent after the other, so
    /// that is done by then.
    ReadAsBefore { asked: u64, to: String, stored: Stored },
    /// Attachments of a project's items, as last read in Zotero.
    #[cfg(not(target_arch = "wasm32"))]
    ReadTo(PathBuf, Vec<lanti_library_zotero::ReadAt>),
    Search(PathBuf, String),
    Searches(PathBuf),
    /// When the store first saw this project; if it never had, now, or the latest `added` in it
    /// (the second value) if later.
    Project(PathBuf, i64),
    Hash(PathBuf),
    /// Everything before it is written: say so.
    Flush(Sender<()>),
}

#[cfg_attr(target_arch = "wasm32", expect(dead_code, reason = "the browser has no store to answer"))]
enum Reply {
    Opened(Vec<(String, Kept)>),
    /// What the store has of those of [`Cmd::ReadTo`] now.
    ReadTo(Vec<(String, Kept)>),
    /// What it has of the one it was asked about, by [`Cmd::ReadAsFar`] or [`Cmd::ReadAsBefore`].
    Status { asked: u64, hash: String, kept: Kept },
    /// The store can't be had: the log says why.
    Unavailable,
    /// It was damaged: a new one is in its place.
    Renewed,
    Searches(PathBuf, Vec<String>),
    FirstSeen(PathBuf, i64),
    Hashed(PathBuf, Option<String>),
}

/// What the store made of a status, once its thread has got to it.
type Stored = Arc<OnceLock<StatusChange>>;

/// Why there is no store.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Without {
    /// None is wanted.
    Off,
    /// There should be one: the person is told, once.
    Failed,
}

#[derive(Default)]
pub struct Remember {
    tx: Option<Sender<Cmd>>,
    rx: Option<Receiver<Reply>>,
    started: bool,
    loaded: bool,
    /// Why the store can't be had, once known; said once.
    unavailable: Option<Without>,
    said: bool,
    /// The store was damaged and a new one made, not said yet.
    renewed: bool,
    kept: HashMap<String, Kept>,
    /// The attachments whose status the store was asked for, each with the number of the last time;
    /// not those that have got another here since.
    asked_status: HashMap<String, u64>,
    questions: u64,
    searches: HashMap<PathBuf, Vec<String>>,
    asked: HashSet<PathBuf>,
    /// When the store first saw each project (Unix seconds), by root, once it has said.
    first_seen: HashMap<PathBuf, i64>,
    seen_asked: HashSet<PathBuf>,
    /// Attachments hashed here (`lock.toml` had no hash), by path.
    hashes: HashMap<PathBuf, String>,
    /// Bumped whenever a reading status, a last opened time or a first pages' answer came in:
    /// what a window shows of them it works out again.
    rev: u64,
}

/// What one window keeps: its tabs on library attachments, and its search.
#[derive(Default)]
pub struct Reading {
    open: HashMap<u64, Open>,
    /// When the search last changed, until it's recorded.
    search_at: Option<Instant>,
    /// The store's `rev` it last took in.
    seen: u64,
}

/// The store, to read from.
pub fn store(s: &App) -> std::cell::Ref<'_, Remember> {
    s.library.backend.remember.borrow()
}

fn store_mut(s: &App) -> std::cell::RefMut<'_, Remember> {
    s.library.backend.remember.borrow_mut()
}

impl Remember {
    fn send(&self, c: Cmd) {
        // Refused: the store's thread has ended, so nothing is kept from here on; `pump_remember`
        // says so, as for a store that couldn't be opened.
        if let Some(tx) = &self.tx {
            tx.send(c).unwrap_or_default();
        }
    }

    /// The status of the attachment `hash` is `st`, here and in the store.
    fn set_status(&mut self, hash: &str, st: Status) {
        self.kept.entry(hash.to_string()).or_default().status = st;
        self.asked_status.remove(hash);
        self.rev += 1;
        self.send(Cmd::Status(hash.to_string(), st));
    }

    /// The number of a question to the store about the status of `hash`: only the answer to the last
    /// one counts.
    fn ask_status(&mut self, hash: &str) -> u64 {
        self.questions += 1;
        self.asked_status.insert(hash.to_string(), self.questions);
        self.questions
    }

    /// The reading status of the attachment with this hash, its item in the project at `root`
    /// and added at `added` (as `metadata.toml` has it): the store's when it has a row, else
    /// the rule's ([`reading::reading_status`]). `None` until both are known, and always without the store.
    pub fn status(&self, root: &Path, hash: &str, added: Option<&str>) -> Option<Status> {
        self.status_since(root, hash, added.and_then(lanti_library::time::parse_utc))
    }

    /// The same, with when it was added in Unix seconds.
    fn status_since(&self, root: &Path, hash: &str, added: Option<i64>) -> Option<Status> {
        if !self.loaded {
            return None;
        }
        if let Some(k) = self.kept.get(hash) {
            return Some(k.status);
        }
        Some(reading::reading_status(None, added, *self.first_seen.get(root)?))
    }

    /// The hash of the item's main attachment: `lock.toml`'s, else the one worked out here.
    pub fn hash_of<'a>(&'a self, item: &'a lanti_library::Item) -> Option<&'a str> {
        item.main_hash().or_else(|| self.hashes.get(&item.dir.join(item.main_attachment()?)).map(String::as_str))
    }

    /// The status of an item in the project at `root` ([`item_status`]).
    pub fn item_status(&self, root: &Path, item: &lanti_library::Item) -> Option<Status> {
        self.status(root, self.hash_of(item)?, item.added.as_deref())
    }

    /// When the item's paper was last opened (Unix seconds): the Last read column.
    pub fn last_read(&self, item: &lanti_library::Item) -> Option<i64> {
        self.opened_at(self.hash_of(item)?)
    }

    /// When the attachment with this hash was last opened (Unix seconds).
    pub fn opened_at(&self, hash: &str) -> Option<i64> {
        self.kept.get(hash)?.opened
    }

    /// The page (0-based) the attachment with this hash was left at; of a book, out of how many, which
    /// its first page doesn't tell.
    pub fn page(&self, hash: &str) -> Option<(u32, Option<u32>)> {
        let k = self.kept.get(hash)?;
        k.place.map(|(page, _)| (page, k.book.as_ref().map(|b| b.pages)))
    }

    /// When the store first saw the project at `root`, asking it the first time (with `latest`,
    /// the latest `added` in it as far as known).
    pub fn first_seen(&mut self, root: &Path, latest: impl FnOnce() -> i64) -> Option<i64> {
        if let Some(t) = self.first_seen.get(root) {
            return Some(*t);
        }
        if self.available() && self.seen_asked.insert(root.to_path_buf()) {
            self.send(Cmd::Project(root.to_path_buf(), latest()));
        }
        None
    }

    /// The project's recent searches, the latest first.
    pub fn searches(&self, project: &Path) -> &[String] {
        self.searches.get(project).map_or(&[], Vec::as_slice)
    }

    /// Whether the store is (or may yet be) there: what's written goes somewhere.
    pub fn available(&self) -> bool {
        self.unavailable.is_none()
    }
}

impl Remember {
    /// Start the store's thread, once, after the first frame. Headless runs leave it alone unless
    /// asked (`on`: `READER_SESSION`, as for the session).
    fn start(&mut self, on: bool) {
        if std::mem::replace(&mut self.started, true) {
            return;
        }
        if !on {
            self.unavailable = Some(Without::Off);
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (tx, rx) = channel();
            let (rtx, rrx) = channel();
            let path = lanti_state::default_path(crate::brand::BUNDLE_ID);
            if std::thread::Builder::new().name("state-store".into()).spawn(move || {
                // Its end lets go of `rtx`, which `pump_remember` sees once it's woken.
                if guarded(|| keeper::worker(path, rx, rtx)).is_err() {
                    crate::library::wake();
                }
            }).is_ok() {
                self.tx = Some(tx);
                self.rx = Some(rrx);
            } else {
                self.unavailable = Some(Without::Failed);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.unavailable = Some(Without::Off);
        }
    }

    /// The app quitting: the store's thread is given a moment to write what it was sent.
    pub fn flush(&self) {
        if let Some(tx) = &self.tx {
            let (done, wait) = channel();
            if tx.send(Cmd::Flush(done)).is_ok() && wait.recv_timeout(QUIT_WAIT).is_err() {
                // The window is going: there is no one left to tell but the log.
                tracing::warn!("quitting before the app's state store had written everything: the last reading places may not be kept");
            }
        }
    }

    /// Items are elsewhere: the hashes worked out here go with their files, or the next paper at
    /// one's path would have its status and place.
    pub fn follow(&mut self, moved: &moved::Moved) {
        self.hashes = std::mem::take(&mut self.hashes).into_iter().map(|(p, h)| (moved.path(&p).unwrap_or(p), h)).collect();
    }

    /// The attachment known by `hash` is being opened: read now, and reading if it was unread.
    /// `fresh`: its status when the store has no row for it. What is kept of it, after.
    fn opened(&mut self, hash: &str, fresh: Option<Status>) -> Kept {
        self.send(Cmd::Opened(hash.to_string()));
        let k = self.kept.entry(hash.to_string()).or_insert_with(|| Kept { status: fresh.unwrap_or_default(), ..Kept::default() });
        k.opened = Some(lanti_library::time::now());
        let first = k.status == Status::Unread;
        if first {
            k.status = Status::Reading;
        }
        let k = k.clone();
        // An unread one becomes reading. One that was there before the project was first seen
        // stays read, written as such: the row `Opened` makes would otherwise say unread.
        if first || fresh == Some(Status::Read) {
            self.set_status(hash, k.status);
        }
        self.rev += 1;
        k
    }
}

/// The hash a table row's reading status is kept under: its main attachment's
/// (`Item::main_attachment`), as `lock.toml` has it (an attachment not hashed there has none
/// until it is opened).
pub fn item_hash(s: &App, item: &lanti_library::Item) -> Option<String> {
    store(s).hash_of(item).map(str::to_string)
}

/// The reading status of a table row's item (its main attachment's, `Remember::hash_of`), the item in
/// the open project. `None` while it isn't known (the store's rows, or when it first saw the
/// project, not in yet), when the attachment has no hash yet, and without the store.
pub fn item_status(s: &App, item: &lanti_library::Item) -> Option<Status> {
    store(s).item_status(&s.library.data.as_ref()?.lib.project.root, item)
}

/// Whether every one of `items` is read, of those whose status is known (`item_status`); `None`
/// when none is.
pub fn all_read(s: &App, items: &[&lanti_library::Item]) -> Option<bool> {
    items.iter().filter_map(|i| item_status(s, i)).map(|st| st == Status::Read).reduce(|a, b| a && b)
}

impl Backend {
    /// The store's answers, the first of them waited for that long.
    pub(super) fn pump_remember(&self, wait: Duration) {
        let mut r = self.remember.borrow_mut();
        let mut replies: Vec<Reply> = Vec::new();
        if !wait.is_zero() && let Some(rx) = &r.rx {
            replies.extend(rx.recv_timeout(wait));
        }
        while let Some(rx) = &r.rx {
            match rx.try_recv() {
                Ok(reply) => replies.push(reply),
                Err(TryRecvError::Empty) => break,
                // The store's thread ends before the app only by a panic: whoever waits for what it
                // knew goes on without it.
                Err(TryRecvError::Disconnected) => {
                    r.rx = None;
                    replies.push(Reply::Unavailable);
                }
            }
        }
        let some = !replies.is_empty();
        for reply in replies {
            match reply {
                Reply::Opened(kept) => {
                    // A place the UI saved meanwhile is newer than the one read.
                    for (h, k) in kept {
                        match r.kept.get_mut(&h) {
                            Some(ui) => {
                                ui.zoom = ui.zoom.or(k.zoom);
                                ui.status = k.status;
                                ui.opened = ui.opened.max(k.opened);
                                ui.stand_at(k);
                            }
                            None => {
                                r.kept.insert(h, k);
                            }
                        }
                    }
                    r.loaded = true;
                }
                Reply::ReadTo(kept) => {
                    // One known here is as the UI left it, perhaps since that was sent.
                    for (h, k) in kept {
                        match r.kept.get_mut(&h) {
                            Some(ui) => ui.stand_at(k),
                            None => {
                                r.kept.insert(h, k);
                            }
                        }
                    }
                }
                Reply::Status { asked, hash, kept } => {
                    if r.asked_status.get(&hash) == Some(&asked) {
                        r.asked_status.remove(&hash);
                        r.kept.entry(hash).and_modify(|ui| ui.status = kept.status).or_insert(kept);
                    }
                }
                Reply::FirstSeen(root, t) => {
                    r.first_seen.insert(root, t);
                }
                Reply::Unavailable => r.unavailable = Some(Without::Failed),
                Reply::Renewed => r.renewed = true,
                Reply::Searches(p, list) => {
                    r.searches.insert(p, list);
                }
                Reply::Hashed(path, h) => {
                    if let Some(h) = h {
                        r.hashes.insert(path, h);
                    }
                }
            }
        }
        // Said once, quietly: a neutral notice, no error (nothing is lost but convenience).
        let say = r.unavailable.is_some_and(|why| !std::mem::replace(&mut r.said, true) && why != Without::Off);
        let renewed = std::mem::take(&mut r.renewed);
        if some {
            r.rev += 1;
        }
        drop(r);
        if some {
            self.redraw();
        }
        if renewed && let Some(w) = self.windows.last_used() {
            self.tell(w, News::Notice(reader_i18n::t::library_remembering_anew().to_string(), None));
        }
        if say && let Some(w) = self.windows.last_used() {
            self.tell(w, News::Notice(reader_i18n::t::library_not_remembering().to_string(), None));
        }
    }
}

/// Once a frame (after `Backend::pump`): what the store said taken in; tabs' places saved, at most
/// once a second each; a search left still recorded.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    store_mut(s).start(s.use_session());
    let mut changed = false;
    let rev = store(s).rev;
    if s.library.reading.seen != rev {
        s.library.reading.seen = rev;
        places::hashed(s);
        s.library.reads_changed();
        changed = true;
    }
    places::save_due(s, tx);
    // When the store first saw the open project: asked as soon as it's open, so that is when.
    // An item stamped later than that by a clock ahead of this one was there too: the latest
    // `added` moves it on (5000 items: 0.56 ms, median of five, once a project).
    if let Some(d) = s.library.data.as_ref() {
        let latest = || reading::latest_added(d.lib.items.iter().map(|i| i.added.as_deref()));
        let mut r = store_mut(s);
        r.first_seen(&d.lib.project.root, latest);
        // The project's recent searches, asked for once.
        if r.available() && !r.asked.contains(&d.lib.project.root) {
            r.asked.insert(d.lib.project.root.clone());
            r.send(Cmd::Searches(d.lib.project.root.clone()));
        }
    }
    searches::poll(s, tx);
    changed
}

/// Set an attachment's reading status (the details pane's and the row menu's Mark as read/unread).
pub fn set_status(s: &mut App, hash: &str, st: Status) {
    put_status(&s.library.backend, hash, st);
}

pub fn put_status(b: &Backend, hash: &str, st: Status) {
    b.remember.borrow_mut().set_status(hash, st);
    b.redraw();
}

/// How far the PDF of a merge's one has been read, to be taken back with the merge.
#[derive(Clone)]
pub struct AsFar {
    pdf: String,
    /// What the copy here made of it; none when that knew nothing.
    here: Option<StatusChange>,
    stored: Stored,
}

/// The PDFs `of`, of the project at `root`, are one work's now, whose own is `to`: that has been read
/// as far as any of them was. That is the store's to say (`Store::read_as_far`), for a command may
/// have written there what the copy here doesn't know of. Until its answer is in, and where there is
/// no store, what the copy makes of it shows.
pub fn read_as_far(b: &Backend, root: &Path, of: Vec<MainPdf>, to: String) -> AsFar {
    let mut r = b.remember.borrow_mut();
    let status = |p: &MainPdf| r.status_since(root, &p.hash, p.added);
    let was = of.iter().find(|p| p.hash == to).and_then(status);
    let here = was.map(|was| StatusChange { was, now: of.iter().filter_map(status).max().unwrap_or(was) });
    if let Some(c) = here {
        r.kept.entry(to.clone()).or_default().status = c.now;
        r.rev += 1;
    }
    let done = AsFar { pdf: to.clone(), here, stored: Stored::default() };
    let asked = r.ask_status(&to);
    r.send(Cmd::ReadAsFar { asked, root: root.to_path_buf(), of, to, stored: Arc::clone(&done.stored) });
    drop(r);
    b.redraw();
    done
}

/// That is taken back, unless the PDF has got another status since.
pub fn read_as_before(b: &Backend, done: &AsFar) {
    let mut r = b.remember.borrow_mut();
    if let Some(c) = done.stored.get().or(done.here.as_ref())
        && let Some(k) = r.kept.get_mut(&done.pdf).filter(|k| k.status == c.now)
    {
        k.status = c.was;
        r.rev += 1;
    }
    let asked = r.ask_status(&done.pdf);
    r.send(Cmd::ReadAsBefore { asked, to: done.pdf.clone(), stored: Arc::clone(&done.stored) });
    drop(r);
    b.redraw();
}

/// What an operation on a project's items makes of what is kept of them.
pub fn keep(b: &Backend, kept: Vec<kept::Kept>) {
    if !kept.is_empty() {
        b.remember.borrow().send(Cmd::Keep(kept));
    }
}

/// Where an import's files were last read to in Zotero, their items now in the project at `root`:
/// the store's to decide (`Store::read_to`), for a command may have written there what the copy
/// here doesn't know of. Its answer is what the copy shows ([`Reply::ReadTo`]).
#[cfg(not(target_arch = "wasm32"))]
pub fn read_to(b: &Backend, root: &Path, report: &lanti_library_zotero::Report) {
    let pages: Vec<_> = report.items.iter().flat_map(|i| &i.pages).cloned().collect();
    if !pages.is_empty() {
        b.remember.borrow().send(Cmd::ReadTo(root.to_path_buf(), pages));
    }
}
