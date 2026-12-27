//! Opening windows, and what goes from one to another: a tab as it is, the files the system
//! hands the app, and the session, which every window has its part in.
//!
//! No window reaches into another's `App`. What one has for another waits here
//! ([`Exchange`]) until that one's next poll.

use super::{Id, handle, key, set_handle, wake};
use crate::app::{App, Opened};
use crate::session::{SavedWindow, Session};
use crate::tab::Tab;
use crate::tab_search::Found;
use rune::{Tx, WindowPlacement};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// How far a new window opens from the one it came from, in points.
const CASCADE: f64 = 28.0;

#[derive(Default)]
pub struct Exchange {
    /// Tabs on their way to a window already open.
    moving: RefCell<Vec<Moving>>,
    /// Where the tabs moved so far are now, for what a worker still sends to the window that
    /// opened them (`stray`).
    moved: RefCell<HashMap<u64, Id>>,
    strays: RefCell<Vec<Opened>>,
    /// What each window shows: the document's title or the project's name.
    names: RefCell<BTreeMap<Id, String>>,
    /// The documents open in each window, for a search of them all.
    tabs: RefCell<BTreeMap<Id, Vec<Found>>>,
    /// Each window's part of the session, the last used first.
    parts: RefCell<Vec<(Id, Session)>>,
    /// Windows the person closed while others were open: no longer in the session.
    gone: RefCell<Vec<Id>>,
    /// The session's other windows, until the first one shows its page.
    rest: RefCell<Vec<Session>>,
    /// Where each window is on the desktop.
    places: RefCell<BTreeMap<Id, WindowPlacement>>,
    /// The window a dragged tab is over (drag.rs).
    pub over: Cell<Option<super::drag::Over>>,
    /// The window that follows the pointer with a dragged tab (drag.rs).
    pub flight: RefCell<Option<super::drag::Flight>>,
}

impl Exchange {
    /// The documents open in the windows other than `s`, the last used first.
    pub fn tabs_elsewhere(&self, s: &App) -> Vec<Found> {
        let tabs = self.tabs.borrow();
        s.shared.windows.all().into_iter().filter(|w| *w != s.id).filter_map(|w| tabs.get(&w)).flatten().cloned().collect()
    }

    pub fn placed(&self, id: Id, p: WindowPlacement) {
        self.places.borrow_mut().insert(id, p);
    }

    /// Where window `id` is, while it shows.
    pub fn place(&self, id: Id) -> Option<WindowPlacement> {
        self.places.borrow().get(&id).filter(|p| !p.minimized).copied()
    }
}

/// A tab between two windows, with what its window kept for it.
struct Moving {
    to: Id,
    tab: Box<Tab>,
    searching: bool,
    saved: Option<u64>,
    lines: Option<Vec<crate::edit::text_edit::Manual>>,
    place: Option<crate::library::hooks::TabPlace>,
}

/// Once a frame: what the others sent here is taken in, the window's name kept, and the
/// session's other windows opened. True when the view changed.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let shared = Rc::clone(&s.shared);
    let x = &shared.exchange;
    let mut changed = false;
    if !x.moving.borrow().is_empty() {
        let front = shared.windows.last_used() == Some(s.id);
        // One whose window closed meanwhile goes to the window last used.
        let mine: Vec<Moving> = x.moving.borrow_mut().extract_if(.., |m| m.to == s.id || front && !shared.windows.is_open(m.to)).collect();
        for m in mine {
            take_in(s, m);
            super::drag::landed(s);
            changed = true;
        }
    }
    if !x.strays.borrow().is_empty() {
        let mine: Vec<Opened> = x.strays.borrow_mut().extract_if(.., |o| s.tabs.iter().any(|t| t.id == o.tab())).collect();
        for o in mine {
            s.on_opened(o);
            changed = true;
        }
    }
    if s.released && !x.rest.borrow().is_empty() {
        open_rest(s, tx);
    }
    title(s, tx);
    changed | super::drag::poll(s, tx)
}

/// The window's title: with several, what each shows, so the system's lists of windows tell them
/// apart.
fn title(s: &App, tx: &mut Tx) {
    let name = name_of(s);
    let mut names = s.shared.exchange.names.borrow_mut();
    let several = s.shared.windows.count() > 1;
    if several {
        let mut tabs = s.shared.exchange.tabs.borrow_mut();
        let kept = tabs.entry(s.id).or_default();
        if !crate::tab_search::mine(s).eq(kept.iter().cloned()) {
            *kept = crate::tab_search::mine(s).collect();
        }
    }
    if names.get(&s.id) != Some(&name) {
        names.insert(s.id, name.clone());
    }
    let title = if several { crate::edit::document::ellipsize_middle(&name, crate::app::TITLE) } else { crate::i18n::display_name().to_string() };
    TITLES.with(|t| {
        t.with(s.id, |was| {
            if *was != title && (several || !was.is_empty()) {
                tx.set_title(title.clone());
                *was = title;
            }
        })
    });
}

