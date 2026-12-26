//! One document edited in several views, each with an undo of its own: taking back a view's last
//! operation from among the others' later ones, and putting it back.
//!
//! An operation comes out of the middle by applying the rest again without it. Later operations name objects by number (`Ref::NEW`), so the
//! one taken out leaves an operation in its place that uses up the numbers it used
//! (`Op::Reserve`): every later one keeps its number, and the one taken out goes back where it
//! was. When a later operation rests on it (it writes on the page this one added, or changes the
//! mark this one made), nothing is taken out and the answer is `Step::Leaned`: applied to another
//! state, it could land on another page or paragraph.
//!
//! With one view and nothing taken out this way, undo is `EditDoc::undo` as ever.

use super::super::obj::Ref;
use super::{Before, EditDoc, State};
use crate::edit::ops::Op;
use reader_core::Result;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

/// Whose each operation is, and those taken out.
#[derive(Clone, Default)]
pub(crate) struct Apart {
    /// The view editing now, and whether it's the document's only one (then every step is its).
    who: u64,
    alone: bool,
    /// For each history entry: whose it is, and the mark it was given when it was first applied
    /// (an entry's mark changes with what's under it).
    owners: Vec<(u64, u64)>,
    /// Operations taken out, by their place in the history, each with the entries it rested on.
    out: BTreeMap<usize, (Op, Vec<usize>)>,
    /// The mark of an entry over the state named by the first: the same operation over the same
    /// state has the same name, so undoing back to the saved state is being saved.
    names: HashMap<(u64, u64), u64>,
}

/// What undoing or redoing did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Done,
    /// This view has nothing to take back, or to put back.
    Nothing,
    /// A later operation of another view rests on it.
    Leaned,
}

/// What an operation changes, as far as another one may rest on it.
#[derive(Default)]
struct Reach {
    /// Pages come, go or move, or the whole document changes: later operations count its pages.
    all: bool,
    /// What it draws or writes on these pages: later operations count what's on them.
    pages: HashSet<Ref>,
    /// Annotations and form fields it changes.
    objects: HashSet<Ref>,
    /// A part of the document there is one of.
    part: Option<&'static str>,
}

impl Reach {
    fn of(d: &EditDoc, op: &Op) -> Reach {
        let mut r = Reach::default();
        r.add(d, op);
        r
    }

    fn add(&mut self, d: &EditDoc, op: &Op) {
        let mut on = |pages: &mut dyn Iterator<Item = usize>| self.pages.extend(pages.filter_map(|p| d.page(p).ok()));
        match op {
            Op::Reserve { .. } | Op::AddMarkup { .. } | Op::AddLink { .. } | Op::AddStamp { .. } | Op::AddSignature { .. } | Op::AddSound { .. } | Op::AddScreenMedia { .. } => {}
            Op::EditMarkup { annot, .. } | Op::SetAnnotMeta { annot, .. } | Op::EditLink { annot, .. } | Op::RepeatStamp { annot, .. } | Op::TurnStamp { annot, .. } | Op::StampOpacity { annot, .. } | Op::SetAnnotRect { annot, .. } => {
                self.objects.insert(*annot);
            }
            Op::DeleteAnnots { items } | Op::DeleteLinks { items } => self.objects.extend(items.iter().map(|i| i.1)),
            Op::SetFields { values } => self.objects.extend(values.iter().map(|v| v.0)),
            Op::UpdateForm { changes, .. } => self.objects.extend(changes.iter().map(|c| c.field)),
            Op::Draw { page, .. }
            | Op::AddText { page, .. }
            | Op::AddImage { page, .. }
            | Op::MoveImage { page, .. }
            | Op::RemoveImage { page, .. }
            | Op::MovePageImage { page, .. }
            | Op::ReplacePageImage { page, .. }
            | Op::RemovePageImage { page, .. }
            | Op::PlacePdfPage { page, .. }
            | Op::PlaceSvg { page, .. }
            | Op::AddTextLayer { page, .. }
            | Op::EditText { page, .. }
            | Op::EditBlock { page, .. }
            | Op::CloseUp { page, .. }
            | Op::MoveText { page, .. }
            | Op::DeleteText { page, .. }
            | Op::ReflowText { page, .. }
            | Op::EditCell { page, .. }
            | Op::EditTable { page, .. } => on(&mut std::iter::once(*page)),
            Op::Stamp { items, .. } => on(&mut items.iter().map(|i| i.0)),
            Op::Crop { boxes } => on(&mut boxes.iter().map(|b| b.0)),
            Op::Rotate { pages, .. } | Op::Uncrop { pages } | Op::Resize { pages, .. } => on(&mut pages.iter().copied()),
            Op::SetMetadata { .. } => self.part = Some("info"),
            Op::SetOutline { .. } => self.part = Some("outline"),
            Op::Group(ops) => ops.iter().for_each(|op| self.add(d, op)),
            _ => self.all = true,
        }
    }

