//! Delete (spec 10): the selected items' folders go to the system's trash, where the person can
//! put them back. Act on the press (interaction.md): the rows leave at once and a neutral pill says
//! so with Undo and its time left; the folders stay where they are, only out of view, until that
//! time is up (or the project changes, or the app quits), then go to the trash on a thread. A
//! folder the trash refuses comes back, and an error pill says why. Nothing is ever lost by
//! quitting early: a folder not yet trashed is still there.
//!
//! Each Delete is a batch of its own, which waits in the list of what can be undone (`undo`), with
//! its own time and its pill. Every batch remembers its project, so what it forgets once trashed
//! is forgotten there even if the person has switched since, and every batch's answer from the
//! trash is read.
//!
//! A collection goes the same way (the sidebar's Delete): its folder, in every reference
//! directory that has one, out of view with the items under it, then to the trash whole, so the
//! trash puts it back as it was. A paper in it that is in another collection too stays in view:
//! it is moved there just before the folder goes.
//!
//! An item that is only a link where it is deleted keeps its folder: the link goes, at once, its
//! own Undo beside it (`moves::TakeOut`). One that does go to the trash takes its links with it.
//!
//! What a Delete takes and how it is done is `lanti_library::delete`'s: a plan is made at the
//! press, and carried out when the time is up. Here are what is out of view, and the words.
//!
//! What is out of view is the back end's ([`Pending`], in `backend::Backend`), so an item deleted in one
//! window is out of view in every one.

use crate::library::sidebar::collections;
use crate::library::{Failed, errors, links, notice};
use super::jobs::Job;
use super::merges::Finishing;
use super::moved::Moved;
use super::moves::{self, TakeOut, Todo};
use super::undo::{Done, Undos};
use super::{Backend, News, remember};
use crate::app::App;
use crate::windows::Id;
use lanti_library::delete::{self, Deleted, Plan};
use lanti_library::transfer::What;
use lanti_library::{Collection, Error, ErrorKind, Item, listing};
use reader_i18n::t;
use rune::Tx;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use rune::time::Instant;
use std::time::Duration;

/// One Delete.
pub struct Batch {
    /// The project its items are in.
    root: PathBuf,
    /// The collection deleted; none: items.
    collection: Option<String>,
    /// What goes: its items, and the other projects' that leave with a collection, are out of
    /// view until then.
    plan: Plan,
}

impl Batch {
    /// Items' folders, or collections' whole, are elsewhere now: it takes them from there.
    pub fn follow(&mut self, moved: &Moved) {
        self.plan.follow(&moved.folders);
        if let Some(c) = &mut self.collection {
            moved.follow_name(&self.root, c);
        }
    }
}

/// One batch handed to the trash on a thread, until it says how it went.
struct Going {
    window: Id,
    batch: Batch,
    job: Job<Result<Deleted, Error>>,
}

#[derive(Default)]
pub struct Pending {
    going: Vec<Going>,
    /// Merges whose originals are on their way (`merges`).
    finishing: Vec<Finishing>,
    /// Every folder out of view, waiting or on its way: the table's filter asks per row.
    hidden: HashSet<PathBuf>,
    /// Collections deleted, waiting or on their way, by project: the sidebar leaves them out.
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

/// The collections out of view, for the service browsers save through (`connector`) and for what
/// is being added (`ingest`), on their own threads.
static DELETED: Mutex<Option<HashSet<(PathBuf, String)>>> = Mutex::new(None);

/// Whether the collection `path` of the project at `root` was deleted, or is under one that was,
/// its folder perhaps still there.
pub fn deleted(root: &Path, path: &str) -> bool {
    DELETED.lock().unwrap_or_else(PoisonError::into_inner).as_ref().is_some_and(|out| covers(out, root, path))
}

/// Whether `path` in the project at `root` is one of `out`, or under one.
fn covers(out: &HashSet<(PathBuf, String)>, root: &Path, path: &str) -> bool {
    out.iter().any(|(r, c)| r == root && (path == c || path.strip_prefix(c.as_str()).is_some_and(|r| r.starts_with('/'))))
}

impl Pending {
    /// What is out of view changed.
    fn changed(&mut self) {
        self.rev += 1;
        *DELETED.lock().unwrap_or_else(PoisonError::into_inner) = Some(self.hidden_collections.clone());
    }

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
        covers(&self.hidden_collections, root, path)
    }