thread_local! {
    /// The title each window was last given; none while it has the one it opened with.
    static TITLES: super::Own<String> = const { super::Own::new() };
}

fn name_of(s: &App) -> String {
    if crate::library::hooks::home(s) {
        return crate::library::hooks::window_title(s);
    }
    s.tab().map(|t| t.name().to_string()).unwrap_or_default()
}

/// The other windows and what they show, the last used first.
pub fn others(s: &App) -> Vec<(Id, String)> {
    let names = s.shared.exchange.names.borrow();
    s.shared.windows.all().into_iter().filter(|w| *w != s.id).map(|w| (w, names.get(&w).cloned().unwrap_or_default())).collect()
}

/// File ▸ New window: the library, at the project this window has.
pub fn new_window(s: &mut App, _: &mut Tx) {
    let w = beside(s);
    let place = cascade(s);
    launch(w, place);
    s.mark_dirty();
}

/// A window that looks as `s` does, with no tabs yet.
fn beside(s: &App) -> App {
    let mut w = crate::app::beside(s);
    w.sidebar = s.sidebar;
    crate::edit::restore_panel(&mut w, s.edit.preferred_panel.as_pref_str());
    (w.tab_layout, w.scale, w.last_view) = (s.tab_layout, s.scale, s.current_last_view());
    // The system's, the same for every window: a tab that moves there is zoomed for it already.
    w.text_scale = s.text_scale;
    w.observed_text_scale.set(s.text_scale);
    if let Some(p) = crate::library::hooks::project(s) {
        crate::library::hooks::open_project(&mut w, p);
    }
    w
}

/// Whether tab `i` can go to another window as it is: not a Start tab, nor one being scanned
/// into or whose pages are all being recognised, nor while a question about unsaved changes is open.
pub fn movable(s: &App, i: usize) -> bool {
    s.tabs.get(i).is_some_and(|t| !t.start && !crate::scan::running_in(s, t.id) && !crate::ocr::batch_in(s, t)) && s.edit.closing.is_none()
}

/// The tab shown can go to another window.
pub fn can_move(s: &App) -> bool {
    !crate::library::hooks::home(s) && movable(s, s.active)
}

/// Tab `id` to a window of its own, at `place`, else beside this one. This one stays, with the
/// library when that was its last tab: the paper on one side, the library on the other.
pub fn to_new_window(s: &mut App, id: u64, place: Option<WindowPlacement>) {
    let Some(m) = take_out(s, id, 0) else { return };
    let place = place.or_else(|| cascade(s));
    let mut w = beside(s);
    // Laid out as it was until the window says its size: the page stays where it is.
    (w.viewport, w.canvas) = (s.viewport, s.canvas);
    take_in(&mut w, m);
    launch(w, place);
    s.mark_dirty();
}

/// A window at `place` with another view of tab `id`'s document, for the time the tab is dragged:
/// it takes no focus, or the drag would end. Its number, the view's tab and the window. `None`
/// for a tab whose document isn't open, or has no file to be known by.
pub fn follow(s: &mut App, id: u64, place: WindowPlacement) -> Option<(Id, u64, rune::WindowHandle)> {
    s.tabs.iter().find(|t| t.id == id).filter(|t| t.doc.is_some() && !t.edit.untitled)?;
    if !crate::edit::commit_typing(s) {
        return None;
    }
    let copy = s.copy_of(id)?;
    let mut w = beside(s);
    (w.viewport, w.canvas) = (s.viewport, s.canvas);
    crate::library::hooks::tab_switched(&mut w);
    let (to, view) = (w.id, w.add_copy(copy));
    let handle = launch_as(w, Some(place), |spec| spec.inactive());
    // The person is still in this one.
    s.shared.windows.used(s.id);
    Some((to, view, handle))
}

/// Tab `id` to window `to`, the one that followed the pointer with it.
pub fn into_follower(s: &mut App, id: u64, to: Id) -> bool {
    let Some(m) = take_out(s, id, to) else { return false };
    s.shared.exchange.moving.borrow_mut().push(m);
    if let Some(h) = handle(to) {
        h.open();
    }
    s.mark_dirty();
    wake();
    true
}

