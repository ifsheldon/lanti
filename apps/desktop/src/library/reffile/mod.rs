//! Reference files opened as files (spec 10.2): a `.bib`, a `.ris` or any other format the library
//! reads, in a tab of its own after the library's and the shelf's. It shows what is in the file,
//! writes it in another format, renames its citation keys, changes its entries, and adds them to
//! the library only when asked.
//!
//! What a file holds and how it is changed is `lanti_library::reffile`'s; here is what the tab
//! keeps: the file as it is now, the changes made to undo, and what the table shows of it. A
//! `.bib` is written where it is, on Save. Another format is never changed where it is: the first
//! change makes a `.bib` of it in memory, saved as a new file. What isn't saved outlives a crash
//! (`recovery`).
//!
//! These tabs aren't the reader's (`crate::tab::Tab`), which holds a PDF everywhere it is used:
//! they stand beside them as the library's do.

mod ask;
mod detail;
mod doc;
mod entries;
pub mod recovery;
mod save;
mod tabs;
mod view;

pub(super) use ask::lost_name;
pub use ask::{dialogs, holds};
pub use doc::Doc;
pub use entries::*;
pub use save::*;
pub use tabs::*;
pub use view::{body, offers, save_columns, usual_columns, widest};

use super::backend::moved;
use super::backend::watched_files::WatchedFiles;
use super::errors;
use super::table::columns;
use super::tabs::Front;
use crate::app::App;
use crate::edit::Closing;
use ask::Writing;
use detail::settled;
use doc::{Content, Form, Unreadable};
use lanti_library::columns::Column;
use lanti_library::ingest::dup;
use lanti_library::listing::Sort;
use lanti_library::reffile::RefFile;
use lanti_library::ErrorKind;
use reader_i18n::t;
use rune::Tx;
use rune_kit::{SortDir, TableState};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// The extensions that are only ever reference files.
pub const EXTENSIONS: [&str; 5] = ["bib", "ris", "nbib", "enw", "ciw"];
/// Those another kind of file can have too: what's in one says.
const MAYBE: [&str; 6] = ["xml", "json", "txt", "rdf", "mrc", "marc"];
/// The most a file of no telling name is read to see what it is.
const SNIFF: u64 = 64 * 1024 * 1024;
/// And the most that is read as it is opened, which takes a millisecond.
const AT_ONCE: u64 = 64 * 1024;
/// The columns shown at first: a file's entries go by their keys.
const COLUMNS: [Column; 4] = [Column::CitationKey, Column::Authors, Column::Year, Column::Venue];

/// The first of these tabs' ids: past any a document's gets, so that the reader's lists of tabs
/// (those let go of as the window closes, `TabEdit`'s) can name either.
const FIRST: u64 = 1 << 40;

/// The table's key, the search field's.
const TABLE: &str = "file-table";
const SEARCH: &str = "file-search";

/// The open files, for another editor's save, a `git checkout`, an agent's `lib file rekey`.
static WATCHED: WatchedFiles = WatchedFiles::new("watch-reference-files", Duration::from_secs(1), true);

#[derive(Default)]
pub struct State {
    open: Vec<Doc>,
    /// How many there have been, for their ids ([`FIRST`]).
    opened: u64,
    /// The question over the window, and those that came up while it was.
    ask: Option<ask::Ask>,
    waiting: Vec<ask::Ask>,
    /// A file that was read here and holds no references: on its way to the reader, which says
    /// what is wrong with it.
    refused: Option<PathBuf>,
    /// The shown project's items by what makes two the same paper, and which project's as of when.
    index: Option<(PathBuf, u64, dup::Index)>,
    /// What a session that didn't end had unsaved, not answered yet.
    found: Vec<recovery::Found>,
    lane: Lane,
}

impl State {
    /// The table of the file `id`, while it is open.
    pub fn table(&self, id: u64) -> Option<&TableState> {
        self.open.iter().find(|d| d.id == id).map(|d| &d.table)
    }

    pub fn table_mut(&mut self, id: u64) -> Option<&mut TableState> {
        self.open.iter_mut().find(|d| d.id == id).map(|d| &mut d.table)
    }
}

