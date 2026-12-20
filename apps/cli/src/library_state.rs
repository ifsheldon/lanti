//! What the library's commands keep in the app-state store (spec 8), as the app does
//! (`apps/desktop/src/library/remember.rs`): the BibTeX a lookup fetched, kept at `lib add` and
//! `lib complete`; an item's row moved to its new key at `lib rename`. Rows are keyed by the
//! project's root, as the app keys them (the store spells it canonically).
//!
//! Best effort: the store holds only convenience (spec 8), so one that can't be had (another
//! process kept it busy past the wait, a newer build's, a file that doesn't read, no state
//! folder) is one warning on stderr and the command goes on as it would have. It is opened only
//! when there is something to write, once per command, at the app's path (`RUNE_DIRS_ROOT` moves
//! it, as it does the app's). A corrupt store is left for the app to move aside: a command line
//! doesn't replace a file the app may have open. A dry run writes nothing, here as in the project.

use crate::brand;
use crate::out::note;
use reader_state::Store;
use std::cell::OnceCell;
use std::path::Path;

/// The store, opened when first needed.
#[derive(Default)]
pub struct Remember {
    store: OnceCell<Option<Store>>,
}

impl Remember {
    fn store(&self) -> Option<&Store> {
        self.store
            .get_or_init(|| {
                let r = reader_state::default_path(brand::BUNDLE_ID).ok_or_else(|| reader_state::Error::new("io", "no home folder to find the app's state folder in")).and_then(|p| Store::open(&p));
                r.map_err(|e| note(format!("warning: the app's state store can't be used ({}): {e}; the project's files are written all the same", e.code))).ok()
            })
            .as_ref()
    }

    fn keep(&self, what: &str, f: impl FnOnce(&Store) -> reader_state::Result<()>) {
        if let Some(s) = self.store()
            && let Err(e) = f(s)
        {
            note(format!("warning: couldn't keep {what} in the app's state store ({}): {e}", e.code));
        }
    }

    /// A lookup fetched the item's BibTeX: kept, for the update check to come (spec 7.3).
    pub fn fetched(&self, project: &Path, key: &str, bibtex: &str) {
        self.keep("the fetched BibTeX", |s| s.set_fetched(project, key, bibtex));
    }

    /// The item's key changed: its row follows.
    pub fn renamed(&self, project: &Path, old: &str, new: &str) {
        self.keep("a renamed key", |s| s.rename_item(project, old, new).map(drop));
    }
}