/// Tab `id` to window `to`: after its tabs, or where it was dragged among them. A window that
/// showed it and has no other tab closes: nothing is left in it that isn't in that one.
pub fn to_window(s: &mut App, id: u64, to: Id, tx: &mut Tx) {
    if to == s.id || !s.shared.windows.is_open(to) {
        return;
    }
    let shown = !crate::library::hooks::home(s);
    let Some(m) = take_out(s, id, to) else { return };
    s.shared.exchange.moving.borrow_mut().push(m);
    if shown && s.tabs.is_empty() {
        tx.close_window();
    }
    if let Some(h) = handle(to) {
        h.open();
    }
    wake();
}

/// Window ▸ Move tab to another window: at once when there's one other, else which is asked.
pub fn choose_window(s: &mut App, tx: &mut Tx) {
    use crate::own_menu::{At, Item, Rows};
    let Some(id) = s.tab().map(|t| t.id) else { return };
    let others = others(s);
    if let [(to, _)] = others[..] {
        to_window(s, id, to, tx);
        return;
    }
    let rows = others.iter().fold(Rows::new(), |rows, (w, name)| rows.item(Item::new(format!("to-window-{w}"), name.clone()))).done();
    crate::own_menu::open(s, reader_i18n::t::move_to_other_window(), rows, At::Under(crate::rail::LEAD.into()), move |s, picked, tx| {
        pick(s, id, picked, tx);
    });
}

/// The tab menu's rows for tab `id`: to a window of its own, or to one already open.
pub fn tab_items(s: &App, id: u64, rows: crate::own_menu::Rows) -> crate::own_menu::Rows {
    use crate::own_menu::Item;
    if !crate::windows::BUILT || !s.tabs.iter().position(|t| t.id == id).is_some_and(|i| movable(s, i)) {
        return rows;
    }
    let rows = rows.group().item(Item::new("to-new-window", reader_i18n::t::mobile_move_to_new_window()));
    others(s).into_iter().fold(rows, |rows, (w, name)| rows.item(Item::new(format!("to-window-{w}"), reader_i18n::t::move_to_window(&name))))
}

/// A row of [`tab_items`] picked; false for any other.
pub fn pick(s: &mut App, id: u64, picked: &str, tx: &mut Tx) -> bool {
    if picked == "to-new-window" {
        to_new_window(s, id, None);
        return true;
    }
    let Some(to) = picked.strip_prefix("to-window-").and_then(|w| w.parse().ok()) else { return false };
    to_window(s, id, to, tx);
    true
}

/// Tab `id` leaves this window whole, for window `to` (0: one not made yet): its document, its
/// unsaved changes and their undo, its page, search and reading mode. `None` when it can't go now.
fn take_out(s: &mut App, id: u64, to: Id) -> Option<Moving> {
    // What is being typed is in the document before it goes; what can't be taken in stays open.
    if !crate::edit::commit_typing(s) {
        return None;
    }
    let i = s.tabs.iter().position(|t| t.id == id).filter(|i| movable(s, *i))?;
    let searching = s.search_open && s.active == i;
    let place = crate::library::hooks::tab_leaving(s, i);
    let saved = s.recovery.saved_at(id);
    let lines = s.edit.te.manual.remove(&id);
    let mut tab = s.remove_tab(i, true);
    tab.search.stop();
    tab.search.stale = !tab.search.query.trim().is_empty();
    (tab.group, tab.second) = (None, None);
    s.shared.exchange.moved.borrow_mut().insert(id, to);
    Some(Moving { to, tab: Box::new(tab), searching, saved, lines, place })
}

/// A tab arrives from another window, and is the one shown.
fn take_in(s: &mut App, m: Moving) {
    crate::settings::close(s);
    crate::library::hooks::tab_switched(s);
    let id = m.tab.id;
    let at = super::drag::slot(s).unwrap_or(s.tabs.len());
    s.incoming = None;
    s.shared.exchange.over.set(None);
    s.shared.exchange.moved.borrow_mut().insert(id, s.id);
    crate::documents::moved(s, id);
    s.prev_tab = s.tab().map(|t| t.id);
    if let Some(t) = s.tabs.get_mut(s.active) {
        t.view.stop_scroll_motion();
    }
    s.tabs.insert(at, *m.tab);
    s.active = at;
    if let Some(at) = m.saved {
        s.recovery.set_saved(id, at);
    }
    if let Some(l) = m.lines {
        s.edit.te.manual.insert(id, l);
    }
    if let Some(p) = m.place {
        crate::library::hooks::tab_arrived(s, id, p);
    }
    #[cfg(feature = "fs")]
    if s.tabs[at].inbox.take().is_some() {
        let tab = &mut s.tabs[at];
        s.watcher.follow(tab, crate::files::watch::Stamp::read(&tab.path));
    }
    crate::split::left(s);
    s.reveal_tab = true;
    crate::edit::bookmarks::clear_selection(s);
    if s.tabs[at].doc.is_none() && s.tabs[at].error.is_none() {
        let path = s.tabs[at].path.clone();
        s.start_open(id, path);
    }
    crate::edit::sync_panel(s);
    crate::tiles::let_go(s);
    s.relayout();
    s.goto_open = false;
    s.search_open = m.searching;
    if let Some(q) = s.tab().filter(|t| t.search.stale).map(|t| t.search.query.clone()) {
        s.start_search(q);
    }
    s.mark_dirty();
}

