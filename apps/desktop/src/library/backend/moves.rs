//! What changes where items are, one at a time on a thread (each waits for whoever else writes the
//! project; `lanti_library::transfer`, `link`, `rename` and `collection` do the work): a paste (`clip`), rows dragged onto a collection (`row_drag`), a link
//! added, items taken out of a collection and put back (`links`), broken links removed, a citation
//! key or a collection renamed (`editing`, `collections`: what is typed stays until it's done), and
//! tags given to several items or taken off them (`tagging`, `sidebar::tags`), items related to
//! each other or no longer (`related`), items merged (`merges`), and the project's citation style
//! (`citing`). One asked for while another runs waits for it. What came of it is said in the window that asked,
//! tabs follow the items that moved, and the projects are read again: links tie an item to
//! folders all over the project, which no single folder read again shows.
//!
//! The first time a copy or a link is made (and each time, until told not to) a dialog says what
//! it is, before anything is done (`links::explain`).

use crate::library::errors::why;
use crate::library::{Failed, citing, links, notice};
use super::jobs::Job;
use super::merges::{Merge, One};
use super::moved::Moved;
use super::undo::Done;
use super::{Backend, News, remember};
use crate::app::App;
use crate::windows::Id;
use lanti_library::cited::{self, Cited};
use lanti_library::index::{ReadItem, read_items};
use lanti_library::link::Unlinked;
use lanti_library::related;
use lanti_library::tags::{self, Change, Changed};
use lanti_library::takeout::{self, Taken};
use lanti_library::rename;
use lanti_library::scan::Library;
use lanti_library::tree::Move;
use lanti_library::transfer::{self, ItemResult, Mode, Options, Report, Status, What};
use lanti_library::{Collection, Error, ErrorKind, Project, Run, collection, delete};
use reader_i18n::t;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use rune::time::Instant;
use std::time::Duration;

/// Items or collections moved, copied or linked into a collection.
#[derive(Clone, PartialEq, Eq)]
pub struct Carry {
    pub mode: Mode,
    /// The project they are in, and the one they go to.
    pub from: PathBuf,
    pub to: PathBuf,
    pub what: Vec<What>,
    /// The collection they are taken from, as the sidebar had it: what is there by a link has
    /// the link moved (`transfer::Options::from`).
    pub out_of: Option<Collection>,
    /// Where they go; empty: the top.
    pub collection: Collection,
    /// It is a paste: what fails says so.
    pub paste: bool,
}

/// Items taken out of a collection, none deleted.
#[derive(Clone)]
pub struct TakeOut {
    pub root: PathBuf,
    /// The collection, or the project, as the notice names it.
    pub place: String,
    pub what: Out,
}

#[derive(Clone)]
pub enum Out {
    /// Each item out of exactly this collection, the item itself moving when it is there.
    Of(Vec<String>, Collection),
    /// These links gone: the item's key and folder, and the link's.
    Links(Vec<(String, PathBuf, PathBuf)>),
}

/// What a take-out did, to be undone: each item's folder as it was, and how it was taken out.
#[derive(Clone)]
pub struct PutBack {
    root: PathBuf,
    took: Vec<(PathBuf, Taken)>,
}

#[derive(Clone)]
pub enum Todo {
    Carry(Carry),
    TakeOut(TakeOut),
    PutBack(PutBack),
    /// Links that lead nowhere, removed.
    Clear(PathBuf, Vec<PathBuf>),
    Key(NewKey),
    Name(NewName),
    Tags(Retag),
    Relate(Relate),
    Restyle(Restyle),
    Merge(Box<Merge>),
    Unmerge(Box<One>),
}

/// Which items of the project at `root` are related, changed (`related`).
#[derive(Clone)]
pub struct Relate {
    pub root: PathBuf,
    pub how: Between,
    /// How many of those selected were left out: another project's.
    pub outside: usize,
}

#[derive(Clone)]
pub enum Between {
    /// Every two of these related.
    Joined(Vec<String>),
    /// No two of them.
    Parted(Vec<String>),
    /// Relations to items that aren't there, taken out.
    Forgot,
    Back(related::Change),
}

/// The style that the file of the project at `root` names, for all who have the project (`citing::restyle`).
#[derive(Clone)]
#[cfg_attr(target_arch = "wasm32", expect(dead_code, reason = "nothing is cited in the browser"))]
pub struct Restyle {
    pub root: PathBuf,
    pub how: Styled,
}

