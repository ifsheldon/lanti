//! Quitting with inputs still waiting, items on their way to another place or to the trash, or a
//! file being written: the question, and its answers.

use crate::library::backend::Backend;
use crate::app::App;
use crate::edit::Closing;
use rune::Tx;
use rune::time::Instant;
use std::time::Duration;

/// How long moves and Deletes may take before the question whether to wait: they are done in
/// less, unless something holds the project or a lot is copied.
const ASK_AFTER: Duration = Duration::from_millis(300);

/// The app is to quit once everything is done, and how it was asked to.
pub(in crate::library) struct Leaving {
    how: Closing,
    since: Instant,
    /// The question whether to wait shows.
    asked: bool,
    /// `Backend::refusals` then.
    refusals: u64,
}

/// The app is about to quit (`how`) and things are still being added, moved, deleted or exported: true when
/// it waits, and this window asks whether to. It quits by itself once the last is done (`leave`).
/// A Delete still within its Undo goes to the trash now.
pub fn holds_quit(s: &mut App, how: Closing) -> bool {
    let backend = &s.library.backend;
    let hold = backend.ingest.borrow().quit_now != Some(s.shared.quits.get()) && busy(s);
    s.library.ingest.leaving = hold.then(|| Leaving { how, since: Instant::now(), asked: left(backend) > 0, refusals: backend.refusals() });
    if hold {
        backend.undo.borrow_mut().hurry(None);
        crate::library::wake();
    }
    hold
}

fn busy(s: &App) -> bool {
    let backend = &s.library.backend;
    left(backend) > 0 || backend.moves.borrow().busy() || backend.deleting() || backend.exporting.borrow().busy() || backend.citing.borrow().busy() || backend.exchanging.borrow().busy() || backend.adding.borrow().busy() || s.library.first.making.is_some()
}

/// Items still coming in: papers being added, and an import's.
pub(in crate::library) fn left(backend: &Backend) -> usize {
    backend.ingest.borrow().left() + backend.left_to_import()
}

/// The question shows.
pub(in crate::library) fn asks(s: &App) -> bool {
    s.library.ingest.leaving.as_ref().is_some_and(|l| l.asked)
}

/// The question's answer: quit at once, without what's left.
pub fn quit_now(s: &mut App, tx: &mut Tx) {
    let Some(l) = s.library.ingest.leaving.take() else { return };
    s.library.backend.ingest.borrow_mut().quit_now = Some(s.shared.quits.get());
    crate::edit::go_on(s, l.how, tx);
}

/// The question's other answer: don't quit after all.
pub fn stay(s: &mut App) {
    if s.library.ingest.leaving.take().is_some_and(|l| l.how == Closing::Quit) {
        crate::edit::call_off_quit(s);
    }
}

/// Once a frame: when everything is done, the quit that waited for it goes on. It doesn't when
/// something couldn't be done, which the window says instead.
pub(in crate::library) fn leave(s: &mut App, tx: &mut Tx) -> bool {
    if s.library.ingest.leaving.is_none() {
        return false;
    }
    let busy = busy(s);
    let backend = &s.library.backend;
    let Some(l) = &mut s.library.ingest.leaving else { return false };
    if busy {
        // Those of another window since, too.
        backend.undo.borrow_mut().hurry(None);
        let rest = ASK_AFTER.saturating_sub(l.since.elapsed());
        if !l.asked && !rest.is_zero() {
            tx.wake_after(rest);
            return false;
        }
        return !std::mem::replace(&mut l.asked, true);
    }
    if backend.refusals() != l.refusals {
        stay(s);
        return true;
    }
    let Some(l) = s.library.ingest.leaving.take() else { return false };
    crate::edit::go_on(s, l.how, tx);
    true
}
