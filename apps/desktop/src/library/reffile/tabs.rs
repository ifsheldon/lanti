//! The files' tabs: opened, closed, moved, and kept for the next start.

use crate::library::backend::jobs::guarded;
use crate::library::errors;
use crate::library::tabs::{self, Front};
use super::doc::{Unreadable, read};
use super::{AT_ONCE, Doc, EXTENSIONS, FIRST, MAYBE, News, SNIFF, WATCHED, ask, doc, find, recovery, settled, shown_id, view};
use crate::app::App;
use crate::edit::Closing;
use lanti_library::reffile::RefFile;
use reader_i18n::t;
use rune::Tx;
use rune_kit::shell::{TabItem, TabItemStatus};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

/// How many tabs there are.
pub fn count(s: &App) -> usize {
    s.library.files.open.len()
}

/// The id of the one showing.
pub fn tab_shown(s: &App) -> Option<String> {
    doc(s).map(Doc::tab)
}

pub fn tab_name(s: &App) -> Option<String> {
    doc(s).map(Doc::name)
}

/// The files' tabs: after the pinned two, each with its × and its dot while it has changes.
pub fn row_tabs(s: &App) -> impl Iterator<Item = tabs::RowTab> + '_ {
    s.library.files.open.iter().map(|d| {
        let status = match () {
            () if d.broken.is_some() => Some(TabItemStatus::Failed),
            () if d.content.is_none() => Some(TabItemStatus::Busy),
            () if d.dirty() => Some(TabItemStatus::Unread),
            () => None,
        };
        tabs::RowTab { id: d.tab(), name: d.name(), help: d.path.display().to_string(), icon: &view::ICON, status, pinned: false }
    })
}

/// The same tabs in the vertical rail.
pub fn tab_items<'a>(s: &App, k: &'a rune_kit::Kit, compact: bool) -> impl Iterator<Item = TabItem<'a, App>> {
    let on = tab_shown(s);
    row_tabs(s).map(move |t| {
        let on = on.as_deref() == Some(t.id.as_str());
        tabs::named(TabItem::new(t.id, "").icon(t.icon).status(t.status).allow_drop_onto(false).help(t.help), t.name, on, k, compact)
    })
}

/// A press on the tab `id`: true when it is one of these.
pub fn select_tab(s: &mut App, id: &str) -> bool {
    let Some(id) = s.library.files.open.iter().find(|d| d.tab() == id).map(|d| d.id) else { return false };
    show(s, id);
    crate::settings::close(s);
    true
}

pub(super) fn show(s: &mut App, id: u64) {
    if shown_id(s) != Some(id) {
        // A menu open is about the file that showed: a file opened from outside comes under it.
        crate::own_menu::close(s);
        tabs::go(s, Front::File(id));
    }
}

/// The tab `at` places after the library's and the shelf's.
pub fn show_at(s: &mut App, at: usize) {
    if let Some(id) = s.library.files.open.get(at).map(|d| d.id) {
        show(s, id);
    }
}

/// Which place the tab `id` has among them.
pub(in crate::library) fn place(s: &App, id: u64) -> Option<usize> {
    s.library.files.open.iter().position(|d| d.id == id)
}

/// Moved among the files' own tabs.
pub fn move_tab(s: &mut App, from: usize, to: usize) {
    let open = &mut s.library.files.open;
    if let Some(d) = open.try_remove(from) {
        open.insert(to.min(open.len()), d);
        s.mark_dirty();
    }
}

/// A tab's ×: true when it is one of these.
pub fn close_tab(s: &mut App, id: &str) -> bool {
    let Some(id) = s.library.files.open.iter().find(|d| d.tab() == id).map(|d| d.id) else { return false };
    leave(s, id);
    true
}

/// Close tab, on the one showing: true when one is.
pub fn close_shown(s: &mut App) -> bool {
    let Some(id) = shown_id(s) else { return false };
    leave(s, id);
    true
}

/// Tab `id` closed by the person, once what is asked now is answered. What is typed in it that
/// can't be written keeps it open once, and shows with why under it (`settled`).
fn leave(s: &mut App, id: u64) {
    if s.library.files.ask.is_some() {
        return;
    }
    if settled(s, id) {
        close(s, id);
    } else {
        show(s, id);
    }
}