    /// The collections of the project at `root` that are out of view.
    fn collections_out<'a>(&'a self, root: &'a Path) -> impl Iterator<Item = &'a str> + Clone {
        self.hidden_collections.iter().filter(move |(r, _)| r == root).map(|(_, c)| c.as_str())
    }

    /// Whether `item`, itself in view, is in the collection `within` only by what is in one that
    /// is out of view: a link in it, or its own folder there when it's linked elsewhere.
    pub fn leaves(&self, root: &Path, item: &Item, within: &[String]) -> bool {
        if self.hidden_collections.is_empty() || item.links.is_empty() {
            return false;
        }
        let out: Vec<Vec<&str>> = self.collections_out(root).map(|c| c.split('/').collect()).collect();
        let hidden = |c: &Collection| out.iter().any(|o| c.len() >= o.len() && c.iter().zip(o).all(|(a, b)| a == b));
        item.collections().filter(|c| c.starts_with(within)).all(hidden)
    }

    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// Window `from` closed: what the trash refuses is said in `to`.
    pub fn hand_over(&mut self, from: Id, to: Id) {
        for w in self.going.iter_mut().map(|g| &mut g.window).chain(self.finishing.iter_mut().map(|f| &mut f.window)).filter(|w| **w == from) {
            *w = to;
        }
    }

    /// Out of view from here on, until Undo or the trash's answer.
    fn hide(&mut self, b: &Batch) {
        self.hidden.extend(out_of_view(&b.plan).cloned());
        if let Some(path) = &b.collection {
            self.hidden_collections.insert((b.root.clone(), path.clone()));
        }
        self.changed();
    }

    /// A Delete was taken back or answered: what is still out of view is the others', those
    /// `waiting` and those on their way.
    fn show(&mut self, waiting: &Undos) {
        let batches = || waiting.deletes().chain(self.going.iter().map(|g| &g.batch));
        let hidden = batches().flat_map(|b| out_of_view(&b.plan)).chain(self.finishing.iter().flat_map(|f| &f.passing)).cloned().collect();
        let collections = batches().filter_map(|b| Some((b.root.clone(), b.collection.clone()?))).collect();
        (self.hidden, self.hidden_collections) = (hidden, collections);
        self.changed();
    }

    /// Items and collections are elsewhere now, those `waiting` told already. Where they were
    /// stays out of view as well, for the rows read before.
    pub fn follow(&mut self, waiting: &Undos, moved: &Moved) {
        for g in &mut self.going {
            g.batch.follow(moved);
        }
        let (hidden, collections) = (std::mem::take(&mut self.hidden), std::mem::take(&mut self.hidden_collections));
        self.show(waiting);
        self.hidden.extend(hidden);
        self.hidden_collections.extend(collections);
        self.changed();
    }

    /// Hand `b` to the trash, on a thread.
    fn send(&mut self, window: Id, batch: Batch) {
        let plan = batch.plan.clone();
        let job = Job::spawn("library-trash", move || plan.apply(&lanti_trash::Trash));
        self.going.push(Going { window, batch, job });
    }
}

/// The folders of the items out of view while `plan` waits.
fn out_of_view(plan: &Plan) -> impl Iterator<Item = &PathBuf> {
    plan.items.iter().map(|(dir, _)| dir).chain(&plan.outside)
}

/// What `d`'s counts leave out, if the items (`data_rev`) or what's out of view changed since
/// `was` was counted.
pub fn recount(p: &Pending, was: &mut Counts, d: &crate::library::Data, data_rev: u64) {
    if was.at == (data_rev, p.rev) {
        return;
    }
    let mut c = Counts { at: (data_rev, p.rev), ..Counts::default() };
    if !p.hidden.is_empty() {
        // Counted by borrowed collection and tag first: no string made per item. One that is in
        // several collections counts once in each and in each above them.
        let mut under: HashMap<&[String], usize> = HashMap::new();
        let mut tagged: HashMap<&str, usize> = HashMap::new();
        for it in d.lib.items.iter().filter(|it| p.hidden.contains(&it.dir)) {
            c.total += 1;
            for path in listing::above_all(it) {
                *under.entry(path).or_default() += 1;
            }
            for t in &it.tags {
                *tagged.entry(t.as_str()).or_default() += 1;
            }
        }
        c.under = under.into_iter().map(|(path, n)| (path.join("/"), n)).collect();
        c.tagged = tagged.into_iter().map(|(t, n)| (t.to_string(), n)).collect();
    }
    // Those that stay in view elsewhere, out of the collections above one that is out of view.
    if !p.hidden_collections.is_empty() {
        let root = &d.lib.project.root;
        for it in d.lib.items.iter().filter(|it| !it.links.is_empty() && !p.hidden.contains(&it.dir)) {
            for path in listing::above_all(it).into_iter().filter(|path| p.leaves(root, it, path)) {
                *c.under.entry(path.join("/")).or_default() += 1;
            }
        }
    }
    *was = c;
}

