//! One open file as its tab has it: what it holds, the changes made to undo, and what the table
//! shows of it.

use super::{FieldEdit, TABLE, view};
use lanti_library::columns::Column;
use lanti_library::listing::{self, Listing};
use lanti_library::reffile::{Lost, RefFile};
use lanti_library::{Item, search};
use rune::TextEdit;
use rune_kit::TableState;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A file as it is now, and what the table shows of it.
pub(super) struct Content {
    pub(super) file: Arc<RefFile>,
    /// The file's bytes as last read or written: another app's change is seen by them.
    pub(super) disk: Vec<u8>,
    pub(super) items: Vec<Item>,
    pub(super) rows: Vec<Listing>,
}

pub(super) fn listed(file: &RefFile) -> (Vec<Item>, Vec<Listing>) {
    let items = file.listed();
    let rows = items.iter().map(listing::listing).collect();
    (items, rows)
}

pub(super) fn read(path: &Path) -> Result<Content, String> {
    let disk = std::fs::read(path).map_err(|e| crate::library::why::why_io(path, e))?;
    let ext = path.extension().map(|e| e.to_string_lossy());
    let file = RefFile::read(&disk, ext.as_deref()).map_err(|e| crate::library::why::why(&e))?;
    let (items, rows) = listed(&file);
    Ok(Content { file: Arc::new(file), disk, items, rows })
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

/// An open reference file.
pub struct Doc {
    pub(super) id: u64,
    pub(super) path: PathBuf,
    /// `None` while it is read, and when it can't be (`broken`).
    pub(super) content: Option<Content>,
    pub(super) broken: Option<String>,
    /// The file as it was opened, of a format that isn't changed where it is, once there are
    /// changes; and what the `.bib` made of it hasn't got.
    pub(super) origin: Option<(Arc<RefFile>, Vec<Lost>)>,
    pub(super) undo: Vec<Step>,
    pub(super) redo: Vec<Step>,
    /// How many changes the file on disk has; `None`: it is at none of these states.
    pub(super) saved: Option<usize>,
    /// The entries that are in the project shown, by their items' folders.
    pub(super) here: Vec<Option<PathBuf>>,
    /// `here` is to be worked out again.
    pub(super) stale: bool,
    pub(super) search: TextEdit,
    pub(super) table: TableState,
    /// `None`: the file's own order.
    pub(super) sort: Option<(Column, bool)>,
    /// Entries in the order shown.
    pub(super) visible: Vec<usize>,
    /// A field being edited in place (`item`: the entry's row).
    pub(super) field: Option<FieldEdit>,
    /// The name of a field being added.
    pub(super) adding: Option<FieldEdit>,
    /// A conversion under way.
    pub(super) converting: bool,
}

impl Doc {
    pub(super) fn new(id: u64, path: PathBuf) -> Doc {
        let mut table = TableState::new().key(TABLE).multi_select(true);
        view::put_columns(&mut table);
        Doc { id, path, content: None, broken: None, origin: None, undo: Vec::new(), redo: Vec::new(), saved: Some(0), here: Vec::new(), stale: true, search: TextEdit::new(""), table, sort: None, visible: Vec::new(), field: None, adding: None, converting: false }
    }

    /// The tab's id in the strip (a document's is a number alone).
    pub(super) fn tab(&self) -> String {
        format!("file-{}", self.id)
    }

    pub(super) fn name(&self) -> String {
        self.path.file_name().map_or_else(|| self.path.display().to_string(), |n| n.to_string_lossy().into_owned())
    }

    pub(super) fn dirty(&self) -> bool {
        self.saved != Some(self.undo.len())
    }

    pub(super) fn file(&self) -> Option<&Arc<RefFile>> {
        self.content.as_ref().map(|c| &c.file)
    }

    pub(super) fn row(id: &str) -> Option<usize> {
        id.strip_prefix('e')?.parse().ok()
    }

    pub(super) fn row_id(entry: usize) -> String {
        format!("e{entry}")
    }

    /// The entries an action is for: those selected that show, in the table's order, else the
    /// one the cursor is on.
    pub(super) fn targets(&self) -> Vec<usize> {
        let picked: Vec<usize> = self.visible.iter().copied().filter(|&i| self.table.is_selected(&Doc::row_id(i))).collect();
        if !picked.is_empty() {
            return picked;
        }
        self.table.cursor().and_then(Doc::row).filter(|i| self.visible.contains(i)).into_iter().collect()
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
        (c.items, c.rows) = listed(&file);
        c.file = Arc::new(file);
        self.stale = true;
        self.refilter();
    }

    /// Read again or for the first time: the entry selected stays, by its key.
    pub(super) fn take(&mut self, content: Content) {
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
    pub(super) fn bib(&mut self) -> Option<Arc<RefFile>> {
        let file = Arc::clone(self.file()?);
        if file.is_bib() {
            return Some(file);
        }
        let (bib, lost) = file.as_bib();
        self.origin = Some((file, lost));
        self.put(bib);
        self.file().cloned()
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
            && let Some((file, _)) = self.origin.take()
            && let Some(c) = &mut self.content
        {
            (c.items, c.rows) = listed(&file);
            c.file = file;
            self.stale = true;
            self.refilter();
        }
    }

    pub(super) fn step(&mut self, back: bool) {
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