#[derive(Clone)]
#[cfg_attr(target_arch = "wasm32", expect(dead_code, reason = "nothing is cited in the browser"))]
pub enum Styled {
    /// This one, by its id or its file's path in the project, and in `lang` where it has no language of
    /// its own. `copy`: its file goes into the project though it comes with the app.
    In { style: String, lang: String, copy: bool },
    /// None: each in their own.
    Free,
    Back(cited::Change),
}

/// What came of it.
pub struct Restyled {
    /// What the file says now.
    pub now: Cited,
    /// In words, and what it takes to undo it: none when nothing changed, and after an Undo.
    pub done: Option<(String, cited::Change)>,
}

/// Items' tags, changed.
#[derive(Clone)]
pub struct Retag {
    /// The project shown, whose items they are or that has links to them.
    pub root: PathBuf,
    /// Each item's folder, and what changes there.
    pub items: Vec<(PathBuf, Change)>,
    pub how: How,
}

#[derive(Clone)]
pub enum How {
    Added(String),
    Removed(String),
    /// Renamed or removed in the whole project, but for `outside` items: another project's, linked
    /// here.
    RemovedAll { tag: String, outside: usize },
    /// `fresh`: no item had the new name before.
    Renamed { old: String, new: String, fresh: bool, outside: usize },
    /// Undone; with the name that one tag has for another again.
    Back(Option<(String, String)>),
}

/// An item's citation key, renamed.
#[derive(Clone)]
pub struct NewKey {
    pub root: PathBuf,
    /// The item's folder, as it was.
    pub item: PathBuf,
    pub old: String,
    pub new: String,
}

/// A collection made, or renamed.
#[derive(Clone)]
pub struct NewName {
    pub root: PathBuf,
    pub parent: Collection,
    /// The one renamed; none: a new one.
    pub old: Option<Collection>,
    pub name: String,
    /// Items to be linked in it then.
    pub link: Vec<What>,
}

impl NewName {
    /// The collection by its new name.
    pub fn path(&self) -> Collection {
        self.parent.iter().chain([&self.name]).cloned().collect()
    }
}

/// How it went.
enum Outcome {
    Carried(Result<Report, Error>),
    Took { took: Vec<(PathBuf, Taken)>, unlinked: Vec<Unlinked>, failed: Vec<(String, Error)> },
    PutBack { moved: Vec<Move>, unlinked: Vec<Unlinked>, failed: Vec<Error> },
    Cleared(Vec<Unlinked>),
    Keyed(Result<rename::Renamed, Error>),
    /// Nothing renamed for a new collection.
    Named(Result<collection::Renamed, Error>),
    /// With the items changed, read again.
    Tagged(Changed, Vec<ReadItem>),
    Related(Result<related::Change, Error>),
    Restyled(Result<Restyled, String>),
    Merged(Result<Box<One>, Error>),
    Unmerged(Result<Vec<Unlinked>, Error>),
}

struct Going {
    window: Id,
    todo: Todo,
    job: Job<Outcome>,
}

#[derive(Default)]
pub struct Moves {
    going: Option<Going>,
    waiting: VecDeque<(Id, Todo)>,
}

impl Carry {
    /// What it carries, or where to, is elsewhere now perhaps.
    pub fn follow(&mut self, moved: &Moved) {
        moved.follow_taken(&mut self.from, &mut self.what, &mut self.out_of);
        if let Some((there, What::Collection(now))) = moved.what(&self.to, &What::Collection(self.collection.clone())) {
            (self.to, self.collection) = (there.to_path_buf(), now);
        }
    }
}

impl PutBack {
    pub fn follow(&mut self, moved: &Moved) {
        for (item, taken) in &mut self.took {
            moved.follow(item);
            match taken {
                Taken::Link(dir) => moved.follow(dir),
                Taken::ToLink { from, to, .. } | Taken::ToTop { from, to } => {
                    moved.follow(to);
                    // Back into its collection, wherever that is, under the key it has.
                    if let (Some(above), Some(name)) = (from.parent(), to.file_name()) {
                        *from = moved.path(above).unwrap_or_else(|| above.to_path_buf()).join(name);
                    }
                }
            }
        }
    }
}

