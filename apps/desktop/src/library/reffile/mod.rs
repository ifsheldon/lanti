//! Reference files opened as files (spec 10.2): a `.bib`, a `.ris` or any other format the library
//! reads, in a tab of its own after the library's and the shelf's. It shows what is in the file,
//! writes it in another format, renames its citation keys, changes its entries, and adds them to
//! the library only when asked.
//!
//! What a file holds and how it is changed is `lanti_library::reffile`'s; here is what the tab
//! keeps: the file as it is now, the changes made to undo, and what the table shows of it. A
//! `.bib` is written where it is, on Save. Another format is never changed where it is: the first
//! change makes a `.bib` of it in memory, saved as a new file.
//!
//! These tabs aren't the reader's (`crate::tab::Tab`), which holds a PDF everywhere it is used:
//! they stand beside them as the library's do.

mod ask;
mod detail;
mod view;
mod watch;

pub use ask::{dialogs, holds};
pub use view::body;

use super::{FieldEdit, notice};
use crate::app::App;
use crate::edit::Closing;
use lanti_library::columns::Column;
use lanti_library::ingest::dup;
use lanti_library::listing::{self, Listing};
use lanti_library::reffile::{self as files, Converted, Lost, RefFile};
use lanti_library::{Item, search};
use lanti_library::convert::Target;
use reader_i18n::t;
use rune::{TextEdit, Tx};
use rune_kit::{SortDir, TableState};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// The extensions that are only ever reference files.
pub const EXTENSIONS: [&str; 5] = ["bib", "ris", "nbib", "enw", "ciw"];
/// Those another kind of file can have too: what's in one says.
const MAYBE: [&str; 6] = ["xml", "json", "txt", "rdf", "mrc", "marc"];
/// The most a file of no telling name is read to see what it is.
const SNIFF: u64 = 64 * 1024 * 1024;
/// The columns shown at first: a file's entries go by their keys.
const COLUMNS: [Column; 4] = [Column::CitationKey, Column::Authors, Column::Year, Column::Venue];

/// The first of these tabs' ids: past any a document's gets, so that the reader's lists of tabs
/// (those let go of as the window closes, `TabEdit`'s) can name either.
const FIRST: u64 = 1 << 40;

/// The table's key, the search field's.
const TABLE: &str = "file-table";
const SEARCH: &str = "file-search";

#[derive(Default)]
pub struct State {
    open: Vec<Doc>,
    /// The one showing, when it isn't the library or the shelf.
    pub on: Option<u64>,
    /// How many there have been, for their ids ([`FIRST`]).
    opened: u64,
    /// The question over the window.
    ask: Option<ask::Ask>,
    /// The shown project's items by what makes two the same paper, and which project's as of when.
    index: Option<(PathBuf, u64, dup::Index)>,
    lane: Lane,
    watch: watch::Watch,
}

/// What the threads that read and convert send back.
struct Lane {
    tx: Sender<News>,
    rx: Receiver<News>,
}

impl Default for Lane {
    fn default() -> Lane {
        let (tx, rx) = channel();
        Lane { tx, rx }
    }
}

enum News {
    /// A file read: its place in the tabs, its bytes and what they hold.
    Read(u64, Result<Box<Content>, String>),
    Converted(u64, Target, Box<Converted>),
}

/// A file as it is now, and what the table shows of it.
struct Content {
    file: Arc<RefFile>,
    /// The file's bytes as last read or written: another app's change is seen by them.
    disk: Vec<u8>,
    items: Vec<Item>,
    rows: Vec<Listing>,
}

fn listed(file: &RefFile) -> (Vec<Item>, Vec<Listing>) {
    let items = file.listed();
    let rows = items.iter().map(listing::listing).collect();
    (items, rows)
}

fn read(path: &Path) -> Result<Content, String> {
    let disk = std::fs::read(path).map_err(|e| super::why::why_io(path, e))?;
    let ext = path.extension().map(|e| e.to_string_lossy());
    let file = RefFile::read(&disk, ext.as_deref()).map_err(|e| super::why::why(&e))?;
    let (items, rows) = listed(&file);
    Ok(Content { file: Arc::new(file), disk, items, rows })
}

/// One change of the text: what was at `at`, and what is there now. The texts themselves would
/// be the whole file for each.
struct Step {
    at: usize,
    was: String,
    now: String,
}