/// What a worker opened for a tab that has gone to another window since: sent on there. Given
/// back when it's for this window.
pub fn stray(s: &App, o: Opened) -> Option<Opened> {
    let x = &s.shared.exchange;
    let elsewhere = x.moved.borrow().get(&o.tab()).is_some_and(|w| *w != s.id);
    if !elsewhere {
        return Some(o);
    }
    x.strays.borrow_mut().push(o);
    wake();
    None
}

/// Window `id` closed, and the app goes on.
pub fn forget(s: &App) {
    super::drag::closed(s);
    let x = &s.shared.exchange;
    x.names.borrow_mut().remove(&s.id);
    x.tabs.borrow_mut().remove(&s.id);
    x.places.borrow_mut().remove(&s.id);
    x.parts.borrow_mut().retain(|(w, _)| *w != s.id);
    x.gone.borrow_mut().push(s.id);
    x.moved.borrow_mut().retain(|_, w| *w != s.id);
}

/// The system couldn't make the window: its tabs go to the one last used.
pub fn failed(s: &mut App, why: &str, _: &mut Tx) {
    tracing::error!("can't open a window: {why}");
    s.shared.windows.closed(s.id);
    // The tab it followed the pointer with is still where it was.
    super::drag::lost(s);
    let Some(to) = s.shared.windows.last_used() else { return };
    let ids: Vec<u64> = s.tabs.iter().map(|t| t.id).collect();
    for id in ids {
        if let Some(m) = take_out(s, id, to) {
            s.shared.exchange.moving.borrow_mut().push(m);
        }
    }
    wake();
}

/// `w` on screen, at `place` if given.
fn launch(w: App, place: Option<WindowPlacement>) {
    launch_as(w, place, |spec| spec);
}

fn launch_as(mut w: App, place: Option<WindowPlacement>, with: impl FnOnce(rune::WindowSpec<App>) -> rune::WindowSpec<App>) -> rune::WindowHandle {
    let id = w.id;
    let size = place.map_or_else(crate::boot::window_size, |p| p.logical_content_size());
    w.window = place.as_ref().map(SavedWindow::of).filter(SavedWindow::valid);
    let app = crate::window(size, crate::app::init, place).on_open_failed(failed);
    let app = if cfg!(target_os = "macos") { crate::menu::items(Some(&w)).into_iter().fold(app, rune::App::menu_item) } else { app };
    set_handle(id, app.handle());
    w.mark_dirty();
    rune::open_window(with(rune::WindowSpec::from_app(key(id), app).state(w)))
}

/// Beside this window and as large, a little down and to the right; smaller where the display
/// ends first. `None` where the window doesn't know its place: the system puts it.
fn cascade(s: &App) -> Option<WindowPlacement> {
    let from = s.window.filter(SavedWindow::valid)?;
    let step = (CASCADE * from.scale) as i32;
    let (mut x, mut y) = (from.position.0 + step, from.position.1 + step);
    let (mut w, mut h) = from.size;
    let on = |d: &rune::Display| {
        let ((dx, dy), (dw, dh)) = (d.position, d.size);
        (dx..dx + dw as i32).contains(&x) && (dy..dy + dh as i32).contains(&y)
    };
    if let Some(((ax, ay), (aw, ah))) = rune::displays().iter().find(|d| on(d)).map(rune::Display::work_area) {
        let (right, bottom) = (ax + aw as i32, ay + ah as i32);
        let (room_w, room_h) = ((right - x).max(0) as u32, (bottom - y).max(0) as u32);
        if room_w * 5 < w * 4 || room_h * 5 < h * 4 {
            // At the display's corner already: from its start again.
            (x, y) = (ax, ay);
        } else {
            (w, h) = (w.min(room_w), h.min(room_h));
        }
    }
    Some(WindowPlacement { position: (x, y), content_size: (w, h), scale: from.scale, ..Default::default() })
}