impl Todo {
    /// What it is about is elsewhere now perhaps: it is done there.
    pub fn follow(&mut self, moved: &Moved) {
        match self {
            Todo::Carry(c) => c.follow(moved),
            Todo::TakeOut(TakeOut { root, what: Out::Of(keys, collection), .. }) => {
                for key in keys {
                    if let Some((there, What::Item(now))) = moved.what(root, &What::Item(key.clone()))
                        && there == *root
                    {
                        *key = now;
                    }
                }
                moved.follow_collection(root, collection);
            }
            Todo::TakeOut(TakeOut { what: Out::Links(links), .. }) => {
                for (key, item, link) in links {
                    if let Some(now) = moved.path(item) {
                        (*key, *item) = (crate::library::name_of(&now), now);
                    }
                    moved.follow(link);
                }
            }
            Todo::PutBack(p) => p.follow(moved),
            Todo::Clear(_, links) => links.iter_mut().for_each(|l| moved.follow(l)),
            // One elsewhere isn't as it was chosen from: that is said, and chosen again.
            Todo::Merge(_) | Todo::Restyle(_) => {}
            Todo::Unmerge(one) => one.merged.follow(&moved.folders),
            Todo::Key(k) => {
                if let Some((there, _)) = moved.what(&k.root, &What::Item(k.old.clone())) {
                    k.root = there.to_path_buf();
                }
                if let Some(now) = moved.path(&k.item) {
                    (k.old, k.item) = (crate::library::name_of(&now), now);
                }
            }
            Todo::Name(n) => {
                moved.follow_collection(&n.root, &mut n.parent);
                if let Some(old) = &mut n.old {
                    moved.follow_collection(&n.root, old);
                }
                moved.follow_all(&n.root, &mut n.link);
            }
            Todo::Tags(r) => r.items.iter_mut().for_each(|(dir, _)| {
                moved.follow(dir);
            }),
            Todo::Relate(r) => {
                let now = |key: &String| match moved.what(&r.root, &What::Item(key.clone())) {
                    Some((there, What::Item(now))) if *there == *r.root => Some(now),
                    _ => None,
                };
                match &mut r.how {
                    Between::Joined(keys) | Between::Parted(keys) => keys.iter_mut().for_each(|k| {
                        if let Some(now) = now(k) {
                            *k = now;
                        }
                    }),
                    Between::Back(change) => {
                        for k in change.keys() {
                            if let Some(now) = now(&k) {
                                change.rename(&k, &now);
                            }
                        }
                    }
                    Between::Forgot => {}
                }
            }
        }
    }

    /// The same paste as `other`, into the same place.
    fn same_paste(&self, other: &Todo) -> bool {
        matches!((self, other), (Todo::Carry(a), Todo::Carry(b)) if a.paste && a == b)
    }

    fn roots(&self) -> Vec<&PathBuf> {
        match self {
            Todo::Carry(c) if c.from != c.to => vec![&c.to, &c.from],
            Todo::Carry(c) => vec![&c.to],
            Todo::TakeOut(t) => vec![&t.root],
            Todo::PutBack(p) => vec![&p.root],
            Todo::Clear(root, _) => vec![root],
            Todo::Name(n) => vec![&n.root],
            Todo::Relate(r) => vec![&r.root],
            // The items alone are read again (`Backend::keyed`, `tagged`, `merged`), or none (`restyled`).
            Todo::Key(_) | Todo::Tags(_) | Todo::Restyle(_) | Todo::Merge(_) | Todo::Unmerge(_) => Vec::new(),
        }
    }
}

impl Moves {
    /// One is under way or waiting (a headless `--settle` waits for it).
    pub fn busy(&self) -> bool {
        self.going.is_some() || !self.waiting.is_empty()
    }

    fn all(&self) -> impl Iterator<Item = &Todo> {
        self.going.iter().map(|g| &g.todo).chain(self.waiting.iter().map(|(_, t)| t))
    }

    /// What was cut, `what` of the project `from`, is being pasted: pasting it once more does
    /// nothing. (Something else cut since is another paste.)
    pub fn pasting_cut(&self, from: &Path, what: &[What]) -> bool {
        self.all().any(|t| matches!(t, Todo::Carry(c) if c.paste && c.mode == Mode::Move && c.from == from && c.what == what))
    }

    /// The key of the item in `item` is being renamed.
    pub fn renaming(&self, item: &Path) -> bool {
        self.all().any(|t| matches!(t, Todo::Key(k) if k.item == item))
    }

    /// A collection is being made or renamed.
    pub fn naming(&self) -> bool {
        self.all().any(|t| matches!(t, Todo::Name(_)))
    }

    fn start(&mut self, window: Id, todo: Todo) {
        if self.going.is_some() {
            // A Paste held down is one paste more, not thirty.
            if !self.waiting.iter().any(|(_, t)| t.same_paste(&todo)) {
                self.waiting.push_back((window, todo));
            }
            return;
        }
        let work = todo.clone();
        self.going = Some(Going { window, todo, job: Job::spawn("library-move", move || work.run()) });
    }