impl Step {
    fn between(old: &str, new: &str) -> Step {
        let mut at = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
        while !old.is_char_boundary(at) || !new.is_char_boundary(at) {
            at -= 1;
        }
        let (a, b) = (old.get(at..).unwrap_or(""), new.get(at..).unwrap_or(""));
        let mut end = a.bytes().rev().zip(b.bytes().rev()).take_while(|(x, y)| x == y).count();
        while !a.is_char_boundary(a.len() - end) || !b.is_char_boundary(b.len() - end) {
            end -= 1;
        }
        let part = |s: &str| s.get(..s.len() - end).unwrap_or(s).to_string();
        Step { at, was: part(a), now: part(b) }
    }

    /// `text` with this change taken back (`back`) or made again.
    fn turn(&self, text: &str, back: bool) -> String {
        let (from, to) = if back { (&self.now, &self.was) } else { (&self.was, &self.now) };
        let mut out = text.to_string();
        out.replace_range(self.at..self.at + from.len(), to);
        out
    }
}

/// An open reference file.
pub struct Doc {
    id: u64,
    path: PathBuf,
    /// `None` while it is read, and when it can't be (`broken`).
    content: Option<Content>,
    broken: Option<String>,
    /// The file as it was opened, of a format that isn't changed where it is, once there are
    /// changes; and what the `.bib` made of it hasn't got.
    origin: Option<(Arc<RefFile>, Vec<Lost>)>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// How many changes the file on disk has; `None`: it is at none of these states.
    saved: Option<usize>,
    /// The entries that are in the project shown, by their items' folders.
    here: Vec<Option<PathBuf>>,
    /// `here` is to be worked out again.
    stale: bool,
    search: TextEdit,
    table: TableState,
    /// `None`: the file's own order.
    sort: Option<(Column, bool)>,
    /// Entries in the order shown.
    visible: Vec<usize>,
    /// A field being edited in place (`item`: the entry's row).
    field: Option<FieldEdit>,
    /// The name of a field being added.
    adding: Option<FieldEdit>,
    /// A conversion under way.
    converting: bool,
}

impl Doc {
    fn new(id: u64, path: PathBuf) -> Doc {
        let mut table = TableState::new().key(TABLE).multi_select(true);
        view::put_columns(&mut table);
        Doc { id, path, content: None, broken: None, origin: None, undo: Vec::new(), redo: Vec::new(), saved: Some(0), here: Vec::new(), stale: true, search: TextEdit::new(""), table, sort: None, visible: Vec::new(), field: None, adding: None, converting: false }
    }

    /// The tab's id in the strip (a document's is a number alone).
    fn tab(&self) -> String {
        format!("file-{}", self.id)
    }

    fn name(&self) -> String {
        self.path.file_name().map_or_else(|| self.path.display().to_string(), |n| n.to_string_lossy().into_owned())
    }

    fn dirty(&self) -> bool {
        self.saved != Some(self.undo.len())
    }

    fn file(&self) -> Option<&Arc<RefFile>> {
        self.content.as_ref().map(|c| &c.file)
    }

    fn row(id: &str) -> Option<usize> {
        id.strip_prefix('e')?.parse().ok()
    }

    fn row_id(entry: usize) -> String {
        format!("e{entry}")
    }

    /// The entries an action is for: those selected that show, in the table's order, else the
    /// one the cursor is on.
    fn targets(&self) -> Vec<usize> {
        let picked: Vec<usize> = self.visible.iter().copied().filter(|&i| self.table.is_selected(&Doc::row_id(i))).collect();
        if !picked.is_empty() {
            return picked;
        }
        self.table.cursor().and_then(Doc::row).filter(|i| self.visible.contains(i)).into_iter().collect()
    }