    /// Whether `later` rests on this one, which made the objects numbered `made`.
    fn under(&self, later: &Reach, made: &Range<u32>) -> bool {
        self.all
            || (later.all && !self.pages.is_empty())
            || (self.part.is_some() && self.part == later.part)
            || !self.pages.is_disjoint(&later.pages)
            || !self.objects.is_disjoint(&later.objects)
            || later.objects.iter().any(|r| r.is_new() && made.contains(&r.num))
    }
}

/// The entry's name when nothing is there: apart from the operation's own.
const OUT: u64 = 1 << 63;

impl EditDoc {
    /// View `who` edits from here on, `alone` when the document has no other view: operations
    /// applied are its, and undo and redo take its steps (alone, anyone's).
    pub fn edited_by(&mut self, who: u64, alone: bool) {
        // Edits from before anyone was named (restored from a journal) are the first view's.
        if self.apart.who == 0 {
            self.apart.who = who;
        }
        self.settle();
        if !alone && !self.redo.is_empty() {
            // What this view took back while it was the only one goes in the history as taken
            // out: another view's next edit would drop it. Nothing comes after, so nothing
            // rests on it.
            let from = self.history.len();
            while !self.redo.is_empty() {
                if self.redo().is_err() {
                    self.redo.clear();
                }
            }
            self.settle();
            let all: Vec<usize> = (from..self.history.len()).collect();
            let _ = self.swap(&all, false);
        }
        (self.apart.who, self.apart.alone) = (who, alone);
    }

    /// View `from`'s steps are `to`'s: a tab moved to another window.
    pub fn hand_steps(&mut self, from: u64, to: u64) {
        self.settle();
        self.apart.owners.iter_mut().filter(|o| o.0 == from).for_each(|o| o.0 = to);
    }

    /// Bring the owners in step with the history (which `apply`, `undo` and `redo` change): new
    /// entries are the present view's, and end what it could redo.
    fn settle(&mut self) {
        let n = self.history.len();
        let mut had = self.apart.owners.len().min(n);
        // An undo, then another edit, leaves an entry that isn't the one that was there.
        while had > 0 && {
            let (own, gone) = (self.apart.owners[had - 1].1, matches!(self.history[had - 1], Op::Reserve { .. }));
            self.apart.names.get(&(self.name_under(had - 1), if gone { own | OUT } else { own })) != Some(&self.marks[had - 1])
        } {
            had -= 1;
        }
        self.apart.owners.truncate(had);
        self.apart.out.retain(|i, _| *i < had);
        if n <= had {
            return;
        }
        self.forget_apart();
        let mut under = self.name_under(had);
        for i in had..n {
            let mark = self.marks[i];
            self.apart.owners.push((self.apart.who, mark));
            if matches!(self.history[i], Op::Reserve { .. }) {
                self.apart.names.insert((under, mark | OUT), mark);
            } else {
                self.apart.names.insert((under, mark), mark);
                under = mark;
            }
        }
    }