impl State {
    pub(super) fn composing(&self) -> bool {
        matches!(&self.ask, Some(ask::Ask::Rekey(_, r)) if r.composing())
            || self.open.iter().any(|d| d.search.is_composing() || d.field.iter().map(|f| &f.typed).chain(&d.adding).any(|t| t.edit.is_composing()))
    }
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
    /// A tab's file, read when the tab was at this version.
    Read(u64, u64, Result<Box<Content>, Unreadable>),
    /// Read in place of its changes, for a closing.
    Again(u64, u64, Option<Closing>, Result<Box<Content>, Unreadable>),
    /// The `.bib` for the changes to this file, should there be any.
    Ahead(u64, Arc<RefFile>, Box<Form>),
    Converted(Box<Writing>),
    /// It couldn't be, for a closing perhaps, and why.
    Unconverted(u64, Option<Closing>, String),
    /// Written where it is: its bytes, or `None` when another app had changed it.
    Saved(u64, Result<Option<Arc<[u8]>>, String>),
    /// Written to a new file: where that is, and what it holds when the tab goes on as it.
    Written(Box<Writing>, PathBuf, Option<Box<Content>>),
    /// The new file couldn't be written, and why.
    Unwritten(u64, PathBuf, String),
    /// What a session that didn't end left behind, one of those read for its tab, and a tab
    /// whose changes couldn't be kept.
    Found(Vec<recovery::Found>),
    Recovered(u64, recovery::Found, Result<Box<recovery::Before>, String>),
    Unkept(u64),
}

fn shown_id(s: &App) -> Option<u64> {
    match super::tabs::front(s)? {
        Front::File(id) => Some(id),
        _ => None,
    }
}

/// The files' tabs, by the reader's own reckoning of a closing: "Don't save" was said to it.
fn may_go(s: &App, id: u64) -> bool {
    s.edit.discarding.contains(&id)
}

/// "Don't save", and nothing calls the closing off any more: what it holds counts as saved.
pub fn let_go(s: &mut App, id: u64) {
    if let Some(d) = find(s, id) {
        d.saved = Some(d.undo.len());
    }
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

/// An item's `ref.bib` open as a file is elsewhere now perhaps: where it was, there is no folder
/// left to save it in.
pub(super) fn follow_moved(s: &mut App, moved: &moved::Moved) {
    let mut any = false;
    for d in &mut s.library.files.open {
        if let Some(now) = moved.path(&d.path) {
            d.path = now;
            d.kept.outdated();
            any = true;
        }
    }
    if any {
        follow(s);
    }
}

/// A file is being read, made another or written (`--settle` waits for it).
pub fn loading(s: &App) -> bool {
    s.library.files.open.iter().any(|d| d.content.is_none() && d.broken.is_none() || d.busy > 0 || d.saving.is_some())
}

/// Once a frame: what the threads and the watcher have, and which entries the project has.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let mut changed = false;
    while let Ok(n) = s.library.files.lane.rx.try_recv() {
        changed = true;
        match n {
            News::Read(id, of, read) => landed(s, id, of, read),
            News::Again(id, of, how, read) => landed_over(s, id, of, how, read, tx),
            News::Ahead(id, of, bib) => {
                if let Some(d) = find(s, id).filter(|d| d.is_at(&of)) {
                    d.ahead = Some(*bib);
                }
            }
            News::Converted(w) => converted(s, w),
            News::Saved(id, done) => saved_to(s, id, done, tx),
            News::Unconverted(id, how, why) => unconverted(s, id, how, why),
            News::Written(w, to, content) => written(s, *w, to, content, tx),
            News::Unwritten(id, to, why) => unwritten(s, id, &to, why),
            News::Found(found) => recovery::offer(s, found),
            News::Recovered(id, found, before) => recovery::recovered(s, id, found, before),
            News::Unkept(id) => {
                if let Some(d) = find(s, id) {
                    d.kept.outdated();
                }
            }
        }
    }
    changed |= ask::next(s, tx);
    for (path, now) in WATCHED.changed() {
        // One that is gone may be on its way back, as some programs write a file: what was read
        // stays till then.
        if let Some(d) = s.library.files.open.iter_mut().find(|d| d.path == path)
            && now.is_some()
            && d.content.as_ref().is_none_or(|c| c.stamp != now)
        {
            d.look = true;
        }
    }
    let asked = ask::of_entries(s);
    let look: Vec<u64> = s.library.files.open.iter().filter(|d| d.look && !d.held(asked == Some(d.id))).map(|d| d.id).collect();
    for id in look {
        load(s, id);
    }
    recovery::poll(s, tx);
    changed | mark(s)
}

/// A file read: for the first time, or because it changed on disk. One of a version (`of`) the tab
/// isn't at any more, or that is in use now, is read again.
fn landed(s: &mut App, id: u64, of: u64, read: Result<Box<Content>, Unreadable>) {
    let asked = ask::of_entries(s);
    let Some(d) = find(s, id) else { return };
    match read {
        _ if d.version != of || d.held(asked == Some(id)) => d.look = true,
        // The app's own save, or a change back.
        Ok(c) if d.content.as_ref().is_some_and(|have| have.disk == c.disk) => {}
        Ok(_) if d.dirty() => ask::later(s, ask::Ask::Changed(id, None)),
        Ok(c) => {
            d.show(*c);
            prepare(s, id);
        }
        Err(e) if d.content.is_none() => {
            d.broken = Some(e.why);
            if e.other && d.guess {
                let path = d.path.clone();
                drop_doc(s, id);
                s.library.files.refused = Some(path.clone());
                s.open_path(path);
            }
        }
        // Gone or unreadable now: what was read stays, to be saved again.
        Err(e) => tracing::debug!("{} doesn't read now: {}", d.path.display(), e.why),
    }
}