    /// Items and collections are elsewhere now: what waits for its turn is done there, and what
    /// is under way is known by what it is about.
    pub fn follow(&mut self, moved: &Moved) {
        self.going.iter_mut().map(|g| &mut g.todo).chain(self.waiting.iter_mut().map(|(_, t)| t)).for_each(|t| t.follow(moved));
    }

    /// Window `from` closed: what it asked for is said in `to`.
    pub fn hand_over(&mut self, from: Id, to: Id) {
        let theirs = self.going.iter_mut().map(|g| &mut g.window).chain(self.waiting.iter_mut().map(|(w, _)| w));
        for w in theirs.filter(|w| **w == from) {
            *w = to;
        }
    }
}

/// Do `todo`, explained first when it copies or links and the person hasn't said not to.
pub fn run(s: &mut App, todo: Todo) {
    if s.library.explaining.is_some() {
        return;
    }
    match todo {
        Todo::Carry(c) if links::explains(c.mode) => s.library.explaining = Some(links::Explaining::new(c)),
        t => start(s, t),
    }
}

/// Do `todo` now, or once what is under way has landed.
pub fn start(s: &App, todo: Todo) {
    s.library.backend.moves.borrow_mut().start(s.library.me, todo);
}

fn read(root: &Path) -> Result<Library, Error> {
    Ok(lanti_library::scan::scan(&Project::open(root, crate::brand::PROJECT_FILE)?))
}

impl Todo {
    /// On the thread. The projects are read again: the window's may be older than the disk.
    fn run(self) -> Outcome {
        match &self {
            Todo::Carry(c) => Outcome::Carried((|| {
                let mut src = read(&c.from)?;
                let mut dst = if c.from == c.to { None } else { Some(read(&c.to)?) };
                transfer::transfer(&mut src, dst.as_mut(), &c.what, c.mode, &Options { collection: c.collection.clone(), from: c.out_of.clone(), dry_run: false })
            })()),
            Todo::TakeOut(TakeOut { root, what: Out::Of(keys, collection), .. }) => match read(root).and_then(|mut lib| takeout::take_out(&mut lib, keys, collection, Run::Real)) {
                Ok(out) => {
                    let (mut took, mut failed) = (Vec::new(), Vec::new());
                    for (k, r) in out.results {
                        match r {
                            Ok(t) => took.push(t),
                            Err(e) => failed.push((k, e)),
                        }
                    }
                    Outcome::Took { took, unlinked: out.unlinked, failed }
                }
                Err(e) => self.refused(&e),
            },
            Todo::TakeOut(TakeOut { root, what: Out::Links(links), .. }) => match delete::links(root, &links.iter().map(|(_, _, dir)| dir.clone()).collect::<Vec<_>>()) {
                Ok(went) => {
                    let (mut took, mut failed) = (Vec::new(), Vec::new());
                    for ((key, item, _), (dir, r)) in links.iter().zip(went) {
                        match r {
                            Ok(()) => took.push((item.clone(), Taken::Link(dir))),
                            Err(e) => failed.push((key.clone(), e)),
                        }
                    }
                    Outcome::Took { took, unlinked: Vec::new(), failed }
                }
                Err(e) => self.refused(&e),
            },
            Todo::PutBack(p) => match read(&p.root).and_then(|mut lib| takeout::put_back(&mut lib, &p.took)) {
                Ok(takeout::PutBack { moved, failed, unlinked }) => Outcome::PutBack { moved, unlinked, failed },
                Err(e) => self.refused(&e),
            },
            Todo::Clear(root, links) => match delete::links(root, links) {
                Ok(went) => Outcome::Cleared(went.into_iter().filter_map(|(l, r)| Some((l, r.err()?))).collect()),
                Err(e) => self.refused(&e),
            },
            Todo::Key(k) => Outcome::Keyed(read(&k.root).and_then(|lib| rename::plan(&lib, &k.old, &k.new)?.apply())),
            Todo::Name(n) => Outcome::Named((|| {
                let project = Project::open(&n.root, crate::brand::PROJECT_FILE)?;
                match &n.old {
                    None => collection::create(&project, &n.parent, &n.name).map(|_| collection::Renamed::default()),
                    Some(old) => collection::rename(&project, old, &n.name),
                }
            })()),
            Todo::Tags(r) => {
                let changed = tags::change(&r.items);
                let dirs: Vec<PathBuf> = changed.done.iter().map(|(dir, _)| dir.clone()).collect();
                // One that can't be read now is reported by the watcher's next look.
                let read = Project::open(&r.root, crate::brand::PROJECT_FILE).map_or_default(|p| read_items(&p, &dirs));
                Outcome::Tagged(changed, read)
            }
            Todo::Relate(r) => Outcome::Related(read(&r.root).and_then(|mut lib| match &r.how {
                Between::Joined(keys) => related::relate(&mut lib, keys, Run::Real),
                Between::Parted(keys) => related::unrelate(&mut lib, keys, Run::Real),
                Between::Forgot => related::forget_missing(&mut lib),
                Between::Back(change) => related::apply(&mut lib, change),
            })),
            Todo::Restyle(r) => Outcome::Restyled(citing::restyle(r)),
            Todo::Merge(m) => Outcome::Merged(m.run()),
            Todo::Unmerge(one) => Outcome::Unmerged(one.merged.clone().undo(&lanti_trash::Trash)),
        }
    }

