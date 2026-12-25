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
//! the windows ([`Remember`], in `back::Back`); what each window keeps is which of its tabs are
//! attachments and where they were last saved ([`Reading`]). A store
//! kept busy by another process past the wait (`locked`) or written by a newer build
//! (`newer_schema`) leaves the app without it: everything works, nothing is remembered, and the
//! library says so once. A corrupt file is moved aside and a new one made with what still reads
//! of it, whenever the damage shows: at the start, or when a statement comes upon it
//! ([`Keeper::with`]). The library says so too.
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

use super::back::{Back, News};
#[cfg(not(target_arch = "wasm32"))]
use super::jobs::guarded;
use crate::app::App;
use crate::tab::{Fit, Restore, Tab};
use lanti_library::reading;
pub use lanti_library::reading::ReadingStatus as Status;
use rune::Tx;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use rune::time::Instant;
use std::time::Duration;

/// Where reading is saved at most this often (and when the tab closes or the app quits).
const EVERY: Duration = Duration::from_secs(1);
/// A search left this long with results counts as used, and goes in the recent ones.
const STILL: Duration = Duration::from_secs(3);
/// How long quitting waits for the store's thread to write what's left.
const QUIT_WAIT: Duration = Duration::from_millis(500);

/// What is kept of one attachment.
#[derive(Clone, Copy, Debug, Default)]
struct Kept {
    /// The page (0-based) at the top of the view and how far down it the view starts (0..1).
    place: Option<(u32, f32)>,
    zoom: Option<(Fit, f32)>,
    status: Status,
    /// When it was last opened (Unix seconds).
    opened: Option<i64>,
}

/// A view's camera as kept: page, offset, fit, zoom.
type Camera = (u32, f32, Fit, f32);

/// A library attachment open in a tab.
pub struct Open {
    path: PathBuf,
    hash: Option<String>,
    /// Its place from the store goes into the view when it lands (an open, not a session's tab).
    restore: bool,
    /// Recorded as opened (once its hash and the store's rows are known).
    seen: bool,
    sent: Option<Camera>,
    sent_at: Option<Instant>,
}

#[cfg_attr(target_arch = "wasm32", expect(dead_code, reason = "the browser has no store to send it to"))]
enum Cmd {
    Place(String, u32, f32),
    Zoom(String, Fit, f32),
    Status(String, Status),
    Opened(String),
    Fetched(PathBuf, String, String),
    Renamed(PathBuf, String, String),
    Forget(PathBuf, String),
    /// An item copied or moved into another project: (from, old key, to, new key, moved).
    Carried(PathBuf, String, PathBuf, String, bool),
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
    /// The store can't be had (its error code).
    Unavailable(&'static str),
    /// It was damaged: a new one is in its place.
    Renewed,
    Searches(PathBuf, Vec<String>),
    FirstSeen(PathBuf, i64),
    Hashed(PathBuf, Option<String>),
}

#[derive(Default)]
pub struct Remember {
    tx: Option<Sender<Cmd>>,
    rx: Option<Receiver<Reply>>,
    started: bool,
    loaded: bool,
    /// Why the store can't be had, once known; said once.
    unavailable: Option<&'static str>,
    said: bool,
    /// The store was damaged and a new one made, not said yet.
    renewed: bool,
    kept: HashMap<String, Kept>,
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
pub(super) fn store(s: &App) -> std::cell::Ref<'_, Remember> {
    s.library.back.remember.borrow()
}

fn store_mut(s: &App) -> std::cell::RefMut<'_, Remember> {
    s.library.back.remember.borrow_mut()
}

impl Remember {
    fn send(&self, c: Cmd) {
        // Refused: the store's thread has ended, so nothing is kept from here on; `pump_remember`
        // says so, as for a store that couldn't be opened.
        if let Some(tx) = &self.tx {
            tx.send(c).unwrap_or_default();
        }
    }

    /// The reading status of the attachment with this hash, its item in the project at `root`
    /// and added at `added` (as `metadata.toml` has it): the store's when it has a row, else
    /// the rule's ([`reading::reading_status`]). `None` until both are known, and always without the store.
    pub(super) fn status(&self, root: &Path, hash: &str, added: Option<&str>) -> Option<Status> {
        if !self.loaded {
            return None;
        }
        if let Some(k) = self.kept.get(hash) {
            return Some(k.status);
        }
        Some(reading::reading_status(None, added.and_then(lanti_library::time::parse_utc), *self.first_seen.get(root)?))
    }

