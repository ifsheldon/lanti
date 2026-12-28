//! Cut, copy and paste of items and collections (`moves` does the work, `lanti_library::transfer`
//! under it).
//!
//! What they act on: the sidebar's collection when the keyboard is on its row, else the table's
//! selection (`super::targets`). Paste goes into the collection picked in the sidebar (none, or
//! a tag: the project's top level), in the project shown, so an item copied in one project is
//! pasted in another after switching to it. What was copied can be pasted as a link too: the same
//! item, in that collection as well.
//!
//! Copy and Cut also put the items' BibTeX on the system clipboard as text, so pasting in an
//! editor gives their entries. How the app knows, on Paste, that the clipboard is still its own:
//! it remembers the exact text it put there, and a paste whose text is that text (and no files)
//! is its own; any other paste is someone else's (a DOI, BibTeX from a web page) and is today's
//! Add. A paste that isn't ours also drops what was cut: the person copied something else since.
//! The text is compared whole, not hashed or tagged: what's on the clipboard is plain text, as
//! every other program sees it, and a clipboard manager that hands the same text back is still
//! pasting the same items. The one false match is someone copying exactly the same BibTeX from
//! elsewhere, which would paste the same items: those, by the same rules.
//!
//! That text goes without the fields the setting says (`without`), and so does Copy BibTeX's. Pasted
//! here it is the entry with every field all the same: the whole text is kept beside what was put on
//! the clipboard, and stands in for it ([`whole`]).
//!
//! What was cut shows dimmed in the table until it's pasted, or until the cut is dropped: Escape,
//! another Copy or Cut, or a paste of something else. Cut in one window, it can be pasted in
//! another, as the clipboard is every window's. A cut pastes once; a copy can be pasted
//! again (the second time the paper is in that project already, and says so).

use super::backend::jobs::Job;
use super::backend::moved::Moved;
use super::backend::moves::{self, Carry, Todo};
use super::first_run::tour;
use super::sidebar::collections;
use super::table::below;
use super::{Failed, actions, errors, notice, without};
use crate::app::App;
use crate::windows::Id;
use lanti_library::{Collection, Item, Without};
use lanti_library::transfer::{Mode, What};
use reader_i18n::t;
use rune::Tx;
use std::borrow::Cow;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// What Copy or Cut took, until it's pasted or dropped.
pub struct Held {
    mode: Mode,
    /// The project it is in.
    root: PathBuf,
    what: Vec<What>,
    /// The collection it was taken from, as the sidebar had it: what is there by a link has the
    /// link cut, not the item.
    from: Option<Collection>,
    /// The items' folders: dimmed while cut.
    dirs: HashSet<PathBuf>,
    /// The text put on the system clipboard: a paste of exactly this is ours. None while it is
    /// being read, for what the clipboard holds then is still what it was.
    text: Option<Rc<str>>,
}

/// Entries' BibTeX on its way to the clipboard.
pub(super) struct Bib {
    entries: usize,
    text: String,
    /// The same with every field, when some were left out.
    whole: Option<String>,
}

impl Bib {
    /// Of each entry's text: `without` some fields, a blank line between two.
    pub fn new(entries: &[String], without: &Without) -> Bib {
        let mut whole = entries.iter().map(|t| t.trim_end()).collect::<Vec<_>>().join("\n\n");
        if !whole.is_empty() {
            whole.push('\n');
        }
        let less = match without.text(&whole) {
            Cow::Owned(less) => Some(less),
            Cow::Borrowed(_) => None,
        };
        let (text, whole) = match less {
            Some(less) => (less, Some(whole)),
            None => (whole, None),
        };
        Bib { entries: entries.len(), text, whole }
    }
}

/// More items than this have their BibTeX read on a thread: thousands of files take a while, and
/// a few are on the clipboard before the key is up.
const AT_ONCE: usize = 50;

/// What reading them came to: their text, or why one can't be read.
type Read = Result<Bib, String>;

/// Items' BibTeX being read for the clipboard.
struct Reading {
    window: Id,
    job: Job<Read>,
    then: Then,
}

/// What the text is for.
enum Then {
    /// Copy or Cut (`Clip::held`), and what is said of it; for an empty collection, its path.
    Held { words: String, empty: String },
    /// Copy BibTeX.
    Bib,
}

#[derive(Default)]
pub struct Clip {
    held: Option<Held>,
    /// The last one asked for: one before it no longer goes on the clipboard.
    reading: Option<Reading>,
    /// The BibTeX last put there with fields left out, and the same with all of them.
    whole: Option<(Rc<str>, String)>,
}

