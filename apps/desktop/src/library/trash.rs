//! Delete (spec 10): the selected items' folders go to the system's trash, where the person can
//! put them back. Act on the press (DESIGN.md): the rows leave at once and a neutral pill says
//! so with Undo and its time left; the folders stay where they are, only out of view, until that
//! time is up (or the project changes, or the app quits), then go to the trash on a thread. A
//! folder the trash refuses comes back, and an error pill says why. Nothing is ever lost by
//! quitting early: a folder not yet trashed is still there.
//!
//! Each Delete is a batch of its own, with its own time: a second Delete doesn't cut the first's
//! Undo short, and neither does another notice (copied, exported) taking the hint pill's place.
//! The pill shows the latest batch still waiting; Undo there or Ctrl/Cmd+Z in the library puts
//! the latest back, then the one before. Every batch remembers its project, so what it forgets
//! once trashed is forgotten there even if the person has switched since, and every batch's
//! answer from the trash is read.

use super::{Failed, notice};
use crate::app::App;
use crate::chrome::Countdown;
use reader_i18n::t;
use rune::Tx;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// A folder handed to the trash, its key, and how it went.
type Trashed = (PathBuf, String, Result<(), String>);

/// One Delete still within its Undo time.
struct Batch {
    /// The project its items are in.
    root: PathBuf,
    /// The folders out of view and their keys.
    items: Vec<(PathBuf, String)>,
    words: String,
    countdown: Countdown,
}

/// One batch handed to the trash on a thread, until it says how it went.
struct Going {
    root: PathBuf,
    rx: Receiver<Vec<Trashed>>,
}

#[derive(Default)]
pub struct Pending {
    /// Deletes waiting for their Undo's time, the latest last.
    batches: Vec<Batch>,
    going: Vec<Going>,
    /// Every folder out of view, waiting or on its way: the table's filter asks per row.
    hidden: HashSet<PathBuf>,
    /// Bumped whenever `hidden` changes, so `counts` is worked out once per change.
    rev: u64,
    counts: Counts,
}

/// How many items out of view each count leaves out: all of them, under each collection (its
/// own and below), and per tag. Worked out once per change (`Pending::recount`), not per frame:
/// after Ctrl+A and Delete on 5,000 items the sidebar asked about every hidden item for every
/// collection and tag on every frame.
#[derive(Default)]
pub struct Counts {
    pub total: usize,
    under: HashMap<String, usize>,
    tagged: HashMap<String, usize>,
    /// The library's and the trash's revisions they were counted at.
    at: (u64, u64),
}

impl Counts {
    /// Items out of view in the collection `path` and those below it.
    pub fn under(&self, path: &str) -> usize {
        self.under.get(path).copied().unwrap_or(0)
    }

    pub fn tagged(&self, tag: &str) -> usize {
        self.tagged.get(tag).copied().unwrap_or(0)
    }
}

impl Pending {
    /// Nothing is out of view.
    pub fn is_empty(&self) -> bool {
        self.hidden.is_empty()
    }

    /// Whether the item in `dir` is out of view: deleted, Undo still possible, or on its way.
    pub fn hides(&self, dir: &Path) -> bool {
        self.hidden.contains(dir)
    }

    /// A Delete can still be undone.
    pub fn can_undo(&self) -> bool {
        !self.batches.is_empty()
    }

    pub fn counts(&self) -> &Counts {
        &self.counts
    }

    /// The counts again, if the items (`data_rev`) or what's out of view changed since.
    pub(super) fn recount(&mut self, d: &super::Data, data_rev: u64) {
        if self.counts.at == (data_rev, self.rev) {
            return;
        }
        let mut c = Counts { at: (data_rev, self.rev), ..Counts::default() };
        if !self.hidden.is_empty() {
            // Counted by borrowed collection and tag first (few distinct ones), then rolled up
            // into each collection above: no string made per item.
            let mut exact: HashMap<&[String], usize> = HashMap::new();
            let mut tagged: HashMap<&str, usize> = HashMap::new();
            for it in d.lib.items.iter().filter(|it| self.hidden.contains(&it.dir)) {
                c.total += 1;
                *exact.entry(it.collection.as_slice()).or_default() += 1;
                for t in &it.tags {
                    *tagged.entry(t.as_str()).or_default() += 1;
                }
            }
            #[expect(clippy::iter_over_hash_type, reason = "sums: the order they're added in doesn't change them")]
            for (path, n) in exact {
                for depth in 1..=path.len() {
                    *c.under.entry(path[..depth].join("/")).or_default() += n;
                }
            }
            c.tagged = tagged.into_iter().map(|(t, n)| (t.to_string(), n)).collect();
        }
        self.counts = c;
    }
}

