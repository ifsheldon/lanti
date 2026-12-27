//! What can be undone in the library, for a moment: a Delete (`trash`), and what `moves` did that
//! has a way back: items taken out of a collection, tags changed, items merged (`merges`). One list
//! of all, the latest last, so that Ctrl/Cmd+Z takes back what was done last. Each has its own time, which nothing after it cuts short, and its pill
//! says what was done, with Undo and the time left; the latest Delete shows, and the latest of the rest.
//!
//! The list is the back end's ([`Undos`], in `backend::Backend`), for a Delete is out of view in every
//! window; the pill and its Undo are the window's it was done in. When a Delete's time is up it
//! is carried out (`Backend::pump_trash`), and what a merge set aside goes to the trash. The rest
//! was done at once: only its Undo goes.

use crate::library::notice;
use super::merges::One;
use super::moved::Moved;
use super::moves::{self, Todo};
use super::trash::{self, Batch};
use crate::app::App;
use crate::chrome::Countdown;
use crate::windows::Id;
use reader_i18n::t;
use rune::time::Instant;
use rune::{El, Tx};
use rune_kit::Kit;
use std::time::Duration;

pub enum Done {
    Delete(Box<Batch>),
    /// Done already; this takes it back.
    Back(Box<Todo>),
    /// Done already, but for the originals' going to the trash.
    Merge(Box<One>),
}

pub struct Entry {
    id: u64,
    /// The window it was done in: its Undo is there.
    pub window: Id,
    pub done: Done,
    words: String,
    countdown: Countdown,
}

impl Entry {
    fn is_delete(&self) -> bool {
        matches!(self.done, Done::Delete(_))
    }
}

#[derive(Default)]
pub struct Undos {
    entries: Vec<Entry>,
    /// How many there have been, for their ids.
    count: u64,
}

impl Undos {
    pub fn push(&mut self, window: Id, done: Done, words: String) {
        self.count += 1;
        self.entries.push(Entry { id: self.count, window, done, words, countdown: Countdown::new(notice::SHOWN, Instant::now()) });
    }

    fn of(&self, me: Id) -> impl DoubleEndedIterator<Item = &Entry> {
        self.entries.iter().filter(move |e| e.window == me)
    }

    /// The ones window `me` has a pill for: the latest of each kind.
    fn shown(&self, me: Id) -> Vec<&Entry> {
        self.of(me).filter(|e| !self.of(me).any(|o| o.id > e.id && o.is_delete() == e.is_delete())).collect()
    }

    fn remove(&mut self, id: u64) -> Option<Entry> {
        let at = self.entries.iter().position(|e| e.id == id)?;
        Some(self.entries.remove(at))
    }

    /// The Deletes waiting for their time.
    pub fn deletes(&self) -> impl Iterator<Item = &Batch> {
        self.entries.iter().filter_map(|e| if let Done::Delete(b) = &e.done { Some(b.as_ref()) } else { None })
    }

    /// `keep` of each Delete and its words: one it says no to is over.
    pub fn retain_deletes(&mut self, mut keep: impl FnMut(&mut Batch, &mut String) -> bool) {
        self.entries.retain_mut(|e| if let Done::Delete(b) = &mut e.done { keep(b, &mut e.words) } else { true });
    }

    /// A merge waits for its time.
    pub fn merges(&self) -> bool {
        self.entries.iter().any(|e| matches!(e.done, Done::Merge(_)))
    }

    /// Those whose time is up, taken out of the list, but for what has to wait to go to the trash
    /// (`hold`).
    pub fn over(&mut self, hold: bool) -> Vec<Entry> {
        let now = Instant::now();
        self.entries.extract_if(.., |e| !(hold && !matches!(e.done, Done::Back(_))) && e.countdown.until.is_some_and(|until| until <= now)).collect()
    }

    /// How long until the next one's time is up. One the pointer holds has none.
    pub fn next(&self) -> Option<Duration> {
        let now = Instant::now();
        self.entries.iter().filter_map(|e| e.countdown.until?.checked_duration_since(now)).filter(|d| !d.is_zero()).min()
    }

