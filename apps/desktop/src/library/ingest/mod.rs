//! Papers coming in from the window (spec 7.1): PDFs dropped on the library (into the collection
//! under the pointer, else the one picked, else the top), a PDF dropped on an item that has none
//! (its attachment), a `.bib` dropped, and what's pasted (a DOI, an arXiv id, a URL of either or
//! of a PDF, BibTeX), from the keyboard or the toolbar's Add… field.
//!
//! Each thing shows at once as a row "recognising…" at the top of the table, nothing on disk yet.
//! The work is the library's (`lanti_library::ingest`, as `lib add` does it), on one thread of
//! its own, one input at a time in the order given: the recogniser's spacing is inside the
//! library. When an input is done its row goes and the item's comes (read from its folder, as
//! the watcher would), selected if it was the only one. Cancel drops what hasn't started; the
//! one under way finishes.
//!
//! What came of each: added (its row); added but left to be completed (the row's mark); there
//! already (the existing item selected, a notice with Add anyway); the same arXiv paper in
//! another version (a question: only the person can choose, interaction.md: errors); possibly the
//! same paper as another (a notice naming it, once the rest is in); without some of its fields,
//! which the library has no place for (a notice too); failed (an error pill with Try again).
//!
//! The queue and its worker are the back end's ([`Queue`], in `backend::Backend`): every window showing
//! the project shows its rows, and each item as it comes in. What came of an input is said in the
//! window that added it ([`Adds`]).

pub mod by_hand;
pub mod complete;
pub mod dialogs;
pub mod folder;
#[cfg_attr(target_arch = "wasm32", path = "../../off/library_zotero.rs")]
pub mod zotero;

mod input;
mod outcome;
mod pump;
mod queue;
mod quit;

pub(super) use input::{add_blank, add_folder, add_from_file, add_sample, beside, left_out};
pub use input::{accepts, answer_unsure, drop_files, drop_on_item, drop_on_project, import, open_field, paste, pick_pdf, submit_field};
use outcome::{Away, Failure, Tally};
pub use outcome::{ShowIn, again, answer, arrived, can_retry, retry, reveal_waiting, show_in, switched};
#[cfg(not(target_arch = "wasm32"))]
pub(super) use outcome::show_item;
pub(super) use outcome::{after_trash, landed, pick_out, reveal, settle};
pub(super) use queue::into;
pub use queue::{Done, ToAdd, Left, Queue, Row};
pub use quit::{holds_quit, quit_now, stay};
pub(super) use quit::{asks, leave, left};

use super::State;
use super::field_editor::Typed;
use crate::app::App;
use lanti_library::Collection;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

/// The Add… field's key.
pub const FIELD: &str = "library-add-field";

/// The same arXiv paper in another version: replace the item's PDF, keep both, or neither.
pub struct Question {
    job: ToAdd,
    pub key: String,
    pub have: u32,
    pub new: u32,
}

/// What nothing recognises: only the person knows whether it belongs in the library.
pub enum What {
    /// Text, and why it isn't anything that can be looked up.
    Text(String, &'static str),
    Files(Vec<PathBuf>),
    /// A picture on the clipboard, as PNG.
    Picture(Arc<[u8]>),
}

/// Something unrecognised, and where it would go.
pub struct Unsure {
    pub what: What,
    collection: Collection,
    root: PathBuf,
}

/// What one window added, and what it asks about.
#[derive(Default)]
pub struct Adds {
    /// The shown project's inputs waiting or under way (`Queue::rows`, as last looked).
    pub rows: Vec<Arc<Row>>,
    /// The project and the queue's `rev` they were taken at.
    at: Option<(PathBuf, u64)>,
    /// How many of how many, when it's several (for "3 of 12").
    pub progress: Option<(usize, usize)>,
    /// The items this window's batch added into the project shown.
    added: Vec<PathBuf>,
    /// The person picked or looked for something since they last added: what comes of it leaves
    /// them there ([`outcome::settle`]).
    pub(super) went_on: bool,
    /// This batch's inputs that failed: the error pill, and Try again.
    failures: Vec<Failure>,
    /// What else came of this batch, said once it's over.
    tally: Tally,
    /// Questions waiting for an answer, the first one asked.
    pub questions: VecDeque<Question>,
    /// What came in that nothing recognises, waiting to hear whether to add it all the same.
    pub unsure: VecDeque<Unsure>,
    /// The item a PDF is being picked for, and its project.
    picking: Option<(PathBuf, lanti_library::transfer::What)>,
    /// The toolbar's Add… field while it's open.
    pub field: Option<Typed>,
    /// What came of adds into projects other than the one shown, per project, until its last
    /// one is in: said together in one notice (`report_away`).
    away: Vec<Away>,
    /// The app is to quit once everything is done.
    pub(super) leaving: Option<quit::Leaving>,
}

impl State {
    /// The shown project's rows "recognising…" and how far they are, when they changed.
    pub(super) fn take_rows(&mut self) -> bool {
        let q = self.backend.ingest.borrow();
        let at = self.current.clone().map(|root| (root, q.rev));
        if self.ingest.at == at {
            return false;
        }
        let root = at.as_ref().map(|(root, _)| root.as_path());
        self.ingest.rows = q.rows.iter().filter(|r| Some(r.root.as_path()) == root).cloned().collect();
        self.ingest.progress = root.and_then(|root| q.batches.get(root)).filter(|(total, _)| *total > 1).map(|(total, done)| (done + 1, *total));
        self.ingest.at = at;
        true
    }
}

/// Stop: what hasn't started is dropped; the one under way finishes. Only the current project's:
/// adds into another one (dropped on it in the sidebar) carry on.
pub fn cancel(s: &mut App) {
    let st = &mut s.library;
    if let Some(root) = &st.current {
        st.backend.ingest.borrow_mut().cancel(root);
    }
    st.backend.redraw();
    st.take_rows();
}
