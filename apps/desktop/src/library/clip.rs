//! Cut, copy and paste of items and collections (`lanti_library::transfer` does the work).
//!
//! What they act on: the sidebar's collection when the keyboard is on its row, else the table's
//! selection (`super::targets`). Paste goes into the collection picked in the sidebar (none, or
//! a tag: the project's top level), in the project shown, so an item copied in one project is
//! pasted in another after switching to it.
//!
//! Copy and Cut also put the items' BibTeX on the system clipboard as text, so pasting in an
//! editor gives their entries. How the app knows, on Paste, that the clipboard is still its own:
//! it remembers the exact text it put there, and a paste whose text is that text (and no files)
//! is its own; any other paste is someone else's (a DOI, BibTeX from a web page) and is today's
//! Add. A paste that isn't ours also drops what was cut: the person copied something else since.
//! The text is compared whole, not hashed or tagged: what's on the clipboard is plain text, as
//! every other program sees it, and a clipboard manager that hands the same text back is still
//! pasting the same items. The one false match is someone copying exactly the same BibTeX from
//! elsewhere, which would paste the same items: those, by the same rules.
//!
//! What was cut shows dimmed in the table until it's pasted, or until the cut is dropped: Escape,
//! another Copy or Cut, or a paste of something else. Cut in one window, it can be pasted in
//! another, as the clipboard is every window's. A cut pastes once; a copy can be pasted
//! again (the second time the paper is in that project already, and says so).

use super::back::{Back, News};
use super::{Failed, Pick, notice};
use crate::app::App;
use crate::windows::Id;
use lanti_library::transfer::{self, Mode, Options, Report, Status, What};
use lanti_library::Project;
use reader_i18n::t;
use rune::Tx;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

/// What Copy or Cut took, until it's pasted or dropped.
pub struct Held {
    mode: Mode,
    /// The project it is in.
    root: PathBuf,
    what: Vec<What>,
    /// The items' folders: dimmed while cut.
    dirs: HashSet<PathBuf>,
    /// The text put on the system clipboard: a paste of exactly this is ours.
    text: String,
}

/// A paste under way on a thread, until it lands.
struct Going {
    window: Id,
    mode: Mode,
    from: PathBuf,
    to: PathBuf,
    /// Where it went, as the notice names it.
    place: String,
    rx: Receiver<Result<Report, lanti_library::Error>>,
}

#[derive(Default)]
pub struct Clip {
    held: Option<Held>,
    going: Option<Going>,
    /// Paste was asked for again, in this window, while one was under way.
    again: Option<Id>,
}

/// Cut and Copy can run: the library shows a project and nothing is being typed in.
pub fn can_take(s: &App) -> bool {
    super::can_add(s) && !s.settings.open && s.library.field.is_none() && s.library.key_edit.is_none() && s.library.tag.is_none() && s.library.ingest.field.is_none() && s.library.collections.naming.is_none()
}

pub fn cut(s: &mut App, tx: &mut Tx) {
    let coll = s.library.collections.focused.clone();
    take(s, tx, Mode::Move, coll);
}

pub fn copy(s: &mut App, tx: &mut Tx) {
    let coll = s.library.collections.focused.clone();
    take(s, tx, Mode::Copy, coll);
}

/// The row menu's Cut and Copy: the table's selection, wherever the keyboard is.
pub(super) fn cut_selection(s: &mut App, tx: &mut Tx) {
    take(s, tx, Mode::Move, None);
}

pub(super) fn copy_selection(s: &mut App, tx: &mut Tx) {
    take(s, tx, Mode::Copy, None);
}

/// Cut or Copy of the sidebar's collection `path` (its row's menu).
pub(super) fn take_collection(s: &mut App, tx: &mut Tx, mode: Mode, path: String) {
    take(s, tx, mode, Some(path));
}