    /// Drop what this view could put back.
    pub(super) fn forget_apart(&mut self) {
        let Apart { who, alone, owners, out, .. } = &mut self.apart;
        out.retain(|i, _| !*alone && owners.get(*i).is_none_or(|o| o.0 != *who));
    }

    /// The name of the state entry `at` was applied over.
    fn name_under(&self, at: usize) -> u64 {
        (0..at).rev().find(|&i| !matches!(self.history[i], Op::Reserve { .. })).map_or(0, |i| self.marks[i])
    }

    /// Whether undo and redo go through here: another view is open, or operations are out.
    fn is_apart(&self) -> bool {
        !self.apart.alone && self.apart.who != 0 || !self.apart.out.is_empty() || self.history.iter().any(|o| matches!(o, Op::Reserve { .. }))
    }

    fn mine(&self, i: usize) -> bool {
        // An entry past the ones settled was just applied by this view.
        self.apart.alone || self.apart.who == 0 || self.apart.owners.get(i).is_none_or(|o| o.0 == self.apart.who)
    }

    /// The history entry this view's undo takes back next, counted from 1; 0 with none.
    pub fn last_step(&self) -> usize {
        (0..self.history.len()).rev().find(|&i| self.mine(i) && !matches!(self.history[i], Op::Reserve { .. })).map_or(0, |i| i + 1)
    }

    /// Where in the history this view's redo puts an operation back next.
    pub fn next_step(&self) -> Option<usize> {
        let out = self.apart.out.keys().copied().find(|&i| self.mine(i));
        out.or_else(|| (!self.redo.is_empty()).then_some(self.history.len()))
    }

    /// Take back (or put back) this view's next step: the operation, with those of its group
    /// (`groups`: history ranges that are one step) that are this view's too.
    pub fn step_back(&mut self, groups: &[Range<usize>]) -> Result<Step> {
        self.settle();
        let Some(at) = self.last_step().checked_sub(1) else { return Ok(Step::Nothing) };
        let group = groups.iter().find(|g| g.contains(&at)).cloned().unwrap_or(at..at + 1);
        if !self.is_apart() {
            let n = at + 1 - group.start;
            if n > 1 { self.undo_many(n) } else { self.undo() }?;
            return Ok(Step::Done);
        }
        let which: Vec<usize> = group.filter(|&i| i < self.history.len() && self.mine(i) && !matches!(self.history[i], Op::Reserve { .. })).collect();
        self.swap(&which, false)
    }

    pub fn step_forward(&mut self, groups: &[Range<usize>]) -> Result<Step> {
        self.settle();
        let Some(at) = self.next_step() else { return Ok(Step::Nothing) };
        let group = groups.iter().find(|g| g.contains(&at)).cloned().unwrap_or(at..at + 1);
        if self.apart.out.contains_key(&at) {
            let which: Vec<usize> = group.filter(|&i| self.mine(i) && self.apart.out.contains_key(&i)).collect();
            return self.swap(&which, true);
        }
        for _ in 0..group.len() {
            self.redo()?;
        }
        Ok(Step::Done)
    }