/// Cut and Copy can run: the library shows a project and nothing is being typed in.
pub fn can_take(s: &App) -> bool {
    super::can_add(s) && !actions::typing(s)
}

pub fn cut(s: &mut App, tx: &mut Tx) {
    let coll = s.library.collections.focused.clone();
    take(s, tx, Mode::Move, coll);
}

pub fn copy(s: &mut App, tx: &mut Tx) {
    let coll = s.library.collections.focused.clone();
    take(s, tx, Mode::Copy, coll);
}

/// The row menu's Cut and Copy: the table's selection, wherever the keyboard is.
pub(super) fn cut_selection(s: &mut App, tx: &mut Tx) {
    take(s, tx, Mode::Move, None);
}

pub(super) fn copy_selection(s: &mut App, tx: &mut Tx) {
    take(s, tx, Mode::Copy, None);
}

/// Cut or Copy of the sidebar's collection `path` (its row's menu).
pub(super) fn take_collection(s: &mut App, tx: &mut Tx, mode: Mode, path: String) {
    take(s, tx, mode, Some(path));
}

/// Cut (`Move`) or Copy: the collection `coll`, else the table's selection, held, and its BibTeX
/// on the clipboard.
fn take(s: &mut App, tx: &mut Tx, mode: Mode, coll: Option<String>) {
    if tx.text_focused() || !can_take(s) {
        return;
    }
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    let (what, from, items, words) = match coll {
        Some(path) => {
            let items = collections::items_under(s, &path);
            let name = collections::name(&path);
            let words = if mode == Mode::Move { t::library_cut_collection(name) } else { t::library_copied_collection(name) };
            let parts = collections::parts(&path);
            (vec![What::Collection(parts.clone())], Some(parts), items, words)
        }
        None => {
            let items = super::targets(s);
            if items.is_empty() {
                // Rows below an item: their words, which nothing takes away.
                if mode == Mode::Copy {
                    below::copy(s, tx);
                }
                return;
            }
            let n = items.len() as u64;
            let words = if mode == Mode::Move { t::library_cut_items(n) } else { t::library_copied_items(n) };
            (items.iter().map(|i| What::Item(i.key.clone())).collect(), s.library.pick.parts(), items, words)
        }
    };
    // An empty collection has no BibTeX: its path, so the clipboard still holds something that
    // is ours to recognise.
    let empty = match what.first() {
        Some(What::Collection(p)) => p.join("/"),
        _ => String::new(),
    };
    let dirs: HashSet<PathBuf> = items.iter().map(|i| i.dir.clone()).collect();
    let texts = texts(&items);
    s.library.backend.clip.borrow_mut().held = Some(Held { mode, root, what, from, dirs, text: None });
    s.library.backend.redraw();
    read(s, texts, Then::Held { words, empty }, tx);
}

/// Copy BibTeX: the selected items' alone.
pub(super) fn copy_text(s: &mut App, tx: &mut Tx) {
    let items = super::targets(s);
    if !items.is_empty() {
        let texts = texts(&items);
        read(s, texts, Then::Bib, tx);
    }
}

/// Where the BibTeX of one item comes from: its file as it is on disk, or its entry written out
/// where there's no disk.
type Text = (String, Result<PathBuf, String>);

fn texts(items: &[&Item]) -> Vec<Text> {
    items
        .iter()
        .map(|i| {
            let entry = i.bib.as_ref().filter(|_| !super::ON_DISK).map(lanti_library::bibtex::Entry::to_canonical);
            (i.key.clone(), entry.map_or_else(|| Ok(i.dir.clone()), Err))
        })
        .collect()
}

fn read(s: &mut App, texts: Vec<Text>, then: Then, tx: &mut Tx) {
    if matches!(then, Then::Bib) {
        // What was being copied before never reaches the clipboard, to be pasted from there.
        s.library.backend.clip.borrow_mut().held.take_if(|h| h.text.is_none());
    }
    let few = texts.len() <= AT_ONCE || !super::ON_DISK;
    let without = without::usual();
    let work = move || {
        let one = |(key, from): (String, Result<PathBuf, String>)| match from {
            Ok(dir) => Ok(lanti_library::item::read_bib(&dir).map_err(|e| format!("{key}: {}", errors::why_at(&e)))?.0),
            Err(text) => Ok(text),
        };
        Ok(Bib::new(&texts.into_iter().map(one).collect::<Result<Vec<String>, String>>()?, &without))
    };
    if few {
        s.library.backend.clip.borrow_mut().reading = None;
        landed(s, work(), then, tx);
    } else {
        let reading = Reading { window: s.library.me, job: Job::spawn("library-copy", work), then };
        s.library.backend.clip.borrow_mut().reading = Some(reading);
    }
}