    /// The time is up for those of window `of`, or of every one.
    pub fn hurry(&mut self, of: Option<Id>) {
        let now = Instant::now();
        for e in self.entries.iter_mut().filter(|e| of.is_none_or(|w| w == e.window)) {
            e.countdown.until = Some(now);
        }
    }

    /// Window `from` closed: what was done there can be undone in `to`, a held one's time running on.
    pub fn hand_over(&mut self, from: Id, to: Id) {
        let now = Instant::now();
        for e in self.entries.iter_mut().filter(|e| e.window == from) {
            e.window = to;
            e.countdown.until.get_or_insert(now + notice::SHOWN);
        }
    }

    pub fn follow(&mut self, moved: &Moved) {
        // What was done before a merge is taken back after it is, on the originals: that they are
        // the one now is nothing to it.
        let mut before: Option<Moved> = None;
        for e in self.entries.iter_mut().rev() {
            let moved = before.as_ref().unwrap_or(moved);
            match &mut e.done {
                Done::Delete(b) => b.follow(moved),
                Done::Back(todo) => todo.follow(moved),
                Done::Merge(one) => {
                    one.merged.follow(&moved.folders);
                    before = Some(moved.without(&one.merged));
                    // In another project it stays what it is.
                    if !one.merged.dir.starts_with(one.merged.root()) {
                        e.countdown.until = Some(Instant::now());
                    }
                }
            }
        }
    }
}

/// Ctrl/Cmd+Z in the library has something to take back.
pub fn can(s: &App) -> bool {
    s.library.backend.undo.borrow().of(s.library.me).next().is_some()
}

/// Ctrl/Cmd+Z in the library: what was done last.
pub fn latest(s: &mut App) {
    let id = s.library.backend.undo.borrow().of(s.library.me).next_back().map(|e| e.id);
    if let Some(id) = id {
        take_back(s, id);
    }
}

fn take_back(s: &mut App, id: u64) {
    // A merge's one, deleted since, comes back with the originals in its place; on its way to the
    // trash, it gets there first.
    let one = s.library.backend.undo.borrow().entries.iter().find(|e| e.id == id).and_then(|e| if let Done::Merge(one) = &e.done { Some(one.merged.dir.clone()) } else { None });
    if one.is_some_and(|dir| trash::take_back(s, &dir) == trash::Was::Going) {
        return;
    }
    let Some(e) = s.library.backend.undo.borrow_mut().remove(id) else { return };
    match e.done {
        Done::Delete(b) => trash::undo(s, &b),
        Done::Back(todo) => moves::run(s, *todo),
        Done::Merge(one) => moves::start(s, Todo::Unmerge(one)),
    }
}

/// Once a frame: one the pointer held, whose pill shows another now, runs on.
pub fn poll(s: &App, tx: &mut Tx) {
    let mut undos = s.library.backend.undo.borrow_mut();
    let shown: Vec<u64> = undos.shown(s.library.me).iter().map(|e| e.id).collect();
    for e in undos.entries.iter_mut().filter(|e| e.window == s.library.me && !shown.contains(&e.id)) {
        e.countdown.hover(false, tx);
    }
}

/// The pills: what was done, Undo, the time left.
pub fn pills(s: &App, k: &Kit) -> Vec<El> {
    let pill = |e: &Entry| {
        let id = e.id;
        let hover = move |s: &mut App, over: bool, tx: &mut Tx| {
            if let Some(e) = s.library.backend.undo.borrow_mut().entries.iter_mut().find(|e| e.id == id) {
                e.countdown.hover(over, tx);
            }
        };
        let key = if e.is_delete() { "library-undo" } else { "library-put-back" };
        notice::hint(key, &e.words, Some((t::undo(), move |s: &mut App, _: &mut Tx| take_back(s, id))), &e.countdown, hover, k)
    };
    s.library.backend.undo.borrow().shown(s.library.me).into_iter().map(pill).collect()
}
