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
use crate::out::{Fail, note, quiet};
use lanti_library::Item;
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
                let r = lanti_state::default_path(brand::BUNDLE_ID).ok_or_else(|| lanti_state::Error::new("io", "no home folder to find the app's state folder in")).and_then(|p| Store::open(&p));
                r.inspect_err(|e| note(format!("warning: the app's state store can't be used ({}): {e}; the project's files are written all the same", e.code))).ok()
            })
            .as_ref()
    }

    fn keep(&self, what: &str, f: impl FnOnce(&Store) -> lanti_state::Result<()>) {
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

    /// An item was copied or moved into another project (`lib copy`, `lib move`): its fetched
    /// BibTeX goes with it, under its key there; a move leaves no row behind.
    pub fn carried(&self, from: &Path, old: &str, to: &Path, new: &str, moved: bool) {
        self.keep("a copied item's fetched BibTeX", |s| {
            if let Some(f) = s.item(from, old)?.and_then(|st| st.fetched) {
                s.set_fetched(to, new, &f)?;
            }
            if moved {
                s.forget_item(from, old)?;
            }
            Ok(())
        });
    }

    /// Where files were last read at in Zotero, their items now in `project`: kept for those the
    /// app has no place for yet. One it has nothing of is no longer unread either: being read, or
    /// read when its item is older than the project here (`lanti_state::reading_status`).
    pub fn read_to(&self, project: &Path, pages: &[&lanti_library_zotero::ReadAt]) {
        self.keep("where files were read to", |s| {
            let seen = s.seen_at(project)?.unwrap_or(i64::MAX);
            for r in pages {
                let kept = s.attachment(&r.hash)?;
                if kept.is_none() {
                    let old = lanti_state::reading_status(None, r.added, seen) == lanti_state::ReadingStatus::Read;
                    s.set_status(&r.hash, if old { lanti_state::ReadingStatus::Read } else { lanti_state::ReadingStatus::Reading })?;
                }
                if kept.is_none_or(|a| a.position.is_none()) {
                    s.set_position(&r.hash, lanti_state::Position { page: r.page, offset: 0.0 })?;
                }
            }
            Ok(())
        });
    }

    /// The item's key changed: its row follows.
    pub fn renamed(&self, project: &Path, old: &str, new: &str) {
        self.keep("a renamed key", |s| s.rename_item(project, old, new).map(drop));
    }
}

/// Each item's reading status as the app shows it (spec 8), for `lib list` and `lib shelf`: the store's rows read
/// once, and its rule (`lanti_state::reading_status`) applied per item.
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
        let fail = |e: lanti_state::Error| Fail::new(e.code, crate::cmd::library::exit_for(e.code), format!("the app's state store can't be used ({}): {e}", e.code));
        let path = lanti_state::default_path(brand::BUNDLE_ID).ok_or_else(|| Fail::new("io", 3, "no home folder to find the app's state store in"))?;
        if !path.is_file() {
            return Err(Fail::new("io", 3, format!("the app's state store isn't there ({}): reading status is kept there once the app has run", path.display())));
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
        let hash = main_hash(item)?;
        let added = item.added.as_deref().and_then(lanti_library::time::parse_utc);
        Some(lanti_state::reading_status(self.kept.get(hash).map(|k| k.status), added, self.at))
    }

    /// When the item's main attachment was last opened (Unix seconds).
    pub fn last_read(&self, item: &Item) -> Option<i64> {
        self.kept.get(main_hash(item)?)?.opened_at
    }

    /// The page (from 1) the item's main attachment was left at.
    pub fn page(&self, item: &Item) -> Option<u32> {
        self.kept.get(main_hash(item)?)?.position.map(|p| p.page + 1)
    }
}

/// The main attachment's hash in `lock.toml`: what the app's state is kept under.
fn main_hash(item: &Item) -> Option<&str> {
    let main = item.main_attachment()?;
    item.lock.iter().find(|e| e.name == main)?.hash.as_deref()
}

/// Say `words` on stderr the first time the command line does `what` on this computer: what a
/// copy or a link is, for someone (or an agent) who has made none yet. Kept in a small file
/// beside the state store; one that can't be written means it is said again. Not for a dry run,
/// nor with `--quiet`: neither is the first time, and nobody would have read it.
pub fn tell_once(dry_run: bool, what: &str, words: &str) {
    if dry_run || quiet() {
        return;
    }
    let Some(file) = lanti_state::default_path(brand::BUNDLE_ID).and_then(|p| Some(p.parent()?.join("cli-told"))) else { return };
    let told = std::fs::read_to_string(&file).unwrap_or_default();
    if told.lines().any(|l| l == what) {
        return;
    }
    note(format!("note: {words} (said once)"));
    let kept = file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&file, format!("{told}{what}\n")));
    kept.unwrap_or_default();
}
