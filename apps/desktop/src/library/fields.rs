//! Editing an item in the details pane: a field of its `ref.bib`, its citation key, its tags. Each
//! writes at once (spec 10: no Save) and reloads the item's row.
//!
//! What is being typed belongs to its item, by its folder, and not to what shows: whatever takes
//! the item out of view (another row, a filter, another project, another tab, the window closing),
//! it is written then ([`settle_edits`]). What can't be written keeps its words, and why, for
//! when the item shows again. A new key waits for Return: a rename moves the folder.

use super::field_editor::{Field, Typed};
use super::moves::{self, NewKey, Todo};
use super::went::Went;
use super::{Failed, TABLE, detail, reload_items};
use crate::app::App;
use crate::edit::Closing;
use lanti_library::{Error, Item, edit};
use reader_i18n::t;
use rune::Tx;
use std::path::{Path, PathBuf};

/// What of an item is being typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// A field of `ref.bib`, by its name.
    Field(String),
    Key,
    /// A tag to add.
    Tag,
}

pub struct Editing {
    /// The item's folder.
    pub item: PathBuf,
    pub what: What,
    pub typed: Typed,
}

/// The editors open: one, but for those whose words couldn't be written, and a key not decided on.
#[derive(Default)]
pub struct Edits {
    open: Vec<Editing>,
    /// Folders the rows shown have where they were (from, to), until those are read again: an
    /// item is asked for by its row's.
    ahead: Vec<(PathBuf, PathBuf)>,
}

impl Edits {
    pub fn get(&self, item: &Path, what: &What) -> Option<&Typed> {
        let item = self.now(item);
        self.open.iter().find(|e| e.item == item && e.what == *what).map(|e| &e.typed)
    }

    pub fn get_mut(&mut self, item: &Path, what: &What) -> Option<&mut Typed> {
        let item = self.now(item);
        self.open.iter_mut().find(|e| e.item == item && e.what == *what).map(|e| &mut e.typed)
    }

    pub fn open(&mut self, item: &Path, what: What, typed: Typed) {
        self.close(item, &what);
        self.open.push(Editing { item: self.now(item), what, typed });
    }

    pub fn close(&mut self, item: &Path, what: &What) {
        let item = self.now(item);
        self.open.retain(|e| e.item != item || e.what != *what);
    }

    pub(super) fn composing(&self) -> bool {
        self.open.iter().any(|e| e.typed.edit.is_composing())
    }

    /// Something of the item in `item` is being typed.
    fn on(&self, item: &Path) -> bool {
        let item = self.now(item);
        self.open.iter().any(|e| e.item == item)
    }

    /// Items are elsewhere now perhaps: what is being typed in them goes on there.
    pub(super) fn went(&mut self, w: &Went) {
        self.open.iter_mut().map(|e| &mut e.item).chain(self.ahead.iter_mut().map(|(_, to)| to)).for_each(|dir| w.follow(dir));
        self.ahead.extend(w.folders.iter().cloned());
    }

    /// Where the item a row has in `dir` is.
    pub(super) fn now(&self, dir: &Path) -> PathBuf {
        self.ahead.iter().find_map(|(from, to)| moved_to(dir, from, to)).unwrap_or_else(|| dir.to_path_buf())
    }

    /// The rows are as the disk is.
    pub(super) fn caught_up(&mut self) {
        self.ahead.clear();
    }

    /// The items in `dirs` went to the trash.
    pub fn trashed(&mut self, dirs: &[PathBuf]) {
        self.open.retain(|e| !dirs.contains(&e.item));
    }
}

/// Where `item` is once the folder `from`, its own or one above it, is `to`; none: where it was.
pub(super) fn moved_to(item: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let rest = item.strip_prefix(from).ok()?;
    // Joined with nothing, a path gains a slash at its end.
    Some(if rest.as_os_str().is_empty() { to.to_path_buf() } else { to.join(rest) })
}

/// The item whose details show: none when another tab does, nor with several selected.
fn in_view(s: &App) -> Option<&Item> {
    let one = super::shown(s) && (s.library.table.selected_len() < 2 || super::targets(s).len() < 2);
    s.library.selected_item().filter(|_| one)
}

/// Something of the item in view is being typed: Delete, Cut and Copy are the text's then.
pub(super) fn editing(s: &App) -> bool {
    !s.library.edits.open.is_empty() && in_view(s).is_some_and(|i| s.library.edits.on(&i.dir))
}