/// The items Delete acts on: the selection's targets (`super::targets`), as folders and keys.
pub fn targets(s: &App) -> Vec<(PathBuf, String)> {
    super::targets(s).into_iter().map(|it| (it.dir.clone(), it.key.clone())).filter(|(dir, _)| !s.library.trash.hides(dir)).collect()
}

/// Delete (⌫, the row's menu): the targets out of view now, to the trash when Undo's time is up.
pub fn delete(s: &mut App, items: Vec<(PathBuf, String)>, tx: &mut Tx) {
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    if items.is_empty() || s.library.stale() {
        return;
    }
    let words = match items.as_slice() {
        [(_, key)] => t::library_moved_to_trash(key),
        _ => t::library_moved_many_to_trash(items.len() as u64),
    };
    let st = &mut s.library;
    // The cursor to the row after the last one going (or before), so the keys go on from there.
    let going: HashSet<&Path> = items.iter().map(|(d, _)| d.as_path()).collect();
    let next = st.data.as_ref().and_then(|d| {
        let pos: Vec<usize> = st.visible.iter().enumerate().filter(|&(_, &i)| going.contains(d.lib.items[i].dir.as_path())).map(|(p, _)| p).collect();
        let last = *pos.last()?;
        let first = *pos.first()?;
        let after = st.visible.get(last + 1).or_else(|| first.checked_sub(1).and_then(|p| st.visible.get(p)));
        after.map(|&i| d.ids[i].clone())
    });
    st.field = None;
    st.tag = None;
    st.key_edit = None;
    // The pill moves to this batch: one the pointer was holding runs on.
    if let Some(b) = st.trash.batches.last_mut() {
        b.countdown.hover(false, tx);
    }
    st.trash.hidden.extend(items.iter().map(|(d, _)| d.clone()));
    st.trash.rev += 1;
    st.trash.batches.push(Batch { root, items, words, countdown: Countdown::new(notice::SHOWN, Instant::now()) });
    st.refilter();
    st.table.reset_selection();
    if let Some(id) = next {
        st.table.select(id);
    }
    tx.wake_after(notice::SHOWN);
}

pub fn delete_selected(s: &mut App, tx: &mut Tx) {
    // Backspace in a text field is the field's, even one that passes it on (empty).
    if tx.text_focused() {
        return;
    }
    let items = targets(s);
    delete(s, items, tx);
}

/// Undo (the pill's button, Ctrl/Cmd+Z in the library): the latest Delete's rows back, selected.
pub fn undo(s: &mut App, tx: &mut Tx) {
    let st = &mut s.library;
    let Some(b) = st.trash.batches.pop() else { return };
    for (dir, _) in &b.items {
        st.trash.hidden.remove(dir);
    }
    st.trash.rev += 1;
    // The pill moves to the batch before, if any: it runs on from what it had left.
    if let Some(prev) = st.trash.batches.last_mut() {
        prev.countdown.hover(false, tx);
    }
    st.refilter();
    let Some(d) = &st.data else { return };
    if d.lib.project.root != b.root {
        return;
    }
    st.table.reset_selection();
    let back: HashSet<&Path> = b.items.iter().map(|(d, _)| d.as_path()).collect();
    for (i, it) in d.lib.items.iter().enumerate() {
        if back.contains(it.dir.as_path()) {
            st.table.select(d.ids[i].clone());
        }
    }
}

/// Ctrl/Cmd+Z in the library: there's a Delete to take back.
pub fn can_undo(s: &App) -> bool {
    super::shown(s) && s.library.trash.can_undo()
}

/// Hand `b` to the trash, on a thread.
fn send(p: &mut Pending, b: Batch) {
    let (tx, rx) = channel();
    p.going.push(Going { root: b.root, rx });
    let items = b.items;
    let (failed, again) = (tx.clone(), items.clone());
    let spawned = crate::background::spawn("library-trash", move || {
        let done = items.into_iter().map(|(dir, key)| {
            let r = super::platform::to_trash(&dir);
            (dir, key, r)
        });
        if tx.send(done.collect()).is_ok() {
            super::wake();
        }
    });
    // No thread: each item fails to go as it would to the trash, back in the table, said why.
    if let Err(e) = spawned {
        drop(failed.send(again.into_iter().map(|(dir, key)| (dir, key, Err(e.to_string()))).collect()));
    }
}

/// Every Delete still waiting goes to the trash now (the project is changing): Undo can't be
/// offered for a project no longer shown.
pub fn flush(s: &mut App) {
    let p = &mut s.library.trash;
    for b in std::mem::take(&mut p.batches) {
        send(p, b);
    }
}