    /// The entry the details are of.
    fn selected(&self) -> Option<usize> {
        match self.targets().as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    fn refilter(&mut self) {
        let Some(c) = &self.content else {
            self.visible.clear();
            return;
        };
        let words = search::query_words(&self.search.text);
        let order = match self.sort {
            Some((column, down)) => listing::sorted(&c.items, &c.rows, column, down, |_| None),
            None => (0..c.rows.len()).collect(),
        };
        self.visible = order.into_iter().filter(|&i| search::hay_matches(&c.rows[i].hay, &words)).collect();
    }

    /// What the file holds now is `file`.
    fn put(&mut self, file: RefFile) {
        let Some(c) = &mut self.content else { return };
        (c.items, c.rows) = listed(&file);
        c.file = Arc::new(file);
        self.stale = true;
        self.refilter();
    }

    /// Read again or for the first time: the entry selected stays, by its key.
    fn take(&mut self, content: Content) {
        let was = self.selected().and_then(|i| Some(self.content.as_ref()?.items.get(i)?.key.clone()));
        self.content = Some(content);
        (self.broken, self.origin) = (None, None);
        (self.undo, self.redo, self.saved) = (Vec::new(), Vec::new(), Some(0));
        (self.field, self.adding) = (None, None);
        self.stale = true;
        self.refilter();
        self.table.reset_selection();
        if let Some(i) = was.and_then(|k| self.content.as_ref()?.items.iter().position(|i| i.key == k)) {
            self.table.select(Doc::row_id(i));
        }
    }

    /// The `.bib` its changes go into: itself, or one made of it at the first of them.
    fn bib(&mut self) -> Option<Arc<RefFile>> {
        let file = Arc::clone(self.file()?);
        if file.is_bib() {
            return Some(file);
        }
        let (bib, lost) = file.as_bib();
        self.origin = Some((file, lost));
        self.put(bib);
        self.file().cloned()
    }

    fn change(&mut self, make: impl FnOnce(&RefFile) -> lanti_library::Result<String>) -> lanti_library::Result<bool> {
        let made = self.origin.is_none();
        let Some(file) = self.bib() else { return Ok(false) };
        let old = file.text().unwrap_or_default();
        let new = match make(&file) {
            Ok(new) if new != old => new,
            r => {
                // Nothing changed: the file stays the one it was.
                if made {
                    self.back_to_origin();
                }
                return r.map(|_| false);
            }
        };
        if self.saved.is_some_and(|n| n > self.undo.len()) {
            self.saved = None;
        }
        self.undo.push(Step::between(old, &new));
        self.redo.clear();
        self.put(file.with_text(new));
        Ok(true)
    }

    fn back_to_origin(&mut self) {
        if self.undo.is_empty()
            && let Some((file, _)) = self.origin.take()
            && let Some(c) = &mut self.content
        {
            (c.items, c.rows) = listed(&file);
            c.file = file;
            self.stale = true;
            self.refilter();
        }
    }

    fn step(&mut self, back: bool) {
        (self.field, self.adding) = (None, None);
        let from = if back { &mut self.undo } else { &mut self.redo };
        let Some(step) = from.pop() else { return };
        if let Some(file) = self.bib() {
            self.put(file.with_text(step.turn(file.text().unwrap_or_default(), back)));
        }
        if back { &mut self.redo } else { &mut self.undo }.push(step);
        self.back_to_origin();
    }
}

fn shown_id(s: &App) -> Option<u64> {
    let st = &s.library.files;
    st.on.filter(|_| super::home(s) && !s.library.shelf.on)
}

/// The files' tabs, by the reader's own reckoning of a closing: "Don't save" was said to it.
fn let_go(s: &App, id: u64) -> bool {
    s.edit.discarding.contains(&id)
}

/// Whether a reference file is the tab showing.
pub fn shown(s: &App) -> bool {
    shown_id(s).is_some()
}

fn doc(s: &App) -> Option<&Doc> {
    let id = shown_id(s)?;
    s.library.files.open.iter().find(|d| d.id == id)
}

fn doc_mut(s: &mut App) -> Option<&mut Doc> {
    let id = shown_id(s)?;
    find(s, id)
}

fn find(s: &mut App, id: u64) -> Option<&mut Doc> {
    s.library.files.open.iter_mut().find(|d| d.id == id)
}

// ---- Tabs ----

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
pub fn tab_items<'a>(s: &App, k: &'a rune_kit::Kit, vertical: bool, compact: bool) -> Vec<rune_kit::shell::TabItem<'a, App>> {
    use rune_kit::shell::{TabItem, TabItemStatus};
    let on = shown_id(s);
    let st = &s.library.files;
    st.open
        .iter()
        .map(|d| {
            let status = match () {
                () if d.broken.is_some() => Some(TabItemStatus::Failed),
                () if d.content.is_none() => Some(TabItemStatus::Busy),
                () if d.dirty() => Some(TabItemStatus::Unread),
                () => None,
            };
            let name = d.name();
            let item = TabItem::new(d.tab(), if vertical { String::new() } else { name.clone() }).icon(&view::ICON).status(status).allow_drop_onto(false).help(d.path.display().to_string());
            if !vertical {
                return item;
            }
            let color = if on == Some(d.id) { k.c.text_strong } else { k.c.text_base };
            item.decorate(move |e, _| {
                let e = e.label(name.clone());
                if compact {
                    return e;
                }
                let label = rune::text(name).font(k.ty.ui_compact).color(color).truncate_middle().w_full().a11y_hidden();
                e.child(rune::row().pin(Some(32.0), Some(0.0), Some(26.0), Some(0.0)).center_y().child(label))
            })
        })
        .collect()
}

/// A press on the tab `id`: true when it is one of these.
pub fn select_tab(s: &mut App, id: &str) -> bool {
    let Some(id) = s.library.files.open.iter().find(|d| d.tab() == id).map(|d| d.id) else { return false };
    show(s, id);
    crate::settings::close(s);
    true
}

