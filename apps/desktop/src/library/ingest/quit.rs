//! Quitting with inputs still waiting: the question, and its answers.

use crate::library::back::Back;
use crate::app::App;
use crate::edit::Closing;
use rune::Tx;

/// The app is about to quit (`how`) and things are still being added: true when it waits, and
/// this window asks whether to. It quits by itself once the last one is in (`leave`).
pub fn holds_quit(s: &mut App, how: Closing) -> bool {
    let q = s.library.back.ingest.borrow();
    let go = (q.rows.is_empty() && s.library.back.left_to_import() == 0) || q.quit_now == Some(s.shared.quits.get());
    drop(q);
    s.library.ingest.leaving = (!go).then_some(how);
    !go
}

/// Items still coming in: papers being added, and an import's.
pub(in crate::library) fn left(back: &Back) -> usize {
    back.ingest.borrow().left() + back.left_to_import()
}

/// The question's answer: quit at once, without what's left.
pub fn quit_now(s: &mut App, tx: &mut Tx) {
    let Some(how) = s.library.ingest.leaving.take() else { return };
    s.library.back.ingest.borrow_mut().quit_now = Some(s.shared.quits.get());
    crate::edit::go_on(s, how, tx);
}

/// The question's other answer: don't quit after all.
pub fn stay(s: &mut App) {
    if s.library.ingest.leaving.take() == Some(Closing::Quit) {
        crate::edit::call_off_quit(s);
    }
}

/// Everything is in: the quit that waited for it goes on.
pub(in crate::library) fn leave(s: &mut App, tx: &mut Tx) -> bool {
    if s.library.ingest.leaving.is_none() || left(&s.library.back) > 0 {
        return false;
    }
    let Some(how) = s.library.ingest.leaving.take() else { return false };
    crate::edit::go_on(s, how, tx);
    true
}
