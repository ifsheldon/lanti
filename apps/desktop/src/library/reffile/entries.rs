//! What is done to a file's entries: deleted, copied, added to the project, their keys renamed.

use super::{Doc, ask, change, detail, doc, failed, find, shown_id};
use crate::app::App;
use crate::library::notice;
use lanti_library::reffile::RefFile;
use reader_i18n::t;
use rune::Tx;
use std::path::Path;

/// The field or key being edited in the file showing is written, or the tab stays: false when it
/// can't be.
pub(in crate::library) fn commit(s: &mut App) -> bool {
    shown_id(s).is_none_or(|id| detail::commit_in(s, id))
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
    let (id, gone) = (d.id, d.targets());
    let Some(file) = d.file() else { return };
    let named = named_by(file, &gone);
    if named.is_empty() {
        delete(s, id, &gone);
    } else {
        s.library.files.ask = Some(ask::Ask::Named(id, gone, named));
    }
}

/// The keys of the entries that name one of `gone` and stay.
pub(super) fn named_by(file: &RefFile, gone: &[usize]) -> Vec<String> {
    let mut by: Vec<usize> = file.left_dangling(gone).into_iter().map(|(i, _)| i).collect();
    by.dedup();
    by.into_iter().filter_map(|i| file.entries.get(i)).map(|e| e.key.clone()).collect()
}

pub(super) fn delete(s: &mut App, id: u64, gone: &[usize]) {
    let Some(d) = find(s, id) else { return };
    let at = d.visible.iter().position(|i| gone.contains(i)).unwrap_or(0);
    if let Err(why) = change(s, id, |f| f.without(gone)) {
        return failed(s, t::library_couldnt_save().to_string(), why);
    }
    // The one that took its place.
    let Some(d) = find(s, id) else { return };
    d.table.reset_selection();
    if let Some(&i) = d.visible.get(at.min(d.visible.len().saturating_sub(1))) {
        d.table.select(Doc::row_id(i));
    }
}

pub(super) fn copy_keys(s: &mut App, tx: &mut Tx) {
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
pub(super) fn can_add(s: &App) -> bool {
    s.library.data.is_some() && !s.library.stale() && doc(s).and_then(Doc::file).is_some_and(|f| !f.entries.is_empty())
}

/// Add the entries selected to the project shown, in the collection picked there; with several
/// in the file and one selected by the cursor alone, that one.
pub(super) fn add_to_library(s: &mut App, which: Option<Vec<usize>>) {
    if !can_add(s) {
        return;
    }
    let Some(d) = doc(s) else { return };
    let Some(f) = d.file() else { return };
    let reqs = f.requests(which.as_deref(), &d.name());
    crate::library::ingest::add_from_file(s, reqs);
}

/// An entry that is in the project: shown there.
pub(super) fn show_there(s: &mut App, dir: &Path, tx: &mut Tx) {
    crate::library::show(s);
    crate::library::ingest::reveal(s, dir, tx);
}

/// Rename keys…: what each would be by the convention, to look through first.
pub fn rekey_command(s: &mut App, _tx: &mut Tx) {
    if !commit(s) {
        return;
    }
    let Some((id, f)) = doc(s).and_then(|d| Some((d.id, d.file()?))) else { return };
    let rows: Vec<ask::Rename> = f.conventional_keys().into_iter().enumerate().filter_map(|(entry, new)| f.entries.get(entry).filter(|e| e.key != new).map(|e| ask::Rename { entry, old: e.key.clone(), new, on: true })).collect();
    if rows.is_empty() {
        return notice::show(s, t::library_file_keys_fine().to_string(), None);
    }
    s.library.files.ask = Some(ask::Ask::Rekey(id, Box::new(ask::Rekey::new(rows))));
}

/// Find duplicates….
pub fn duplicates_command(s: &mut App, _tx: &mut Tx) {
    if !commit(s) {
        return;
    }
    let Some(id) = shown_id(s) else { return };
    if !ask::next_twins(s, id, 0) {
        notice::show(s, t::library_file_no_duplicates().to_string(), None);
    }
}

/// A file with entries is showing (the commands above).
pub fn has_entries(s: &App) -> bool {
    doc(s).and_then(Doc::file).is_some_and(|f| !f.entries.is_empty())
}