fn show(s: &mut App, id: u64) {
    if shown_id(s) != Some(id) {
        commit(s);
        super::show(s);
        s.library.files.on = Some(id);
    }
}

/// Another tab shows: what was being typed is written, as on leaving a field.
pub fn put_away(s: &mut App) {
    commit(s);
    s.library.files.on = None;
}

/// The tab `at` places after the library's and the shelf's.
pub fn show_at(s: &mut App, at: usize) {
    if let Some(id) = s.library.files.open.get(at).map(|d| d.id) {
        show(s, id);
    }
}

/// Which place the one showing has.
pub fn shown_at(s: &App) -> Option<usize> {
    let id = shown_id(s)?;
    s.library.files.open.iter().position(|d| d.id == id)
}

/// Moved among the files' own tabs.
pub fn move_tab(s: &mut App, from: usize, to: usize) {
    let open = &mut s.library.files.open;
    if from < open.len() {
        let d = open.remove(from);
        open.insert(to.min(open.len()), d);
        s.mark_dirty();
    }
}

/// A tab's ×: true when it is one of these.
pub fn close_tab(s: &mut App, id: &str) -> bool {
    let Some(id) = s.library.files.open.iter().find(|d| d.tab() == id).map(|d| d.id) else { return false };
    if commit(s) {
        close(s, id);
    }
    true
}

/// Close tab, on the one showing: true when one is.
pub fn close_shown(s: &mut App) -> bool {
    let Some(id) = shown_id(s) else { return false };
    if commit(s) {
        close(s, id);
    }
    true
}

fn close(s: &mut App, id: u64) {
    if s.library.files.open.iter().any(|d| d.id == id && d.dirty()) {
        show(s, id);
        s.library.files.ask = Some(ask::Ask::Closing(id, Closing::Tab(id)));
    } else {
        drop_doc(s, id);
    }
}

/// The tab goes: the one after it shows, or the one before, or what is behind them all.
fn drop_doc(s: &mut App, id: u64) {
    let was = shown_id(s) == Some(id);
    let st = &mut s.library.files;
    let Some(at) = st.open.iter().position(|d| d.id == id) else { return };
    let d = st.open.remove(at);
    if was {
        st.on = None;
        if let Some(next) = st.open.get(at).or_else(|| at.checked_sub(1).and_then(|i| st.open.get(i))).map(|d| d.id) {
            st.on = Some(next);
        } else if !s.tabs.is_empty() {
            super::leave(s);
        }
    }
    follow(s);
    if crate::recents::enabled() && d.broken.is_none() {
        s.recent.retain(|p| *p != d.path);
        s.recent.insert(0, d.path);
        s.recent.truncate(crate::app::RECENT);
    }
    s.mark_dirty();
}

// ---- Opening ----

thread_local! {
    /// Every window's open files: one file is in one tab, whichever window is asked for it.
    static OPEN: RefCell<Vec<(crate::windows::Id, PathBuf)>> = const { RefCell::new(Vec::new()) };
}

/// The files open changed, or where they are: watched there.
fn follow(s: &mut App) {
    let me = s.id;
    let st = &mut s.library.files;
    st.watch.follow(st.open.iter().map(|d| (d.id, d.path.clone())).collect());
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
    if super::ON_DISK { options.filter(t::library_reference_files(), &EXTENSIONS) } else { options }
}

/// Whether the file at `path` is one to open here: by its name, or for a name that says nothing,
/// by what is in it.
pub fn is(path: &Path) -> bool {
    if !super::ON_DISK {
        return false;
    }
    if named(path) {
        return !path.is_dir();
    }
    let maybe = path.extension().is_none_or(|e| MAYBE.iter().any(|x| e.eq_ignore_ascii_case(x)));
    if !maybe || std::fs::metadata(path).map_or(true, |m| !m.is_file() || m.len() > SNIFF) {
        return false;
    }
    let ext = path.extension().map(|e| e.to_string_lossy());
    std::fs::read(path).is_ok_and(|b| !crate::files::has_pdf_header(&b) && RefFile::read(&b, ext.as_deref()).is_ok())
}

