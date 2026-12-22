//! Try again, for an item ingest left to be completed (spec 7.1): the library looks it up again
//! (`Ingest::complete`, as `lib complete` does), on a thread, and the item's row and details are
//! read again when it lands. The citation key stays (spec 4.1); when the new data would name it
//! otherwise, completion marks the item (`metadata.toml`'s `provisional-key`) and
//! the details pane offers that rename, worked out from the item as read (the marker is on
//! `Item`, the watcher reads the item again when the file changes), so the offer outlives a
//! restart. What fails says why in the error pill.

use super::back::{Back, News};
use super::{Failed, platform};
use crate::app::App;
use crate::windows::Id;
use reader_i18n::t;
use lanti_library::ingest::{AddError, Completed, Ingest, Services};
use lanti_library::{Project, scan};
use rune::Tx;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

type Outcome = Result<Completed, AddError>;

struct Item {
    window: Id,
    dir: PathBuf,
    key: String,
    root: PathBuf,
    recognize: bool,
}

/// One item at a time, as adding does: the services are asked no faster.
#[derive(Default)]
pub struct Completing {
    /// The item being looked up again, and the answer to come.
    running: Option<(Item, Receiver<Outcome>)>,
    waiting: VecDeque<Item>,
}

impl Completing {
    /// Whether the item in `dir` is being looked up again, or is to be.
    pub fn running(&self, dir: &std::path::Path) -> bool {
        self.running.iter().map(|(it, _)| it).chain(&self.waiting).any(|it| it.dir == dir)
    }

    /// The next one's turn, unless one is under way.
    fn next(&mut self) {
        if self.running.is_some() {
            return;
        }
        let Some(item) = self.waiting.pop_front() else { return };
        let (tx, rx) = channel();
        let (root, key, recognize) = (item.root.clone(), item.key.clone(), item.recognize);
        self.running = Some((item, rx));
        let failed = tx.clone();
        let spawned = crate::background::spawn("library-complete", move || {
            let net = platform::net();
            let off = super::ingest::Off;
            let r = match Project::open(&root, crate::brand::PROJECT_FILE) {
                Ok(p) => {
                    let mut lib = scan::scan(&p);
                    let recognizer: &dyn lanti_library::net::Recognizer = if recognize { net.recognizer.as_ref() } else { &off };
                    Ingest::new(&mut lib, Services { recognizer, resolver: net.resolver.as_ref(), downloader: net.downloader.as_ref(), pdf: platform::pdf() }).complete(&key, false)
                }
                Err(e) => Err(AddError::Failed(e)),
            };
            // Not sent: the app stopped waiting (it never does before the answer, but the window may
            // be closing).
            if tx.send(r).is_ok() {
                super::wake();
            }
        });
        // No thread: said in the error pill, as any failure to complete.
        if let Err(e) = spawned {
            drop(failed.send(Err(AddError::Failed(lanti_library::Error::new("io", e.to_string())))));
        }
    }
}

/// Try again on the selected item: now, or after those before it.
pub fn start(s: &mut App, _tx: &mut Tx) {
    let Some(item) = s.library.selected_item() else { return };
    if !item.incomplete || s.library.back.completing.borrow().running(&item.dir) {
        return;
    }
    let (dir, key) = (item.dir.clone(), item.key.clone());
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    let mut c = s.library.back.completing.borrow_mut();
    c.waiting.push_back(Item { window: s.library.me, dir, key, root, recognize: super::first_run::recognize() });
    c.next();
    drop(c);
    s.library.failed = None;
    s.library.back.redraw();
}

impl Back {
    /// The answer: the item read again and its fetched BibTeX kept; or why not.
    pub(super) fn pump_complete(&self) {
        let (Item { window, dir, key, root, .. }, r) = {
            let mut c = self.completing.borrow_mut();
            let Some(Ok(r)) = c.running.as_ref().map(|(_, rx)| rx.try_recv()) else { return };
            let Some((item, _)) = c.running.take() else { return };
            c.next();
            drop(c);
            (item, r)
        };
        match r {
            Ok(done) => {
                // Kept for its project, even if no window shows it any more.
                if let Some(bib) = &done.fetched {
                    super::remember::fetched(self, &root, &done.key, bib);
                }
                self.reload(&root, &[done.dir]);
            }
            Err(e) => {
                let why = match e {
                    AddError::Duplicate { key: other, .. } | AddError::OtherVersion { key: other, .. } => t::library_duplicate(&other),
                    AddError::Failed(e) => super::why::why(&e),
                };
                tracing::warn!("couldn't complete {}: {why}", dir.display());
                self.tell(window, News::Failed(Failed { title: t::library_couldnt_complete(&key), details: Some(why), shown: false }));
            }
        }
        self.redraw();
    }
}

/// The key the selected item's data gives, offered while its key is provisional.
pub fn suggested(s: &App) -> Option<String> {
    let d = s.library.data.as_ref()?;
    lanti_library::rename::suggested(&d.lib, s.library.selected_item()?)
}

/// Take the key the new data gives (the details pane's Rename to …).
pub fn rename(s: &mut App, tx: &mut Tx) {
    let (Some(new), Some(id)) = (suggested(s), s.library.selected_id().map(str::to_string)) else { return };
    let mut edit = rune::TextEdit::new(&new);
    edit.set_selection(new.len(), new.len());
    s.library.key_edit = Some(super::FieldEdit { item: id, field: "key".to_string(), edit, error: None });
    super::commit_key(s, tx);
}

/// Keep the key: the offer goes, for good (the marker comes off `metadata.toml`).
pub fn dismiss(s: &mut App, _tx: &mut Tx) {
    let Some(dir) = s.library.selected_item().map(|i| i.dir.clone()) else { return };
    match lanti_library::edit::set_provisional_key(&dir, false) {
        Ok(()) => super::reload_items(s, &[dir]),
        Err(e) => s.library.failed = Some(Failed { title: t::library_couldnt_save().to_string(), details: Some(super::why::why_at(&e)), shown: false }),
    }
}