/// Cut (`Move`) or Copy: the collection `coll`, else the table's selection, held, and its BibTeX
/// on the clipboard.
fn take(s: &mut App, tx: &mut Tx, mode: Mode, coll: Option<String>) {
    if tx.text_focused() || !can_take(s) {
        return;
    }
    let Some(root) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    let (what, items, words) = match coll {
        Some(path) => {
            let items = super::collections::items_under(s, &path);
            let name = path.rsplit('/').next().unwrap_or(&path).to_string();
            let words = if mode == Mode::Move { t::library_cut_collection(&name) } else { t::library_copied_collection(&name) };
            (vec![What::Collection(path.split('/').map(str::to_string).collect())], items, words)
        }
        None => {
            let items = super::targets(s);
            if items.is_empty() {
                return;
            }
            let n = items.len() as u64;
            let words = if mode == Mode::Move { t::library_cut_items(n) } else { t::library_copied_items(n) };
            (items.iter().map(|i| What::Item(i.key.clone())).collect(), items, words)
        }
    };
    let read: Result<Vec<String>, String> = items.iter().map(|i| i.read_bib().map(|(text, _)| text.trim_end().to_string()).map_err(|e| format!("{}: {}", i.key, super::why::why_at(&e)))).collect();
    let dirs: HashSet<PathBuf> = items.iter().map(|i| i.dir.clone()).collect();
    let mut text = match read {
        Ok(texts) => texts.join("\n\n"),
        Err(e) => {
            s.library.failed = Some(Failed { title: t::library_couldnt_copy_bibtex().to_string(), details: Some(e), shown: false });
            return;
        }
    };
    // An empty collection has no BibTeX: its path, so the clipboard still holds something that
    // is ours to recognise.
    if text.is_empty() {
        if let Some(What::Collection(p)) = what.first() {
            text = p.join("/");
        }
    } else {
        text.push('\n');
    }
    tx.copy(text.clone());
    s.library.back.clip.borrow_mut().held = Some(Held { mode, root, what, dirs, text });
    s.library.back.redraw();
    notice::show(s, words, None);
}

/// Whether the item in `dir` is cut and waiting to be pasted: the table shows it dimmed.
pub fn dims(s: &App, dir: &Path) -> bool {
    s.library.back.clip.borrow().held.as_ref().is_some_and(|h| h.mode == Mode::Move && h.dirs.contains(dir))
}

impl Clip {
    /// A paste is under way (a headless `--settle` waits for it).
    pub fn busy(&self) -> bool {
        self.going.is_some()
    }
}

/// Paste in a menu can run: something Copy or Cut took waits, none being pasted.
pub fn can_paste(s: &App) -> bool {
    super::can_add(s) && {
        let c = s.library.back.clip.borrow();
        c.held.is_some() && c.going.is_none()
    }
}

/// Something is cut (Escape drops it).
pub fn has_cut(s: &App) -> bool {
    super::shown(s) && s.library.back.clip.borrow().held.as_ref().is_some_and(|h| h.mode == Mode::Move)
}

/// Escape: the cut dropped, its rows no longer dimmed. The clipboard keeps the text.
pub fn drop_cut(s: &mut App, _tx: &mut Tx) {
    s.library.back.clip.borrow_mut().held.take_if(|h| h.mode == Mode::Move);
    s.library.back.redraw();
}

/// Edit ▸ Paste: the clipboard read, as Ctrl/Cmd+V does (`paste`).
pub fn paste_command(_s: &mut App, tx: &mut Tx) {
    tx.request_paste();
}

/// A paste on the library: when it's what Copy or Cut put on the clipboard, paste those here
/// and say true; otherwise false (the caller adds what was pasted), and a cut is dropped.
pub fn paste(s: &mut App, content: &rune::ClipboardContent) -> bool {
    {
        let mut c = s.library.back.clip.borrow_mut();
        let Some(h) = &c.held else { return false };
        if !content.files().is_empty() || content.text() != h.text {
            c.held = None;
            drop(c);
            s.library.back.redraw();
            return false;
        }
        // One at a time: a second Paste before the first lands runs once it has.
        if c.going.is_some() {
            c.again = Some(s.library.me);
            return true;
        }
    }
    start(s);
    true
}