/// The file at `path` opened in a tab, or the tab it is in shown. False when it isn't one to
/// open here (`App::open_path`, which every way of opening a file goes through, then goes on).
pub fn open(s: &mut App, path: &Path) -> bool {
    if !is(path) {
        return false;
    }
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if let Some(h) = window_with(s, &path).filter(|w| *w != s.id).and_then(crate::windows::handle) {
        h.update(move |s: &mut App, _: &mut Tx| {
            open(s, &path);
        });
        h.open();
        return true;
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
    true
}

fn add(s: &mut App, path: PathBuf) -> u64 {
    let st = &mut s.library.files;
    let id = FIRST + st.opened;
    st.opened += 1;
    st.open.push(Doc::new(id, path));
    follow(s);
    load(s, id);
    id
}

/// Read the file of tab `id` on a thread.
fn load(s: &mut App, id: u64) {
    let tx = s.library.files.lane.tx.clone();
    let Some(d) = find(s, id) else { return };
    let path = d.path.clone();
    run(tx, move || News::Read(id, read(&path).map(Box::new)));
}

/// On a thread; here, where there can be none.
fn run(tx: Sender<News>, work: impl FnOnce() -> News + Send + 'static) {
    let spawned = crate::background::spawn("reference-file", move || {
        // Not sent: the window closed.
        if tx.send(work()).is_ok() {
            super::wake();
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("couldn't start a thread for a reference file: {e}");
    }
}

/// The files open, and the place of the one showing, for the session.
pub fn saved(s: &App) -> (Vec<PathBuf>, Option<usize>) {
    if !crate::session::reopens() {
        return (Vec::new(), None);
    }
    let kept = |d: &&Doc| d.broken.is_none();
    let open: Vec<PathBuf> = s.library.files.open.iter().filter(kept).map(|d| d.path.clone()).collect();
    let at = shown_id(s).and_then(|id| s.library.files.open.iter().filter(kept).position(|d| d.id == id));
    (open, at)
}

/// The session's files open again.
pub fn restore(s: &mut App, files: &[PathBuf], shown: Option<usize>) {
    if !super::ON_DISK {
        return;
    }
    for (i, path) in files.iter().enumerate().filter(|(_, p)| p.is_file()) {
        let id = add(s, path.clone());
        if shown == Some(i) {
            show(s, id);
        }
    }
}

/// A file is being read (`--settle` waits for it).
pub fn loading(s: &App) -> bool {
    s.library.files.open.iter().any(|d| d.content.is_none() && d.broken.is_none() || d.converting)
}

/// Once a frame: what the threads and the watcher have, and which entries the project has.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let mut changed = ask::go_ahead(s, tx);
    while let Ok(n) = s.library.files.lane.rx.try_recv() {
        changed = true;
        match n {
            News::Read(id, read) => landed(s, id, read),
            News::Converted(id, target, c) => {
                if let Some(d) = find(s, id) {
                    d.converting = false;
                }
                ask::converted(s, id, target, *c);
                ask::go_ahead(s, tx);
            }
        }
    }
    for id in s.library.files.watch.changed() {
        load(s, id);
    }
    changed | mark(s)
}

/// A file read: for the first time, or because it changed on disk.
fn landed(s: &mut App, id: u64, read: Result<Box<Content>, String>) {
    let Some(d) = find(s, id) else { return };
    match read {
        // The app's own save, or a change back.
        Ok(c) if d.content.as_ref().is_some_and(|have| have.disk == c.disk) => {}
        Ok(_) if d.dirty() => s.library.files.ask = Some(ask::Ask::Changed(id, None)),
        Ok(c) => {
            d.take(*c);
            if let Some(first) = d.visible.first().filter(|_| d.table.cursor().is_none()) {
                d.table.select(Doc::row_id(*first));
            }
        }
        // Gone or unreadable now: what was read stays, to be saved again.
        Err(why) if d.content.is_none() => d.broken = Some(why),
        Err(why) => tracing::debug!("{} doesn't read now: {why}", d.path.display()),
    }
}

/// Which entries the project shown has, worked out when either changed and nothing is being added.
fn mark(s: &mut App) -> bool {
    let Some(id) = shown_id(s) else { return false };
    let st = &mut s.library;
    let Some(data) = st.data.as_ref().filter(|_| !matches!(st.load, super::Load::Loading(_))) else { return false };
    let root = &data.lib.project.root;
    if st.back.ingest.borrow().has(root, st.me) {
        return false;
    }
    let files = &mut st.files;
    if files.index.as_ref().is_none_or(|(r, rev, _)| r != root || *rev != st.data_rev) {
        files.index = Some((root.clone(), st.data_rev, dup::Index::new(&data.lib)));
        for d in &mut files.open {
            d.stale = true;
        }
    }
    let Some((_, _, ix)) = &files.index else { return false };
    let Some(d) = files.open.iter_mut().find(|d| d.id == id && d.stale) else { return false };
    let Some(c) = &d.content else { return false };
    d.here = c.file.already_in(ix).into_iter().map(|at| at.and_then(|i| data.lib.items.get(i)).map(|i| i.dir.clone())).collect();
    d.stale = false;
    true
}

/// Nothing in any of the files is unsaved.
pub fn none_unsaved(s: &App) -> bool {
    !s.library.files.open.iter().any(Doc::dirty)
}

// ---- What is done to them ----

fn failed(s: &mut App, title: String, why: String) {
    s.library.failed = Some(super::Failed { title, details: Some(why), shown: false });
}

/// A change of the file showing: true when it was made, or there was nothing to change.
fn change(s: &mut App, make: impl FnOnce(&RefFile) -> lanti_library::Result<String>) -> Result<(), String> {
    let Some(d) = doc_mut(s) else { return Ok(()) };
    d.change(make).map(|_| ()).map_err(|e| {
        tracing::debug!("a reference file wasn't changed: {e}");
        match e.code {
            "invalid_key" => t::library_key_invalid().to_string(),
            "key_exists" => t::library_file_key_taken().to_string(),
            _ if e.message.contains("brace") => t::library_braces().to_string(),
            _ => super::why::why(&e),
        }
    })
}

pub fn can_undo(s: &App) -> bool {
    doc(s).is_some_and(|d| !d.undo.is_empty()) && s.library.files.ask.is_none()
}

pub fn can_redo(s: &App) -> bool {
    doc(s).is_some_and(|d| !d.redo.is_empty()) && s.library.files.ask.is_none()
}

pub fn undo(s: &mut App, _tx: &mut Tx) {
    if let Some(d) = doc_mut(s) {
        d.step(true);
    }
}

pub fn redo(s: &mut App, _tx: &mut Tx) {
    if let Some(d) = doc_mut(s) {
        d.step(false);
    }
}

pub fn can_save(s: &App) -> bool {
    doc(s).is_some_and(|d| d.content.is_some())
}

/// Save: the `.bib` where it is; what was made of another format, where the person says.
pub fn save_command(s: &mut App, tx: &mut Tx) {
    if !commit(s) {
        return;
    }
    if let Some(id) = shown_id(s) {
        save(s, id, None, false, tx);
    }
}

/// Save As: the file's records in any format that can be written.
pub fn save_as_command(s: &mut App, tx: &mut Tx) {
    if commit(s)
        && let Some(id) = shown_id(s)
    {
        save_as(s, id, None, tx);
    }
}

/// Save tab `id`'s file, then go on `closing`. `over`: whatever another app wrote there since.
fn save(s: &mut App, id: u64, closing: Option<Closing>, over: bool, tx: &mut Tx) {
    let Some(d) = find(s, id) else { return };
    if d.origin.is_some() {
        return save_as(s, id, closing, tx);
    }
    if !d.dirty() {
        return go_on(s, id, closing, tx);
    }
    let path = d.path.clone();
    let Some(c) = &d.content else { return };
    // Gone is no one's change: it is written again.
    if !over && std::fs::read(&path).is_ok_and(|now| now != c.disk) {
        s.library.files.ask = Some(ask::Ask::Changed(id, closing));
        return;
    }
    let Some(bytes) = c.file.bytes() else { return };
    match write(&path, &bytes) {
        Ok(()) => {
            if let Some(d) = find(s, id) {
                d.saved = Some(d.undo.len());
                if let Some(c) = &mut d.content {
                    c.disk = bytes;
                }
            }
            s.mark_dirty();
            go_on(s, id, closing, tx);
        }
        Err(why) => {
            crate::edit::call_off(s, closing);
            failed(s, t::library_file_couldnt_save(name_of(&path)), why);
        }
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    // Never over a library attachment (spec 4.6), as every save the app makes.
    super::annotations::guard(path).map_err(|e| e.to_string())?;
    lanti_library::fsio::save(path, bytes).map_err(|e| super::why::why(&e))
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// Once tab `id` is saved or let go of: the closing that waited for it.
fn go_on(s: &mut App, id: u64, closing: Option<Closing>, tx: &mut Tx) {
    match closing {
        None => {}
        Some(Closing::Tab(_)) => drop_doc(s, id),
        Some(how) => crate::edit::go_on(s, how, tx),
    }
}

/// The system's dialog for a new file in `target`, or in any format that can be written;
/// `closing` is called off when it is cancelled.
fn ask_where(d: &Doc, target: Option<Target>, closing: Option<Closing>, tx: &mut Tx, then: impl FnOnce(&mut App, Target, PathBuf, &mut Tx) + 'static) {
    let first = target.unwrap_or(Target::Bibtex);
    let to = files::beside(&d.path, first);
    let mut options = rune::FileDialogOptions { title: t::save_as_title().into(), directory: to.parent().map(Path::to_path_buf), file_name: to.file_name().map(|n| n.to_string_lossy().into_owned()), ..Default::default() };
    for f in std::iter::once(first).chain(Target::ALL.into_iter().filter(|f| target.is_none() && *f != first)) {
        options = options.filter(f.name(), extensions(f));
    }
    tx.save_file(options, move |s: &mut App, result, tx| {
        let Ok(Some(to)) = result else { return crate::edit::call_off(s, closing) };
        let ext = to.extension().map(|e| e.to_string_lossy().into_owned());
        then(s, target.or_else(|| Target::from_extension(ext.as_deref()?)).unwrap_or(first), to, tx);
    });
}

fn extensions(f: Target) -> &'static [&'static str] {
    match f {
        Target::Bibtex => &["bib"],
        Target::Ris => &["ris"],
        Target::CslJson => &["json"],
        Target::EndnoteXml => &["xml"],
    }
}

fn save_as(s: &mut App, id: u64, closing: Option<Closing>, tx: &mut Tx) {
    let Some(d) = find(s, id) else { return };
    ask_where(d, None, closing, tx, move |s, target, to, tx| {
        let Some(d) = find(s, id) else { return };
        let Some(file) = d.file() else { return };
        let mut made = file.convert(target, None);
        if let Some((_, lost)) = &d.origin {
            // What the changes began without, before what this format has no place for.
            made.lost.splice(0..0, lost.iter().cloned());
        }
        ask::before_writing(s, ask::Writing { id, target, made, to: Some(to), becomes: true, closing }, tx);
    });
}

/// The file in another format, written as a new file.
fn convert(s: &mut App, target: Target) {
    let tx = s.library.files.lane.tx.clone();
    let Some(d) = doc_mut(s) else { return };
    let Some(file) = d.file().cloned() else { return };
    d.converting = true;
    let id = d.id;
    run(tx, move || News::Converted(id, target, Box::new(file.convert(target, None))));
}

/// A file written: the tab goes on as it (Save As), or stays (Convert), and it is said.
fn written(s: &mut App, w: ask::Writing, to: &Path, tx: &mut Tx) {
    let bytes = w.made.text.into_bytes();
    if let Err(why) = write(to, &bytes) {
        crate::edit::call_off(s, w.closing);
        return failed(s, t::library_file_couldnt_save(name_of(to)), why);
    }
    if w.becomes
        && let Some(d) = find(s, w.id)
    {
        d.path = std::fs::canonicalize(to).unwrap_or_else(|_| to.to_path_buf());
        if w.target == Target::Bibtex && d.file().is_some_and(|f| f.is_bib()) {
            // The same text: what was done stays to be undone.
            d.origin = None;
            d.saved = Some(d.undo.len());
            if let Some(c) = &mut d.content {
                c.disk = bytes;
            }
        } else {
            let read = read(&d.path);
            if let Ok(c) = read {
                d.take(c);
            }
        }
        follow(s);
        s.mark_dirty();
    }
    notice::show(s, t::library_file_saved(name_of(to)), None);
    go_on(s, w.id, w.closing, tx);
}

// ---- Entries ----

/// The field or key being edited is written, or the tab stays: false when it can't be.
fn commit(s: &mut App) -> bool {
    detail::commit(s)
}

pub fn can_copy(s: &App) -> bool {
    doc(s).is_some_and(|d| d.field.is_none() && d.adding.is_none() && !d.targets().is_empty()) && s.library.files.ask.is_none() && !s.settings.open
}

pub fn can_delete(s: &App) -> bool {
    can_copy(s)
}

/// Delete the entries selected; those another entry names are asked about.
pub fn delete_command(s: &mut App, _tx: &mut Tx) {
    let Some(d) = doc(s) else { return };
    let gone = d.targets();
    let Some(file) = d.file() else { return };
    let named = named_by(file, &gone);
    if named.is_empty() {
        delete(s, &gone);
    } else {
        s.library.files.ask = Some(ask::Ask::Named(gone, named));
    }
}

/// The keys of the entries that name one of `gone` and stay.
fn named_by(file: &RefFile, gone: &[usize]) -> Vec<String> {
    let mut by: Vec<usize> = gone.iter().flat_map(|&g| file.referring(g)).map(|(i, _)| i).filter(|i| !gone.contains(i)).collect();
    by.sort_unstable();
    by.dedup();
    by.into_iter().filter_map(|i| file.entries.get(i)).map(|e| e.key.clone()).collect()
}

fn delete(s: &mut App, gone: &[usize]) {
    let Some(d) = doc_mut(s) else { return };
    let at = d.visible.iter().position(|i| gone.contains(i)).unwrap_or(0);
    if let Err(why) = change(s, |f| f.without(gone)) {
        return failed(s, t::library_couldnt_save().to_string(), why);
    }
    // The one that took its place.
    let Some(d) = doc_mut(s) else { return };
    d.table.reset_selection();
    if let Some(&i) = d.visible.get(at.min(d.visible.len().saturating_sub(1))) {
        d.table.select(Doc::row_id(i));
    }
}

fn copy_keys(s: &mut App, tx: &mut Tx) {
    let Some(d) = doc(s) else { return };
    let Some(f) = d.file() else { return };
    let keys: Vec<&str> = d.targets().into_iter().filter_map(|i| f.entries.get(i)).map(|e| e.key.as_str()).filter(|k| !k.is_empty()).collect();
    if keys.is_empty() {
        return;
    }
    let (n, words) = (keys.len(), keys.join(","));
    tx.copy(words);
    notice::show(s, t::library_copied_keys(n as u64), None);
}

pub fn copy_bibtex(s: &mut App, tx: &mut Tx) {
    let Some(d) = doc(s) else { return };
    let Some(f) = d.file() else { return };
    let texts: Vec<String> = d.targets().into_iter().filter_map(|i| f.entry_text(i)).map(|t| t.trim_end().to_string()).collect();
    if texts.is_empty() {
        return;
    }
    tx.copy(format!("{}\n", texts.join("\n\n")));
    notice::show(s, t::library_copied_bibtex(texts.len() as u64), None);
}

/// Whether there is a project to add to.
fn can_add(s: &App) -> bool {
    s.library.data.is_some() && !s.library.stale() && doc(s).and_then(Doc::file).is_some_and(|f| !f.entries.is_empty())
}

/// Add the entries selected to the project shown, in the collection picked there; with several
/// in the file and one selected by the cursor alone, that one.
fn add_to_library(s: &mut App, which: Option<Vec<usize>>) {
    if !can_add(s) {
        return;
    }
    let Some(d) = doc(s) else { return };
    let Some(f) = d.file() else { return };
    let reqs = f.requests(which.as_deref(), &d.name());
    super::ingest::add_from_file(s, reqs);
}

/// An entry that is in the project: shown there.
fn show_there(s: &mut App, dir: &Path, tx: &mut Tx) {
    super::show(s);
    super::ingest::reveal(s, dir, tx);
}

// ---- The list ----

pub fn focus_search(_s: &mut App, tx: &mut Tx) {
    tx.focus(SEARCH, true);
    tx.select_all_text(SEARCH);
}

fn to_top(s: &App, tx: &mut Tx) {
    if let Some(&i) = doc(s).and_then(|d| d.visible.first()) {
        tx.scroll_into_view_in(TABLE, Doc::row_id(i));
    }
}

fn search_changed(s: &mut App, tx: &mut Tx) {
    if let Some(d) = doc_mut(s) {
        d.refilter();
    }
    to_top(s, tx);
}

/// A header pressed: up, down, then the file's own order again.
fn sort_by(s: &mut App, column: &str, dir: SortDir, tx: &mut Tx) {
    let Some(c) = Column::from_id(column) else { return };
    let Some(d) = doc_mut(s) else { return };
    if d.sort == Some((c, true)) {
        d.sort = None;
        d.table.clear_sort();
    } else {
        d.sort = Some((c, dir == SortDir::Descending));
    }
    d.refilter();
    to_top(s, tx);
}

// ---- Renaming keys ----

/// Rename keys…: what each would be by the convention, to look through first.
pub fn rekey_command(s: &mut App, _tx: &mut Tx) {
    if !commit(s) {
        return;
    }
    let Some(f) = doc(s).and_then(Doc::file) else { return };
    let rows: Vec<ask::Rename> = f.conventional_keys().into_iter().enumerate().filter_map(|(entry, new)| f.entries.get(entry).filter(|e| e.key != new).map(|e| ask::Rename { entry, old: e.key.clone(), new, on: true })).collect();
    if rows.is_empty() {
        return notice::show(s, t::library_file_keys_fine().to_string(), None);
    }
    s.library.files.ask = Some(ask::Ask::Rekey(Box::new(ask::Rekey::new(rows))));
}

/// Find duplicates….
pub fn duplicates_command(s: &mut App, _tx: &mut Tx) {
    if !commit(s) {
        return;
    }
    if !ask::next_twins(s, 0) {
        notice::show(s, t::library_file_no_duplicates().to_string(), None);
    }
}

/// A file with entries is showing (the commands above).
pub fn has_entries(s: &App) -> bool {
    doc(s).and_then(Doc::file).is_some_and(|f| !f.entries.is_empty())
}
