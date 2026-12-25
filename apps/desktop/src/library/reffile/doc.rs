//! One open file as its tab has it: what it holds, the changes made to undo, and what the table
//! shows of it.

use crate::library::backend::watched_files::{Stamp, stamp};
use crate::library::errors;
use crate::library::field_editor::Typed;
use super::ask::Writing;
use super::recovery::Kept;
use super::{TABLE, view};
use crate::edit::Closing;
use lanti_library::columns::Column;
use lanti_library::listing::{self, Listing};
use lanti_library::reffile::{Lost, RefFile};
use lanti_library::{Entry, Item, search};
use rune::TextEdit;
use rune_kit::TableState;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What a file holds, and its entries as the table shows them.
pub(super) struct Shown {
    pub(super) file: Arc<RefFile>,
    pub(super) items: Vec<Item>,
    pub(super) rows: Vec<Listing>,
    /// What each entry is known by while the file is open, for its place changes with those
    /// before it and its key can be changed.
    ids: Vec<u64>,
    /// How many there have been.
    count: u64,
}

impl Shown {
    pub(super) fn of(file: RefFile) -> Shown {
        let mut shown = Shown { file: Arc::new(file), items: Vec::new(), rows: Vec::new(), ids: Vec::new(), count: 0 };
        shown.follow(0, 0);
        shown.list(0, 0);
        shown
    }

    /// The file with a change made. The rows of the entries before and after it stay: of the
    /// 120 ms an undo took in a file of 20,000, 45 were for listing them all again.
    pub(super) fn put(&mut self, file: RefFile) {
        self.file = Arc::new(file);
        let now = self.file.whole();
        let head = self.items.iter().zip(now).take_while(same).count();
        let rest = self.items.len().min(now.len()) - head;
        let tail = self.items.iter().rev().zip(now.iter().rev()).take(rest).take_while(same).count();
        self.follow(head, tail);
        self.list(head, tail);
    }

    /// Which entry is which after a change, but for the first `head` and the last `tail`, before
    /// they are listed: one that was changed keeps its id, one there wasn't gets its own.
    fn follow(&mut self, head: usize, tail: usize) {
        let now = &self.file.whole()[head..self.file.whole().len() - tail];
        let range = head..self.items.len() - tail;
        let was = &self.items[range.clone()];
        let named = |i: usize, j: usize| was.get(i).zip(now.get(j)).is_some_and(|(i, e)| i.key == e.key);
        let is = |i: usize, j: usize| was.get(i).zip(now.get(j)).is_some_and(|p| same(&p));
        let mut i = 0;
        let ids: Vec<u64> = (0..now.len())
            .map(|j| {
                let left = now.len() - j;
                // Changed where it is: its key is there, and it isn't that of the one beside it.
                while was.len() - i > left && !is(i, j) && !(named(i, j) && !is(i + 1, j)) {
                    i += 1;
                }
                if was.len() - i < left && !is(i, j) && !(named(i, j) && !is(i, j + 1)) {
                    self.count += 1;
                    return self.count;
                }
                i += 1;
                self.ids[head + i - 1]
            })
            .collect();
        self.ids.splice(range, ids);
    }

    /// List the entries again, but for the first `head` and the last `tail`.
    fn list(&mut self, head: usize, tail: usize) {
        let new = self.file.listed(head..self.file.whole().len() - tail);
        let was = head..self.items.len() - tail;
        self.rows.splice(was.clone(), new.iter().map(listing::listing));
        self.items.splice(was, new);
    }
}

fn same((i, e): &(&Item, &Entry)) -> bool {
    i.bib.as_ref().is_some_and(|b| b.kind == e.kind && b.key == e.key && b.fields == e.fields)
}

/// A file as it is now.
pub(super) struct Content {
    pub(super) now: Shown,
    /// The file's bytes as last read or written: another app's change is seen by them.
    pub(super) disk: Arc<[u8]>,
    /// What the file was before it was read: the watcher's first look needs no reading again.
    pub(super) stamp: Stamp,
}