    /// Nothing of it done, for `e`.
    fn refused(&self, e: &Error) -> Outcome {
        match self {
            Todo::Carry(_) => Outcome::Carried(Err(e.clone())),
            Todo::TakeOut(t) => {
                let keys: Vec<&String> = match &t.what {
                    Out::Of(keys, _) => keys.iter().collect(),
                    Out::Links(l) => l.iter().map(|(k, ..)| k).collect(),
                };
                Outcome::Took { took: Vec::new(), unlinked: Vec::new(), failed: keys.into_iter().map(|k| (k.clone(), e.clone())).collect() }
            }
            Todo::PutBack(_) => Outcome::PutBack { moved: Vec::new(), unlinked: Vec::new(), failed: vec![e.clone()] },
            Todo::Clear(_, links) => Outcome::Cleared(links.iter().map(|l| (l.clone(), e.clone())).collect()),
            Todo::Key(_) => Outcome::Keyed(Err(e.clone())),
            Todo::Name(_) => Outcome::Named(Err(e.clone())),
            Todo::Tags(r) => Outcome::Tagged(Changed { done: Vec::new(), failed: r.items.iter().map(|(dir, _)| (dir.clone(), e.clone())).collect() }, Vec::new()),
            Todo::Relate(_) => Outcome::Related(Err(e.clone())),
            Todo::Restyle(_) => Outcome::Restyled(Err(why(e))),
            Todo::Merge(_) => Outcome::Merged(Err(e.clone())),
            Todo::Unmerge(_) => Outcome::Unmerged(Err(e.clone())),
        }
    }
}

/// The item folder a take-out moved.
fn moved_by(t: &Taken) -> Option<Move> {
    match t {
        Taken::Link(_) => None,
        Taken::ToLink { from, to, .. } | Taken::ToTop { from, to } => Some(Move { from: from.clone(), to: to.clone() }),
    }
}

/// A list of what failed and why, for an error pill's Details.
fn whys(failed: &[(String, Error)]) -> String {
    failed.iter().map(|(k, e)| format!("{k}: {}", why(e))).collect::<Vec<_>>().join("\n")
}

impl Backend {
    /// One that landed: said in its window, the projects read again, the next one started.
    pub(in crate::library) fn pump_moves(&self) {
        self.land(Duration::ZERO);
    }

    /// Quitting without waiting any longer: until `until` for the one under way and those after
    /// it. Ended between moving an item and putting its links right, it would leave them leading
    /// nowhere. What isn't done by then isn't done.
    pub(in crate::library) fn quit_moves(&self, until: Instant) {
        while self.land(until.saturating_duration_since(Instant::now())) {}
        if std::mem::take(&mut *self.moves.borrow_mut()).busy() {
            tracing::warn!("quitting before the items on their way were moved");
        }
    }