/// Once a frame: what was being typed in an item no longer in view is written.
pub(super) fn settle_edits(s: &mut App) {
    if s.library.edits.open.is_empty() {
        return;
    }
    let shown = in_view(s).map(|i| s.library.edits.now(&i.dir));
    // One that failed isn't tried again on every frame, only as it is left once more.
    let out: Vec<(PathBuf, What)> = s.library.edits.open.iter().filter(|e| e.typed.error.is_none() && Some(&e.item) != shown.as_ref()).map(|e| (e.item.clone(), e.what.clone())).collect();
    for (item, what) in out {
        left(s, &item, &what);
    }
}

/// The window is closing, or the app quitting: everything typed is written, but for a key not
/// decided on.
pub(super) fn settle_all(s: &mut App) {
    let all: Vec<(PathBuf, What)> = s.library.edits.open.iter().map(|e| (e.item.clone(), e.what.clone())).collect();
    for (item, what) in all {
        left(s, &item, &what);
    }
}

/// Whether closing waits for words that can't be written: their item shows, with why under them.
/// Once: asked again with the same words, it goes.
pub(super) fn holds(s: &mut App, how: Closing) -> bool {
    settle_all(s);
    let mut item = None;
    for e in s.library.edits.open.iter_mut().filter(|e| e.what != What::Key) {
        if !e.typed.may_go() {
            item.get_or_insert_with(|| e.item.clone());
        }
    }
    let Some(item) = item else { return false };
    crate::settings::close(s);
    super::show(s);
    let root = s.library.projects.iter().map(|p| &p.path).find(|p| item.starts_with(p)).cloned();
    match root {
        Some(root) if s.library.current.as_ref() != Some(&root) => {
            super::switch(s, root.clone());
            s.library.reveal_after = Some((root, item));
        }
        _ => drop(super::ingest::pick_out(s, &item)),
    }
    if matches!(how, Closing::Quit) {
        crate::edit::call_off_quit(s);
    }
    true
}

/// The keyboard leaves an editor, or its item goes out of view: a field and a tag are written; a
/// key changed waits.
pub(super) fn left(s: &mut App, item: &Path, what: &What) {
    match what {
        What::Key if s.library.edits.get(item, what).is_some_and(Typed::changed) => {}
        What::Key => s.library.edits.close(item, what),
        What::Field(_) | What::Tag => {
            write(s, item, what);
        }
    }
}

/// Write what was typed in a field or as a tag, and read the item again. True when the editor
/// closed: written, or nothing changed. A failure keeps it open, its words as they are.
pub(super) fn write(s: &mut App, item: &Path, what: &What) -> bool {
    let Some(e) = s.library.edits.get(item, what) else { return true };
    let typed = e.words().to_string();
    let item = &s.library.edits.now(item);
    let done = match what {
        _ if !e.changed() => {
            s.library.edits.close(item, what);
            return true;
        }
        What::Field(f) => edit::set_field(item, f, &typed),
        What::Tag => edit::add_tag(item, &typed),
        What::Key => return false,
    };
    let Err(e) = done else {
        s.library.edits.close(item, what);
        reload_items(s, std::slice::from_ref(item));
        return true;
    };
    tracing::warn!("couldn't write {}: {e}", item.display());
    if !item.is_dir() {
        // Its item was renamed or removed outside: no pane will show it again, so the words are
        // given back here.
        s.library.edits.close(item, what);
        let gone = t::library_why_gone(item.file_name().map_or_default(|n| n.to_string_lossy()));
        s.library.failed = Some(Failed { title: t::library_couldnt_save().to_string(), details: Some(format!("{gone}\n{typed}")), shown: true });
        return true;
    }
    let words = match e.code {
        "invalid_argument" => t::library_braces().to_string(),
        _ => super::why::known(&e).unwrap_or_else(|| t::library_couldnt_save().to_string()),
    };
    if let Some(f) = s.library.edits.get_mut(item, what) {
        f.error = Some(words);
    }
    false
}

/// The editor of `what` of the item in `item`, in the details pane.
pub(super) struct Editor {
    pub item: PathBuf,
    pub what: What,
}

impl Field for Editor {
    const TABLE: &'static str = TABLE;

    fn typed<'a>(&self, s: &'a mut App) -> Option<&'a mut Typed> {
        s.library.edits.get_mut(&self.item, &self.what)
    }

    fn submit(&self, s: &mut App, tx: &mut Tx) {
        match self.what {
            What::Key => commit_key(s, &self.item, tx),
            What::Tag => commit_tag(s, &self.item, tx),
            // The keys go back to the table (as Esc and a key's rename do), rather than to whatever
            // control comes next; a failure keeps the field and its focus.
            What::Field(_) if write(s, &self.item, &self.what) => tx.focus(TABLE, false),
            What::Field(_) => {}
        }
    }

    fn close(&self, s: &mut App) {
        s.library.edits.close(&self.item, &self.what);
    }

    fn left(&self, s: &mut App) {
        // A tag typed and not entered waits in its box while its item shows.
        let waits = self.what == What::Tag && s.library.edits.get(&self.item, &self.what).is_some_and(|t| !t.words().is_empty());
        if !waits {
            left(s, &self.item, &self.what);
        }
    }

    fn next(&self, s: &mut App, back: bool, tx: &mut Tx) -> bool {
        let What::Field(now) = &self.what else { return false };
        let Some(next) = detail::beside(s, &self.item, now, back) else { return false };
        // A write that fails keeps the field, with why under it.
        if write(s, &self.item, &self.what) {
            detail::start_edit(s, &self.item, &next, tx);
        }
        true
    }
}