/// The held items pasted into the collection picked, on a thread.
pub(super) fn start(s: &App) {
    let mut c = s.library.back.clip.borrow_mut();
    let Some(h) = &c.held else { return };
    let Some(to) = s.library.data.as_ref().map(|d| d.lib.project.root.clone()) else { return };
    let collection: Vec<String> = match &s.library.pick {
        Pick::Collection(c) => c.split('/').map(str::to_string).collect(),
        _ => Vec::new(),
    };
    let place = collection.last().cloned().unwrap_or_else(|| s.library.back.name_of(&to));
    let (mode, from, what) = (h.mode, h.root.clone(), h.what.clone());
    let (send, rx) = channel();
    let failed = send.clone();
    let (src_root, dst_root) = (from.clone(), to.clone());
    let spawned = crate::background::spawn("library-paste", move || {
        let r = (|| {
            let marker = crate::brand::PROJECT_FILE;
            let src = lanti_library::scan::scan(&Project::open(&src_root, marker)?);
            let mut dst = if src_root == dst_root { None } else { Some(lanti_library::scan::scan(&Project::open(&dst_root, marker)?)) };
            transfer::transfer(&src, dst.as_mut(), &what, mode, &Options { collection, from: None, dry_run: false })
        })();
        if send.send(r).is_ok() {
            super::wake();
        }
    });
    // No thread: said as the paste failing, never a paste that waits.
    if let Err(e) = spawned {
        drop(failed.send(Err(lanti_library::Error::new("io", e.to_string()))));
    }
    c.going = Some(Going { window: s.library.me, mode, from, to, place, rx });
}

impl Back {
    /// A paste that landed: said in its window, and the projects read again.
    pub(super) fn pump_clip(&self) {
        let (g, r, again) = {
            let mut c = self.clip.borrow_mut();
            let Some(Ok(r)) = c.going.as_ref().map(|g| g.rx.try_recv()) else { return };
            let Some(g) = c.going.take() else { return };
            if g.mode == Mode::Move {
                c.held = None;
            }
            (g, r, c.again.take())
        };
        match r {
            Ok(report) => self.pasted(&g, &report),
            Err(e) => {
                let title = match e.code {
                    "copy_within_project" => t::library_paste_within().to_string(),
                    "into_itself" => t::library_paste_into_itself().to_string(),
                    _ => t::library_couldnt_paste_here().to_string(),
                };
                self.tell(g.window, News::Failed(Failed { title, details: Some(super::why::why(&e)), shown: false }));
            }
        }
        // Folders moved in or out, collections made or gone: read again where they show, keeping
        // what's picked and selected (as the watcher's rescan does).
        self.rescan(&g.to);
        if g.from != g.to {
            self.rescan(&g.from);
        }
        if let Some(w) = again {
            self.tell(w, News::PasteAgain);
        }
        self.redraw();
    }

    fn pasted(&self, g: &Going, report: &Report) {
        let mut done = 0u64;
        let mut already = None;
        let mut failed = Vec::new();
        for r in &report.items {
            match &r.status {
                Status::Done => {
                    done += 1;
                    if !report.same_project {
                        super::remember::carried(self, &g.from, &r.key, &g.to, &r.new_key, g.mode == Mode::Move);
                    }
                }
                Status::Unchanged => {}
                Status::Duplicate { key, .. } => {
                    already.get_or_insert_with(|| key.clone());
                }
                Status::Failed(e) => failed.push(format!("{}: {}", r.key, super::why::why(e))),
            }
        }
        let project = self.name_of(&g.to);
        // Folders that moved are the app's own doing; tabs on a moved item's files follow it, into
        // another project too (where the scan's hash lookup can't see).
        self.own(report.items.iter().filter(|r| matches!(r.status, Status::Done)).flat_map(|r| [r.from.clone(), r.to.clone()]));
        if g.mode == Mode::Move {
            let moves: Vec<(PathBuf, PathBuf)> = report.items.iter().filter(|r| matches!(r.status, Status::Done)).map(|r| (r.from.clone(), r.to.clone())).collect();
            self.tell_others(None, || News::Moved(moves.clone()));
        }
        let mut words = Vec::new();
        if done > 0 {
            words.push(if g.mode == Mode::Move { t::library_pasted_moved(done, &g.place) } else { t::library_pasted_copied(done, &g.place) });
        }
        if let Some(key) = already {
            words.push(t::library_already_in(&project, &key));
        }
        // By spec 7.2 the same paper is the same PDF or identifier; a title, authors and year alike
        // are said, not refused (as `lib add` does).
        if let Some(r) = report.items.iter().find(|r| matches!(r.status, Status::Done) && !r.possible_duplicates.is_empty()) {
            words.push(t::library_may_be_same(&r.new_key, &r.possible_duplicates[0]));
        }
        if !words.is_empty() {
            self.tell(g.window, News::Notice(words.join(" "), None));
        }
        if !failed.is_empty() {
            tracing::warn!("couldn't paste: {}", failed.join("; "));
            self.tell(g.window, News::Failed(Failed { title: t::library_couldnt_paste(failed.len() as u64), details: Some(failed.join("\n")), shown: false }));
        }
    }
}