    /// The one under way taken in when it's done, within `wait`: true when it was.
    fn land(&self, wait: Duration) -> bool {
        let (g, outcome) = {
            let mut m = self.moves.borrow_mut();
            let Some(o) = m.going.as_ref().and_then(|g| g.job.wait(wait)) else { return false };
            let Some(g) = m.going.take() else { return false };
            let o = o.unwrap_or_else(|e| g.todo.refused(&e));
            (g, o)
        };
        match (&g.todo, outcome) {
            (Todo::Carry(c), Outcome::Carried(r)) => self.carried(g.window, c, r),
            (Todo::TakeOut(out), Outcome::Took { took, unlinked, failed }) => {
                self.folders_moved(took.iter().filter_map(|(_, t)| moved_by(t)).collect());
                self.unlinked(g.window, &unlinked);
                if !took.is_empty() {
                    let words = t::library_taken_out(took.len() as u64, &out.place);
                    let back = Todo::PutBack(PutBack { root: out.root.clone(), took });
                    self.undo.borrow_mut().push(g.window, Done::Back(Box::new(back)), words);
                }
                if !failed.is_empty() {
                    self.fail(g.window, t::library_couldnt_take_out(failed.len() as u64, &out.place), whys(&failed));
                }
            }
            (Todo::PutBack(_), Outcome::PutBack { moved, unlinked, failed }) => {
                self.folders_moved(moved);
                self.unlinked(g.window, &unlinked);
                if !failed.is_empty() {
                    self.fail(g.window, t::library_couldnt_put_back().to_string(), failed.iter().map(why).collect::<Vec<_>>().join("\n"));
                }
            }
            (Todo::Clear(..), Outcome::Cleared(failed)) if !failed.is_empty() => {
                self.fail(g.window, t::library_couldnt_remove_links(failed.len() as u64), links::unlinked_why(&failed));
            }
            (Todo::Key(k), Outcome::Keyed(r)) => self.keyed(g.window, k, r),
            (Todo::Name(n), Outcome::Named(r)) => self.named(g.window, n, r),
            (Todo::Tags(r), Outcome::Tagged(changed, read)) => self.tagged(g.window, r, changed, read),
            (Todo::Relate(r), Outcome::Related(changed)) => self.related(g.window, r, changed),
            (Todo::Restyle(r), Outcome::Restyled(done)) => self.restyled(g.window, r, done),
            (Todo::Merge(m), Outcome::Merged(r)) => self.merged(g.window, m, r),
            (Todo::Unmerge(one), Outcome::Unmerged(r)) => self.unmerged(g.window, one, r),
            _ => {}
        }
        // The next one's turn: not before it was told where things are now.
        let next = self.moves.borrow_mut().waiting.pop_front();
        if let Some((window, todo)) = next {
            self.moves.borrow_mut().start(window, todo);
        }
        for root in g.todo.roots() {
            self.rescan(root);
        }
        self.redraw();
        true
    }

    fn keyed(&self, to: Id, k: &NewKey, r: Result<rename::Renamed, Error>) {
        let done = r.map(|rename::Renamed { what: p, unlinked, kept }| {
            remember::keep(self, kept);
            self.own([p.from.clone(), p.to.clone()]);
            let name = |key: &String| (k.root.clone(), What::Item(key.clone()));
            self.moved(Moved { folders: vec![Move { from: p.from.clone(), to: p.to.clone() }], files: p.moves, names: vec![Move { from: name(&k.old), to: name(&k.new) }], ..Moved::default() });
            self.reload(&k.root, &[p.from, p.to.clone()]);
            // Links to it follow; those that couldn't are said.
            self.unlinked(to, &unlinked);
            p.to
        });
        self.tell(to, News::Keyed(k.clone(), done));
    }

    fn named(&self, to: Id, n: &NewName, r: Result<collection::Renamed, Error>) {
        let done = r.map(|done| {
            if let Some(old) = &n.old {
                // The watcher isn't told its folder is ours: it would take what the command line
                // does beside it in the next seconds, a link made there, for ours too.
                let name = |c: Collection| (n.root.clone(), What::Collection(c));
                self.moved(Moved { folders: done.folders, names: vec![Move { from: name(old.clone()), to: name(n.path()) }], ..Moved::default() });
            }
            self.unlinked(to, &done.unlinked);
        });
        self.tell(to, News::Named(n.clone(), done));
    }

