//! What changes where items are, one at a time on a thread (`lanti_library::transfer` and
//! `link` do the work): a paste (`clip`), rows dragged onto a collection (`row_drag`), a link
//! added, items taken out of a collection and put back (`links`), broken links removed. One
//! asked for while another runs waits for it. What came of it is said in the window that asked,
//! tabs follow the items that moved, and the projects are read again: links tie an item to
//! folders all over the project, which no single folder read again shows.
//!
//! The first time a copy or a link is made (and each time, until told not to) a dialog says what
//! it is, before anything is done (`links::explain`).

use super::back::{Back, News};
use super::notice::Action;
use super::{Failed, links, why::why};
use crate::app::App;
use crate::windows::Id;
use lanti_library::link::{self, Taken, Unlinked};
use lanti_library::scan::Library;
use lanti_library::transfer::{self, ItemResult, Mode, Options, Report, Status, What};
use lanti_library::{Error, Project};
use reader_i18n::t;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// Items or collections moved, copied or linked into a collection.
#[derive(Clone)]
pub struct Carry {
    pub mode: Mode,
    /// The project they are in, and the one they go to.
    pub from: PathBuf,
    pub to: PathBuf,
    pub what: Vec<What>,
    /// The collection they are taken from, as the sidebar had it: what is there by a link has
    /// the link moved (`transfer::Options::from`).
    pub out_of: Option<Vec<String>>,
    /// Where they go; empty: the top.
    pub collection: Vec<String>,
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
    Of(Vec<String>, Vec<String>),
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
}

/// How it went.
enum Outcome {
    Carried(Result<Report, Error>),
    Took { took: Vec<(PathBuf, Taken)>, unlinked: Vec<Unlinked>, failed: Vec<(String, Error)> },
    PutBack { moved: Vec<(PathBuf, PathBuf)>, unlinked: Vec<Unlinked>, failed: Vec<Error> },
    Cleared(Vec<Unlinked>),
}

struct Going {
    window: Id,
    todo: Todo,
    rx: Receiver<Outcome>,
}

#[derive(Default)]
pub struct Moves {
    going: Option<Going>,
    waiting: VecDeque<(Id, Todo)>,
}

impl Todo {
    fn is_paste(&self) -> bool {
        matches!(self, Todo::Carry(c) if c.paste)
    }

    fn roots(&self) -> Vec<&PathBuf> {
        match self {
            Todo::Carry(c) if c.from != c.to => vec![&c.to, &c.from],
            Todo::Carry(c) => vec![&c.to],
            Todo::TakeOut(t) => vec![&t.root],
            Todo::PutBack(p) => vec![&p.root],
            Todo::Clear(root, _) => vec![root],
        }
    }
}

impl Moves {
    /// One is under way or waiting (a headless `--settle` waits for it).
    pub fn busy(&self) -> bool {
        self.going.is_some() || !self.waiting.is_empty()
    }

    /// What was cut is being pasted: pasting it once more does nothing.
    pub fn pasting_cut(&self) -> bool {
        let cut = |t: &Todo| matches!(t, Todo::Carry(c) if c.paste && c.mode == Mode::Move);
        self.going.as_ref().is_some_and(|g| cut(&g.todo)) || self.waiting.iter().any(|(_, t)| cut(t))
    }

    /// Window `from` closed: what it asked for is said in `to`.
    pub(super) fn hand_over(&mut self, from: Id, to: Id) {
        let theirs = self.going.iter_mut().map(|g| &mut g.window).chain(self.waiting.iter_mut().map(|(w, _)| w));
        for w in theirs.filter(|w| **w == from) {
            *w = to;
        }
    }
}

/// Do `todo`, explained first when it copies or links and the person hasn't said not to.
pub(super) fn run(s: &mut App, todo: Todo) {
    if s.library.explaining.is_some() {
        return;
    }
    match todo {
        Todo::Carry(c) if links::explains(c.mode) => s.library.explaining = Some(links::Explaining::new(c)),
        t => start(s, t),
    }
}

/// Do `todo` now, or once what is under way has landed.
pub(super) fn start(s: &App, todo: Todo) {
    let mut m = s.library.back.moves.borrow_mut();
    if m.going.is_some() {
        // A Paste held down is one paste more, not thirty.
        if !(todo.is_paste() && m.waiting.iter().any(|(_, t)| t.is_paste())) {
            m.waiting.push_back((s.library.me, todo));
        }
        return;
    }
    let (send, rx) = channel();
    let (failed, work) = (send.clone(), todo.clone());
    let spawned = crate::background::spawn("library-move", move || {
        if send.send(work.run()).is_ok() {
            super::wake();
        }
    });
    // No thread: said as it failing, never one that waits.
    if let Err(e) = spawned {
        drop(failed.send(todo.refused(&Error::new("io", e.to_string()))));
    }
    m.going = Some(Going { window: s.library.me, todo, rx });
}

