//! Try again, for an item ingest left to be completed (spec 7.1): the library looks it up again
//! (`Ingest::complete`, as `lib complete` does), on a thread, and the item's row and details are
//! read again when it lands. The citation key stays (spec 4.1); when the new data would name it
//! otherwise, completion marks the item (`metadata.toml`'s `provisional-key`) and
//! the details pane offers that rename, worked out from the item as read (the marker is on
//! `Item`, the watcher reads the item again when the file changes), so the offer outlives a
//! restart. What fails says why in the error pill.

use super::back::{Back, News};
use super::field_editor::Typed;
use super::fields;
use super::jobs::Job;
use super::went::Went;
use super::{Failed, network, platform};
use crate::app::App;
use crate::windows::Id;
use reader_i18n::t;
use lanti_library::ingest::{AddError, Completed, Ingest};
use lanti_library::net::NetErrorKind;
use lanti_library::transfer::What;
use lanti_library::{Project, scan};
use rune::Tx;
use std::collections::VecDeque;
use std::path::PathBuf;

type Outcome = Result<Completed, AddError>;

struct Item {
    window: Id,
    dir: PathBuf,
    key: String,
    root: PathBuf,
    /// It was renamed or moved after the thread took it: what failed there is tried again.
    followed: bool,
}

/// One item at a time, as adding does: the services are asked no faster.
#[derive(Default)]
pub struct Completing {
    /// The item being looked up again, and the answer to come.
    running: Option<(Item, Job<Outcome>)>,
    waiting: VecDeque<Item>,
}

impl Completing {
    /// Whether the item in `dir` is being looked up again, or is to be.
    pub fn running(&self, dir: &std::path::Path) -> bool {
        self.running.iter().map(|(it, _)| it).chain(&self.waiting).any(|it| it.dir == dir)
    }

    /// Items are elsewhere now perhaps.
    pub(super) fn went(&mut self, w: &Went) {
        let follow = |it: &mut Item| {
            let Some(dir) = w.path(&it.dir) else { return false };
            if let Some((root, What::Item(key))) = w.what(&it.root, &What::Item(it.key.clone())) {
                (it.root, it.key) = (root.to_path_buf(), key);
            }
            it.dir = dir;
            true
        };
        if let Some((it, _)) = &mut self.running {
            it.followed |= follow(it);
        }
        for it in &mut self.waiting {
            follow(it);
        }
    }

    /// The items in `dirs` are in the trash: those waiting aren't looked up any more.
    pub(super) fn trashed(&mut self, dirs: &[PathBuf]) {
        self.waiting.retain(|it| !dirs.contains(&it.dir));
    }

    /// The next one's turn, unless one is under way.
    fn next(&mut self) {
        if self.running.is_some() {
            return;
        }
        let Some(item) = self.waiting.pop_front() else { return };
        let (root, key) = (item.root.clone(), item.key.clone());
        let job = Job::spawn("library-complete", move || {
            let net = platform::net();
            match Project::open(&root, crate::brand::PROJECT_FILE) {
                Ok(p) => {
                    let mut lib = scan::scan(&p);
                    Ingest::new(&mut lib, network::services(&net, None)).complete(&key, false)
                }
                Err(e) => Err(AddError::Failed(e)),
            }
        });
        self.running = Some((item, job));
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
    c.waiting.push_back(Item { window: s.library.me, dir, key, root, followed: false });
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
            let Some(r) = c.running.as_ref().and_then(|(_, job)| job.poll()) else { return };
            let Some((mut item, _)) = c.running.take() else { return };
            let r = r.unwrap_or_else(|e| Err(AddError::Failed(e)));
            if std::mem::take(&mut item.followed) && matches!(r, Err(AddError::Failed(_))) {
                c.waiting.push_front(item);
                return c.next();
            }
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
                // Nothing went wrong when a switch is off: which one is what to say.
                let off = matches!(&e, AddError::Failed(e) if e.code == NetErrorKind::SwitchedOff.code());
                let why = match e {
                    AddError::Duplicate { key: other, .. } | AddError::OtherVersion { key: other, .. } => t::library_duplicate(&other),
                    AddError::Failed(e) => super::why::why(&e),
                };
                tracing::warn!("couldn't complete {}: {why}", dir.display());
                let (title, details) = if off { (why, None) } else { (t::library_couldnt_complete(&key), Some(why)) };
                self.tell(window, News::Failed(Failed { title, details, shown: false }));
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
    let (Some(new), Some(item)) = (suggested(s), s.library.selected_item()) else { return };
    let (dir, old) = (item.dir.clone(), item.key.clone());
    let mut key = Typed::new(old);
    key.edit = rune::TextEdit::new(&new);
    key.edit.set_selection(new.len(), new.len());
    s.library.edits.open(&dir, fields::What::Key, key);
    fields::commit_key(s, &dir, tx);
}

/// Keep the key: the offer goes, for good (the marker comes off `metadata.toml`).
pub fn dismiss(s: &mut App, _tx: &mut Tx) {
    let Some(dir) = s.library.selected_item().map(|i| i.dir.clone()) else { return };
    let done = lanti_library::edit::set_provisional_key(&dir, false);
    fields::edited(s, &dir, done);
}