    /// Items' tags are others: read again already, said with Undo, and a tag's new name followed.
    fn tagged(&self, to: Id, r: &Retag, Changed { done, failed }: Changed, read: Vec<ReadItem>) {
        let n = done.len() as u64;
        let renamed = match &r.how {
            How::Renamed { old, new, .. } => Some((old, new)),
            How::Back(Some((old, new))) => Some((old, new)),
            _ => None,
        };
        if n > 0 {
            if let Some((old, new)) = renamed {
                self.moved(Moved { tags: vec![(r.root.clone(), Move { from: old.clone(), to: new.clone() })], ..Moved::default() });
            }
            self.apply(&r.root, read);
        }
        let (words, back, outside) = match &r.how {
            How::Added(tag) => (t::library_tagged(n, tag), None, 0),
            How::Removed(tag) => (t::library_untagged(n, tag), None, 0),
            How::RemovedAll { tag, outside } => (t::library_untagged(n, tag), None, *outside),
            How::Renamed { old, new, fresh, outside } => (t::library_tag_renamed(n, old, new), fresh.then(|| (new.clone(), old.clone())), *outside),
            How::Back(_) => (String::new(), None, 0),
        };
        let left = (outside > 0).then(|| t::library_tag_elsewhere(outside as u64));
        if n > 0 && !matches!(r.how, How::Back(_)) {
            let words = notice::sentences(&[words].into_iter().chain(left).collect::<Vec<_>>());
            let items = done.into_iter().map(|(dir, c)| (dir, c.back())).collect();
            let back = Todo::Tags(Retag { root: r.root.clone(), items, how: How::Back(back) });
            self.undo.borrow_mut().push(to, Done::Back(Box::new(back)), words);
        } else if let Some(left) = left {
            self.tell(to, News::Notice(left, None));
        }
        if !failed.is_empty() {
            let failed: Vec<(String, Error)> = failed.into_iter().map(|(dir, e)| (crate::library::name_of(&dir), e)).collect();
            self.fail(to, t::library_couldnt_tag(failed.len() as u64), whys(&failed));
        }
    }

    /// Items are related, or no longer: said with Undo.
    fn related(&self, to: Id, r: &Relate, changed: Result<related::Change, Error>) {
        let change = match changed {
            Ok(c) if c.is_empty() => return,
            Ok(c) => c,
            Err(e) => return self.fail(to, t::library_couldnt_relate().to_string(), why(&e)),
        };
        let words = match &r.how {
            Between::Joined(keys) => t::library_related_now(keys.len() as u64),
            Between::Parted(_) => t::library_unrelated_now(change.keys().len() as u64),
            // What said they were there goes.
            Between::Forgot | Between::Back(_) => return,
        };
        let left = (r.outside > 0).then(|| t::library_tag_elsewhere(r.outside as u64));
        let words = notice::sentences(&[words].into_iter().chain(left).collect::<Vec<_>>());
        let back = Todo::Relate(Relate { root: r.root.clone(), how: Between::Back(change.back()), outside: 0 });
        self.undo.borrow_mut().push(to, Done::Back(Box::new(back)), words);
    }

    /// The project's style is another: known at once, for the watcher takes a moment, and said with Undo.
    fn restyled(&self, to: Id, r: &Restyle, done: Result<Restyled, String>) {
        match done {
            Ok(Restyled { now, done }) => {
                self.cite_as(&r.root, now);
                if let Some((words, change)) = done {
                    let back = Todo::Restyle(Restyle { root: r.root.clone(), how: Styled::Back(change) });
                    self.undo.borrow_mut().push(to, Done::Back(Box::new(back)), words);
                }
            }
            Err(why) => self.fail(to, t::library_couldnt_restyle().to_string(), why),
        }
    }

    pub(super) fn fail(&self, to: Id, title: String, details: String) {
        tracing::warn!("{title}: {details}");
        self.tell(to, News::Failed(Failed { title, details: Some(details), shown: false }));
    }

    /// Links left leading nowhere after a move: which, and why.
    pub(in crate::library) fn unlinked(&self, to: Id, bad: &[Unlinked]) {
        if !bad.is_empty() {
            self.fail(to, t::library_couldnt_relink(bad.len() as u64), links::unlinked_why(bad));
        }
    }

    /// Item folders that moved within their project: the app's own doing for the
    /// watcher, and what remembers them follows them.
    pub(in crate::library) fn folders_moved(&self, folders: Vec<Move>) {
        self.own(folders.iter().flat_map(|m| [m.from.clone(), m.to.clone()]));
        self.moved(Moved { folders, ..Moved::default() });
    }

    /// The name of a place items went: the collection's, or the project's for its top.
    pub(in crate::library) fn place(&self, root: &Path, collection: &[String]) -> String {
        collection.last().cloned().unwrap_or_else(|| self.name_of(root))
    }