fn read(root: &Path) -> Result<Library, Error> {
    Ok(lanti_library::scan::scan(&Project::open(root, crate::brand::PROJECT_FILE)?))
}

impl Todo {
    /// On the thread. The projects are read again: the window's may be older than the disk.
    fn run(self) -> Outcome {
        match &self {
            Todo::Carry(c) => Outcome::Carried((|| {
                let src = read(&c.from)?;
                let mut dst = if c.from == c.to { None } else { Some(read(&c.to)?) };
                transfer::transfer(&src, dst.as_mut(), &c.what, c.mode, &Options { collection: c.collection.clone(), from: c.out_of.clone(), dry_run: false })
            })()),
            Todo::TakeOut(TakeOut { root, what: Out::Of(keys, collection), .. }) => {
                let lib = match read(root) {
                    Ok(lib) => lib,
                    Err(e) => return self.refused(&e),
                };
                let (mut took, mut unlinked, mut failed) = (Vec::new(), Vec::new(), Vec::new());
                for k in keys {
                    match link::take_out(&lib, k, collection, false) {
                        Ok((t, bad)) => {
                            let item = lib.get(k).map_or_default(|i| i.dir.clone());
                            took.push((item, t));
                            unlinked.extend(bad);
                        }
                        Err(e) => failed.push((k.clone(), e)),
                    }
                }
                Outcome::Took { took, unlinked, failed }
            }
            Todo::TakeOut(TakeOut { what: Out::Links(links), .. }) => {
                let (mut took, mut failed) = (Vec::new(), Vec::new());
                for (key, item, dir) in links {
                    match link::remove(dir) {
                        Ok(()) => took.push((item.clone(), Taken::Link(dir.clone()))),
                        Err(e) => failed.push((key.clone(), e)),
                    }
                }
                Outcome::Took { took, unlinked: Vec::new(), failed }
            }
            Todo::PutBack(p) => {
                let lib = match read(&p.root) {
                    Ok(lib) => lib,
                    Err(e) => return self.refused(&e),
                };
                let (mut moved, mut unlinked, mut failed) = (Vec::new(), Vec::new(), Vec::new());
                for (item, t) in &p.took {
                    match link::put_back(&lib, item, t) {
                        Ok(bad) => {
                            moved.extend(moved_by(t).map(|(from, to)| (to, from)));
                            unlinked.extend(bad);
                        }
                        Err(e) => failed.push(e),
                    }
                }
                Outcome::PutBack { moved, unlinked, failed }
            }
            Todo::Clear(_, links) => Outcome::Cleared(links.iter().filter_map(|l| link::remove(l).err().map(|e| (l.clone(), e))).collect()),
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
        }
    }
}

/// The item folder a take-out moved (from, to).
fn moved_by(t: &Taken) -> Option<(PathBuf, PathBuf)> {
    match t {
        Taken::Link(_) => None,
        Taken::ToLink { from, to, .. } | Taken::ToTop { from, to } => Some((from.clone(), to.clone())),
    }
}

/// A list of what failed and why, for an error pill's Details.
fn whys(failed: &[(String, Error)]) -> String {
    failed.iter().map(|(k, e)| format!("{k}: {}", why(e))).collect::<Vec<_>>().join("\n")
}

impl Back {
    /// One that landed: said in its window, the projects read again, the next one started.
    pub(super) fn pump_moves(&self) {
        self.land(Duration::ZERO);
    }

    /// Quitting: one under way is waited for, 2 s at most (a trash is too). Ended between moving
    /// an item and putting its links right, it would leave them leading nowhere.
    pub(super) fn quit_moves(&self) {
        self.land(Duration::from_secs(2));
    }