    /// The hash of the item's main attachment: `lock.toml`'s, else the one worked out here.
    pub(super) fn hash_of<'a>(&'a self, item: &'a lanti_library::Item) -> Option<&'a str> {
        item.main_hash().or_else(|| self.hashes.get(&item.dir.join(item.main_attachment()?)).map(String::as_str))
    }

    /// When the item's paper was last opened (Unix seconds): the Last read column.
    pub fn last_read(&self, item: &lanti_library::Item) -> Option<i64> {
        self.opened_at(self.hash_of(item)?)
    }

    /// When the attachment with this hash was last opened (Unix seconds).
    pub(super) fn opened_at(&self, hash: &str) -> Option<i64> {
        self.kept.get(hash)?.opened
    }

    /// The page (0-based) the attachment with this hash was left at.
    pub(super) fn page(&self, hash: &str) -> Option<u32> {
        self.kept.get(hash)?.place.map(|(page, _)| page)
    }

    /// When the store first saw the project at `root`, asking it the first time (with `latest`,
    /// the latest `added` in it as far as known).
    pub(super) fn first_seen(&mut self, root: &Path, latest: impl FnOnce() -> i64) -> Option<i64> {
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

/// The open store, on its thread.
#[cfg(not(target_arch = "wasm32"))]
struct Keeper {
    /// `None` once it can't be had.
    store: Option<lanti_state::Store>,
    /// It was damaged and has been replaced in this run. Once: a new one damaged as well is the
    /// disk's doing, and another wouldn't last either.
    renewed: bool,
    tx: Sender<Reply>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Keeper {
    fn open(path: Option<PathBuf>, tx: Sender<Reply>) -> Keeper {
        let mut k = Keeper { store: None, renewed: false, tx };
        match path.ok_or_else(|| lanti_state::Error::new("io", "no state folder")).and_then(|p| lanti_state::Store::open_or_reset(&p)) {
            Ok((s, moved)) => {
                k.store = Some(s);
                if let Some(m) = moved {
                    k.renew(&m);
                }
            }
            Err(e) => k.lost(&e),
        }
        k
    }

    fn reply(&self, r: Reply) {
        // Not sent: the window has closed its end (it is quitting).
        if self.tx.send(r).is_ok() {
            super::wake();
        }
    }

    fn renew(&mut self, moved: &Path) {
        tracing::warn!("the app's state store was damaged: moved aside to {}, starting a new one", moved.display());
        self.renewed = true;
        self.reply(Reply::Renewed);
    }

    fn lost(&mut self, e: &lanti_state::Error) {
        tracing::warn!("running without the app's state store ({}): {e}", e.code);
        self.store = None;
        self.reply(Reply::Unavailable(if e.code == "locked" || e.code == "newer_schema" { e.code } else { "io" }));
    }

    /// `f` on the store: `None` without one, or when it fails, which the log says (`what`: what
    /// it was about). When it comes upon damage the store is replaced, and `f` done on the new one.
    fn with<T>(&mut self, what: &str, f: impl Fn(&lanti_state::Store) -> lanti_state::Result<T>) -> Option<T> {
        let mut r = f(self.store.as_ref()?);
        if let Err(e) = &r
            && e.code == "corrupt"
        {
            tracing::warn!("{what} in the app's state store: {e}");
            if self.renewed {
                self.lost(e);
                return None;
            }
            match self.store.take()?.reset() {
                Ok((s, moved)) => {
                    let path = moved.unwrap_or_else(|| s.path().to_path_buf());
                    r = f(&s);
                    self.store = Some(s);
                    self.renew(&path);
                }
                Err(e) => {
                    self.lost(&e);
                    return None;
                }
            }
        }
        r.inspect_err(|e| tracing::warn!("{what} in the app's state store: {e}")).ok()
    }
}

/// The store's thread: open it, hand the UI every attachment's row, then write what it's sent.
/// Without the store it goes on for the hashes, which still serve the table.
#[cfg(not(target_arch = "wasm32"))]
fn worker(path: Option<PathBuf>, rx: Receiver<Cmd>, tx: Sender<Reply>) {
    use lanti_state::{Position, Store, Zoom};
    let fit = |f: Fit| lanti_state::Fit::parse(f.as_str()).unwrap_or(lanti_state::Fit::Width);
    let mut k = Keeper::open(path, tx);
    let t0 = rune::time::Instant::now();
    if let Some(all) = k.with("reading places and statuses", Store::attachments) {
        let kept: Vec<_> = all
            .into_iter()
            .map(|a| (a.hash, Kept { place: a.position.map(|p| (p.page, p.offset)), zoom: a.zoom.map(|z| (Fit::parse(z.fit.as_str()), z.factor)), status: a.status, opened: a.opened_at }))
            .collect();
        tracing::debug!("state store: {} attachments read in {:.1} ms", kept.len(), t0.elapsed().as_secs_f64() * 1000.0);
        k.reply(Reply::Opened(kept));
    } else if k.store.is_some() {
        // It opened and doesn't read, though not for damage: nothing is known, and writing goes on.
        k.reply(Reply::Opened(Vec::new()));
    }
    while let Ok(c) = rx.recv() {
        // What is written answers nothing: `with` has said what went wrong.
        match c {
            Cmd::Place(h, page, offset) => k.with("a reading position", |s| s.set_position(&h, Position { page, offset })),
            Cmd::Zoom(h, f, factor) => k.with("a zoom", |s| s.set_zoom(&h, Zoom { fit: fit(f), factor })),
            Cmd::Status(h, st) => k.with("a reading status", |s| s.set_status(&h, st)),
            Cmd::Opened(h) => k.with("when an attachment was opened", |s| s.mark_opened(&h)),
            Cmd::Fetched(p, key, bib) => k.with("the fetched BibTeX", |s| s.set_fetched(&p, &key, &bib)),
            Cmd::Renamed(p, old, new) => k.with("a renamed key", |s| s.rename_item(&p, &old, &new).map(drop)),
            Cmd::Forget(p, key) => k.with("a deleted item", |s| s.forget_item(&p, &key).map(drop)),
            Cmd::Carried(from, old, to, new, moved) => k.with("a copied item's fetched BibTeX", |s| s.carry_item(&from, &old, &to, &new, moved)),
            Cmd::Search(p, q) => k.with("a search", |s| s.record_search(&p, &q)),
            Cmd::Searches(p) => k.with("the recent searches", |s| s.recent_searches(&p)).map(|list| k.reply(Reply::Searches(p, list))),
            Cmd::Project(p, latest) => k.with("when a project was first seen", |s| s.first_seen(&p, latest)).map(|t| k.reply(Reply::FirstSeen(p, t))),
            Cmd::Hash(p) => {
                let hash = lanti_library::lock::hash_file(&p).inspect_err(|e| tracing::warn!("couldn't hash {}: {e}", p.display())).ok();
                k.reply(Reply::Hashed(p, hash));
                None
            }
            // Refused: quitting has waited long enough and gone.
            Cmd::Flush(done) => done.send(()).ok(),
        };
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
            self.unavailable = Some("off");
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (tx, rx) = channel();
            let (rtx, rrx) = channel();
            let path = lanti_state::default_path(crate::brand::BUNDLE_ID);
            if std::thread::Builder::new().name("state-store".into()).spawn(move || {
                // Its end lets go of `rtx`, which `pump_remember` sees once it's woken.
                if guarded(|| worker(path, rx, rtx)).is_err() {
                    super::wake();
                }
            }).is_ok() {
                self.tx = Some(tx);
                self.rx = Some(rrx);
            } else {
                self.unavailable = Some("io");
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.unavailable = Some("off");
        }
    }

    /// The app quitting: the store's thread is given a moment to write what it was sent.
    pub(super) fn flush(&self) {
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
    pub(super) fn went(&mut self, w: &super::went::Went) {
        self.hashes = std::mem::take(&mut self.hashes).into_iter().map(|(p, h)| (w.path(&p).unwrap_or(p), h)).collect();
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
        let k = *k;
        // An unread one becomes reading. One that was there before the project was first seen
        // stays read, written as such: the row `Opened` makes would otherwise say unread.
        if first || fresh == Some(Status::Read) {
            self.send(Cmd::Status(hash.to_string(), k.status));
        }
        self.rev += 1;
        k
    }
}

/// The hash of a library attachment: its `lock.toml` entry's, else one worked out here before.
fn hash_of(s: &App, path: &Path) -> Option<String> {
    if let Some(h) = store(s).hashes.get(path) {
        return Some(h.clone());
    }
    let (dir, file) = super::annotations::attachment_of(path)?;
    let text = std::fs::read_to_string(dir.join(lanti_library::item::LOCK_FILE)).ok()?;
    lanti_library::Lock::parse(&text).ok()?.get(&file)?.hash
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
    let root = &s.library.data.as_ref()?.lib.project.root;
    let r = store(s);
    r.status(root, r.hash_of(item)?, item.added.as_deref())
}

/// Whether every one of `items` is read, of those whose status is known (`item_status`); `None`
/// when none is.
pub fn all_read(s: &App, items: &[&lanti_library::Item]) -> Option<bool> {
    items.iter().filter_map(|i| item_status(s, i)).map(|st| st == Status::Read).reduce(|a, b| a && b)
}

/// What decides the status of an attachment the store has no row for ([`reading::reading_status`]): the root of
/// its item's project, as rows are keyed (the open project's root when it's in it), and the
/// item's `added` (Unix seconds), read from its `metadata.toml` now.
fn origin(s: &App, path: &Path) -> Option<(PathBuf, Option<i64>)> {
    let (dir, _) = super::annotations::attachment_of(path)?;
    let added = std::fs::read_to_string(dir.join(lanti_library::item::METADATA_FILE))
        .ok()
        .and_then(|t| lanti_library::Metadata::parse(&t).ok())
        .and_then(|m| m.added())
        .and_then(|a| lanti_library::time::parse_utc(&a));
    // `attachment_of` gives the real path; the open project's root may be spelled otherwise.
    let open = s.library.data.as_ref().map(|d| &d.lib.project.root).filter(|r| r.canonicalize().is_ok_and(|c| dir.starts_with(c)));
    let root = match open {
        Some(r) => r.clone(),
        None => lanti_library::Project::find(&dir, crate::brand::PROJECT_FILE).ok()?.root,
    };
    Some((root, added))
}

/// A tab for a library attachment opening (`App::open_path`, before the document is read): what
/// the store has of it goes into its view, and it's recorded as opened.
pub fn opening(s: &mut App) {
    let Some(t) = s.tabs.last() else { return };
    let (id, path) = (t.id, t.path.clone());
    if super::annotations::attachment_of(&path).is_none() {
        return;
    }
    store_mut(s).start(s.use_session());
    follow(s, id, path);
}

/// Tab `id` shows the library attachment at `path`: its place from the store, and kept from here.
fn follow(s: &mut App, id: u64, path: PathBuf) {
    let hash = hash_of(s, &path);
    s.library.reading.open.insert(id, Open { path: path.clone(), hash: hash.clone(), restore: true, seen: false, sent: None, sent_at: None });
    match hash {
        Some(h) => opened(s, id, &h),
        None => store(s).send(Cmd::Hash(path)),
    }
}

/// The attachment in tab `id` is known by `hash`: recorded as opened (unread becomes reading), and
/// its place put into the view if it hasn't been laid out yet.
fn opened(s: &mut App, id: u64, hash: &str) {
    let (ready, available, row) = {
        let r = store(s);
        (r.loaded || !r.available(), r.available(), r.kept.contains_key(hash))
    };
    // Until the store's rows are in, what it has isn't known: this runs again when they land.
    if !ready {
        return;
    }
    let Some(path) = s.library.reading.open.get(&id).filter(|o| !o.seen).map(|o| o.path.clone()) else { return };
    // No row: its status is the rule's, which may wait for when the store first saw the project
    // (this runs again when that lands). Unknowable (no project found): read, as with no `added`.
    let mut fresh = None;
    if available && !row {
        fresh = Some(match origin(s, &path) {
            // A project that isn't open: its items aren't at hand, so no latest `added`.
            Some((root, added)) => match store_mut(s).first_seen(&root, || 0) {
                Some(seen) => reading::reading_status(None, added, seen),
                None => return,
            },
            None => Status::Read,
        });
    }
    let k = store_mut(s).opened(hash, fresh);
    s.library.back.redraw();
    let Some(o) = s.library.reading.open.get_mut(&id) else { return };
    o.seen = true;
    if !std::mem::replace(&mut o.restore, false) {
        return;
    }
    let Some(t) = s.tabs.iter_mut().find(|t| t.id == id) else { return };
    if t.view.placed {
        return;
    }
    if let Some((page, offset)) = k.place {
        let mut r = t.view.restore.unwrap_or(Restore { page: 0, page_offset: 0.0, zoom: 1.0, per_row: 1, per_row_locked: false, cover: None, r2l: None });
        (r.page, r.page_offset) = (page as usize, offset.clamp(0.0, 1.0));
        if let Some((fit, zoom)) = k.zoom {
            r.zoom = zoom;
            t.view.fit = fit;
        }
        t.view.restore = Some(r);
    }
}

/// Tabs whose attachment's opening waited for the store (its rows, or when it first saw a
/// project): recorded now.
fn retry(s: &mut App) {
    let waiting: Vec<(u64, String)> = s.library.reading.open.iter().filter(|(_, o)| !o.seen).filter_map(|(id, o)| o.hash.clone().map(|h| (*id, h))).collect();
    for (id, h) in waiting {
        opened(s, id, &h);
    }
}

/// Where tab `t` is, as kept: none until its document is laid out.
fn camera(s: &App, t: &Tab) -> Option<Camera> {
    use crate::layout::GAP;
    let v = &t.view;
    if v.layout.is_empty() || !v.placed {
        return None;
    }
    let viewport = if v.viewport[0] > 0.0 { v.viewport } else { s.viewport };
    let grid = v.layout.arrange.grid();
    let (page, offset) = if let Some(k) = crate::reading::kept_place(t) {
        k
    } else if grid {
        (v.current_page(viewport), 0.0)
    } else {
        let p = v.layout.page_at(v.scroll[1] + GAP);
        let h = v.layout.sizes[p].h * v.layout.zoom + GAP;
        (p, ((v.scroll[1] - (v.layout.tops[p] - GAP)) / h).clamp(0.0, 1.0))
    };
    let (zoom, fit) = v.back.filter(|_| grid).map_or((v.layout.zoom, v.fit), |b| (b.1, b.2));
    // As the person reads it (`View::user_zoom`), not of the view's points, which the system's text
    // size changes: what `Restore` takes.
    let zoom = if zoom.is_finite() && zoom > 0.0 { zoom * crate::tab::sanitize_ui_scale(v.ui_scale) } else { 1.0 };
    Some((u32::try_from(page).unwrap_or(u32::MAX), offset, fit, zoom))
}

/// Send tab `id`'s place if it moved since it was last sent.
fn save(s: &mut App, id: u64) {
    let Some(t) = s.tabs.iter().find(|t| t.id == id) else { return };
    let Some(cam) = camera(s, t) else { return };
    let Some(o) = s.library.reading.open.get_mut(&id) else { return };
    let Some(h) = o.hash.clone() else { return };
    // Not before the stored place was put in (or found missing): the view's first place isn't
    // the reader's, and would overwrite theirs.
    if !o.seen || o.sent == Some(cam) {
        return;
    }
    o.sent = Some(cam);
    o.sent_at = Some(Instant::now());
    let mut r = store_mut(s);
    let k = r.kept.entry(h.clone()).or_default();
    k.place = Some((cam.0, cam.1));
    k.zoom = Some((cam.2, cam.3));
    r.send(Cmd::Place(h.clone(), cam.0, cam.1));
    r.send(Cmd::Zoom(h, cam.2, cam.3));
}

/// Tab `i` closing: its place now.
pub fn closing(s: &mut App, i: usize) {
    leaving(s, i);
}

/// The same, for a tab going to another window, which goes on keeping its place (`arrived`).
pub fn leaving(s: &mut App, i: usize) -> Option<Open> {
    let id = s.tabs.get(i)?.id;
    save(s, id);
    s.library.reading.open.remove(&id)
}

/// Tab `id` came from another window, which kept `open` of it.
pub fn arrived(s: &mut App, id: u64, open: Open) {
    s.library.reading.open.insert(id, open);
}

/// The window closing, or the app quitting: every tab's place.
pub(super) fn save_all(s: &mut App) {
    let ids: Vec<u64> = s.library.reading.open.keys().copied().collect();
    for id in ids {
        save(s, id);
    }
}

impl Back {
    /// The store's answers.
    pub(super) fn pump_remember(&self) {
        let mut r = self.remember.borrow_mut();
        let mut replies: Vec<Reply> = Vec::new();
        while let Some(rx) = &r.rx {
            match rx.try_recv() {
                Ok(reply) => replies.push(reply),
                Err(TryRecvError::Empty) => break,
                // The store's thread ends before the app only by a panic: whoever waits for what it
                // knew goes on without it.
                Err(TryRecvError::Disconnected) => {
                    r.rx = None;
                    replies.push(Reply::Unavailable("io"));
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
                                ui.place = ui.place.or(k.place);
                                ui.zoom = ui.zoom.or(k.zoom);
                                ui.status = k.status;
                                ui.opened = ui.opened.max(k.opened);
                            }
                            None => {
                                r.kept.insert(h, k);
                            }
                        }
                    }
                    r.loaded = true;
                }
                Reply::FirstSeen(root, t) => {
                    r.first_seen.insert(root, t);
                }
                Reply::Unavailable(code) => r.unavailable = Some(code),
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
        let say = r.unavailable.is_some_and(|code| !std::mem::replace(&mut r.said, true) && code != "off");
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

/// Once a frame (after `Back::pump`): what the store said taken in; tabs' places saved, at most
/// once a second each; a search left still recorded.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    store_mut(s).start(s.use_session());
    let mut changed = false;
    let rev = store(s).rev;
    if s.library.reading.seen != rev {
        s.library.reading.seen = rev;
        // Hashes worked out since for tabs that waited for theirs.
        let hashed: Vec<(u64, String)> = {
            let r = store(s);
            s.library.reading.open.iter().filter(|(_, o)| o.hash.is_none()).filter_map(|(id, o)| Some((*id, r.hashes.get(&o.path)?.clone()))).collect()
        };
        for (id, h) in hashed {
            if let Some(o) = s.library.reading.open.get_mut(&id) {
                o.hash = Some(h);
            }
        }
        retry(s);
        s.library.reads_changed();
        changed = true;
    }
    // Library attachments open from the last session are kept too, at the store's place when it
    // has one: it's written within a second of every move and on close, the session's only at
    // quit or now and then, so the store's is never older.
    for i in 0..s.tabs.len() {
        let id = s.tabs[i].id;
        if s.tabs[i].edit.library.is_some() && !s.library.reading.open.contains_key(&id) {
            let path = s.tabs[i].path.clone();
            follow(s, id, path);
        }
    }
    // Each open attachment's place, at most once a second.
    let tabs = &s.tabs;
    s.library.reading.open.retain(|id, _| tabs.iter().any(|t| t.id == *id));
    let now = Instant::now();
    let ids: Vec<u64> = s.library.reading.open.keys().copied().collect();
    for id in ids {
        let due = s.library.reading.open.get(&id).and_then(|o| o.sent_at).map_or(Duration::ZERO, |at| EVERY.saturating_sub(now - at));
        if due.is_zero() {
            save(s, id);
        } else if s.tabs.iter().find(|t| t.id == id).and_then(|t| camera(s, t)) != s.library.reading.open.get(&id).and_then(|o| o.sent) {
            tx.wake_after(due);
        }
    }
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
    // A search left still with results counts as used.
    if let Some(at) = s.library.reading.search_at {
        let left = STILL.saturating_sub(now - at);
        if left.is_zero() {
            if !s.library.visible.is_empty() {
                record_search(s);
            }
            s.library.reading.search_at = None;
        } else {
            tx.wake_after(left);
        }
    }
    changed
}

/// The search changed: it counts as used once left still (`poll`), or when an item is picked.
pub fn search_changed(s: &mut App) {
    s.library.reading.search_at = (!s.library.search.text.trim().is_empty()).then(Instant::now);
}

/// The search in the field was used (an item picked or opened from what it found, or it was left
/// still): it goes to the front of the project's recent searches.
pub fn record_search(s: &mut App) {
    let q = s.library.search.text.trim().to_string();
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    if q.is_empty() {
        return;
    }
    s.library.reading.search_at = None;
    let mut r = store_mut(s);
    if !r.available() {
        return;
    }
    let list = r.searches.entry(root.clone()).or_default();
    list.retain(|x| *x != q);
    list.insert(0, q.clone());
    list.truncate(reading::RECENT_SEARCHES);
    r.send(Cmd::Search(root, q));
}

/// Set an attachment's reading status (the details pane's and the row menu's Mark as read/unread).
pub fn set_status(s: &mut App, hash: &str, st: Status) {
    {
        let mut r = store_mut(s);
        r.kept.entry(hash.to_string()).or_default().status = st;
        r.rev += 1;
        r.send(Cmd::Status(hash.to_string(), st));
    }
    s.library.back.redraw();
}

/// Ingest fetched an item's BibTeX: kept, for the update check to come (spec 7.3).
pub(super) fn fetched(b: &Back, project: &Path, key: &str, bibtex: &str) {
    b.remember.borrow().send(Cmd::Fetched(project.to_path_buf(), key.to_string(), bibtex.to_string()));
}

pub(super) fn renamed(b: &Back, project: &Path, old: &str, new: &str) {
    b.remember.borrow().send(Cmd::Renamed(project.to_path_buf(), old.to_string(), new.to_string()));
}

/// An item was copied or moved into another project (paste): its fetched BibTeX goes with it,
/// under its key there; a move leaves no row behind.
pub(super) fn carried(b: &Back, from: &Path, old: &str, to: &Path, new: &str, moved: bool) {
    b.remember.borrow().send(Cmd::Carried(from.to_path_buf(), old.to_string(), to.to_path_buf(), new.to_string(), moved));
}

/// Where an import's files were last read to in Zotero, their items now in the project at `root`:
/// kept for those the store has no place for. One it has nothing of is no longer unread either:
/// [`reading::read_elsewhere`]. (`Store::read_to`, for a copy the UI reads too.)
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn read_to(b: &Back, root: &Path, report: &lanti_library_zotero::Report) {
    let mut r = b.remember.borrow_mut();
    // Before the store's own places are known, one could be taken for missing.
    if !r.loaded {
        return;
    }
    let seen = r.first_seen.get(root).copied().unwrap_or(i64::MAX);
    for z in report.items.iter().flat_map(|i| &i.pages) {
        if !r.kept.contains_key(&z.hash) {
            let status = reading::read_elsewhere(z.added, seen);
            r.kept.insert(z.hash.clone(), Kept { status, ..Kept::default() });
            r.send(Cmd::Status(z.hash.clone(), status));
        }
        if let Some(k) = r.kept.get_mut(&z.hash).filter(|k| k.place.is_none()) {
            k.place = Some((z.page, 0.0));
            r.send(Cmd::Place(z.hash.clone(), z.page, 0.0));
        }
    }
    r.rev += 1;
}

/// An item went to the trash: what was kept of it goes too.
pub(super) fn forget(b: &Back, project: &Path, key: &str) {
    b.remember.borrow().send(Cmd::Forget(project.to_path_buf(), key.to_string()));
}

/// The attachment in tab `id` is at `to` now (its item's key renamed, or its folder moved): kept
/// under the new path, its hash and place as they were.
pub fn moved(s: &mut App, id: u64, from: &Path, to: &Path) {
    let Some(o) = s.library.reading.open.get_mut(&id) else { return };
    o.path = to.to_path_buf();
    let hash = o.hash.clone();
    let mut r = store_mut(s);
    // Its own: another paper may be at `from` by now ([`Remember::went`]).
    if hash.is_some() && r.hashes.get(from) == hash.as_ref()
        && let Some(h) = r.hashes.remove(from)
    {
        r.hashes.insert(to.to_path_buf(), h);
    }
}

/// Tab `id`'s attachment has other bytes now (another version of the paper): known by the hash
/// opening it again would find (`hash_of`), whose place and status are its own from here.
pub fn reloaded(s: &mut App, id: u64) {
    let Some(path) = s.library.reading.open.get(&id).map(|o| o.path.clone()) else { return };
    store_mut(s).hashes.remove(&path);
    let hash = hash_of(s, &path);
    let Some(o) = s.library.reading.open.get_mut(&id) else { return };
    if hash.is_some() && hash == o.hash {
        return;
    }
    (o.seen, o.restore, o.sent) = (false, false, None);
    o.hash.clone_from(&hash);
    match hash {
        Some(h) => opened(s, id, &h),
        None => store(s).send(Cmd::Hash(path)),
    }
}

/// The content hash of the attachment in tab `id`, once known.
pub fn tab_hash(s: &App, id: u64) -> Option<&str> {
    s.library.reading.open.get(&id)?.hash.as_deref()
}