/// Whether the item in `dir` is out of view.
pub fn hides(s: &App, dir: &Path) -> bool {
    s.library.backend.trash.borrow().hides(dir)
}

/// The items Delete acts on: the selection's targets (`crate::library::targets`), as folders and keys.
pub fn targets(s: &App) -> Vec<(PathBuf, String)> {
    crate::library::targets(s).into_iter().map(|it| (it.dir.clone(), it.key.clone())).filter(|(dir, _)| !hides(s, dir)).collect()
}

/// The row menu's Move to Trash: the targets themselves, wherever they are, links or not; not
/// another project's, which are never this one's to delete.
pub fn trash_targets(s: &mut App, tx: &mut Tx) {
    let theirs: HashSet<PathBuf> = crate::library::targets(s).into_iter().filter(|i| i.outside).map(|i| i.dir.clone()).collect();
    let items: Vec<_> = targets(s).into_iter().filter(|(dir, _)| !theirs.contains(dir)).collect();
    delete(s, &items, false, tx);
}

/// Items deleted: out of view now, to the trash when Undo's time is up. With `by_place` (the
/// Delete key), one that is only a link in the collection picked, and another project's
/// anywhere, is taken out of it instead: deleting a link never takes the paper from the other
/// collections.
pub fn delete(s: &mut App, items: &[(PathBuf, String)], by_place: bool, tx: &mut Tx) {
    let Some(d) = &s.library.data else { return };
    if items.is_empty() || s.library.stale() {
        return;
    }
    let root = d.lib.project.root.clone();
    let dirs: HashSet<PathBuf> = items.iter().map(|(d, _)| d.clone()).collect();
    let picked = s.library.pick.parts().unwrap_or_default();
    let (linked, items): (Vec<&Item>, Vec<&Item>) = d.lib.items.iter().filter(|i| dirs.contains(&i.dir)).partition(|i| by_place && i.is_linked_in(&picked));
    let links = links::links_in(&s.library, &linked, &picked);
    // The other collections they are in, which they leave too.
    let mut others: Vec<&Collection> = items.iter().filter(|i| !i.links.is_empty()).flat_map(|i| i.collections()).filter(|c| !c.is_empty() && **c != picked).collect();
    others.sort_unstable();
    others.dedup();
    let others: Vec<String> = others.into_iter().map(links::shown).collect();
    let first = items.first().map_or_default(|i| i.key.clone());
    let going: Vec<PathBuf> = items.into_iter().map(|i| i.dir.clone()).collect();
    let plan = match (!going.is_empty()).then(|| delete::plan(&d.lib, &going, &[])).transpose() {
        Ok(plan) => plan,
        Err(e) => return refuse(s, words::couldnt(&first), &e),
    };
    let mut words = plan.as_ref().map_or_default(|p| moved_words(&p.items));
    if !others.is_empty() {
        words = format!("{words} {}", t::library_also_out_of(notice::some_of(&others)));
    }
    step_past(&mut s.library, &dirs);
    if let Some(plan) = plan {
        s.library.put_out(root.clone(), None, plan, words, tx);
    }
    if !links.is_empty() {
        let place = s.library.backend.place(&root, &picked);
        moves::run(s, Todo::TakeOut(TakeOut { root, place, what: moves::Out::Links(links) }));
    }
}

/// The items in `going` are about to leave the table: the cursor to the row after the last of
/// them (or before the first), so the keys go on from there.
pub fn step_past(st: &mut crate::library::State, going: &HashSet<PathBuf>) {
    let next = st.data.as_ref().and_then(|d| {
        let pos: Vec<usize> = st.visible.iter().enumerate().filter(|&(_, &i)| going.contains(&d.lib.items[i].dir)).map(|(p, _)| p).collect();
        let last = *pos.last()?;
        let first = *pos.first()?;
        let after = st.visible.get(last + 1).or_else(|| first.checked_sub(1).and_then(|p| st.visible.get(p)));
        after.map(|&i| d.ids[i].clone())
    });
    st.went_on();
    st.table.reset_selection();
    if let Some(id) = next {
        st.table.select(id);
    }
}