/// Quitting: what's waiting goes to the trash now, before the process ends, and what was kept
/// of each item that went is forgotten (as `poll` does). Batches already handed to a thread
/// (their time just up) are waited for, 2 s in all, so theirs are forgotten too. Runs before the
/// remembered state's last flush (`super::on_quit`), so the forgetting is written.
pub fn on_quit(s: &mut App) {
    let mut gone: Vec<(PathBuf, String)> = Vec::new();
    for b in std::mem::take(&mut s.library.trash.batches) {
        for (dir, key) in b.items {
            match super::platform::to_trash(&dir) {
                Ok(()) => gone.push((b.root.clone(), key)),
                Err(e) => tracing::warn!("couldn't move {} to the trash: {e}", dir.display()),
            }
        }
    }
    let until = Instant::now() + Duration::from_secs(2);
    for g in std::mem::take(&mut s.library.trash.going) {
        if let Ok(done) = g.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            gone.extend(done.into_iter().filter(|(_, _, r)| r.is_ok()).map(|(_, key, _)| (g.root.clone(), key)));
        }
    }
    for (root, key) in gone {
        super::remember::forget(s, &root, &key);
    }
}

/// Once a frame: batches whose time is up handed to the trash, and the trash's answers: the
/// folders gone dropped from the table, any it refused back in view with an error pill.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let mut changed = false;
    let now = Instant::now();
    let lib = &mut s.library;
    let p = &mut lib.trash;
    let mut soonest: Option<Duration> = None;
    let mut i = 0;
    while i < p.batches.len() {
        match p.batches[i].countdown.until {
            Some(until) if until <= now => {
                let b = p.batches.remove(i);
                // Their folders going is the app's own doing: read again in place, not a rescan.
                lib.watch.own(b.items.iter().map(|(dir, _)| dir.clone()));
                send(p, b);
                changed = true;
            }
            Some(until) => {
                let left = until - now;
                soonest = Some(soonest.map_or(left, |s| s.min(left)));
                i += 1;
            }
            // Held under the pointer.
            None => i += 1,
        }
    }
    if let Some(left) = soonest {
        tx.wake_after(left);
    }
    let mut answers: Vec<(PathBuf, Vec<Trashed>)> = Vec::new();
    let p = &mut s.library.trash;
    p.going.retain(|g| match g.rx.try_recv() {
        Ok(done) => {
            answers.push((g.root.clone(), done));
            false
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => true,
        // The thread went without answering: what it had stays where it was.
        Err(std::sync::mpsc::TryRecvError::Disconnected) => false,
    });
    for (root, done) in answers {
        answered(s, &root, done);
        changed = true;
    }
    changed
}

/// One batch's answer from the trash.
fn answered(s: &mut App, root: &Path, done: Vec<Trashed>) {
    let dirs: Vec<PathBuf> = done.iter().map(|(d, _, _)| d.clone()).collect();
    for d in &dirs {
        s.library.trash.hidden.remove(d);
    }
    s.library.trash.rev += 1;
    // What was kept of an item that went goes with it, in the project it was in.
    for (_, key, _) in done.iter().filter(|(_, _, r)| r.is_ok()) {
        super::remember::forget(s, root, key);
    }
    // The tabs showing an item that went close with it; one still within its Undo stays open.
    let gone: Vec<PathBuf> = done.iter().filter(|(_, _, r)| r.is_ok()).map(|(d, _, _)| d.clone()).collect();
    super::annotations::trashed(s, &gone);
    let refused: Vec<(String, String)> = done.into_iter().filter_map(|(_, key, r)| r.err().map(|e| (key, e))).collect();
    if let Some((key, _)) = refused.first() {
        let why = refused.iter().map(|(k, e)| format!("{k}: {e}")).collect::<Vec<_>>().join("\n");
        tracing::warn!("couldn't move to the trash: {why}");
        s.library.failed = Some(Failed { title: t::library_couldnt_trash(key), details: Some(why), shown: false });
    }
    if s.library.data.as_ref().is_some_and(|d| d.lib.project.root == root) {
        super::reload_items(s, &dirs);
    } else {
        s.library.refilter();
    }
}

/// The pill for the latest Delete still waiting: what went, Undo, its time left.
pub fn pill(s: &App, k: &rune_kit::Kit) -> Option<rune::El> {
    let b = s.library.trash.batches.last()?;
    let hover = |s: &mut App, over: bool, tx: &mut Tx| {
        if let Some(b) = s.library.trash.batches.last_mut() {
            b.countdown.hover(over, tx);
        }
    };
    Some(notice::hint("library-undo", &b.words, Some((t::undo(), undo as notice::Press)), &b.countdown, hover, k))
}