/// Why a file doesn't show.
pub(super) struct Unreadable {
    pub(super) why: String,
    /// It was read, and holds no references.
    pub(super) other: bool,
}

pub(super) fn read(path: &Path) -> Result<Content, Unreadable> {
    let stamp = stamp(path);
    let disk = std::fs::read(path).map_err(|e| Unreadable { why: errors::why_io(path, e), other: false })?;
    of_bytes(path, disk, stamp)
}

/// The file at `path`, whose bytes are `disk`.
pub(super) fn of_bytes(path: &Path, disk: Vec<u8>, stamp: Stamp) -> Result<Content, Unreadable> {
    let ext = path.extension().map(|e| e.to_string_lossy());
    let file = RefFile::read(&disk, ext.as_deref()).map_err(|e| Unreadable { why: errors::why(&e), other: true })?;
    Ok(Content { now: Shown::of(file), disk: disk.into(), stamp })
}

/// A file of a format that isn't changed where it is has two forms: as it was opened, and the
/// `.bib` its changes go into. This is the one that doesn't show.
pub(super) struct Form {
    pub(super) shown: Shown,
    /// What the `.bib` hasn't got of the other.
    pub(super) lost: Vec<Lost>,
}

impl Form {
    pub(super) fn bib_of(file: &RefFile) -> Form {
        let (bib, lost) = file.as_bib();
        Form { shown: Shown::of(bib), lost }
    }
}

/// A file being written, on a thread.
pub(super) struct Saving {
    /// What is written: what was changed since isn't in it.
    pub(super) file: Arc<RefFile>,
    /// Save was asked for again meanwhile.
    pub(super) again: bool,
    /// The closing that waits for it.
    pub(super) closing: Option<Closing>,
    /// What is written after it, and where: two at once couldn't tell whose end it was.
    pub(super) next: Vec<(Box<Writing>, PathBuf)>,
}

impl Saving {
    pub(super) fn new(file: &Arc<RefFile>, closing: Option<Closing>) -> Saving {
        Saving { file: Arc::clone(file), again: false, closing, next: Vec::new() }
    }
}

/// One change of the text: what was at `at`, and what is there now. The texts themselves would
/// be the whole file for each.
pub(super) struct Step {
    pub(super) at: usize,
    pub(super) was: String,
    pub(super) now: String,
}

impl Step {
    pub(super) fn between(old: &str, new: &str) -> Step {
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
    pub(super) fn turn(&self, text: &str, back: bool) -> String {
        let (from, to) = if back { (&self.now, &self.was) } else { (&self.was, &self.now) };
        let mut out = text.to_string();
        out.replace_range(self.at..self.at + from.len(), to);
        out
    }
}

/// A field of an entry being edited in place.
pub(super) struct Editing {
    /// The entry's row id.
    pub(super) item: String,
    pub(super) field: String,
    pub(super) typed: Typed,
}

/// An open reference file.
pub struct Doc {
    pub(super) id: u64,
    pub(super) path: PathBuf,
    /// `None` while it is read, and when it can't be (`broken`).
    pub(super) content: Option<Content>,
    pub(super) broken: Option<String>,
    /// Its name doesn't say that it holds references: what is in it will.
    pub(super) guess: bool,
    /// The file as it was opened, of a format that isn't changed where it is, once there are
    /// changes.
    pub(super) origin: Option<Form>,
    /// Before there are: the `.bib` for them, made ahead on a thread, as it can take a second.
    pub(super) ahead: Option<Form>,
    pub(super) undo: Vec<Step>,
    pub(super) redo: Vec<Step>,
    /// Raised by every change of what it holds or of what is known to be on the disk: a reading
    /// begun before one is of another state.
    pub(super) version: u64,
    /// The file on the disk is to be read again, once nothing holds it ([`Doc::held`]).
    pub(super) look: bool,
    /// How many changes the file on disk has; `None`: it is at none of these states.
    pub(super) saved: Option<usize>,
    /// The entries that are in the project shown, by their ids, and their items' folders.
    pub(super) here: HashMap<u64, PathBuf>,
    /// `here` is to be worked out again.
    pub(super) stale: bool,
    pub(super) search: TextEdit,
    pub(super) table: TableState,
    /// `None`: the file's own order.
    pub(super) sort: Option<(Column, bool)>,
    /// Entries in the order shown.
    pub(super) visible: Vec<usize>,
    pub(super) field: Option<Editing>,
    /// The name of a field being added.
    pub(super) adding: Option<Typed>,
    /// The entry whose authors all show, however many, by its id.
    pub(super) all_authors: Option<u64>,
    /// How many threads are converting it, or reading it again.
    pub(super) busy: usize,
    /// The closing that waits for them.
    pub(super) waits: Option<Closing>,
    pub(super) saving: Option<Saving>,
    /// What is kept of its changes against a crash.
    pub(super) kept: Kept,
}

impl Doc {
    pub(super) fn new(id: u64, path: PathBuf) -> Doc {
        let mut table = TableState::new().key(TABLE).multi_select(true);
        view::put_columns(&mut table);
        Doc { id, guess: !super::named(&path), path, content: None, broken: None, origin: None, ahead: None, undo: Vec::new(), redo: Vec::new(), version: 0, look: false, saved: Some(0), here: HashMap::new(), stale: true, search: TextEdit::new(""), table, sort: None, visible: Vec::new(), field: None, adding: None, all_authors: None, busy: 0, waits: None, saving: None, kept: Kept::default() }
    }