/// The sidebar's Delete: the collection `path` out of view with every item under it, its
/// folders to the trash when Undo's time is up. The pill says how many items go with it, and how
/// many stay because they are in another collection too.
pub fn delete_collection(s: &mut App, path: &str, tx: &mut Tx) {
    let Some(d) = s.library.data.as_ref().filter(|_| !s.library.stale()) else { return };
    let root = d.lib.project.root.clone();
    let name = collections::name(path);
    let mut plan = match delete::plan(&d.lib, &[], &[collections::parts(path)]) {
        Ok(plan) => plan,
        // Gone from the disk already.
        Err(e) if e.kind == ErrorKind::NoSuchCollection => return,
        Err(e) => return refuse(s, words::couldnt(name), &e),
    };
    // Those deleted by themselves a moment ago have an Undo of their own.
    {
        let p = s.library.backend.trash.borrow();
        plan.items.retain(|(dir, _)| !p.hides(dir));
        plan.staying.retain(|(dir, _)| !p.hides(dir));
        plan.outside.retain(|dir| !p.hides(dir));
    }
    // An empty one is said as an item is: by its name alone.
    let mut words = if plan.items.is_empty() { words::moved(name) } else { words::moved_collection(plan.items.len() as u64, name) };
    if !plan.staying.is_empty() {
        words = format!("{words} {}", t::library_stay_elsewhere(plan.staying.len() as u64));
    }
    s.library.put_out(root, Some(path.to_string()), plan, words, tx);
}

fn refuse(s: &mut App, title: String, e: &Error) {
    s.library.failed = Some(Failed { title, details: Some(errors::why(e)), shown: false });
}

impl crate::library::State {
    /// A Delete of this window's: out of view in every window, its pill here.
    fn put_out(&mut self, root: PathBuf, collection: Option<String>, plan: Plan, words: String, tx: &mut Tx) {
        let batch = Batch { root, collection, plan };
        self.backend.trash.borrow_mut().hide(&batch);
        self.backend.undo.borrow_mut().push(self.me, Done::Delete(Box::new(batch)), words);
        self.backend.redraw();
        self.hidden_changed();
        tx.wake_after(notice::SHOWN);
    }

