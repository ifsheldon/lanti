//! Where the attachments open in tabs are read to: put back when one opens, kept as it is read.

use super::{Cmd, InBook, ROWS_WAIT, Status, store, store_mut};
use crate::app::App;
use crate::library::annotations;
use crate::tab::{Fit, Restore, Tab};
use lanti_library::reading;
use rune::Tx;
use rune::time::Instant;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Where reading is saved at most this often (and when the tab closes or the app quits).
const EVERY: Duration = Duration::from_secs(1);

/// A view's camera as kept.
#[derive(Clone, Copy, PartialEq)]
struct Camera {
    page: u32,
    offset: f32,
    fit: Fit,
    zoom: f32,
    /// How many pages a book has as its text is laid out now.
    of: Option<u32>,
}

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

/// The hash of a library attachment: its `lock.toml` entry's, else one worked out here before.
fn hash_of(s: &App, path: &Path) -> Option<String> {
    if let Some(h) = store(s).hashes.get(path) {
        return Some(h.clone());
    }
    let (dir, file) = annotations::attachment_of(path)?;
    let text = std::fs::read_to_string(dir.join(lanti_library::item::LOCK_FILE)).ok()?;
    lanti_library::Lock::parse(&text).ok()?.get(&file)?.hash
}

/// What decides the status of an attachment the store has no row for ([`reading::reading_status`]): the root of
/// its item's project, as rows are keyed (the open project's root when it's in it), and the
/// item's `added` (Unix seconds), read from its `metadata.toml` now.
fn origin(s: &App, path: &Path) -> Option<(PathBuf, Option<i64>)> {
    let (dir, _) = annotations::attachment_of(path)?;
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
    if annotations::attachment_of(&path).is_none() {
        return;
    }
    store_mut(s).start(s.use_session());
    follow(s, id, path);
}

/// The files the app was started with (a double click in the file manager) have their tabs without
/// [`opening`], for they are read while the window is still being made. One the session had open is
/// where that left it.
pub fn started_with(s: &mut App) {
    let given: Vec<PathBuf> = crate::boot::file_args(rune::extra_args()).into_iter().filter_map(|a| std::fs::canonicalize(a).ok()).collect();
    let at_start = |t: &Tab| t.view.restore.is_none_or(|r| r.page == 0 && r.page_offset == 0.0) && t.book.restore_location.is_none();
    let tabs: Vec<_> = s.tabs.iter().filter(|t| given.contains(&t.path) && at_start(t) && annotations::attachment_of(&t.path).is_some()).map(|t| (t.id, t.path.clone())).collect();
    if !tabs.is_empty() {
        store_mut(s).start(s.use_session());
    }
    for (id, path) in tabs {
        follow(s, id, path);
    }
}

