//! Editing an item in the details pane: a field of its `ref.bib`, its citation key, its tags. Each
//! writes at once (spec 10: no Save) and reloads the item's row.
//!
//! What is being typed belongs to its item, by its folder, and not to what shows: whatever takes
//! the item out of view (another row, a filter, another project, another tab, the window closing),
//! it is written then ([`settle_edits`]). What can't be written keeps its words, and why, for
//! when the item shows again. A new key waits for Return: a rename moves the folder.

use super::{Failed, TABLE, detail, reload_items, remember, selected};
use crate::app::App;
use crate::edit::Closing;
use lanti_library::{Item, edit};
use reader_i18n::t;
use rune::{TextEdit, Tx};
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
    pub edit: TextEdit,
    /// The text it opened with: left as it was, nothing is written, or a change made on disk
    /// since would be undone.
    original: String,
    /// Why the last try to write it failed.
    pub error: Option<String>,
}

impl Editing {
    pub fn new(item: &Path, what: What, edit: TextEdit, original: String) -> Editing {
        Editing { item: item.to_path_buf(), what, edit, original, error: None }
    }

    fn typed(&self) -> &str {
        self.edit.text.trim()
    }

    fn changed(&self) -> bool {
        self.typed() != self.original.trim()
    }
}

/// The editors open: one, but for those whose words couldn't be written, and a key not decided on.
#[derive(Default)]
pub struct Edits(Vec<Editing>);

impl Edits {
    pub fn get(&self, item: &Path, what: &What) -> Option<&Editing> {
        self.0.iter().find(|e| e.item == item && e.what == *what)
    }

    pub fn get_mut(&mut self, item: &Path, what: &What) -> Option<&mut Editing> {
        self.0.iter_mut().find(|e| e.item == item && e.what == *what)
    }

    pub fn open(&mut self, e: Editing) {
        self.close(&e.item, &e.what);
        self.0.push(e);
    }

    pub fn close(&mut self, item: &Path, what: &What) {
        self.0.retain(|e| e.item != item || e.what != *what);
    }

    /// Something of the item in `item` is being typed.
    fn on(&self, item: &Path) -> bool {
        self.0.iter().any(|e| e.item == item)
    }

    /// The item's folder `from` is `to` now.
    pub fn moved(&mut self, from: &Path, to: &Path) {
        for e in self.0.iter_mut().filter(|e| e.item == from) {
            e.item = to.to_path_buf();
        }
    }

    /// The items in `dirs` went to the trash.
    pub fn trashed(&mut self, dirs: &[PathBuf]) {
        self.0.retain(|e| !dirs.contains(&e.item));
    }
}

/// The item whose details show: none when another tab does, nor with several selected.
fn in_view(s: &App) -> Option<&Item> {
    let one = super::shown(s) && (s.library.table.selected_len() < 2 || super::targets(s).len() < 2);
    s.library.selected_item().filter(|_| one)
}

/// Something of the item in view is being typed: Delete, Cut and Copy are the text's then.
pub(super) fn editing(s: &App) -> bool {
    !s.library.edits.0.is_empty() && in_view(s).is_some_and(|i| s.library.edits.on(&i.dir))
}

/// Once a frame: what was being typed in an item no longer in view is written.
pub(super) fn settle_edits(s: &mut App) {
    if s.library.edits.0.is_empty() {
        return;
    }
    let shown = in_view(s).map(|i| i.dir.clone());
    // One that failed isn't tried again on every frame, only as it is left once more.
    let out: Vec<(PathBuf, What)> = s.library.edits.0.iter().filter(|e| e.error.is_none() && Some(&e.item) != shown.as_ref()).map(|e| (e.item.clone(), e.what.clone())).collect();
    for (item, what) in out {
        left(s, &item, &what);
    }
}

/// The window is closing, or the app quitting: everything typed is written, but for a key not
/// decided on. True when some of it can't be.
pub(super) fn settle_all(s: &mut App) -> bool {
    let all: Vec<(PathBuf, What)> = s.library.edits.0.iter().map(|e| (e.item.clone(), e.what.clone())).collect();
    for (item, what) in all {
        left(s, &item, &what);
    }
    s.library.edits.0.iter().any(|e| e.what != What::Key)
}