    /// What is out of view changed, here or in another window: the rows and the counts again.
    /// True when it had.
    pub fn hidden_changed(&mut self) -> bool {
        let rev = self.backend.trash.borrow().rev();
        if std::mem::replace(&mut self.trash_seen, rev) == rev {
            return false;
        }
        // The sidebar's pick goes up to where a collection deleted was: its parent, else All items.
        if let Some(d) = &self.data {
            let p = self.backend.trash.borrow();
            while let crate::library::Pick::Collection(c) = &self.pick
                && p.hides_collection(&d.lib.project.root, c)
            {
                self.pick = collections::parent(c).map_or(crate::library::Pick::All, |up| crate::library::Pick::Collection(up.to_string()));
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
    delete(s, &items, true, tx);
}

/// Undo: the rows of `b`, out of the list already, are back, the first of them selected.
pub fn undo(s: &mut App, b: &Batch) {
    let st = &mut s.library;
    st.backend.trash.borrow_mut().show(&st.backend.undo.borrow());
    st.backend.redraw();
    st.hidden_changed();
    let Some(d) = &st.data else { return };
    if d.lib.project.root != b.root {
        return;
    }
    st.table.reset_selection();
    // The first of them as the table shows them: Rune's `TableState` can't be given several rows.
    let back: HashSet<&Path> = b.plan.items.iter().map(|(d, _)| d.as_path()).collect();
    if let Some(&i) = st.visible.iter().find(|&&i| back.contains(d.lib.items[i].dir.as_path())) {
        st.table.select(d.ids[i].clone());
    }
}

/// Where a paper that is being added again was.
#[derive(PartialEq, Eq)]
pub enum Was {
    /// In view, or within its Undo's time and in view again.
    Here,
    /// On its way to the trash: what's asked for has to wait for the answer.
    Going,
}

/// The item in `dir` is wanted after all (the same paper is being added): its Delete, when it is
/// still within its Undo's time, is taken back for it; a collection's, whole.
pub fn take_back(s: &mut App, dir: &Path) -> Was {
    let st = &mut s.library;
    {
        let mut p = st.backend.trash.borrow_mut();
        if !p.hides(dir) {
            return Was::Here;
        }
        let mut undos = st.backend.undo.borrow_mut();
        let mut found = false;
        undos.retain_deletes(|b, words| {
            if !out_of_view(&b.plan).any(|d| d == dir) {
                return true;
            }
            found = true;
            let others = b.collection.is_none() && b.plan.items.len() > 1;
            if others {
                b.plan.keep(dir);
                *words = moved_words(&b.plan.items);
            }
            others
        });
        if !found {
            return Was::Going;
        }
        p.show(&undos);
    }
    st.backend.redraw();
    st.hidden_changed();
    Was::Here
}

/// What the pill says of `items` deleted.
fn moved_words(items: &[(PathBuf, String)]) -> String {
    match items {
        [(_, key)] => words::moved(key),
        _ => words::moved_many(items.len() as u64),
    }
}

/// The trash by the system's name for it: Windows has a Recycle Bin. Whole messages, for languages
/// decline it.
pub mod words {
    use reader_i18n::{Msg, msg, t};

    pub const MOVE: Msg = if cfg!(windows) { msg::LIBRARY_MOVE_TO_RECYCLE_BIN } else { msg::LIBRARY_MOVE_TO_TRASH };
    pub const UNDO: Msg = if cfg!(windows) { msg::LIBRARY_UNDO_RECYCLE } else { msg::LIBRARY_UNDO_DELETE };

    pub(super) fn moved(key: &str) -> String {
        if cfg!(windows) { t::library_moved_to_recycle_bin(key) } else { t::library_moved_to_trash(key) }
    }

    pub(super) fn moved_many(count: u64) -> String {
        if cfg!(windows) { t::library_moved_many_to_recycle_bin(count) } else { t::library_moved_many_to_trash(count) }
    }

    pub(super) fn moved_collection(count: u64, name: &str) -> String {
        if cfg!(windows) { t::library_moved_collection_to_recycle_bin(count, name) } else { t::library_moved_collection_to_trash(count, name) }
    }

    pub fn couldnt(key: &str) -> String {
        if cfg!(windows) { t::library_couldnt_recycle(key) } else { t::library_couldnt_trash(key) }
    }
}

/// None of `plan` went, for `e`.
fn refused(plan: &Plan, e: &Error) -> Deleted {
    Deleted { items: plan.items.iter().map(|(dir, key)| (dir.clone(), key.clone(), Err(e.clone()))).collect(), folders: plan.folders.iter().map(|f| (f.clone(), Err(e.clone()))).collect(), ..Deleted::default() }
}

/// Every Delete of this window's still waiting goes to the trash now (it goes to another project):
/// Undo can't be offered for a project no longer shown.
pub fn flush(s: &App) {
    s.library.backend.undo.borrow_mut().hurry(Some(s.library.me));
    crate::library::wake();
}

impl Backend {
    /// Batches whose time is up handed to the trash, and the trash's answers: the folders gone
    /// dropped from the table, any it refused back in view with an error pill. The answers are
    /// waited for, `wait` in all. How long until the next one's time.
    pub(in crate::library) fn pump_trash(&self, wait: Duration) -> Option<Duration> {
        let now = Instant::now();
        // What is on its way to somewhere else gets there first: a Delete is done where it is.
        let moving = self.moves.borrow().busy();
        let over = self.undo.borrow_mut().over(moving);
        let left = self.undo.borrow().next();
        let answers = {
            let mut p = self.trash.borrow_mut();
            let mut answers: Vec<(Going, Deleted)> = Vec::new();
            for g in std::mem::take(&mut p.going) {
                match g.job.wait((now + wait).saturating_duration_since(Instant::now())) {
                    Some(went) => {
                        // None of it: each is back in the table, said why.
                        let went = went.flatten().unwrap_or_else(|e| refused(&g.batch.plan, &e));
                        answers.push((g, went));
                    }
                    None => p.going.push(g),
                }
            }
            answers
        };
        let finished: Vec<_> = {
            let mut p = self.trash.borrow_mut();
            let mut finished = Vec::new();
            for f in std::mem::take(&mut p.finishing) {
                match f.job.wait((now + wait).saturating_duration_since(Instant::now())) {
                    Some(went) => finished.push((f, went.flatten())),
                    None => p.finishing.push(f),
                }
            }
            finished
        };
        if !over.is_empty() {
            for e in over {
                match e.done {
                    Done::Delete(b) => {
                        // Their folders going is the app's own doing: read again in place, not a rescan.
                        self.own(b.plan.items.iter().map(|(dir, _)| dir).chain(&b.plan.folders).cloned());
                        self.trash.borrow_mut().send(e.window, *b);
                    }
                    Done::Merge(one) => {
                        let f = Finishing::start(e.window, one);
                        self.own(f.passing.iter().cloned());
                        let mut p = self.trash.borrow_mut();
                        p.hidden.extend(f.passing.iter().cloned());
                        p.finishing.push(f);
                        p.changed();
                    }
                    Done::Back(_) => {}
                }
            }
            self.redraw();
        }
        for (g, went) in answers {
            // Before the folders are looked at again: the tabs on what moved go on there.
            self.folders_moved(went.rescued);
            remember::keep(self, went.kept);
            self.trashed(&g, went.items);
            if let Some(c) = &g.batch.collection {
                self.collection_trashed(&g, c, went.folders);
            }
            self.unlinked(g.window, &went.unlinked);
        }
        for (f, went) in finished {
            self.trash.borrow_mut().show(&self.undo.borrow());
            self.finished(f, went);
        }
        left
    }

    /// Quitting without waiting any longer: every Delete goes to the trash now, and is waited for
    /// until `until`, so that what is kept of its items goes too. One that isn't done by then
    /// isn't done.
    pub(in crate::library) fn quit_trash(&self, until: Instant) {
        self.undo.borrow_mut().hurry(None);
        self.pump_trash(Duration::ZERO);
        self.pump_trash(until.saturating_duration_since(Instant::now()));
        if self.deleting() {
            tracing::warn!("quitting before what was deleted was in the trash");
        }
        self.undo.take();
        self.trash.take();
    }

    /// Deletes, or what merges set aside, are waiting for their Undo's time or on their way.
    pub(in crate::library) fn deleting(&self) -> bool {
        let (undo, trash) = (self.undo.borrow(), self.trash.borrow());
        undo.deletes().next().is_some() || undo.merges() || !trash.going.is_empty() || !trash.finishing.is_empty()
    }

    /// One batch's answer from the trash.
    fn trashed(&self, g: &Going, done: Vec<(PathBuf, String, Result<(), Error>)>) {
        let dirs: Vec<PathBuf> = done.iter().map(|(d, _, _)| d.clone()).collect();
        self.trash.borrow_mut().show(&self.undo.borrow());
        let named: Vec<What> = done.iter().filter(|(_, _, r)| r.is_ok()).map(|(_, key, _)| What::Item(key.clone())).collect();
        self.clip.borrow_mut().trashed(&g.batch.root, &named);
        // The tabs showing an item that went close with it; one still within its Undo stays open.
        let gone: Vec<PathBuf> = done.iter().filter(|(_, _, r)| r.is_ok()).map(|(d, _, _)| d.clone()).collect();
        if !gone.is_empty() {
            self.completing.borrow_mut().trashed(&gone);
            self.tell_others(None, || News::Trashed(gone.clone()));
        }
        let refused: Vec<(String, String)> = done.into_iter().filter_map(|(_, key, r)| r.err().map(|e| (key, errors::why(&e)))).collect();
        if let Some((key, _)) = refused.first() {
            let why = refused.iter().map(|(k, e)| format!("{k}: {e}")).collect::<Vec<_>>().join("\n");
            tracing::warn!("couldn't move to the trash: {why}");
            self.tell(g.window, News::Failed(Failed { title: words::couldnt(key), details: Some(why), shown: false }));
        }
        self.reload(&g.batch.root, &dirs);
        self.after_trash(&dirs);
        self.redraw();
    }

    /// A collection's folders' answer: the sidebar shows it again (gone, or back when the trash
    /// refused it), read again where its project shows.
    fn collection_trashed(&self, g: &Going, path: &str, went: Vec<(PathBuf, Result<(), Error>)>) {
        let refused: Vec<String> = went.into_iter().filter_map(|(f, r)| r.err().map(|e| format!("{}: {}", f.display(), errors::why(&e)))).collect();
        if !refused.is_empty() {
            let why = refused.join("\n");
            tracing::warn!("couldn't move a collection to the trash: {why}");
            let name = collections::name(path);
            self.tell(g.window, News::Failed(Failed { title: words::couldnt(name), details: Some(why), shown: false }));
        } else {
            self.clip.borrow_mut().trashed(&g.batch.root, &[What::Collection(collections::parts(path))]);
        }
        self.rescan(&g.batch.root);
        self.redraw();
    }
}