/// A file read in place of its changes, which were let go of for `closing`.
fn landed_over(s: &mut App, id: u64, of: u64, closing: Option<Closing>, read: Result<Box<Content>, Unreadable>, tx: &mut Tx) {
    let asked = ask::of_entries(s);
    let Some(d) = find(s, id) else { return };
    let closing = d.idle(closing);
    match read {
        // Changed since: those changes weren't let go of.
        _ if d.version != of || d.held(asked == Some(id)) => {
            d.look = true;
            crate::edit::call_off(s, closing);
        }
        Ok(c) => {
            d.take(*c);
            prepare(s, id);
            go_on(s, id, closing, tx);
        }
        Err(e) => {
            let name = d.name();
            failed(s, t::library_file_couldnt_open(name), e.why);
            crate::edit::call_off(s, closing);
        }
    }
}

/// The `.bib` that changes to a file of another format go into, made before there are any.
fn prepare(s: &mut App, id: u64) {
    let lane = s.library.files.lane.tx.clone();
    let Some(file) = find(s, id).and_then(|d| d.file()).filter(|f| !f.is_bib()).cloned() else { return };
    run(lane, move || {
        let bib = Form::bib_of(&file);
        News::Ahead(id, file, Box::new(bib))
        // Without it the first change makes its own.
    }, |_| None);
}

/// Which entries the project shown has, worked out when either changed and nothing is being added.
fn mark(s: &mut App) -> bool {
    let Some(id) = shown_id(s) else { return false };
    let st = &mut s.library;
    let Some(data) = st.data.as_ref().filter(|_| !matches!(st.load, super::Load::Loading)) else { return false };
    let root = &data.lib.project.root;
    if st.backend.ingest.borrow().has(root, st.me) {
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
    let there = c.now.file.already_in(ix).into_iter().enumerate();
    d.here = there.filter_map(|(at, item)| Some((d.id_at(at)?, data.lib.items.get(item?)?.dir.clone()))).collect();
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

/// A change of tab `id`'s file: `Ok` when it was made, or there was nothing to change.
fn change(s: &mut App, id: u64, make: impl FnOnce(&RefFile) -> lanti_library::Result<String>) -> Result<(), String> {
    let Some(d) = find(s, id) else { return Ok(()) };
    d.change(make).map(|_| ()).map_err(|e| {
        tracing::debug!("a reference file wasn't changed: {e}");
        match e.kind {
            ErrorKind::KeyExists => t::library_file_key_taken().to_string(),
            ErrorKind::UnbalancedBraces => t::library_braces().to_string(),
            _ => errors::why(&e),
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
    step(s, true);
}

pub fn redo(s: &mut App, _tx: &mut Tx) {
    step(s, false);
}

/// What is being typed is a change like the others: written first, or nothing is taken back.
fn step(s: &mut App, back: bool) {
    if commit(s)
        && let Some(d) = doc_mut(s)
    {
        d.step(back);
    }
}

// ---- The list ----

pub fn focus_search(_s: &mut App, tx: &mut Tx) {
    tx.focus(SEARCH, true);
    tx.select_all_text(SEARCH);
}

fn to_top(s: &App, tx: &mut Tx) {
    if let Some(first) = doc(s).and_then(|d| Some(d.row_id(*d.visible.first()?))) {
        tx.scroll_into_view_in(TABLE, first);
    }
}

fn search_changed(s: &mut App, tx: &mut Tx) {
    if let Some(d) = doc_mut(s) {
        d.refilter();
    }
    to_top(s, tx);
}

/// A header pressed: one way, the other, then the file's own order again.
pub(super) fn sort_by(s: &mut App, column: &str, dir: SortDir, tx: &mut Tx) {
    let Some(c) = Column::from_id(column) else { return };
    let Some(d) = doc_mut(s) else { return };
    // The other way is up for a column of dates, which starts with the latest.
    if d.sort == Some(Sort { column: c, descending: !c.is_date() }) {
        d.sort = None;
        d.table.clear_sort();
    } else {
        let dir = columns::sort_dir(&mut d.table, d.sort.map(|s| s.column), c, dir);
        d.sort = Some(Sort { column: c, descending: dir == SortDir::Descending });
    }
    d.refilter();
    to_top(s, tx);
}
