//! Try again, for an item ingest left to be completed (spec 7.1): the library looks it up again
//! (`Ingest::complete`, as `lib complete` does), on a thread, and the item's row and details are
//! read again when it lands. The citation key stays (spec 4.1); when the new data would name it
//! otherwise, the details pane offers that rename. What fails says why in the error pill.

use super::{Failed, platform};
use crate::app::App;
use reader_i18n::t;
use reader_library::ingest::{AddError, Completed, Ingest, Services};
use reader_library::{Project, scan};
use rune::Tx;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

type Outcome = Result<Completed, AddError>;

#[derive(Default)]
pub struct Completing {
    /// The item being looked up again (its folder), and the answer to come.
    running: Option<(PathBuf, String, Receiver<Outcome>)>,
    /// The key the new data would give the item in this folder.
    pub suggested: Option<(PathBuf, String)>,
}

impl Completing {
    /// Whether the item in `dir` is being looked up again.
    pub fn running(&self, dir: &std::path::Path) -> bool {
        self.running.as_ref().is_some_and(|(d, _, _)| d == dir)
    }
}

/// Try again on the selected item.
pub fn start(s: &mut App, _tx: &mut Tx) {
    let Some(item) = s.library.selected_item() else { return };
    if s.library.completing.running.is_some() || !item.incomplete {
        return;
    }
    let (dir, key) = (item.dir.clone(), item.key.clone());
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    let recognize = super::first_run::recognize();
    let (tx, rx) = channel();
    s.library.completing.running = Some((dir, key.clone(), rx));
    s.library.failed = None;
    let _ = crate::background::spawn("library-complete", move || {
        let net = platform::net();
        let off = super::ingest::Off;
        let r = match Project::open(&root, crate::brand::PROJECT_FILE) {
            Ok(p) => {
                let mut lib = scan::scan(&p);
                let recognizer: &dyn reader_library::net::Recognizer = if recognize { net.recognizer.as_ref() } else { &off };
                Ingest { lib: &mut lib, services: Services { recognizer, resolver: net.resolver.as_ref(), downloader: net.downloader.as_ref(), pdf: platform::pdf() } }.complete(&key, false)
            }
            Err(e) => Err(AddError::Failed(e)),
        };
        let _ = tx.send(r);
        super::wake();
    });
}

/// The answer: the item read again, its fetched BibTeX kept, a rename offered; or why not.
pub fn poll(s: &mut App) -> bool {
    let Some((_, _, rx)) = &s.library.completing.running else { return false };
    let Ok(r) = rx.try_recv() else { return false };
    let Some((dir, key, _)) = s.library.completing.running.take() else { return false };
    match r {
        Ok(done) => {
            if let (Some(bib), Some(root)) = (&done.fetched, s.library.data.as_ref().map(|d| d.lib.project.root.clone())) {
                super::remember::fetched(s, &root, &done.key, bib);
            }
            s.library.completing.suggested = done.suggested_key.map(|k| (done.dir.clone(), k));
            super::reload_items(s, &[done.dir]);
        }
        Err(e) => {
            let why = match e {
                AddError::Duplicate { key: other, .. } | AddError::OtherVersion { key: other, .. } => t::library_duplicate(&other),
                AddError::Failed(e) => e.message,
            };
            tracing::warn!("couldn't complete {}: {why}", dir.display());
            s.library.failed = Some(Failed { title: t::library_couldnt_complete(&key), details: Some(why), shown: false });
        }
    }
    true
}

/// Take the key the new data gives (the details pane's Rename to …).
pub fn rename(s: &mut App, tx: &mut Tx) {
    let Some((dir, new)) = s.library.completing.suggested.take() else { return };
    let Some(id) = s.library.data.as_ref().and_then(|d| d.lib.items.iter().position(|i| i.dir == dir).map(|i| d.ids[i].clone())) else { return };
    let mut edit = rune::TextEdit::new(&new);
    edit.set_selection(new.len(), new.len());
    s.library.key_edit = Some(super::FieldEdit { item: id, field: "key", edit, error: None });
    super::commit_key(s, tx);
}