    fn land(&self, wait: Duration) {
        let (g, outcome, next) = {
            let mut m = self.moves.borrow_mut();
            let Some(Ok(o)) = m.going.as_ref().map(|g| g.rx.recv_timeout(wait)) else { return };
            let Some(g) = m.going.take() else { return };
            (g, o, m.waiting.pop_front())
        };
        match (&g.todo, outcome) {
            (Todo::Carry(c), Outcome::Carried(r)) => self.carried(g.window, c, r),
            (Todo::TakeOut(out), Outcome::Took { took, unlinked, failed }) => {
                self.moved(took.iter().filter_map(|(_, t)| moved_by(t)).collect());
                self.unlinked(g.window, &unlinked);
                if !took.is_empty() {
                    let words = t::library_taken_out(took.len() as u64, &out.place);
                    self.tell(g.window, News::Notice(words, Some(Action::PutBack(Box::new(PutBack { root: out.root.clone(), took })))));
                }
                if !failed.is_empty() {
                    self.fail(g.window, t::library_couldnt_take_out(failed.len() as u64, &out.place), whys(&failed));
                }
            }
            (Todo::PutBack(_), Outcome::PutBack { moved, unlinked, failed }) => {
                self.moved(moved);
                self.unlinked(g.window, &unlinked);
                if !failed.is_empty() {
                    self.fail(g.window, t::library_couldnt_put_back().to_string(), failed.iter().map(why).collect::<Vec<_>>().join("\n"));
                }
            }
            (Todo::Clear(..), Outcome::Cleared(failed)) if !failed.is_empty() => {
                self.fail(g.window, t::library_couldnt_remove_links(failed.len() as u64), links::unlinked_why(&failed));
            }
            _ => {}
        }
        for root in g.todo.roots() {
            self.rescan(root);
        }
        if let Some((w, todo)) = next {
            self.tell(w, News::Go(Box::new(todo)));
        }
        self.redraw();
    }

    fn fail(&self, to: Id, title: String, details: String) {
        tracing::warn!("{title}: {details}");
        self.tell(to, News::Failed(Failed { title, details: Some(details), shown: false }));
    }

    /// Links left leading nowhere after a move: which, and why.
    pub(super) fn unlinked(&self, to: Id, bad: &[Unlinked]) {
        if !bad.is_empty() {
            self.fail(to, t::library_couldnt_relink(bad.len() as u64), links::unlinked_why(bad));
        }
    }

    /// Item folders that moved (from, to): the app's own doing for the watcher, and tabs on their
    /// files follow them, into another project too (where the scan's hash lookup can't see).
    pub(super) fn moved(&self, moves: Vec<(PathBuf, PathBuf)>) {
        if moves.is_empty() {
            return;
        }
        self.own(moves.iter().flat_map(|(from, to)| [from.clone(), to.clone()]));
        self.tell_others(None, || News::Moved(moves.clone()));
    }

    /// The name of a place items went: the collection's, or the project's for its top.
    pub(super) fn place(&self, root: &Path, collection: &[String]) -> String {
        collection.last().cloned().unwrap_or_else(|| self.name_of(root))
    }

    fn carried(&self, to: Id, c: &Carry, r: Result<Report, Error>) {
        if c.paste && c.mode == Mode::Move {
            self.clip.borrow_mut().pasted();
        }
        let couldnt = |n: u64| match c.mode {
            Mode::Link => t::library_couldnt_link(n),
            Mode::Move if !c.paste => t::library_couldnt_move(n),
            _ => t::library_couldnt_paste(n),
        };
        let report = match r {
            Ok(r) => r,
            Err(e) => {
                let title = match e.code {
                    "into_itself" => t::library_paste_into_itself().to_string(),
                    _ if c.paste && c.mode != Mode::Link => t::library_couldnt_paste_here().to_string(),
                    _ => couldnt(c.what.len() as u64),
                };
                return self.fail(to, title, why(&e));
            }
        };
        let done: Vec<&ItemResult> = report.items.iter().filter(|r| matches!(r.status, Status::Done)).collect();
        // The items themselves, not the links to them that were made or moved.
        let themselves = done.iter().copied().filter(|r| !r.link && c.mode != Mode::Link);
        // A collection moved to another project takes copies of what it only links to.
        let (went, copied): (Vec<&ItemResult>, Vec<&ItemResult>) = themselves.partition(|r| c.mode == Mode::Move && !r.from.exists());
        for (r, moved) in went.iter().map(|r| (*r, true)).chain(copied.iter().map(|r| (*r, false))) {
            if !(moved && report.same_project) {
                super::remember::carried(self, &c.from, &r.key, &c.to, &r.new_key, moved);
            }
        }
        self.moved(went.iter().map(|r| (r.from.clone(), r.to.clone())).collect());
        self.own(copied.iter().map(|r| r.to.clone()));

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
        if let Some((r, first)) = done.iter().find_map(|r| Some((r, r.possible_duplicates.first()?))) {
            words.push(t::library_may_be_same(&r.new_key, first));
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
            self.tell(to, News::Notice(words.join(" "), None));
        }
        self.unlinked(to, &report.bad_links);
        let failed: Vec<(String, Error)> = report.items.iter().filter_map(|r| if let Status::Failed(e) = &r.status { Some((r.key.clone(), e.clone())) } else { None }).collect();
        if !failed.is_empty() {
            self.fail(to, couldnt(failed.len() as u64), whys(&failed));
        }
    }
}
