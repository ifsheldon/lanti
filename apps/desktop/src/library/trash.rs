//! Delete (spec 10): the selected items' folders go to the system's trash, where the person can
//! put them back. Act on the press (interaction.md): the rows leave at once and a neutral pill says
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
//!
//! A collection goes the same way (the sidebar's Delete): its folder, in every reference
//! directory that has one, out of view with the items under it, then to the trash whole, so the
//! trash puts it back as it was.
//!
//! What waits is the back end's ([`Pending`], in `back::Back`), so an item deleted in one window
//! is out of view in every one; the pill and its Undo are the window's that deleted it.

use super::back::{Back, News};
use super::{Failed, notice, remember};
use crate::app::App;
use crate::windows::Id;
use crate::chrome::Countdown;
use reader_i18n::t;
use rune::Tx;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use rune::time::Instant;
use std::time::Duration;

/// A folder handed to the trash, its key, and how it went.
type Trashed = (PathBuf, String, Result<(), String>);

/// One Delete still within its Undo time.
struct Batch {
    /// The window it was deleted in: its Undo is there.
    window: Id,
    /// The project its items are in.
    root: PathBuf,
    /// The folders out of view and their keys.
    items: Vec<(PathBuf, String)>,
    words: String,
    countdown: Countdown,
    /// A collection's Delete: its path and its folders, which go to the trash in place of the
    /// item folders (those go with them).
    collection: Option<(String, Vec<PathBuf>)>,
}

/// A collection's folders handed to the trash, and how each went.
type Folders = Vec<(PathBuf, Result<(), String>)>;

/// One batch handed to the trash on a thread, until it says how it went.
struct Going {
    window: Id,
    root: PathBuf,
    collection: Option<String>,
    rx: Receiver<(Vec<Trashed>, Folders)>,
}

#[derive(Default)]
pub struct Pending {
    /// Deletes waiting for their Undo's time, the latest last.
    batches: Vec<Batch>,
    going: Vec<Going>,
    /// Every folder out of view, waiting or on its way: the table's filter asks per row.
    hidden: HashSet<PathBuf>,
    /// Collections deleted, waiting or on their way: the sidebar leaves them out.
    /// By project.
    hidden_collections: HashSet<(PathBuf, String)>,
    /// Bumped whenever `hidden` changes: every window filters and counts again.
    rev: u64,
}

/// How many items out of view each count leaves out: all of them, under each collection (its
/// own and below), and per tag, in the project a window shows. Worked out once per change
/// (`recount`), not per frame:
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

    /// Whether the collection `path` of the project at `root` is out of view, or is under one
    /// that is.
    pub fn hides_collection(&self, root: &Path, path: &str) -> bool {
        self.hidden_collections.iter().any(|(r, c)| r == root && (path == c || path.strip_prefix(c.as_str()).is_some_and(|r| r.starts_with('/'))))
    }

    pub(super) fn rev(&self) -> u64 {
        self.rev
    }

    /// The latest Delete of window `me` still within its Undo time.
    fn latest(&self, me: Id) -> Option<&Batch> {
        self.batches.iter().rev().find(|b| b.window == me)
    }

    fn latest_mut(&mut self, me: Id) -> Option<&mut Batch> {
        self.batches.iter_mut().rev().find(|b| b.window == me)
    }

    /// Window `from` closed: its Deletes can be undone in `to`, a held one's time running on.
    pub(super) fn hand_over(&mut self, from: Id, to: Id) {
        let now = Instant::now();
        for b in self.batches.iter_mut().filter(|b| b.window == from) {
            b.window = to;
            b.countdown.until.get_or_insert(now + notice::SHOWN);
        }
        for g in self.going.iter_mut().filter(|g| g.window == from) {
            g.window = to;
        }
    }

    /// Out of view from here on, until Undo or the trash's answer.
    fn hide(&mut self, b: Batch) {
        self.hidden.extend(b.items.iter().map(|(d, _)| d.clone()));
        if let Some((path, _)) = &b.collection {
            self.hidden_collections.insert((b.root.clone(), path.clone()));
        }
        self.rev += 1;
        self.batches.push(b);
    }

    /// Hand `b` to the trash, on a thread.
    fn send(&mut self, b: Batch) {
        let (tx, rx) = channel();
        let (collection, folders) = b.collection.map_or((None, Vec::new()), |(c, f)| (Some(c), f));
        self.going.push(Going { window: b.window, root: b.root, collection, rx });
        let items = b.items;
        let (failed, again, folders_again) = (tx.clone(), items.clone(), folders.clone());
        let spawned = crate::background::spawn("library-trash", move || {
            if tx.send(trash(items, folders)).is_ok() {
                super::wake();
            }
        });
        // No thread: each item fails to go as it would to the trash, back in the table, said why.
        if let Err(e) = spawned {
            let why = e.to_string();
            drop(failed.send((again.into_iter().map(|(dir, key)| (dir, key, Err(why.clone()))).collect(), folders_again.into_iter().map(|f| (f, Err(why.clone()))).collect())));
        }
    }
}