/// Tab `id`'s document is about to be laid out (`App::apply_opened`). Of one opened as the app starts
/// what the store has may not have been taken in yet: it opened at its start then, which was kept in
/// place of where it had been left.
pub fn laying_out(s: &mut App, id: u64) {
    if s.library.reading.open.get(&id).is_none_or(|o| o.seen || o.hash.is_none()) {
        return;
    }
    let waits = { let r = store(s); !r.loaded && r.available() };
    s.library.backend.pump_remember(if waits { ROWS_WAIT } else { Duration::ZERO });
    hashed(s);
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
    s.library.backend.redraw();
    let Some(o) = s.library.reading.open.get_mut(&id) else { return };
    o.seen = true;
    if !std::mem::replace(&mut o.restore, false) {
        return;
    }
    let Some(i) = s.tabs.iter().position(|t| t.id == id) else { return };
    if s.tabs[i].view.placed {
        // Laid out before this was known. A book still at its start goes on where it was left; otherwise it
        // isn't the reader's place until they go to another.
        let at_start = camera(s, &s.tabs[i]).is_some_and(|c| c.page == 0 && c.offset == 0.0);
        if let Some(b) = k.book.filter(|_| at_start) {
            crate::book_style::reloaded(s, i, Some(crate::book_style::Anchors { primary: Some(b.at), second: None }));
        }
        if k.place.is_some() {
            let at = s.tabs.get(i).and_then(|t| camera(s, t));
            if let Some(o) = s.library.reading.open.get_mut(&id) {
                o.sent = at;
            }
        }
        return;
    }
    let Some(t) = s.tabs.get_mut(i) else { return };
    // A book that has no zoom yet is shown a page at a time, as one that wasn't read (`book_style::opening`).
    if let (Some(at), None) = (&k.book, k.zoom) {
        t.view.fit = Fit::Page;
        t.view.restore = None;
        t.book.restore_location = Some(at.at.clone());
    } else if let Some((page, offset)) = k.place {
        let mut r = t.view.restore.unwrap_or(Restore { page: 0, page_offset: 0.0, zoom: 1.0, per_row: 1, per_row_locked: false, cover: None, r2l: None });
        (r.page, r.page_offset) = (page as usize, offset.clamp(0.0, 1.0));
        if let Some((fit, zoom)) = k.zoom {
            r.zoom = zoom;
            t.view.fit = fit;
        }
        t.view.restore = Some(r);
        t.book.restore_location = k.book.map(|b| b.at);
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
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let of = t.doc.as_ref().filter(|_| crate::book_style::is_book(t)).map(|d| count(d.page_count()));
    Some(Camera { page: count(page), offset, fit, zoom, of })
}

/// Send tab `id`'s place if it moved since it was last sent.
fn save(s: &mut App, id: u64) {
    let Some(t) = s.tabs.iter().find(|t| t.id == id) else { return };
    let Some(cam) = camera(s, t) else { return };
    // Not before the stored place was put in (or found missing): the view's first place isn't
    // the reader's, and would overwrite theirs.
    let Some(h) = s.library.reading.open.get(&id).filter(|o| o.seen && o.sent != Some(cam)).and_then(|o| o.hash.clone()) else { return };
    let book = cam.of.and_then(|pages| Some(InBook { at: crate::book_style::words(t)?, pages }));
    let Some(o) = s.library.reading.open.get_mut(&id) else { return };
    o.sent = Some(cam);
    o.sent_at = Some(Instant::now());
    let mut r = store_mut(s);
    let k = r.kept.entry(h.clone()).or_default();
    k.place = Some((cam.page, cam.offset));
    k.book.clone_from(&book);
    k.zoom = Some((cam.fit, cam.zoom));
    r.send(Cmd::Place(h.clone(), cam.page, cam.offset, book));
    r.send(Cmd::Zoom(h, cam.fit, cam.zoom));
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
pub fn save_all(s: &mut App) {
    let ids: Vec<u64> = s.library.reading.open.keys().copied().collect();
    for id in ids {
        save(s, id);
    }
}

/// The hashes worked out since, for the tabs that waited for theirs.
pub(super) fn hashed(s: &mut App) {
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
}

/// Each open attachment's place saved, at most once a second.
pub(super) fn save_due(s: &mut App, tx: &mut Tx) {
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
    // A book's once its pages are counted: to say which words a place among guessed pages is at, their
    // chapter is laid out on this thread, and a scroll bar dragged through a long book stopped at each.
    let counting = |id: &u64| tabs.iter().any(|t| t.id == *id && t.book.busy());
    let ids: Vec<u64> = s.library.reading.open.keys().copied().filter(|id| !counting(id)).collect();
    for id in ids {
        let due = s.library.reading.open.get(&id).and_then(|o| o.sent_at).map_or(Duration::ZERO, |at| EVERY.saturating_sub(now - at));
        if due.is_zero() {
            save(s, id);
        } else if s.tabs.iter().find(|t| t.id == id).and_then(|t| camera(s, t)) != s.library.reading.open.get(&id).and_then(|o| o.sent) {
            tx.wake_after(due);
        }
    }
}

/// The attachment in tab `id` is at `to` now (its item's key renamed, or its folder moved): kept
/// under the new path, its hash and place as they were.
pub fn moved(s: &mut App, id: u64, from: &Path, to: &Path) {
    let Some(o) = s.library.reading.open.get_mut(&id) else { return };
    o.path = to.to_path_buf();
    let hash = o.hash.clone();
    let mut r = store_mut(s);
    // Its own: another paper may be at `from` by now ([`Remember::follow`]).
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