    fn carried(&self, to: Id, c: &Carry, r: Result<Report, Error>) {
        if c.paste && c.mode == Mode::Move {
            self.clip.borrow_mut().pasted(&c.from, &c.what);
        }
        let couldnt = |n: u64| match c.mode {
            Mode::Link => t::library_couldnt_link(n),
            Mode::Move if !c.paste => t::library_couldnt_move(n),
            _ => t::library_couldnt_paste(n),
        };
        let mut report = match r {
            Ok(r) => r,
            Err(e) => {
                let title = match e.kind {
                    ErrorKind::IntoItself => t::library_paste_into_itself().to_string(),
                    _ if c.paste && c.mode != Mode::Link => t::library_couldnt_paste_here().to_string(),
                    _ => couldnt(c.what.len() as u64),
                };
                return self.fail(to, title, why(&e));
            }
        };
        remember::keep(self, std::mem::take(&mut report.kept));
        let done: Vec<&ItemResult> = report.items.iter().filter(|r| matches!(r.status, Status::Done)).collect();
        let (went, copied): (Vec<_>, Vec<_>) = report.landed(c.mode).partition(|l| l.moved);
        self.own(went.iter().flat_map(|l| [l.item.from.clone(), l.item.to.clone()]).chain(copied.iter().map(|l| l.item.to.clone())));
        let name = |root: &Path, key: &String| (root.to_path_buf(), What::Item(key.clone()));
        let mut w = Moved { folders: went.iter().map(|l| Move { from: l.item.from.clone(), to: l.item.to.clone() }).collect(), ..Moved::default() };
        if c.from != c.to {
            w.names = went.iter().map(|l| Move { from: name(&c.from, &l.item.key), to: name(&c.to, &l.item.new_key) }).collect();
        }
        if let ([What::Collection(parts)], Mode::Move) = (c.what.as_slice(), c.mode) {
            let folders: Vec<_> = report.named.iter().filter(|c| matches!(c.status, Status::Done)).map(|c| Move { from: c.from.clone(), to: c.to.clone() }).collect();
            // One that something stayed in is still there.
            if let Some(name) = folders.first().and_then(|m| m.to.file_name()).filter(|_| report.left.is_empty()) {
                let into = report.into.iter().cloned().chain([name.to_string_lossy().into_owned()]).collect();
                w.names.push(Move { from: (c.from.clone(), What::Collection(parts.clone())), to: (c.to.clone(), What::Collection(into)) });
            }
            if report.same_project {
                w.folders.extend(folders);
            }
        }
        self.moved(w);

        let (here, there, place) = (self.name_of(&c.from), self.name_of(&c.to), self.place(&c.to, &c.collection));
        let mut words = Vec::new();
        match (done.len() as u64, c.mode) {
            (0, Mode::Link) if report.items.iter().any(|r| matches!(r.status, Status::Unchanged)) => words.push(t::library_linked_already(&place)),
            (0, _) => {}
            (n, Mode::Move) => words.push(t::library_pasted_moved(n, &place)),
            (n, Mode::Copy) => words.push(t::library_pasted_copied(n, &place)),
            (n, Mode::Link) => words.push(t::library_linked(n, &place)),
        }
        if let Some(key) = report.items.iter().find_map(|r| if let Status::Duplicate { key, .. } = &r.status { Some(key) } else { None }) {
            words.push(t::library_already_in(&there, key));
        }
        // By spec 7.2 the same paper is the same PDF or identifier; a title, authors and year alike
        // are said, not refused (as `lib add` does).
        let mut compare = None;
        let mut alike = done.iter().filter_map(|r| Some((r, r.possible_duplicates.first()?)));
        if let Some((r, first)) = alike.next() {
            words.push(t::library_may_be_same(&r.new_key, first));
            // Of several, which would it be?
            compare = alike.next().is_none().then(|| notice::Action::Compare(c.to.clone(), [r.new_key.clone(), first.clone()]));
        }
        // Links that lead into another project (spec 3.1): that one alone isn't all of it.
        if !report.same_project && done.iter().any(|r| r.outside) {
            words.push(t::library_shared_alone(&there, &here));
        }
        if !report.now_outside.is_empty() {
            words.push(t::library_links_follow(&here));
            words.push(t::library_shared_alone(&here, &there));
        }
        if !words.is_empty() {
            self.tell(to, News::Notice(notice::sentences(&words), compare));
        }
        self.unlinked(to, &report.bad_links);
        let files = report.bad_files.iter().map(|(f, e)| (f.file_name().unwrap_or_default().display().to_string(), e.clone()));
        let failed: Vec<(String, Error)> = report.items.iter().filter_map(|r| if let Status::Failed(e) = &r.status { Some((r.key.clone(), e.clone())) } else { None }).chain(files).collect();
        if !failed.is_empty() {
            self.fail(to, couldnt(failed.len() as u64), whys(&failed));
        }
    }
}
