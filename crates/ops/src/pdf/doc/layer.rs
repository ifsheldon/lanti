//! Operations drawn over the document but not part of its history: the reference library's
//! annotations, which live in a file of their own.
//!
//! The history's operations are applied, taken back and put back with the layer lifted off, and it
//! is laid over what they leave: what each replaced (`Before`) then holds nothing of a layer that has
//! changed since.

use super::super::obj::Ref;
use super::{Before, EditDoc};
use crate::edit::OpResult;
use crate::edit::ops::Op;
use reader_core::Result;
use std::sync::Arc;

/// Objects a layer operation makes are numbered from here, apart from the history's: an
/// operation's references are the same whether a layer was there when it was applied or not.
const FIRST: u32 = 1 << 30;

#[derive(Clone, Default)]
pub(super) struct Layer {
    ops: Vec<Op>,
    /// The number the next object they make takes.
    next: u32,
    /// What laying them replaced; `None` while they are lifted off, or with none.
    under: Option<Arc<Before>>,
}

impl EditDoc {
    pub fn apply(&mut self, op: Op) -> Result<OpResult> {
        self.over_layer(|d| d.apply_under(op))
    }

    pub(crate) fn apply_with<T>(&mut self, edit: impl FnOnce(&mut Self) -> Result<(Op, T)>) -> Result<T> {
        self.over_layer(|d| d.apply_with_under(edit))
    }

    /// Apply a sequence of operations atomically with a single state snapshot, avoiding O(N^2)
    /// state cloning when adding many per-page operations (such as scan OCR text layers).
    pub fn apply_batch(&mut self, ops: Vec<Op>) -> Result<()> {
        self.over_layer(|d| d.apply_batch_under(ops))
    }

    /// Apply `op` to the live document without pushing an undo step, advancing the clean-state
    /// mark, or clearing redo (for document script timer ticks updating live fields such as
    /// clocks).
    pub fn apply_unrecorded(&mut self, op: Op) -> Result<OpResult> {
        self.over_layer(|d| d.apply_unrecorded_under(op))
    }

    /// Take back the last `n` operations at once: one step the app made of several, as a scan
    /// run's pages.
    pub fn undo_many(&mut self, n: usize) -> Result<()> {
        self.over_layer(|d| d.undo_many_under(n))
    }

    pub fn redo(&mut self) -> Result<()> {
        self.over_layer(Self::redo_under)
    }

    fn over_layer<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.lift();
        let r = f(self);
        self.lay();
        r
    }

    /// Draw `ops` over the history's state without making them part of it: undo and redo leave
    /// them, they're no change to save or journal, and the next `set_layer` replaces them. Each is
    /// applied on its own and one that fails is left out; what each gave, in order.
    pub fn set_layer(&mut self, ops: Vec<Op>) -> Vec<Result<OpResult>> {
        self.lift();
        self.layer.ops = ops;
        self.rev += 1;
        self.lay()
    }

    /// One more operation on the layer, applied over what's there (`set_layer`).
    pub fn push_layer(&mut self, op: Op) -> Result<OpResult> {
        let saved = self.st.clone();
        let next = std::mem::replace(&mut self.st.next, self.layer.next.max(FIRST));
        let r = op.apply(self);
        let after = std::mem::replace(&mut self.st.next, next);
        self.rev += 1;
        if r.is_err() {
            self.st = saved;
            return r;
        }
        self.layer.next = after;
        let before = Before::of(saved, &self.st);
        self.layer.under = Some(Arc::new(match self.layer.under.take() {
            Some(b) => Arc::unwrap_or_clone(b).then(before),
            None => before,
        }));
        self.layer.ops.push(op);
        r
    }

    pub fn layer(&self) -> &[Op] {
        &self.layer.ops
    }

    /// Whether `r` is an object a layer operation made.
    pub fn in_layer(r: Ref) -> bool {
        r.is_new() && r.num >= FIRST
    }

    /// Take the layer off: the state is the history's alone.
    pub(super) fn lift(&mut self) {
        if let Some(b) = self.layer.under.take() {
            b.restore(&mut self.st);
        }
    }

    /// Lay the layer over the history's state.
    pub(super) fn lay(&mut self) -> Vec<Result<OpResult>> {
        self.layer.next = FIRST;
        if self.layer.ops.is_empty() {
            return Vec::new();
        }
        let saved = self.st.clone();
        let next = std::mem::replace(&mut self.st.next, FIRST);
        let ops = std::mem::take(&mut self.layer.ops);
        let out = ops.iter().map(|op| op.apply(self)).collect();
        self.layer.ops = ops;
        self.layer.next = std::mem::replace(&mut self.st.next, next);
        self.layer.under = Some(Arc::new(Before::of(saved, &self.st)));
        out
    }
}