/// What `d`'s counts leave out, if the items (`data_rev`) or what's out of view changed since
/// `was` was counted.
pub(super) fn recount(p: &Pending, was: &mut Counts, d: &super::Data, data_rev: u64) {
    if was.at == (data_rev, p.rev) {
        return;
    }
    let mut c = Counts { at: (data_rev, p.rev), ..Counts::default() };
    if !p.hidden.is_empty() {
        // Counted by borrowed collection and tag first (few distinct ones), then rolled up into
        // each collection above: no string made per item.
        let mut exact: HashMap<&[String], usize> = HashMap::new();
        let mut tagged: HashMap<&str, usize> = HashMap::new();
        for it in d.lib.items.iter().filter(|it| p.hidden.contains(&it.dir)) {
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
    *was = c;
}

/// Whether the item in `dir` is out of view.
pub fn hides(s: &App, dir: &Path) -> bool {
    s.library.back.trash.borrow().hides(dir)
}

/// The items Delete acts on: the selection's targets (`super::targets`), as folders and keys.
pub fn targets(s: &App) -> Vec<(PathBuf, String)> {
    super::targets(s).into_iter().map(|it| (it.dir.clone(), it.key.clone())).filter(|(dir, _)| !hides(s, dir)).collect()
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
    st.put_out(root, items, words, None, tx);
    st.table.reset_selection();
    if let Some(id) = next {
        st.table.select(id);
    }
    tx.wake_after(notice::SHOWN);
}

/// The sidebar's Delete: the collection `path` out of view with every item under it, its
/// folders to the trash when Undo's time is up. The pill says how many items it held.
pub fn delete_collection(s: &mut App, path: &str, tx: &mut Tx) {
    let Some(d) = s.library.data.as_ref().filter(|_| !s.library.stale()) else { return };
    let root = d.lib.project.root.clone();
    let folders: Vec<PathBuf> = d.lib.project.refs_dirs().into_iter().map(|(_, r)| r.join(path)).filter(|f| f.is_dir()).collect();
    if folders.is_empty() {
        return;
    }
    let items: Vec<(PathBuf, String)> = super::collections::items_under(s, path).into_iter().map(|i| (i.dir.clone(), i.key.clone())).collect();
    let name = path.rsplit('/').next().unwrap_or(path);
    // An empty one is said as an item is: by its name alone.
    let words = if items.is_empty() { t::library_moved_to_trash(name) } else { t::library_moved_collection_to_trash(items.len() as u64, name) };
    let st = &mut s.library;
    st.field = None;
    st.tag = None;
    st.key_edit = None;
    st.put_out(root, items, words, Some((path.to_string(), folders)), tx);
    tx.wake_after(notice::SHOWN);
}

impl super::State {
    /// A Delete of this window's: out of view in every window, its pill here.
    fn put_out(&mut self, root: PathBuf, items: Vec<(PathBuf, String)>, words: String, collection: Option<(String, Vec<PathBuf>)>, tx: &mut Tx) {
        {
            let mut p = self.back.trash.borrow_mut();
            // The pill moves to this batch: one the pointer was holding runs on.
            if let Some(b) = p.latest_mut(self.me) {
                b.countdown.hover(false, tx);
            }
            p.hide(Batch { window: self.me, root, items, words, countdown: Countdown::new(notice::SHOWN, Instant::now()), collection });
        }
        self.back.redraw();
        self.hidden_changed();
    }

    /// What is out of view changed, here or in another window: the rows and the counts again.
    /// True when it had.
    pub(super) fn hidden_changed(&mut self) -> bool {
        let rev = self.back.trash.borrow().rev();
        if std::mem::replace(&mut self.trash_seen, rev) == rev {
            return false;
        }
        // The sidebar's pick goes up to where a collection deleted was: its parent, else All items.
        if let Some(d) = &self.data {
            let p = self.back.trash.borrow();
            while let super::Pick::Collection(c) = &self.pick
                && p.hides_collection(&d.lib.project.root, c)
            {
                self.pick = c.rsplit_once('/').map_or(super::Pick::All, |(parent, _)| super::Pick::Collection(parent.to_string()));
            }
        }
        self.refilter();
        true
    }
}

pub fn delete_selected(s: &mut App, tx: &mut Tx) {
    // Backspace in a text field is the field's, even one that passes it on (empty).
    if tx.text_focused() {
        return;
    }
    // On a collection in the sidebar: that collection.
    if let Some(path) = s.library.collections.focused.clone() {
        delete_collection(s, &path, tx);
        return;
    }
    let items = targets(s);
    delete(s, items, tx);
}

/// Undo (the pill's button, Ctrl/Cmd+Z in the library): the latest Delete's rows back, selected.
pub fn undo(s: &mut App, tx: &mut Tx) {
    let st = &mut s.library;
    let b = {
        let mut p = st.back.trash.borrow_mut();
        let Some(at) = p.batches.iter().rposition(|b| b.window == st.me) else { return };
        let b = p.batches.remove(at);
        for (dir, _) in &b.items {
            p.hidden.remove(dir);
        }
        if let Some((path, _)) = &b.collection {
            p.hidden_collections.remove(&(b.root.clone(), path.clone()));
        }
        p.rev += 1;
        // The pill moves to the batch before, if any: it runs on from what it had left.
        if let Some(prev) = p.latest_mut(st.me) {
            prev.countdown.hover(false, tx);
        }
        b
    };
    st.back.redraw();
    st.hidden_changed();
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
    super::shown(s) && s.library.back.trash.borrow().latest(s.library.me).is_some()
}

/// Item folders to the trash, or a collection's folders, each item then as its folder went.
fn trash(items: Vec<(PathBuf, String)>, folders: Vec<PathBuf>) -> (Vec<Trashed>, Folders) {
    if folders.is_empty() {
        return (items.into_iter().map(|(dir, key)| (dir.clone(), key, super::platform::to_trash(&dir))).collect(), Vec::new());
    }
    let went: Folders = folders.into_iter().map(|f| (f.clone(), super::platform::to_trash(&f))).collect();
    let done = items
        .into_iter()
        .map(|(dir, key)| {
            let r = went.iter().find(|(f, _)| dir.starts_with(f)).map_or(Ok(()), |(_, r)| r.clone());
            (dir, key, r)
        })
        .collect();
    (done, went)
}

/// Every Delete of this window's still waiting goes to the trash now (it goes to another project):
/// Undo can't be offered for a project no longer shown.
pub fn flush(s: &App) {
    let mut p = s.library.back.trash.borrow_mut();
    let mine: Vec<Batch> = p.batches.extract_if(.., |b| b.window == s.library.me).collect();
    for b in mine {
        p.send(b);
    }
}

/// Quitting: what's waiting goes to the trash now, before the process ends, and what was kept
/// of each item that went is forgotten (as `pump_trash` does). Batches already handed to a thread
/// (their time just up) are waited for, 2 s in all, so theirs are forgotten too. Runs before the
/// remembered state's last flush (`super::on_quit`), so the forgetting is written.
pub(super) fn on_quit(back: &Back) {
    let (batches, going) = {
        let mut p = back.trash.borrow_mut();
        (std::mem::take(&mut p.batches), std::mem::take(&mut p.going))
    };
    let mut gone: Vec<(PathBuf, String)> = Vec::new();
    for b in batches {
        let folders = b.collection.map(|(_, f)| f).unwrap_or_default();
        let (done, went) = trash(b.items, folders);
        for (dir, key, r) in done {
            match r {
                Ok(()) => gone.push((b.root.clone(), key)),
                Err(e) => tracing::warn!("couldn't move {} to the trash: {e}", dir.display()),
            }
        }
        for (f, r) in went {
            if let Err(e) = r {
                tracing::warn!("couldn't move {} to the trash: {e}", f.display());
            }
        }
    }
    let until = Instant::now() + Duration::from_secs(2);
    for g in going {
        if let Ok((done, _)) = g.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            gone.extend(done.into_iter().filter(|(_, _, r)| r.is_ok()).map(|(_, key, _)| (g.root.clone(), key)));
        }
    }
    for (root, key) in gone {
        remember::forget(back, &root, &key);
    }
}

impl Back {
    /// Batches whose time is up handed to the trash, and the trash's answers: the folders gone
    /// dropped from the table, any it refused back in view with an error pill. How long until the
    /// next one's time.
    pub(super) fn pump_trash(&self) -> Option<Duration> {
        let now = Instant::now();
        let (due, left, answers) = {
            let mut p = self.trash.borrow_mut();
            let due: Vec<Batch> = p.batches.extract_if(.., |b| b.countdown.until.is_some_and(|until| until <= now)).collect();
            // A batch without a time is held under the pointer.
            let left = p.batches.iter().filter_map(|b| b.countdown.until).map(|until| until.saturating_duration_since(now)).min();
            let mut answers: Vec<(Going, Vec<Trashed>, Folders)> = Vec::new();
            for g in std::mem::take(&mut p.going) {
                match g.rx.try_recv() {
                    Ok((done, went)) => answers.push((g, done, went)),
                    Err(std::sync::mpsc::TryRecvError::Empty) => p.going.push(g),
                    // The thread went without answering: what it had stays where it was.
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
                }
            }
            (due, left, answers)
        };
        if !due.is_empty() {
            for b in due {
                // Their folders going is the app's own doing: read again in place, not a rescan.
                self.own(b.items.iter().map(|(dir, _)| dir.clone()).chain(b.collection.iter().flat_map(|(_, f)| f.iter().cloned())));
                self.trash.borrow_mut().send(b);
            }
            self.redraw();
        }
        for (g, done, went) in answers {
            self.trashed(&g, done);
            if let Some(c) = &g.collection {
                self.collection_trashed(&g, c, went);
            }
        }
        left
    }

    /// One batch's answer from the trash.
    fn trashed(&self, g: &Going, done: Vec<Trashed>) {
        let dirs: Vec<PathBuf> = done.iter().map(|(d, _, _)| d.clone()).collect();
        {
            let mut p = self.trash.borrow_mut();
            for d in &dirs {
                p.hidden.remove(d);
            }
            p.rev += 1;
        }
        // What was kept of an item that went goes with it, in the project it was in.
        for (_, key, _) in done.iter().filter(|(_, _, r)| r.is_ok()) {
            remember::forget(self, &g.root, key);
        }
        // The tabs showing an item that went close with it; one still within its Undo stays open.
        let gone: Vec<PathBuf> = done.iter().filter(|(_, _, r)| r.is_ok()).map(|(d, _, _)| d.clone()).collect();
        if !gone.is_empty() {
            self.tell_others(None, || News::Trashed(gone.clone()));
        }
        let refused: Vec<(String, String)> = done.into_iter().filter_map(|(_, key, r)| r.err().map(|e| (key, e))).collect();
        if let Some((key, _)) = refused.first() {
            let why = refused.iter().map(|(k, e)| format!("{k}: {e}")).collect::<Vec<_>>().join("\n");
            tracing::warn!("couldn't move to the trash: {why}");
            self.tell(g.window, News::Failed(Failed { title: t::library_couldnt_trash(key), details: Some(why), shown: false }));
        }
        self.reload(&g.root, &dirs);
        self.redraw();
    }

    /// A collection's folders' answer: the sidebar shows it again (gone, or back when the trash
    /// refused it), read again where its project shows.
    fn collection_trashed(&self, g: &Going, path: &str, went: Folders) {
        {
            let mut p = self.trash.borrow_mut();
            p.hidden_collections.remove(&(g.root.clone(), path.to_string()));
            p.rev += 1;
        }
        let refused: Vec<String> = went.into_iter().filter_map(|(f, r)| r.err().map(|e| format!("{}: {e}", f.display()))).collect();
        if !refused.is_empty() {
            let why = refused.join("\n");
            tracing::warn!("couldn't move a collection to the trash: {why}");
            let name = path.rsplit('/').next().unwrap_or(path);
            self.tell(g.window, News::Failed(Failed { title: t::library_couldnt_trash(name), details: Some(why), shown: false }));
        }
        self.rescan(&g.root);
        self.redraw();
    }
}

/// The pill for the latest Delete still waiting: what went, Undo, its time left.
pub fn pill(s: &App, k: &rune_kit::Kit) -> Option<rune::El> {
    let p = s.library.back.trash.borrow();
    let b = p.latest(s.library.me)?;
    let hover = |s: &mut App, over: bool, tx: &mut Tx| {
        if let Some(b) = s.library.back.trash.borrow_mut().latest_mut(s.library.me) {
            b.countdown.hover(over, tx);
        }
    };
    Some(notice::hint("library-undo", &b.words, Some((t::undo(), undo as notice::Press)), &b.countdown, hover, k))
}