    /// Entries `which` (in order) taken out, or put `back`. The state is worked out apart, so a
    /// refusal leaves the document as it was.
    fn swap(&mut self, which: &[usize], back: bool) -> Result<Step> {
        let Some(&first) = which.first() else { return Ok(Step::Nothing) };
        let nothing = |op: &Op| matches!(op, Op::Reserve { .. });
        // As it is now: what each entry reaches, and the numbers its objects got.
        let mut now = self.beside(self.opened_state(), self.sources.clone());
        let mut steps: Vec<(Reach, Range<u32>)> = Vec::with_capacity(self.history.len());
        // How each entry is taken back in the history as it will be.
        let mut backs = Vec::with_capacity(self.history.len());
        let mut then = None;
        for (i, op) in self.history.iter().enumerate() {
            if i == first {
                then = Some(now.clone());
            }
            let (reach, from) = (Reach::of(&now, op), now.st.next);
            let saved = (i < first).then(|| now.st.clone());
            op.apply(&mut now)?;
            backs.extend(saved.map(|st| Before::of(st, &now.st)));
            steps.push((reach, from..now.st.next));
        }
        // And as it will be, from the first changed entry on.
        let Some(mut then) = then else { return Ok(Step::Nothing) };
        let mut ops = Vec::with_capacity(self.history.len() - first);
        let mut rested = Vec::with_capacity(which.len());
        for (i, op) in self.history.iter().enumerate().skip(first) {
            let made = steps[i].1.clone();
            // One that would get other numbers than it had can't be told from one that names
            // another object.
            if then.st.next != made.start {
                return Ok(Step::Leaned);
            }
            // The live entries before it that it rests on.
            let rests = |reach: &Reach, live: &dyn Fn(usize) -> bool| -> Vec<usize> { (0..i).filter(|&j| live(j) && steps[j].0.under(reach, &steps[j].1)).collect() };
            let op = if !which.contains(&i) {
                if !nothing(op) && which.iter().any(|&j| j < i && steps[j].0.under(&steps[i].0, &steps[j].1)) {
                    return Ok(Step::Leaned);
                }
                op.clone()
            } else if back {
                let Some((op, on)) = self.apart.out.get(&i) else { return Ok(Step::Nothing) };
                let reach = Reach::of(&then, op);
                // It goes back only onto what it was made on.
                if rests(&reach, &|j| which.contains(&j) || !nothing(&self.history[j])) != *on {
                    return Ok(Step::Leaned);
                }
                steps[i].0 = reach;
                op.clone()
            } else {
                rested.push(rests(&steps[i].0, &|j| !nothing(&self.history[j])));
                Op::Reserve { objects: made.end - made.start }
            };
            let saved = then.st.clone();
            if op.apply(&mut then).is_err() {
                return Ok(Step::Leaned);
            }
            backs.push(Before::of(saved, &then.st));
            ops.push(op);
        }
        if then.st.next != now.st.next {
            return Ok(Step::Leaned);
        }
        let mut rested = rested.into_iter();
        for (i, op) in (first..).zip(ops) {
            let was = std::mem::replace(&mut self.history[i], op);
            if which.contains(&i) {
                if back {
                    self.apart.out.remove(&i);
                } else {
                    self.apart.out.insert(i, (was, rested.next().unwrap_or_default()));
                }
            }
        }
        self.rename(first);
        self.lift();
        (self.st, self.sources) = (then.st, then.sources);
        self.steps = backs.into_iter().map(|b| super::Step { ops: 1, before: Arc::new(b), unrecorded: false }).collect();
        // Rebuilt from the history: the unrecorded writes are gone.
        (self.ticks, self.unrecorded) = (None, false);
        self.lay();
        self.rev += 1;
        Ok(Step::Done)
    }

    /// The same document in state `st`, with no history: to work a state out in.
    fn beside(&self, st: State, sources: Vec<Arc<super::Source>>) -> EditDoc {
        let mut d = EditDoc::blank();
        (d.sources, d.st, d.faces) = (sources, st, self.faces.clone());
        d
    }

    /// The document's state before its first operation.
    fn opened_state(&self) -> State {
        let mut d = self.clone();
        d.lift();
        for b in d.ticks.iter().chain(d.steps.iter().rev().map(|s| &s.before)) {
            b.restore(&mut d.st);
        }
        d.st
    }

    /// Entries from `first` on named again by what's under each now.
    fn rename(&mut self, first: usize) {
        let mut under = self.name_under(first);
        for i in first..self.history.len() {
            let gone = matches!(self.history[i], Op::Reserve { .. });
            let own = self.apart.owners[i].1;
            let next = &mut self.next_mark;
            let name = *self.apart.names.entry((under, if gone { own | OUT } else { own })).or_insert_with(|| {
                *next += 1;
                *next
            });
            self.marks[i] = name;
            if !gone {
                under = name;
            }
        }
    }
}