    /// The tab's id in the strip (a document's is a number alone).
    pub(super) fn tab(&self) -> String {
        format!("file-{}", self.id)
    }

    pub(super) fn name(&self) -> String {
        crate::library::name_of(&self.path)
    }

    pub(super) fn dirty(&self) -> bool {
        self.saved != Some(self.undo.len())
    }

    pub(super) fn file(&self) -> Option<&Arc<RefFile>> {
        self.content.as_ref().map(|c| &c.now.file)
    }

    /// The id of the entry at `at`.
    pub(super) fn id_at(&self, at: usize) -> Option<u64> {
        self.content.as_ref()?.now.ids.get(at).copied()
    }

    /// The table's row id of the entry at `at`.
    pub(super) fn row_id(&self, at: usize) -> String {
        self.id_at(at).map_or_default(|id| format!("e{id}"))
    }

    /// Where the entry of the table's row `row` is in the file.
    pub(super) fn at(&self, row: &str) -> Option<usize> {
        let id: u64 = row.strip_prefix('e')?.parse().ok()?;
        self.content.as_ref()?.now.ids.iter().position(|i| *i == id)
    }

    /// The folder of the item that the entry at `at` is in the project shown.
    pub(super) fn here(&self, at: usize) -> Option<&PathBuf> {
        self.here.get(&self.id_at(at)?)
    }

    /// The entries an action is for: those selected that show, in the table's order, else the
    /// one the cursor is on.
    pub(super) fn targets(&self) -> Vec<usize> {
        let picked: Vec<usize> = self.visible.iter().copied().filter(|&i| self.table.is_selected(&self.row_id(i))).collect();
        if !picked.is_empty() {
            return picked;
        }
        self.table.cursor().and_then(|row| self.at(row)).filter(|i| self.visible.contains(i)).into_iter().collect()
    }