/// Once a frame: the text read on a thread, onto the clipboard.
pub(super) fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let done = {
        let backend = &s.library.backend;
        let mut c = backend.clip.borrow_mut();
        // The window that asked says so, or any when it has closed.
        let Some(r) = c.reading.as_ref().filter(|r| r.window == s.library.me || !backend.windows.is_open(r.window)).and_then(|r| r.job.poll()) else { return false };
        c.reading.take().map(|x| (r, x.then))
    };
    if let Some((r, then)) = done {
        landed(s, r.unwrap_or_else(|e| Err(errors::why(&e))), then, tx);
    }
    true
}

fn landed(s: &mut App, r: Read, then: Then, tx: &mut Tx) {
    let mut bib = match r {
        Ok(bib) => bib,
        Err(e) => {
            // Nothing is on the clipboard, so nothing is there to paste.
            s.library.backend.clip.borrow_mut().held.take_if(|h| h.text.is_none());
            s.library.backend.redraw();
            s.library.failed = Some(Failed { title: t::library_couldnt_copy_bibtex().to_string(), details: Some(e), shown: false });
            return;
        }
    };
    let words = match then {
        Then::Held { words, empty } => {
            if bib.text.is_empty() {
                bib.text = empty;
            }
            let text = put(s, bib, tx);
            if let Some(h) = &mut s.library.backend.clip.borrow_mut().held {
                h.text = Some(text);
            }
            words
        }
        Then::Bib => {
            s.library.copied = Some("bib");
            let words = t::library_copied_bibtex(bib.entries as u64);
            put(s, bib, tx);
            match tour::copied() {
                // No space after Chinese's and Japanese's full stop, which is as wide as one.
                Some(last) => format!("{words}{}{last}", if words.ends_with('。') { "" } else { " " }),
                None => words,
            }
        }
    };
    notice::show(s, words, None);
}

/// Put BibTeX on the clipboard: what is there now.
pub(super) fn put(s: &App, bib: Bib, tx: &mut Tx) -> Rc<str> {
    let text: Rc<str> = bib.text.as_str().into();
    s.library.backend.clip.borrow_mut().whole = bib.whole.map(|whole| (Rc::clone(&text), whole));
    tx.copy(bib.text);
    text
}

/// What was pasted, with every field its entries had when that is what was last copied here.
pub(super) fn whole<'a>(s: &App, pasted: &'a str) -> Cow<'a, str> {
    match &s.library.backend.clip.borrow().whole {
        Some((put, whole)) if put.trim() == pasted.trim() => Cow::Owned(whole.clone()),
        _ => Cow::Borrowed(pasted),
    }
}

/// Whether `item` is cut and waiting to be pasted: the table shows it dimmed. One whose link was
/// cut stays as it is elsewhere.
pub fn dims(s: &App, item: &Item) -> bool {
    s.library.backend.clip.borrow().held.as_ref().is_some_and(|h| {
        let linked = || h.from.as_ref().is_some_and(|f| item.is_linked_in(f));
        let there = || s.library.pick.parts().zip(h.from.as_ref()).is_some_and(|(p, f)| p.starts_with(f));
        h.mode == Mode::Move && h.dirs.contains(&item.dir) && (!linked() || there())
    })
}

impl Clip {
    /// What Copy or Cut took is elsewhere now perhaps: it is pasted from there.
    pub(super) fn follow(&mut self, moved: &Moved) {
        let Some(h) = &mut self.held else { return };
        moved.follow_taken(&mut h.root, &mut h.what, &mut h.from);
        h.dirs = std::mem::take(&mut h.dirs).into_iter().map(|dir| moved.path(&dir).unwrap_or(dir)).collect();
    }

    /// `gone` of the project at `root` are in the trash: another by the same name isn't what was
    /// taken.
    pub(super) fn trashed(&mut self, root: &Path, gone: &[What]) {
        let in_it = |what: &What| gone.iter().any(|g| match (what, g) {
            (What::Collection(c), What::Collection(g)) => c.starts_with(g),
            _ => what == g,
        });
        if let Some(h) = self.held.as_mut().filter(|h| h.root == root) {
            h.what.retain(|w| !in_it(w));
        }
        self.held.take_if(|h| h.what.is_empty());
    }

