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
//! trash puts it back as it was. A paper in it that is in another collection too stays in view:
//! it is moved there just before the folder goes (`lanti_library::link::rescue`).
//!
//! An item that is only a link where it is deleted keeps its folder: the link goes, at once, its
//! Undo in the notice (`moves::TakeOut`). One that does go to the trash takes its links with it.
//!
//! What waits is the back end's ([`Pending`], in `back::Back`), so an item deleted in one window
//! is out of view in every one; the pill and its Undo are the window's that deleted it.

use super::back::{Back, News};
use super::jobs::Job;
use super::moves::{self, TakeOut, Todo};
use super::{Failed, notice, remember};
use crate::app::App;
use crate::windows::Id;
use crate::chrome::Countdown;
use lanti_library::link::{self, Unlinked};
use lanti_library::scan::{self, Library};
use lanti_library::{Error, Item, Project, listing};
use reader_i18n::t;
use rune::Tx;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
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
    /// Other projects' items, in the collection by links: out of view with it, their folders
    /// left alone.
    outside: Vec<PathBuf>,
    words: String,
    countdown: Countdown,
    /// A collection's Delete: its path and its folders, which go to the trash in place of the
    /// item folders (those go with them).
    collection: Option<(String, Vec<PathBuf>)>,
}

/// A collection's folders handed to the trash, and how each went.
type Folders = Vec<(PathBuf, Result<(), String>)>;

/// How a batch went.
#[derive(Default)]
struct Went {
    items: Vec<Trashed>,
    folders: Folders,
    /// Items moved out of a collection's folders before they went (from, to).
    rescued: Vec<(PathBuf, PathBuf)>,
    /// Links left leading nowhere: to an item that went or moved.
    unlinked: Vec<Unlinked>,
}

/// One batch handed to the trash on a thread, until it says how it went.
struct Going {
    window: Id,
    root: PathBuf,
    items: Vec<(PathBuf, String)>,
    outside: Vec<PathBuf>,
    collection: Option<(String, Vec<PathBuf>)>,
    job: Job<Went>,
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

/// The collections out of view, for the service browsers save through, on its own threads
/// (`connector`).
static DELETED: Mutex<Option<HashSet<(PathBuf, String)>>> = Mutex::new(None);

/// Whether the collection `path` of the project at `root` was deleted, or is under one that was,
/// its folder perhaps still there.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn deleted(root: &Path, path: &str) -> bool {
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
    pub(super) fn leaves(&self, root: &Path, item: &Item, within: &[String]) -> bool {
        if self.hidden_collections.is_empty() || item.links.is_empty() {
            return false;
        }
        let out: Vec<Vec<&str>> = self.collections_out(root).map(|c| c.split('/').collect()).collect();
        let hidden = |c: &[String]| out.iter().any(|o| c.len() >= o.len() && c.iter().zip(o).all(|(a, b)| a == b));
        item.collections().filter(|c| c.starts_with(within)).all(hidden)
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
        self.hidden.extend(b.items.iter().map(|(d, _)| d.clone()).chain(b.outside.iter().cloned()));
        if let Some((path, _)) = &b.collection {
            self.hidden_collections.insert((b.root.clone(), path.clone()));
        }
        self.changed();
        self.batches.push(b);
    }

    /// `b`, taken back, in view again.
    fn show(&mut self, b: &Batch) {
        for dir in b.items.iter().map(|(dir, _)| dir).chain(&b.outside) {
            self.hidden.remove(dir);
        }
        if let Some((path, _)) = &b.collection {
            self.hidden_collections.remove(&(b.root.clone(), path.clone()));
        }
        self.changed();
    }