/// Files the system opens with the app (Finder, Explorer, another launch), whichever window it
/// told: each in the window that has it open, else in the one last used, which comes forward
/// unless `raise` is off.
pub fn open_files(s: &mut App, files: Vec<PathBuf>, raise: bool) {
    let mut front = s.shared.windows.last_used().unwrap_or(s.id);
    let mut asked = false;
    for f in files {
        asked = true;
        let path = std::fs::canonicalize(&f).unwrap_or(f);
        front = with_file(s, &path).or(s.shared.windows.last_used()).unwrap_or(s.id);
        if front == s.id {
            s.open_path(path);
        } else if let Some(h) = handle(front) {
            h.update(move |s: &mut App, _: &mut Tx| s.open_path(path));
        }
    }
    // Unlike a focus request, open consumes the launcher's activation token on Linux.
    // macOS brings the app forward by itself, not the right window of several.
    if raise
        && (!cfg!(target_os = "macos") || asked && s.shared.windows.count() > 1)
        && let Some(h) = handle(front)
    {
        h.open();
    }
}

/// The window that has the file at `path` open, the last used first.
fn with_file(s: &App, path: &Path) -> Option<Id> {
    let has = s.shared.docs.windows_at(path);
    s.shared.windows.all().into_iter().find(|w| has.contains(w)).or_else(|| crate::library::hooks::window_with(s, path))
}

// ---- The session ----

/// The whole session as window `s` saves it: every window's part, the one last used first, and
/// what they share as this one has it. `reopen_once`: as `App::session_with`.
pub fn session(s: &App, reopen_once: bool) -> Session {
    let x = &s.shared.exchange;
    let reopen = crate::session::reopens() || reopen_once;
    let mut mine = s.session_with(reopen_once);
    mine.project = crate::library::hooks::project(s);
    (mine.reference_files, mine.reference_file) = crate::library::hooks::session_saving(s, reopen);
    let mut parts = x.parts.borrow_mut();
    if !x.gone.borrow().contains(&s.id) {
        match parts.iter_mut().find(|(w, _)| *w == s.id) {
            Some((_, p)) => p.clone_from(&mine),
            None => parts.push((s.id, mine.clone())),
        }
    }
    // While the app quits its windows leave one by one: the order stays as it was.
    let open = s.shared.windows.all();
    if parts.iter().all(|(w, _)| open.contains(w)) {
        parts.sort_by_key(|(w, _)| open.iter().position(|o| o == w));
    }
    let mut all = parts.iter().map(|(_, p)| p.clone());
    let first = all.next().unwrap_or_default();
    let mut whole = Session { recent: mine.recent, recent_meta: mine.recent_meta, folds: mine.folds, reading: mine.reading, sync_two: mine.sync_two, settings_page: mine.settings_page, view: mine.view, ..first };
    whole.others = all.map(own).chain(x.rest.borrow().iter().cloned()).collect();
    if !reopen {
        // Another window's part may be from a quit that was to reopen them.
        whole.reopen_nothing();
    }
    whole.reopen_once = reopen_once;
    whole
}

/// A window's part without what all of them share, which is the whole session's.
fn own(p: Session) -> Session {
    Session { recent: Vec::new(), recent_meta: Vec::new(), folds: Vec::new(), reading: Vec::new(), settings_page: String::new(), view: None, reopen_once: false, ..p }
}

/// The windows the session had beside the first: opened once that one shows its page.
pub fn restore(s: &App, others: &[Session]) {
    s.shared.exchange.rest.borrow_mut().extend(others.iter().cloned());
}

fn open_rest(s: &mut App, tx: &mut Tx) {
    let rest = std::mem::take(&mut *s.shared.exchange.rest.borrow_mut());
    let mut ids = Vec::new();
    for part in rest {
        let mut w = crate::app::beside(s);
        ids.push(w.id);
        crate::app::restore_session(&mut w, &part);
        // What its part leaves out, all windows share.
        crate::together::begin(&mut w, s);
        w.last_view = s.current_last_view();
        if let Some(p) = part.project.filter(|p| crate::library::hooks::knows_project(&w, p)) {
            crate::library::hooks::open_project(&mut w, p);
        }
        launch(w, part.window.filter(SavedWindow::valid).map(|w| w.placement()));
    }
    // In the order they were last used, this one in front.
    ids.iter().rev().chain([&s.id]).for_each(|w| s.shared.windows.used(*w));
    s.mark_dirty();
    tx.focus_window(key(s.id));
}