    /// The entry the details are of.
    pub(super) fn selected(&self) -> Option<usize> {
        match self.targets().as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    pub(super) fn refilter(&mut self) {
        let Some(c) = &self.content else {
            self.visible.clear();
            return;
        };
        let c = &c.now;
        let words = search::query_words(&self.search.text);
        let order = match self.sort {
            Some((column, down)) => listing::sorted(&c.items, &c.rows, column, down, |_| None),
            None => (0..c.rows.len()).collect(),
        };
        self.visible = order.into_iter().filter(|&i| search::hay_matches(&c.rows[i].hay, &words)).collect();
    }

    /// What the file holds now is `file`.
    pub(super) fn put(&mut self, file: RefFile) {
        let Some(c) = &mut self.content else { return };
        c.now.put(file);
        self.version += 1;
        self.stale = true;
        self.refilter();
    }

    /// Whether `file` is what it holds now.
    pub(super) fn is_at(&self, file: &Arc<RefFile>) -> bool {
        self.file().is_some_and(|f| Arc::ptr_eq(f, file))
    }

    /// Whether someone is in the middle of something with what it holds: a field's text being
    /// typed, or a question about its entries (`asked`:
    /// [`ask::of_entries`](super::ask::of_entries) is this one).
    pub(super) fn in_use(&self, asked: bool) -> bool {
        self.content.is_some() && (asked || self.field.is_some() || self.adding.is_some())
    }

    /// Whether what is on the disk can't be looked at now: not while it is in use, nor while the
    /// file is being written.
    pub(super) fn held(&self, asked: bool) -> bool {
        self.in_use(asked) || self.saving.is_some()
    }

    /// `how` goes on once what is being converted or written is: false when nothing is.
    pub(super) fn wait(&mut self, how: Closing) -> bool {
        match &mut self.saving {
            Some(w) => w.closing = Some(how),
            None if self.busy > 0 => self.waits = Some(how),
            None => return false,
        }
        true
    }

    /// One of the threads it was busy on is done, begun for `closing` perhaps: the closing that
    /// waits for it now.
    pub(super) fn idle(&mut self, closing: Option<Closing>) -> Option<Closing> {
        self.busy = self.busy.saturating_sub(1);
        self.waits.take().or(closing)
    }

    /// Read again or for the first time: the entry selected stays, by its key.
    pub(super) fn take(&mut self, content: Content) {
        let was = self.selected().and_then(|i| Some(self.content.as_ref()?.now.items.get(i)?.key.clone()));
        self.content = Some(content);
        self.version += 1;
        self.broken = None;
        (self.origin, self.ahead) = (None, None);
        (self.undo, self.redo, self.saved) = (Vec::new(), Vec::new(), Some(0));
        (self.field, self.adding, self.all_authors) = (None, None, None);
        self.here.clear();
        self.stale = true;
        self.refilter();
        self.table.reset_selection();
        if let Some(i) = was.and_then(|k| self.content.as_ref()?.now.items.iter().position(|i| i.key == k)) {
            self.table.select(self.row_id(i));
        }
    }

    /// Read, and shown with an entry selected.
    pub(super) fn show(&mut self, content: Content) {
        self.take(content);
        if let Some(&first) = self.visible.first().filter(|_| self.table.cursor().is_none()) {
            self.table.select(self.row_id(first));
        }
    }

    /// The `.bib` its changes go into: itself, or the one made of it.
    pub(super) fn bib(&mut self) -> Option<Arc<RefFile>> {
        let file = Arc::clone(self.file()?);
        if file.is_bib() {
            return Some(file);
        }
        let bib = self.ahead.take().unwrap_or_else(|| Form::bib_of(&file));
        self.origin = self.turn(bib);
        self.file().cloned()
    }

    /// `form` shows, and the one that did is what is left. They have the same entries.
    fn turn(&mut self, mut form: Form) -> Option<Form> {
        let now = &mut self.content.as_mut()?.now;
        (form.shown.ids, form.shown.count) = (now.ids.clone(), now.count);
        std::mem::swap(&mut form.shown, now);
        self.version += 1;
        self.stale = true;
        self.refilter();
        Some(form)
    }

    pub(super) fn change(&mut self, make: impl FnOnce(&RefFile) -> lanti_library::Result<String>) -> lanti_library::Result<bool> {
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

    pub(super) fn back_to_origin(&mut self) {
        if self.undo.is_empty()
            && let Some(was) = self.origin.take()
        {
            self.ahead = self.turn(was);
        }
    }

    pub(super) fn step(&mut self, back: bool) {
        let from = if back { &mut self.undo } else { &mut self.redo };
        let Some(step) = from.pop() else { return };
        if let Some(file) = self.bib() {
            self.put(file.with_text(step.turn(file.text().unwrap_or_default(), back)));
        }
        if back { &mut self.redo } else { &mut self.undo }.push(step);
        self.back_to_origin();
    }
}