    /// What was cut, `what` of the project `from`, has been pasted: a cut pastes once.
    pub(super) fn pasted(&mut self, from: &Path, what: &[What]) {
        self.held.take_if(|h| h.mode == Mode::Move && h.root == from && h.what == what);
    }
}

/// What was cut is on its way already.
fn pasting(s: &App) -> bool {
    s.library.backend.clip.borrow().held.as_ref().is_some_and(|h| h.mode == Mode::Move && s.library.backend.moves.borrow().pasting_cut(&h.root, &h.what))
}

/// Paste in a menu can run: something Copy or Cut took waits.
pub fn can_paste(s: &App) -> bool {
    super::can_add(s) && s.library.backend.clip.borrow().held.is_some() && !pasting(s)
}

/// Paste as link can run, into the collection picked: items were copied (not cut, and not a
/// collection), and there is one to link them in. In their own project that is a collection:
/// every item is in the project's top list already.
pub fn can_paste_link(s: &App) -> bool {
    can_paste_link_in(s, s.library.pick.parts().is_some_and(|p| !p.is_empty()))
}

/// The same for the collection a menu is for (`in_collection`), or the top.
pub(super) fn can_paste_link_in(s: &App, in_collection: bool) -> bool {
    can_paste(s) && s.library.backend.clip.borrow().held.as_ref().is_some_and(|h| h.mode == Mode::Copy && h.what.iter().all(|w| matches!(w, What::Item(_))) && (in_collection || s.library.data.as_ref().is_some_and(|d| d.lib.project.root != h.root)))
}

/// Something is cut (Escape drops it).
pub fn has_cut(s: &App) -> bool {
    super::shown(s) && s.library.backend.clip.borrow().held.as_ref().is_some_and(|h| h.mode == Mode::Move)
}

/// Escape: the cut dropped, its rows no longer dimmed. The clipboard keeps the text.
pub fn drop_cut(s: &mut App, _tx: &mut Tx) {
    s.library.backend.clip.borrow_mut().held.take_if(|h| h.mode == Mode::Move);
    s.library.backend.redraw();
}

/// Edit ▸ Paste: the clipboard read, as Ctrl/Cmd+V does (`paste`).
pub fn paste_command(_s: &mut App, tx: &mut Tx) {
    tx.request_paste();
}

/// Edit ▸ Paste as link: what was copied here, when the clipboard still holds it.
pub fn paste_link_command(_s: &mut App, tx: &mut Tx) {
    tx.read_clipboard(|s: &mut App, content, _tx| {
        if ours(s, content) && can_paste_link(s) {
            start(s, Mode::Link);
        }
    });
}

/// Whether the clipboard holds what Copy or Cut put there. When it doesn't, what they took is
/// dropped: the person copied something else since.
fn ours(s: &App, content: &rune::ClipboardContent) -> bool {
    let mut c = s.library.backend.clip.borrow_mut();
    let Some(h) = &c.held else { return false };
    if h.text.as_deref().is_none_or(|t| content.files().is_empty() && content.text() == t) {
        return true;
    }
    c.held = None;
    drop(c);
    s.library.backend.redraw();
    false
}

/// A paste on the library: when it's what Copy or Cut put on the clipboard, paste those here
/// and say true; otherwise false (the caller adds what was pasted), and a cut is dropped.
pub fn paste(s: &mut App, content: &rune::ClipboardContent) -> bool {
    if !ours(s, content) {
        return false;
    }
    let mode = s.library.backend.clip.borrow().held.as_ref().map(|h| h.mode);
    // A second Paste of what was cut is the same one.
    if let Some(mode) = mode.filter(|_| !pasting(s)) {
        start(s, mode);
    }
    true
}

/// The held items into the collection picked: moved or copied as they were taken, or linked.
fn start(s: &mut App, mode: Mode) {
    let Some(to) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    let collection = s.library.pick.parts().unwrap_or_default();
    let carry = s.library.backend.clip.borrow().held.as_ref().map(|h| Carry { mode, from: h.root.clone(), to, what: h.what.clone(), out_of: h.from.clone(), collection, paste: true });
    if let Some(c) = carry {
        moves::run(s, Todo::Carry(c));
    }
}
