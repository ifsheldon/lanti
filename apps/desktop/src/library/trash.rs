//! Delete (spec 12): the selected items' folders go to the system's trash, where the person can
//! put them back. Act on the press (DESIGN.md): the rows leave at once and a neutral pill says
//! so with Undo and its time left; the folders stay where they are, only out of view, until that
//! time is up (or another notice takes the pill's place, the project changes, the app quits),
//! then go to the trash on a thread. A folder the trash refuses comes back, and an error pill
//! says why. Nothing is ever lost by quitting early: a folder not yet trashed is still there.

use super::{Failed, notice};
use crate::app::App;
use reader_i18n::t;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

/// A folder handed to the trash, its key, and how it went.
type Trashed = (PathBuf, String, Result<(), String>);

#[derive(Default)]
pub struct Pending {
    /// Folders out of view waiting for Undo's time, and their keys.
    items: Vec<(PathBuf, String)>,
    /// Folders handed to the trash on a thread, until it says how it went.
    going: Vec<PathBuf>,
    rx: Option<Receiver<Vec<Trashed>>>,
}

impl Pending {
    /// Nothing is out of view.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.going.is_empty()
    }

    /// Whether the item in `dir` is out of view: deleted, Undo still possible, or on its way.
    pub fn hides(&self, dir: &Path) -> bool {
        self.items.iter().any(|(d, _)| d == dir) || self.going.iter().any(|d| d == dir)
    }
}

/// The selected items, or the one the cursor is on.
pub fn targets(s: &App) -> Vec<(PathBuf, String)> {
    let st = &s.library;
    let Some(d) = &st.data else { return Vec::new() };
    let mut ids: Vec<&str> = st.table.selected().collect();
    if ids.is_empty() {
        ids.extend(st.table.cursor());
    }
    ids.iter().filter_map(|id| d.by_id.get(*id)).map(|&i| (d.lib.items[i].dir.clone(), d.lib.items[i].key.clone())).filter(|(dir, _)| !st.trash.hides(dir)).collect()
}

/// Delete (⌫, the row's menu): the targets out of view now, to the trash when Undo's time is up.
pub fn delete(s: &mut App, items: Vec<(PathBuf, String)>) {
    if items.is_empty() {
        return;
    }
    // An earlier delete's Undo goes with its pill.
    flush(s);
    let words = match items.as_slice() {
        [(_, key)] => t::library_moved_to_trash(key),
        _ => t::library_moved_many_to_trash(items.len() as u64),
    };
    let st = &mut s.library;
    // The cursor to the row after the last one going (or before), so the keys go on from there.
    let next = st.data.as_ref().and_then(|d| {
        let pos: Vec<usize> = st.visible.iter().enumerate().filter(|&(_, &i)| items.iter().any(|(dir, _)| *dir == d.lib.items[i].dir)).map(|(p, _)| p).collect();
        let last = *pos.last()?;
        let first = *pos.first()?;
        let after = st.visible.get(last + 1).or_else(|| first.checked_sub(1).and_then(|p| st.visible.get(p)));
        after.map(|&i| d.ids[i].clone())
    });
    st.field = None;
    st.tag = None;
    st.key_edit = None;
    st.trash.items = items;
    st.refilter();
    st.table.reset_selection();
    if let Some(id) = next {
        st.table.select(id);
    }
    notice::show(s, words, Some(notice::Action::Undo));
}

pub fn delete_selected(s: &mut App, tx: &mut rune::Tx) {
    // Backspace in a text field is the field's, even one that passes it on (empty).
    if tx.text_focused() {
        return;
    }
    let items = targets(s);
    delete(s, items);
}

/// Undo: the rows back, selected.
pub fn undo(s: &mut App) {
    let st = &mut s.library;
    let items = std::mem::take(&mut st.trash.items);
    st.refilter();
    st.table.reset_selection();
    if let Some(d) = &st.data {
        for (dir, _) in &items {
            if let Some(i) = d.lib.items.iter().position(|it| &it.dir == dir) {
                st.table.select(d.ids[i].clone());
            }
        }
    }
}

/// Undo's time is up (or it can no longer be offered): the folders to the trash, on a thread.
pub fn flush(s: &mut App) {
    let p = &mut s.library.trash;
    if p.items.is_empty() {
        return;
    }
    let items = std::mem::take(&mut p.items);
    p.going.extend(items.iter().map(|(d, _)| d.clone()));
    let (tx, rx) = channel();
    p.rx = Some(rx);
    let _ = crate::background::spawn("library-trash", move || {
        let done = items.into_iter().map(|(dir, key)| {
            let r = super::platform::to_trash(&dir);
            (dir, key, r)
        });
        let _ = tx.send(done.collect());
        super::wake();
    });
}

/// Quitting: what's waiting goes to the trash now, before the process ends, and what was kept
/// of each item that went is forgotten (as `poll` does). Folders already handed to the thread
/// (Undo's time just up) are waited for a moment, so theirs are forgotten too. Runs before the
/// remembered state's last flush (`super::on_quit`), so the forgetting is written.
pub fn on_quit(s: &mut App) {
    let mut gone = Vec::new();
    for (dir, key) in std::mem::take(&mut s.library.trash.items) {
        match super::platform::to_trash(&dir) {
            Ok(()) => gone.push(key),
            Err(e) => tracing::warn!("couldn't move {} to the trash: {e}", dir.display()),
        }
    }
    if let Some(rx) = s.library.trash.rx.take()
        && let Ok(done) = rx.recv_timeout(std::time::Duration::from_secs(2))
    {
        gone.extend(done.into_iter().filter(|(_, _, r)| r.is_ok()).map(|(_, key, _)| key));
    }
    if let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) {
        for key in gone {
            super::remember::forget(s, &root, &key);
        }
    }
}

/// The trash's answer: the folders gone dropped from the table, any it refused back in view with
/// an error pill.
pub fn poll(s: &mut App, _tx: &mut rune::Tx) -> bool {
    let p = &mut s.library.trash;
    let Some(rx) = &p.rx else { return false };
    let Ok(done) = rx.try_recv() else { return false };
    p.rx = None;
    let dirs: Vec<PathBuf> = done.iter().map(|(d, _, _)| d.clone()).collect();
    p.going.retain(|d| !dirs.contains(d));
    // What was kept of an item that went goes with it.
    if let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) {
        for (_, key, _) in done.iter().filter(|(_, _, r)| r.is_ok()) {
            super::remember::forget(s, &root, key);
        }
    }
    let refused: Vec<(String, String)> = done.into_iter().filter_map(|(_, key, r)| r.err().map(|e| (key, e))).collect();
    if let Some((key, _)) = refused.first() {
        let why = refused.iter().map(|(k, e)| format!("{k}: {e}")).collect::<Vec<_>>().join("\n");
        tracing::warn!("couldn't move to the trash: {why}");
        s.library.failed = Some(Failed { title: t::library_couldnt_trash(key).to_string(), details: Some(why), shown: false });
    }
    super::reload_items(s, &dirs);
    true
}
