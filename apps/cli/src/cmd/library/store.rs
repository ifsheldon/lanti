//! What the library's commands keep in the app-state store (spec 8), as the app does
//! (`apps/desktop/src/library/backend/remember`): what an operation says is kept of its items
//! (`lanti_library::kept`), and where files were read to in Zotero.
//!
//! Best effort: the store holds only convenience (spec 8), so one that can't be had (another
//! process kept it busy past the wait, a newer build's, a file that doesn't read, no state
//! folder) is one warning on stderr and the command goes on as it would have. It is opened only
//! when there is something to write, once per command, at the app's path (`RUNE_DIRS_ROOT` moves
//! it, as it does the app's). A corrupt store is left for the app to move aside: a command line
//! doesn't replace a file the app may have open. A dry run writes nothing, here as in the project.

use super::common::warn;
use crate::brand;
use crate::out::Fail;
use lanti_library::reading::reading_status;
use lanti_library::{Item, Kept};
use lanti_state::{ReadingStatus, Store};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The store, opened when first needed.
#[derive(Default)]
pub struct Remember {
    store: OnceCell<Option<Store>>,
}

impl Remember {
    fn store(&self) -> Option<&Store> {
        self.store
            .get_or_init(|| {
                let r = lanti_state::default_path(brand::BUNDLE_ID).ok_or_else(|| lanti_state::Error::new(lanti_state::ErrorKind::Io, "no home folder to find the app's state folder in")).and_then(|p| Store::open(&p));
                r.inspect_err(|e| warn(format!("the app's state store can't be used ({}): {e}; the project's files are written all the same", e.code()))).ok()
            })
            .as_ref()
    }

    fn with(&self, what: &str, f: impl FnOnce(&Store) -> lanti_state::Result<()>) {
        if let Some(s) = self.store()
            && let Err(e) = f(s)
        {
            warn(format!("couldn't keep {what} in the app's state store ({}): {e}", e.code()));
        }
    }

    /// What an operation on a project's items makes of what is kept of them.
    pub fn keep(&self, kept: &[Kept]) {
        if !kept.is_empty() {
            self.with("an item's fetched BibTeX", |s| s.keep(kept));
        }
    }

    /// Where files were last read at in Zotero, their items now in `project` (`Store::read_to`).
    pub fn read_to(&self, project: &Path, pages: &[&lanti_library_zotero::ReadAt]) {
        self.with("where files were read to", |s| pages.iter().try_for_each(|r| s.read_to(project, &r.hash, r.page, r.book.as_ref().and_then(in_book).as_ref(), r.added)));
    }

    /// The one item `plan` made has been read as far as any of those it is made of.
    pub fn read_as_far(&self, project: &Path, plan: &lanti_library::combine::Plan) {
        if let Some(pdf) = &plan.pdf {
            self.with("how far it was read", |s| s.read_as_far(project, &plan.read, pdf).map(drop));
        }
    }
}

/// Each item's reading status as the app shows it (spec 8), for `lib list` and `lib shelf`: the store's rows read
/// once, and its rule ([`reading_status`]) applied per item.
pub struct Statuses {
    /// By hash.
    kept: HashMap<String, lanti_state::AttachmentState>,
    /// When the store first saw each project; `i64::MAX` when it never has, so every item already
    /// there counts as read, as it will when the app first opens it (nothing is recorded here).
    seen: HashMap<PathBuf, i64>,
    /// The one of them [`Statuses::of`] answers for.
    at: i64,
}

impl Statuses {
    /// Read from the store at the app's path, for the projects at `roots`, answering for the first. Errors say why there is
    /// none: no state folder, no store yet (the app hasn't run here), or the store's own error
    /// (`locked`, `corrupt`, `newer_schema`). A missing store isn't made.
    pub fn read(roots: &[&Path]) -> Result<Statuses, Fail> {
        let fail = |e: lanti_state::Error| Fail::of(e.kind, format!("the app's state store can't be used ({}): {e}", e.code()));
        let path = lanti_state::default_path(brand::BUNDLE_ID).ok_or_else(|| Fail::io("no home folder to find the app's state store in"))?;
        if !path.is_file() {
            return Err(Fail::io(format!("the app's state store isn't there ({}): reading status is kept there once the app has run", path.display())));
        }
        let store = Store::open(&path).map_err(fail)?;
        let kept = store.attachments().map_err(fail)?.into_iter().map(|a| (a.hash.clone(), a)).collect();
        let mut seen = HashMap::new();
        for root in roots {
            seen.insert(root.to_path_buf(), store.seen_at(root).map_err(fail)?.unwrap_or(i64::MAX));
        }
        let mut read = Statuses { kept, seen, at: i64::MAX };
        if let Some(first) = roots.first() {
            read.look_at(first);
        }
        Ok(read)
    }

    /// Answers for the items of the project at `root` from here on, one of those read for.
    pub fn look_at(&mut self, root: &Path) {
        self.at = self.seen.get(root).copied().unwrap_or(i64::MAX);
    }

    /// The item's status, by its main attachment's hash in `lock.toml`; `None` when it has none
    /// (no PDF, or one `lock.toml` doesn't hash), as the app then shows none.
    pub fn of(&self, item: &Item) -> Option<ReadingStatus> {
        let hash = item.main_hash()?;
        let added = item.added.as_deref().and_then(lanti_library::time::parse_utc);
        Some(reading_status(self.kept.get(hash).map(|k| k.status), added, self.at))
    }

    /// When the item's main attachment was last opened (Unix seconds).
    pub fn last_read(&self, item: &Item) -> Option<i64> {
        self.kept.get(item.main_hash()?)?.opened_at
    }

    /// The page (from 1) the item's main attachment was left at. Not a book's: its pages are as many
    /// as the size of its text makes ([`percent`](Self::percent)).
    pub fn page(&self, item: &Item) -> Option<u32> {
        let k = self.kept.get(item.main_hash()?)?;
        k.position.filter(|_| k.book.is_none()).map(|p| p.page + 1)
    }

    /// How far of a book was read, 0 to 100.
    pub fn percent(&self, item: &Item) -> Option<u32> {
        let k = self.kept.get(item.main_hash()?)?;
        let (page, pages) = (k.position?.page + 1, k.book.as_ref()?.pages.max(1));
        Some((page.min(pages).saturating_mul(100) + pages / 2) / pages)
    }
}

/// A place in a book as the store has it.
fn in_book((at, pages): &(reader_core::DocLocation, u32)) -> Option<lanti_state::BookPlace> {
    let reader_core::DocLocation::Flow { spine, block, char_offset, anchor } = at else { return None };
    Some(lanti_state::BookPlace { chapter: *spine, block: *block, char: *char_offset, anchor: anchor.clone(), pages: *pages })
}