pub(super) fn close(s: &mut App, id: u64) {
    let Some(d) = find(s, id) else { return };
    if d.wait(Closing::Tab(id)) {
        return;
    }
    if d.dirty() {
        show(s, id);
        s.library.files.ask = Some(ask::Ask::Closing(id, Closing::Tab(id)));
    } else {
        drop_doc(s, id);
    }
}

/// The tab goes: the one after it shows, or the one before, or what is behind them all.
pub(super) fn drop_doc(s: &mut App, id: u64) {
    let was = shown_id(s) == Some(id);
    let st = &mut s.library.files;
    let Some(at) = st.open.iter().position(|d| d.id == id) else { return };
    let mut d = st.open.remove(at);
    ask::gone(s, id);
    recovery::forget(s, std::mem::take(&mut d.kept));
    let st = &mut s.library.files;
    if was {
        match st.open.get(at).or_else(|| at.checked_sub(1).and_then(|i| st.open.get(i))).map(|d| d.id) {
            Some(next) => tabs::go(s, Front::File(next)),
            None if s.tabs.is_empty() => tabs::go(s, Front::Library),
            None => {
                tabs::leave(s);
            }
        }
    }
    follow(s);
    recent(s, d);
    s.mark_dirty();
}

/// The window closed while others go on: its files are closed with it.
pub(in crate::library) fn window_closed(s: &mut App) {
    for d in std::mem::take(&mut s.library.files.open).into_iter().rev() {
        recent(s, d);
    }
    follow(s);
}

/// A file closed goes first among the recent ones, unless it couldn't be read.
fn recent(s: &mut App, d: Doc) {
    if crate::recents::enabled() && d.broken.is_none() {
        s.recent.retain(|p| *p != d.path);
        s.recent.insert(0, d.path);
        s.recent.truncate(crate::app::RECENT);
    }
}

thread_local! {
    /// Every window's open files: one file is in one tab, whichever window is asked for it.
    static OPEN: RefCell<Vec<(crate::windows::Id, PathBuf)>> = const { RefCell::new(Vec::new()) };
}

/// The files open changed, or where they are: watched there.
pub(super) fn follow(s: &mut App) {
    let me = s.id;
    let st = &mut s.library.files;
    WATCHED.show(me, st.open.iter().map(|d| d.path.clone()).collect());
    OPEN.with_borrow_mut(|all| {
        all.retain(|(w, _)| *w != me);
        all.extend(st.open.iter().map(|d| (me, d.path.clone())));
    });
}

/// The window with a tab of the file at `path`.
pub fn window_with(s: &App, path: &Path) -> Option<crate::windows::Id> {
    let there = s.shared.windows.all();
    OPEN.with_borrow(|all| all.iter().find(|(w, p)| p == path && there.contains(w)).map(|(w, _)| *w))
}