/// Return in the citation key: the item is renamed (`moves`, on a thread: it may have to wait for
/// another writer). What was typed stays till then; a key that can't be had says why under it.
pub(super) fn commit_key(s: &mut App, item: &Path, tx: &mut Tx) {
    let Some(f) = s.library.edits.get(item, &What::Key) else { return };
    if !f.changed() {
        s.library.edits.close(item, &What::Key);
        tx.focus(TABLE, false);
        return;
    }
    let new = f.words().to_string();
    let Some(d) = &s.library.data else { return };
    let Some(old) = d.at(item).map(|i| d.lib.items[i].key.clone()) else { return };
    if s.library.back.moves.borrow().renaming(item) {
        return;
    }
    // Its row may be the one it had before its collection was renamed.
    let item = &s.library.edits.now(item);
    let to = item.with_file_name(&new);
    s.library.back.own([item.clone(), to]);
    let root = d.lib.project.root.clone();
    moves::start(s, Todo::Key(NewKey { root, item: item.clone(), old, new }));
}

/// The key is the item's, whose folder is `Ok`'s now; or why not.
pub(super) fn keyed(s: &mut App, k: &NewKey, r: Result<PathBuf, Error>, tx: &mut Tx) {
    match r {
        Ok(to) => {
            // Still open, unless it was left or typed in since.
            if s.library.edits.get(&to, &What::Key).is_none_or(|e| e.words() != k.new) {
                return;
            }
            s.library.edits.close(&to, &What::Key);
            // It may have waited for a long copy: whoever is at another paper or field by now, or
            // typing, is left alone.
            if !super::shown(s) || tx.focused() != Some(detail::KEY_FIELD) || s.library.cursor_at().as_ref() != Some(&to) {
                return;
            }
            if let Some(row) = s.library.row_at(&to).filter(|_| s.library.selected_item().is_some_and(|i| i.dir == to)) {
                s.library.table.reveal(row, tx);
            } else {
                // Linked elsewhere: the whole project is being read again, and it's selected then.
                s.library.reveal_after = Some((k.root.clone(), to));
            }
            tx.focus(TABLE, false);
        }
        Err(e) => {
            tracing::warn!("couldn't rename {} to {}: {e}", k.old, k.new);
            let words = match e.code {
                "invalid_key" => super::why::not_a_key(&k.new),
                "key_exists" => t::library_key_taken(&k.new),
                // The library's own words (English, a path) go to the log above, not under the field.
                _ => super::why::known(&e).unwrap_or_else(|| t::library_couldnt_rename().to_string()),
            };
            match s.library.edits.get_mut(&k.item, &What::Key) {
                Some(f) => f.error = Some(words),
                // Esc closed it meanwhile.
                None => s.library.failed = Some(Failed { title: words, details: None, shown: false }),
            }
        }
    }
}

/// Add the typed tag to its item; the box stays, empty, ready for another. An empty box closes.
pub(super) fn commit_tag(s: &mut App, item: &Path, tx: &mut Tx) {
    let another = s.library.edits.get(item, &What::Tag).is_some_and(Typed::changed);
    if write(s, item, &What::Tag) && another {
        s.library.edits.open(item, What::Tag, Typed::default());
        tx.focus_when_shown(detail::TAG_FIELD, false);
    }
}

pub fn remove_tag(s: &mut App, tag: &str) {
    let Some(dir) = s.library.selected_item().map(|i| i.dir.clone()) else { return };
    let done = lanti_library::edit::remove_tag(&dir, tag);
    edited(s, &dir, done);
}

/// What a small change to the item in `dir`, with no field to say it under, came to.
pub(super) fn edited(s: &mut App, dir: &Path, done: Result<(), Error>) {
    match done {
        Ok(()) => reload_items(s, &[dir.to_path_buf()]),
        Err(e) => s.library.failed = Some(Failed { title: t::library_couldnt_save().to_string(), details: Some(super::why::why_at(&e)), shown: false }),
    }
}