    /// Hand `b` to the trash, on a thread.
    fn send(&mut self, b: Batch) {
        let folders = b.collection.as_ref().map_or_default(|(_, f)| f.clone());
        let (root, items) = (b.root.clone(), b.items.clone());
        let job = Job::spawn("library-trash", move || trash(&read(&root), items, folders));
        self.going.push(Going { window: b.window, root: b.root, items: b.items, outside: b.outside, collection: b.collection, job });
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
    s.library.back.trash.borrow().hides(dir)
}

/// The items Delete acts on: the selection's targets (`super::targets`), as folders and keys.
pub fn targets(s: &App) -> Vec<(PathBuf, String)> {
    super::targets(s).into_iter().map(|it| (it.dir.clone(), it.key.clone())).filter(|(dir, _)| !hides(s, dir)).collect()
}

/// The row menu's Move to Trash: the targets themselves, wherever they are, links or not; not
/// another project's, which are never this one's to delete.
pub fn trash_targets(s: &mut App, tx: &mut Tx) {
    let theirs: HashSet<PathBuf> = super::targets(s).into_iter().filter(|i| i.outside).map(|i| i.dir.clone()).collect();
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
    let links = super::links::links_in(&s.library, &linked, &picked);
    // The other collections they are in, which they leave too.
    let mut others: Vec<&[String]> = items.iter().filter(|i| !i.links.is_empty()).flat_map(|i| i.collections()).filter(|c| !c.is_empty() && *c != picked).collect();
    others.sort_unstable();
    others.dedup();
    let others: Vec<String> = others.into_iter().map(super::links::shown).collect();
    let items: Vec<(PathBuf, String)> = items.into_iter().map(|i| (i.dir.clone(), i.key.clone())).collect();
    let mut words = moved_words(&items);
    if !others.is_empty() {
        words = format!("{words} {}", t::library_also_out_of(notice::some_of(&others)));
    }
    step_past(&mut s.library, &dirs);
    if !items.is_empty() {
        s.library.put_out(root.clone(), Out { items, ..Out::default() }, words, tx);
        tx.wake_after(notice::SHOWN);
    }
    if !links.is_empty() {
        let place = s.library.back.place(&root, &picked);
        moves::run(s, Todo::TakeOut(TakeOut { root, place, what: moves::Out::Links(links) }));
    }
}

/// The items in `going` are about to leave the table: the cursor to the row after the last of
/// them (or before the first), so the keys go on from there.
pub(super) fn step_past(st: &mut super::State, going: &HashSet<PathBuf>) {
    let next = st.data.as_ref().and_then(|d| {
        let pos: Vec<usize> = st.visible.iter().enumerate().filter(|&(_, &i)| going.contains(&d.lib.items[i].dir)).map(|(p, _)| p).collect();
        let last = *pos.last()?;
        let first = *pos.first()?;
        let after = st.visible.get(last + 1).or_else(|| first.checked_sub(1).and_then(|p| st.visible.get(p)));
        after.map(|&i| d.ids[i].clone())
    });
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
    let folders: Vec<PathBuf> = d.lib.project.refs_dirs().into_iter().map(|(_, r)| r.join(path)).filter(|f| f.is_dir()).collect();
    if folders.is_empty() {
        return;
    }
    let parts: Vec<String> = path.split('/').map(str::to_string).collect();
    let (going, staying): (Vec<&Item>, Vec<&Item>) = super::collections::items_under(s, path).into_iter().partition(|i| i.collections().all(|c| c.starts_with(&parts)));
    let staying = staying.len() as u64;
    let (outside, items): (Vec<&Item>, Vec<&Item>) = going.into_iter().partition(|i| i.outside);
    let outside: Vec<PathBuf> = outside.into_iter().map(|i| i.dir.clone()).collect();
    let items: Vec<(PathBuf, String)> = items.into_iter().map(|i| (i.dir.clone(), i.key.clone())).collect();
    let name = path.rsplit('/').next().unwrap_or(path);
    // An empty one is said as an item is: by its name alone.
    let mut words = if items.is_empty() { t::library_moved_to_trash(name) } else { t::library_moved_collection_to_trash(items.len() as u64, name) };
    if staying > 0 {
        words = format!("{words} {}", t::library_stay_elsewhere(staying));
    }
    s.library.put_out(root, Out { items, outside, collection: Some((path.to_string(), folders)) }, words, tx);
    tx.wake_after(notice::SHOWN);
}

/// What a Delete takes out of view (`Batch`'s own).
#[derive(Default)]
struct Out {
    items: Vec<(PathBuf, String)>,
    outside: Vec<PathBuf>,
    collection: Option<(String, Vec<PathBuf>)>,
}

impl super::State {
    /// A Delete of this window's: out of view in every window, its pill here.
    fn put_out(&mut self, root: PathBuf, out: Out, words: String, tx: &mut Tx) {
        {
            let mut p = self.back.trash.borrow_mut();
            // The pill moves to this batch: one the pointer was holding runs on.
            if let Some(b) = p.latest_mut(self.me) {
                b.countdown.hover(false, tx);
            }
            p.hide(Batch { window: self.me, root, items: out.items, outside: out.outside, words, countdown: Countdown::new(notice::SHOWN, Instant::now()), collection: out.collection });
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
    delete(s, &items, true, tx);
}

/// Undo (the pill's button, Ctrl/Cmd+Z in the library): the latest Delete's rows back, selected.
pub fn undo(s: &mut App, tx: &mut Tx) {
    let st = &mut s.library;
    let b = {
        let mut p = st.back.trash.borrow_mut();
        let Some(at) = p.batches.iter().rposition(|b| b.window == st.me) else { return };
        let b = p.batches.remove(at);
        p.show(&b);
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

/// Where a paper that is being added again was.
#[derive(PartialEq, Eq)]
pub(super) enum Was {
    /// In view, or within its Undo's time and in view again.
    Here,
    /// On its way to the trash: what's asked for has to wait for the answer.
    Going,
}

/// The item in `dir` is wanted after all (the same paper is being added): its Delete, when it is
/// still within its Undo's time, is taken back for it; a collection's, whole.
pub(super) fn take_back(s: &mut App, dir: &Path) -> Was {
    let st = &mut s.library;
    {
        let mut p = st.back.trash.borrow_mut();
        if !p.hides(dir) {
            return Was::Here;
        }
        let Some(at) = p.batches.iter().position(|b| b.items.iter().any(|(d, _)| d == dir) || b.outside.iter().any(|d| d == dir)) else { return Was::Going };
        let b = &mut p.batches[at];
        if b.collection.is_none() && b.items.len() > 1 {
            b.items.retain(|(d, _)| d != dir);
            b.words = moved_words(&b.items);
            p.hidden.remove(dir);
            p.changed();
        } else {
            let b = p.batches.remove(at);
            p.show(&b);
        }
    }
    st.back.redraw();
    st.hidden_changed();
    Was::Here
}

/// What the pill says of `items` deleted.
fn moved_words(items: &[(PathBuf, String)]) -> String {
    match items {
        [(_, key)] => t::library_moved_to_trash(key),
        _ => t::library_moved_many_to_trash(items.len() as u64),
    }
}

/// Ctrl/Cmd+Z in the library: there's a Delete to take back.
pub fn can_undo(s: &App) -> bool {
    super::shown(s) && s.library.back.trash.borrow().latest(s.library.me).is_some()
}

/// None of it went, for `why`.
fn refused(items: Vec<(PathBuf, String)>, folders: Vec<PathBuf>, why: &str) -> Went {
    Went { items: items.into_iter().map(|(dir, key)| (dir, key, Err(why.to_string()))).collect(), folders: folders.into_iter().map(|f| (f, Err(why.to_string()))).collect(), ..Went::default() }
}

/// The project at `root`, for its links as they are now.
fn read(root: &Path) -> Result<Library, Error> {
    Project::open(root, crate::brand::PROJECT_FILE).map(|p| scan::scan(&p))
}

/// Item folders to the trash, each one's links removed once it's there; or a collection's
/// folders, each item then as its folder went. `lib` is the project just read: before a
/// collection goes, the papers in it that are in another one too are moved there, and when one
/// can't be, the collection stays.
fn trash(lib: &Result<Library, Error>, items: Vec<(PathBuf, String)>, folders: Vec<PathBuf>) -> Went {
    let mut w = Went::default();
    if folders.is_empty() {
        for (dir, key) in items {
            let r = super::platform::to_trash(&dir);
            if let (Ok(()), Ok(lib)) = (&r, lib) {
                let links = lib.items.iter().find(|i| i.dir == dir).into_iter().flat_map(|i| lib.links_to(i));
                w.unlinked.extend(links.filter_map(|l| link::remove(&l.dir).err().map(|e| (l.dir.clone(), e))));
            }
            w.items.push((dir, key, r));
        }
        return w;
    }
    let lib = match lib {
        Ok(lib) => lib,
        Err(e) => return refused(items, folders, &super::why::why(e)),
    };
    let r = link::rescue(lib, &folders);
    if let Some(e) = &r.stopped {
        w = refused(items, folders, &super::why::why(e));
    } else {
        w.folders = folders.into_iter().map(|f| (f.clone(), super::platform::to_trash(&f))).collect();
        let went = |dir: &Path| w.folders.iter().find(|(f, _)| dir.starts_with(f)).map_or(Ok(()), |(_, r)| r.clone());
        w.items = items.into_iter().map(|(dir, key)| (dir.clone(), key, went(&dir))).collect();
    }
    // One linked elsewhere since it was deleted moved there with the rest: it hasn't gone.
    w.items.retain(|(dir, _, _)| !r.moved.iter().any(|(from, _)| from == dir));
    (w.rescued, w.unlinked) = (r.moved, r.unlinked);
    w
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
    // Each project is read once, not once per Delete; again after a collection's, which moves
    // the papers that are in another one too.
    let mut lib: Option<(PathBuf, Result<Library, Error>)> = None;
    for b in batches {
        let folders = b.collection.map(|(_, f)| f).unwrap_or_default();
        let whole = !folders.is_empty();
        lib.take_if(|(root, _)| *root != b.root);
        let (_, project) = lib.get_or_insert_with(|| (b.root.clone(), read(&b.root)));
        let went = trash(project, b.items, folders);
        lib.take_if(|_| whole);
        for (dir, key, r) in went.items {
            match r {
                Ok(()) => gone.push((b.root.clone(), key)),
                Err(e) => tracing::warn!("couldn't move {} to the trash: {e}", dir.display()),
            }
        }
        for (dir, e) in went.unlinked {
            tracing::warn!("couldn't update the link {}: {e}", dir.display());
        }
        for (f, r) in went.folders {
            if let Err(e) = r {
                tracing::warn!("couldn't move {} to the trash: {e}", f.display());
            }
        }
    }
    let until = Instant::now() + Duration::from_secs(2);
    for g in going {
        if let Some(Ok(Went { items: done, .. })) = g.job.wait(until.saturating_duration_since(Instant::now())) {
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
            let mut answers: Vec<(Going, Went)> = Vec::new();
            for g in std::mem::take(&mut p.going) {
                match g.job.poll() {
                    Some(went) => {
                        // It didn't get to them: each is back in the table, said why.
                        let went = went.unwrap_or_else(|e| refused(g.items.clone(), g.collection.as_ref().map_or_default(|(_, f)| f.clone()), &super::why::why(&e)));
                        answers.push((g, went));
                    }
                    None => p.going.push(g),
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
        for (g, went) in answers {
            // Before the folders are looked at again: the tabs on what moved go on there.
            self.moved(went.rescued);
            self.trashed(&g, went.items);
            if let Some((c, _)) = &g.collection {
                self.collection_trashed(&g, c, went.folders);
            }
            self.unlinked(g.window, &went.unlinked);
        }
        left
    }

    /// One batch's answer from the trash.
    fn trashed(&self, g: &Going, done: Vec<Trashed>) {
        let dirs: Vec<PathBuf> = done.iter().map(|(d, _, _)| d.clone()).collect();
        {
            let mut p = self.trash.borrow_mut();
            for d in dirs.iter().chain(&g.outside) {
                p.hidden.remove(d);
            }
            p.changed();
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
        self.after_trash(&dirs);
        self.redraw();
    }

    /// A collection's folders' answer: the sidebar shows it again (gone, or back when the trash
    /// refused it), read again where its project shows.
    fn collection_trashed(&self, g: &Going, path: &str, went: Folders) {
        {
            let mut p = self.trash.borrow_mut();
            p.hidden_collections.remove(&(g.root.clone(), path.to_string()));
            p.changed();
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