/// Whether closing waits for words that can't be written: their item shows, with why under them.
pub(super) fn holds(s: &mut App, how: Closing) -> bool {
    if !settle_all(s) {
        return false;
    }
    let Some(item) = s.library.edits.0.iter().find(|e| e.what != What::Key).map(|e| e.item.clone()) else { return false };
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
        What::Key if s.library.edits.get(item, what).is_some_and(Editing::changed) => {}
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
    let typed = e.typed().to_string();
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
        reload_items(s, &[item.to_path_buf()]);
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
    let words = if e.code == "invalid_argument" { t::library_braces().to_string() } else { t::library_couldnt_save().to_string() };
    if let Some(f) = s.library.edits.get_mut(item, what) {
        f.error = Some(words);
    }
    false
}

/// Return in a field: written, the keys go back to the table (as Esc and a key's rename do),
/// rather than to whatever control comes next; a failure keeps the field and its focus.
pub(super) fn submit_field(s: &mut App, item: &Path, what: &What, tx: &mut Tx) {
    if write(s, item, what) {
        tx.focus(TABLE, false);
    }
}

/// Rename the selected item's citation key to what's typed (`lanti_library::rename`), and keep
/// it selected under its new name; a key that can't be had says why under the field.
pub(super) fn commit_key(s: &mut App, item: &Path, tx: &mut Tx) {
    let Some(f) = s.library.edits.get(item, &What::Key) else { return };
    let Some(d) = &s.library.data else { return };
    let Some(old) = d.lib.items.iter().find(|i| i.dir == item).map(|i| i.key.clone()) else { return };
    let new = f.typed().to_string();
    if new == old {
        s.library.edits.close(item, &What::Key);
        tx.focus(TABLE, false);
        return;
    }
    let r = lanti_library::rename::plan(&d.lib, &old, &new).and_then(|mut p| p.apply().map(|bad| (p, bad)));
    match r {
        Ok((p, bad)) => {
            s.library.edits.close(item, &What::Key);
            // Links to it follow; those that couldn't are said.
            s.library.back.unlinked(s.library.me, &bad);
            if let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) {
                remember::renamed(s, &root, &old, &new);
            }
            // Tabs on its files go on there (spec 10), rather than stay on a path that's gone.
            s.library.moved(&p.from, &p.to);
            super::annotations::moved(s, &p.from, &p.to, &p.moves);
            s.library.back.tell_others(Some(s.library.me), || super::back::News::Renamed(p.from.clone(), p.to.clone(), p.moves.clone()));
            // Read here; the watcher seeing the old folder go is told it was ours.
            s.library.back.own([p.from.clone(), p.to.clone()]);
            reload_items(s, &[p.from.clone(), p.to.clone()]);
            let st = &mut s.library;
            if let Some(id) = st.data.as_ref().and_then(|d| d.lib.items.iter().position(|it| it.dir == p.to).map(|i| d.ids[i].clone())) {
                st.table.reset_selection();
                st.table.select(id.clone());
                st.table.reveal(id, tx);
            } else if let Some(root) = st.current.clone() {
                // Linked elsewhere: the whole project is being read again, and it's selected then.
                st.reveal_after = Some((root, p.to.clone()));
            }
            selected(s);
            tx.focus(TABLE, false);
        }
        Err(e) => {
            tracing::warn!("couldn't rename {old} to {new}: {e}");
            let words = match e.code {
                "invalid_key" => t::library_key_invalid().to_string(),
                "key_exists" => t::library_key_taken(&new),
                // The library's own words (English, a path) go to the log above, not under the field.
                _ => t::library_couldnt_rename().to_string(),
            };
            if let Some(f) = s.library.edits.get_mut(item, &What::Key) {
                f.error = Some(words);
            }
        }
    }
}

/// Add the typed tag to its item; the box stays, empty, ready for another. An empty box closes.
pub(super) fn commit_tag(s: &mut App, item: &Path, tx: &mut Tx) {
    let another = s.library.edits.get(item, &What::Tag).is_some_and(Editing::changed);
    if write(s, item, &What::Tag) && another {
        s.library.edits.open(Editing::new(item, What::Tag, TextEdit::new(""), String::new()));
        tx.focus_when_shown(detail::TAG_FIELD, false);
    }
}

pub fn remove_tag(s: &mut App, tag: &str) {
    let Some(dir) = s.library.selected_item().map(|i| i.dir.clone()) else { return };
    match lanti_library::edit::remove_tag(&dir, tag) {
        Ok(()) => reload_items(s, &[dir]),
        Err(e) => s.library.failed = Some(Failed { title: t::library_couldnt_save().to_string(), details: Some(super::why::why_at(&e)), shown: false }),
    }
}