/// Whether a file's name says it holds references (a `.json` may: what is in it says).
pub fn named(path: &Path) -> bool {
    path.extension().is_some_and(|e| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// The Open dialog's options with these files offered beside PDFs.
pub fn openable(options: rune::FileDialogOptions) -> rune::FileDialogOptions {
    if crate::library::ON_DISK { options.filter(t::library_reference_files(), &EXTENSIONS) } else { options }
}

/// Whether the file at `path` is one to open here: by its name, or for a name that says nothing,
/// by what is in it. A large one is taken for one until it is read, on a thread, and goes on to
/// the reader when it isn't (`landed`).
pub fn is(path: &Path) -> bool {
    if !crate::library::ON_DISK {
        return false;
    }
    if named(path) {
        return !path.is_dir();
    }
    let maybe = path.extension().is_none_or(|e| MAYBE.iter().any(|x| e.eq_ignore_ascii_case(x)));
    let Some(len) = std::fs::metadata(path).ok().filter(|m| maybe && m.is_file() && m.len() <= SNIFF).map(|m| m.len()) else { return false };
    if !matches!(crate::files::probe(path), crate::files::Probe::NotPdf) {
        return false;
    }
    let ext = path.extension().map(|e| e.to_string_lossy());
    len > AT_ONCE || std::fs::read(path).is_ok_and(|b| RefFile::read(&b, ext.as_deref()).is_ok())
}

/// The file at `path` opened in a tab, or the tab it is in shown. False when it isn't one to
/// open here (`App::open_path`, which every way of opening a file goes through, then goes on).
pub fn open(s: &mut App, path: &Path) -> bool {
    if s.library.files.refused.take_if(|p| p == path).is_some() || !is(path) {
        return false;
    }
    let path = lanti_library::fsio::real(path).unwrap_or_else(|_| path.to_path_buf());
    in_its_tab(s, path, |_, _| {});
    true
}

/// `then` with the tab the file at `path` is in, whichever window's, or a new one: it shows.
pub(super) fn in_its_tab(s: &mut App, path: PathBuf, then: impl FnOnce(&mut App, u64) + Send + 'static) {
    if let Some(h) = window_with(s, &path).filter(|w| *w != s.id).and_then(crate::windows::handle) {
        h.update(move |s: &mut App, _: &mut Tx| in_its_tab(s, path, then));
        h.open();
        return;
    }
    let start = s.tab().filter(|t| t.start).map(|t| t.id);
    let id = match s.library.files.open.iter().find(|d| d.path == path) {
        Some(d) => d.id,
        None => add(s, path),
    };
    show(s, id);
    // From a Start tab, as a PDF takes its place.
    if let Some(start) = start {
        s.close_tab_id(start);
        show(s, id);
    }
    s.mark_dirty();
    then(s, id);
}

pub(super) fn add(s: &mut App, path: PathBuf) -> u64 {
    let st = &mut s.library.files;
    let id = FIRST + st.opened;
    st.opened += 1;
    st.open.push(Doc::new(id, path));
    follow(s);
    load(s, id);
    id
}

/// Read the file of tab `id` on a thread.
pub(super) fn load(s: &mut App, id: u64) {
    let tx = s.library.files.lane.tx.clone();
    let Some(d) = find(s, id) else { return };
    d.look = false;
    let (path, of) = (d.path.clone(), d.version);
    run(tx, move || News::Read(id, of, read(&path).map(Box::new)), move |why| Some(News::Read(id, of, Err(Unreadable { why, other: false }))));
}

/// Its changes let go of: what is on the disk instead, then `closing`.
pub(super) fn load_over(s: &mut App, id: u64, closing: Option<Closing>) {
    let tx = s.library.files.lane.tx.clone();
    let Some(d) = find(s, id) else { return };
    d.busy += 1;
    let (path, of) = (d.path.clone(), d.version);
    run(tx, move || News::Again(id, of, closing, read(&path).map(Box::new)), move |why| Some(News::Again(id, of, closing, Err(Unreadable { why, other: false }))));
}

/// On a thread, which always answers: when there can be none, or `work` panicked, with what
/// `failed` makes of why. A file "being written" for good couldn't be closed.
pub(super) fn run(tx: Sender<News>, work: impl FnOnce() -> News + Send + 'static, failed: impl Fn(String) -> Option<News> + Clone + Send + 'static) {
    let tell = move |n: Option<News>| {
        // Not sent: the window closed.
        if n.is_some_and(|n| tx.send(n).is_ok()) {
            crate::library::wake();
        }
    };
    let (here, none) = (tell.clone(), failed.clone());
    let spawned = crate::background::spawn("reference-file", move || tell(guarded(work).map_or_else(|e| failed(errors::why(&e)), Some)));
    if let Err(e) = spawned {
        tracing::warn!("couldn't start a thread for a reference file: {e}");
        here(none(e.to_string()));
    }
}

/// The files open, and the place of the one showing, for the session; none when it `reopen`s none.
pub fn saved(s: &App, reopen: bool) -> (Vec<PathBuf>, Option<usize>) {
    if !reopen {
        return (Vec::new(), None);
    }
    let kept = |d: &&Doc| d.broken.is_none();
    let open: Vec<PathBuf> = s.library.files.open.iter().filter(kept).map(|d| d.path.clone()).collect();
    let at = shown_id(s).and_then(|id| s.library.files.open.iter().filter(kept).position(|d| d.id == id));
    (open, at)
}

/// The session's files open again.
pub fn restore(s: &mut App, files: &[PathBuf], shown: Option<usize>) {
    if !crate::library::ON_DISK {
        return;
    }
    for (i, path) in files.iter().enumerate().filter(|(_, p)| p.is_file()) {
        let id = add(s, path.clone());
        if shown == Some(i) {
            show(s, id);
        }
    }
}
