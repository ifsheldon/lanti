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
//! What was cut shows dimmed in the table until it's pasted, or until the cut is dropped: Escape,
//! another Copy or Cut, or a paste of something else. Cut in one window, it can be pasted in
//! another, as the clipboard is every window's. A cut pastes once; a copy can be pasted
//! again (the second time the paper is in that project already, and says so).

use super::moves::{self, Carry, Todo};
use super::{Failed, notice};
use crate::app::App;
use lanti_library::Item;
use lanti_library::transfer::{Mode, What};
use reader_i18n::t;
use rune::Tx;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// What Copy or Cut took, until it's pasted or dropped.
pub struct Held {
    mode: Mode,
    /// The project it is in.
    root: PathBuf,
    what: Vec<What>,
    /// The collection it was taken from, as the sidebar had it: what is there by a link has the
    /// link cut, not the item.
    from: Option<Vec<String>>,
    /// The items' folders: dimmed while cut.
    dirs: HashSet<PathBuf>,
    /// The text put on the system clipboard: a paste of exactly this is ours.
    text: String,
}

#[derive(Default)]
pub struct Clip {
    held: Option<Held>,
}

/// Cut and Copy can run: the library shows a project and nothing is being typed in.
pub fn can_take(s: &App) -> bool {
    super::can_add(s) && !s.settings.open && !super::fields::editing(s) && s.library.ingest.field.is_none() && s.library.collections.naming.is_none()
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
            let items = super::collections::items_under(s, &path);
            let name = path.rsplit('/').next().unwrap_or(&path).to_string();
            let words = if mode == Mode::Move { t::library_cut_collection(&name) } else { t::library_copied_collection(&name) };
            let parts: Vec<String> = path.split('/').map(str::to_string).collect();
            (vec![What::Collection(parts.clone())], Some(parts), items, words)
        }
        None => {
            let items = super::targets(s);
            if items.is_empty() {
                return;
            }
            let n = items.len() as u64;
            let words = if mode == Mode::Move { t::library_cut_items(n) } else { t::library_copied_items(n) };
            (items.iter().map(|i| What::Item(i.key.clone())).collect(), s.library.pick.parts(), items, words)
        }
    };
    let read: Result<Vec<String>, String> = items.iter().map(|i| i.read_bib().map(|(text, _)| text.trim_end().to_string()).map_err(|e| format!("{}: {}", i.key, super::why::why_at(&e)))).collect();
    let dirs: HashSet<PathBuf> = items.iter().map(|i| i.dir.clone()).collect();
    let mut text = match read {
        Ok(texts) => texts.join("\n\n"),
        Err(e) => {
            s.library.failed = Some(Failed { title: t::library_couldnt_copy_bibtex().to_string(), details: Some(e), shown: false });
            return;
        }
    };
    // An empty collection has no BibTeX: its path, so the clipboard still holds something that
    // is ours to recognise.
    if text.is_empty() {
        if let Some(What::Collection(p)) = what.first() {
            text = p.join("/");
        }
    } else {
        text.push('\n');
    }
    tx.copy(text.clone());
    s.library.back.clip.borrow_mut().held = Some(Held { mode, root, what, from, dirs, text });
    s.library.back.redraw();
    notice::show(s, words, None);
}

/// Whether `item` is cut and waiting to be pasted: the table shows it dimmed. One whose link was
/// cut stays as it is elsewhere.
pub fn dims(s: &App, item: &Item) -> bool {
    s.library.back.clip.borrow().held.as_ref().is_some_and(|h| {
        let linked = || h.from.as_ref().is_some_and(|f| item.is_linked_in(f));
        let there = || s.library.pick.parts().zip(h.from.as_ref()).is_some_and(|(p, f)| p.starts_with(f));
        h.mode == Mode::Move && h.dirs.contains(&item.dir) && (!linked() || there())
    })
}

impl Clip {
    /// What was cut, `what` of the project `from`, has been pasted: a cut pastes once.
    pub(super) fn pasted(&mut self, from: &Path, what: &[What]) {
        self.held.take_if(|h| h.mode == Mode::Move && h.root == from && h.what == what);
    }
}

/// What was cut is on its way already.
fn pasting(s: &App) -> bool {
    s.library.back.clip.borrow().held.as_ref().is_some_and(|h| h.mode == Mode::Move && s.library.back.moves.borrow().pasting_cut(&h.root, &h.what))
}

/// Paste in a menu can run: something Copy or Cut took waits.
pub fn can_paste(s: &App) -> bool {
    super::can_add(s) && s.library.back.clip.borrow().held.is_some() && !pasting(s)
}

/// Paste as link can run, into the collection picked: items were copied (not cut, and not a
/// collection), and there is one to link them in. In their own project that is a collection:
/// every item is in the project's top list already.
pub fn can_paste_link(s: &App) -> bool {
    can_paste_link_in(s, s.library.pick.parts().is_some_and(|p| !p.is_empty()))
}

/// The same for the collection a menu is for (`in_collection`), or the top.
pub(super) fn can_paste_link_in(s: &App, in_collection: bool) -> bool {
    can_paste(s) && s.library.back.clip.borrow().held.as_ref().is_some_and(|h| h.mode == Mode::Copy && h.what.iter().all(|w| matches!(w, What::Item(_))) && (in_collection || s.library.data.as_ref().is_some_and(|d| d.lib.project.root != h.root)))
}

/// Something is cut (Escape drops it).
pub fn has_cut(s: &App) -> bool {
    super::shown(s) && s.library.back.clip.borrow().held.as_ref().is_some_and(|h| h.mode == Mode::Move)
}

/// Escape: the cut dropped, its rows no longer dimmed. The clipboard keeps the text.
pub fn drop_cut(s: &mut App, _tx: &mut Tx) {
    s.library.back.clip.borrow_mut().held.take_if(|h| h.mode == Mode::Move);
    s.library.back.redraw();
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
    let mut c = s.library.back.clip.borrow_mut();
    let Some(h) = &c.held else { return false };
    if content.files().is_empty() && content.text() == h.text {
        return true;
    }
    c.held = None;
    drop(c);
    s.library.back.redraw();
    false
}

/// A paste on the library: when it's what Copy or Cut put on the clipboard, paste those here
/// and say true; otherwise false (the caller adds what was pasted), and a cut is dropped.
pub fn paste(s: &mut App, content: &rune::ClipboardContent) -> bool {
    if !ours(s, content) {
        return false;
    }
    let mode = s.library.back.clip.borrow().held.as_ref().map(|h| h.mode);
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
    let carry = s.library.back.clip.borrow().held.as_ref().map(|h| Carry { mode, from: h.root.clone(), to, what: h.what.clone(), out_of: h.from.clone(), collection, paste: true });
    if let Some(c) = carry {
        moves::run(s, Todo::Carry(c));
    }
}
