//! A library attachment open in a tab (spec 5, 6): its annotations live in the item's
//! `annotation.jsonc`, written the moment one is added, changed or deleted, and the PDF is never
//! written. Everything else about the tab is the reader's.
//!
//! The file's annotations are drawn as the editor's own marks, so they look, pick, hover and
//! open as upstream's do: each becomes the markup operation the tools would make, laid over the
//! document as the editor's layer (`EditDoc::set_layer`), which undo leaves as it is and saving
//! and the recovery journal leave out, since it isn't in the history. A markup operation the tools
//! make on such a tab comes here instead of into the history (`intercept`, from `edit::apply`):
//! it is written to the file, then drawn by pushing the same operation onto the layer. Undo and
//! redo of these are steps of this module's (`undo`, `redo`), taken in turn with the history's
//! by where in it they happened, and write the file back.
//!
//! What isn't an annotation (edit text, redact, sign, crop, fill a form…) is the reader's own
//! edit on the open document: it makes the tab edited, and since the attachment has no place to
//! be saved back to (`has_place`), Save asks where, starting in the item's `assets/`
//! (`ask_save`), and the tab goes on as that copy (`leaving`). Every write the app makes goes
//! through `files`, which refuses an attachment (`guard`).

pub mod areas;
pub mod book;
pub mod edit_mode;
pub mod exchange;
pub mod list;
#[cfg(feature = "ocr-native")]
pub mod ocr;

mod retarget;
mod ops;
mod embedded;
mod save_copy;
mod watch;

pub use retarget::trashed;
pub(super) use retarget::follow_moved;
pub(super) use ops::give_back;
pub use ops::{Routed, can_redo, can_undo, intercept, page_scale, redo, remove, set_comment, undo};
pub use embedded::{has_own, own, own_at, read_only};
#[cfg(feature = "fs")]
pub use save_copy::ask_copy;
pub use save_copy::{ask_save, leaving};
pub use watch::{Followed, window_closed};

use super::backend::jobs::Job;
use super::backend::remember;
use super::errors;
use crate::app::App;
use reader_core::measure::Scale;
use reader_i18n::t;
use lanti_library::item::ANNOTATION_FILE;
use lanti_library::{Annotation, AnnotationFile};
use lanti_library_pdf::markup::{Layer, Placing};
use reader_ops::edit::EditDoc;
use reader_ops::pdf::Ref;
use rune::El;
use rune_kit::Kit;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

/// A tab showing a library attachment.
pub struct Mode {
    /// The attachment, as the tab opened it: the tab is in library mode while its path is this.
    pub(in crate::library) path: PathBuf,
    /// The item's folder, its key and the attachment's name in it.
    pub(in crate::library) dir: PathBuf,
    pub(in crate::library) key: String,
    pub(in crate::library) file: String,
    pub(in crate::library) shown: Drawn,
    /// The root of the project it is in, and the paths from there of the files with its bytes
    /// while it was in place, once that project was read: how it is found again (`check_moved`).
    root: Option<PathBuf>,
    copies: Option<Vec<PathBuf>>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The PDF's own annotations, once read, and what reads them, kept once it has answered (the
    /// attachment never changes, so again only when others are hidden: the ones known stay
    /// meanwhile).
    own: Option<Arc<[Own]>>,
    reading_own: Option<Job<Arc<[Own]>>>,
    /// Whether it has any, for the command that copies them, and what looks for them as soon as
    /// the paper shows, `own` being read only for the list.
    has_own: bool,
    any_own: Option<Job<bool>>,
    /// The list's comment being typed, and the name it's filtered by.
    pub(in crate::library) typing: Option<list::Typing>,
    pub(in crate::library) filter: Option<String>,
    /// The tools that change the PDF are out (`edit_mode`).
    pub(in crate::library) tools: bool,
    /// What its boxes are drawn around, for the list.
    pub(in crate::library) areas: areas::Areas,
    /// The drawing scales set on its pages (from 0) while it is open (`ops::page_scale`).
    scales: HashMap<usize, Option<Scale>>,
    /// A book's: its marks being placed, that they wait for its pages to be known, and its text
    /// being read.
    placing: Option<book::Placing>,
    unplaced: bool,
    reading: Option<Job<()>>,
}

/// What a tab shows of its annotations, for another view of the document to show the same
/// (documents.rs): the layer they are drawn as goes with the editor. What each view can undo stays
/// its own.
#[derive(Clone, Default)]
pub struct Drawn {
    /// This attachment's annotations as the file has them now (the file's order: by page, then
    /// top to bottom), and the file's text they were read from.
    pub(in crate::library) list: Rc<[Annotation]>,
    text: Option<Rc<str>>,
    /// The PDF's own annotations that aren't shown, by the names the file has for them: they were
    /// brought into it (`AnnotationFile::hidden`).
    hidden: Rc<[String]>,
    /// Why the file can't be read (it doesn't parse, or is a newer version), or that the item's
    /// folder is gone: nothing is written to it then, and the list says so.
    pub(in crate::library) error: Option<String>,
    /// The attachment isn't where the tab opened it (its folder renamed, moved or deleted from
    /// outside): looked for again, by its content hash, each time the library reads items.
    pub(in crate::library) gone: bool,
    /// The layer's annotations.
    refs: Rc<[Known]>,
    /// Where the attachment's pages were in the edited document, and how each was shown, when the
    /// layer was last drawn, and the editor's revision then: deleting, inserting, moving, turning
    /// or cropping pages draws it again.
    pages: Option<(u64, Placing)>,
    /// There is a layer (one lost with its editor is drawn again).
    layer: bool,
    /// Where a book's marks are on its pages, and the page each starts on, for the list.
    book: Option<book::Placed>,
    pages_of: Option<Rc<HashMap<String, usize>>>,
}

/// The object an annotation is drawn as, its id and the page of the edited document it is on.
type Known = (Ref, Rc<str>, usize);

/// One change this tab made to the file: the annotation as it was and as it became, and the
/// history's length then (undo takes the later of this and the history's last step first).
struct Step {
    id: String,
    before: Option<Annotation>,
    after: Option<Annotation>,
    at: usize,
    /// Made with the one before it: undone and redone together.
    joined: bool,
}

impl Step {
    fn of(id: &str, before: Option<Annotation>, after: Option<Annotation>) -> Step {
        Step { id: id.to_string(), before, after, at: 0, joined: false }
    }
}

/// One of the PDF's own annotations, as the list shows it (read-only).
#[derive(Clone, Debug)]
pub struct Own {
    pub page: usize,
    pub annot: reader_core::outline::PageAnnot,
    pub quote: Option<String>,
}

/// The item and attachment name of `path`, when it is a library attachment.
pub fn attachment_of(path: &Path) -> Option<(PathBuf, String)> {
    lanti_library::item::attachment_of(path, crate::brand::PROJECT_FILE)
}

/// Refuse to write `path` when it is a library attachment (spec 4.6: never changed once added), or would
/// be an item's own by its name: every save and replace the app makes passes here (`files`).
pub fn guard(path: &Path) -> std::io::Result<()> {
    let may = attachment_of(path).is_none() && lanti_library::item::main_at(path, crate::brand::PROJECT_FILE).is_none();
    may.ok_or_else(|| std::io::Error::new(std::io::ErrorKind::PermissionDenied, t::library_attachment_read_only()))
}

/// Tab `i`'s library mode, while it shows the attachment it opened.
pub fn mode(s: &App, i: usize) -> Option<&Mode> {
    let tab = s.tabs.get(i)?;
    tab.edit.library.as_ref().filter(|m| m.path == tab.path)
}

pub(super) fn mode_mut(s: &mut App, i: usize) -> Option<&mut Mode> {
    let tab = s.tabs.get_mut(i)?;
    tab.edit.library.as_mut().filter(|m| m.path == tab.path)
}

/// The tab in view is a library attachment.
pub fn in_view(s: &App) -> bool {
    s.tab().is_some() && mode(s, s.active).is_some()
}

/// The same, and a PDF, which has tools that change it.
pub fn active(s: &App) -> bool {
    s.tab().is_some_and(|t| t.doc.as_ref().is_none_or(reader_core::Document::is_pdf)) && mode(s, s.active).is_some()
}

// ---- Opening, drawing, reloading ----

/// Tab `id`'s document opened: a library attachment's annotations are read and drawn before its
/// first frame.
pub fn opened(s: &mut App, id: u64) {
    let Some(i) = s.tabs.iter().position(|t| t.id == id) else { return };
    let tab = &mut s.tabs[i];
    let Some((dir, file)) = tab.doc.as_ref().and_then(|_| attachment_of(&tab.path)) else {
        tab.edit.library = None;
        return;
    };
    if tab.edit.library.as_ref().is_some_and(|m| m.path == tab.path) {
        return;
    }
    let key = dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    tab.edit.library = Some(Mode {
        path: tab.path.clone(),
        dir: dir.clone(),
        key,
        file,
        shown: Drawn::default(),
        root: root_of(&dir),
        copies: None,
        undo: Vec::new(),
        redo: Vec::new(),
        own: None,
        reading_own: None,
        has_own: false,
        any_own: None,
        typing: None,
        filter: None,
        tools: false,
        areas: areas::Areas::default(),
        scales: HashMap::new(),
        placing: None,
        unplaced: false,
        reading: None,
    });
    reload(s, i, true);
    // What the project has now, should it move (`poll`).
    s.library.tabs.rev = None;
}

/// The root of the project the item in `dir` is in, as its real path.
fn root_of(dir: &Path) -> Option<PathBuf> {
    lanti_library::Project::find(dir, crate::brand::PROJECT_FILE).ok()?.root.canonicalize().ok()
}

/// Tab `i`'s PDF was replaced from outside (another version added, a `git checkout`) and read
/// again (`edit::reload`): the layer went with the old document, so the annotations are drawn on
/// the new one.
pub fn reloaded(s: &mut App, i: usize) {
    let Some(m) = mode_mut(s, i) else { return };
    (m.shown.refs, m.shown.layer, m.shown.pages) = (Rc::default(), false, None);
    // Another PDF, with annotations of its own.
    (m.own, m.reading_own, m.has_own, m.any_own) = (None, None, false, None);
    // The document's own history starts again: what's left to undo here comes before all of it.
    for step in m.undo.iter_mut().chain(&mut m.redo) {
        step.at = 0;
    }
    let id = s.tabs[i].id;
    remember::reloaded(s, id);
    reload(s, i, true);
}

/// The annotation file of the item in `dir` was written by something else in this app, or outside
/// it: read again in the tabs on it. Whether there are any.
pub(super) fn written(s: &mut App, dir: &Path) -> bool {
    let mut any = false;
    for i in 0..s.tabs.len() {
        if mode(s, i).is_some_and(|m| m.dir == dir) {
            reload(s, i, false);
            any = true;
        }
    }
    any
}

/// Why the last mark on a library paper wasn't kept, or its file can't be read, over the page: the
/// list, which says the latter too, is closed most of the time.
pub fn error_pill(s: &App, k: &Kit) -> Option<El> {
    mode(s, s.active)?;
    let title = s.edit.error.clone()?;
    Some(crate::chrome::error_pill(crate::chrome::Failed { key: "annotation-error", title, about: None, fix: None, details: None, close: |s: &mut App| s.edit.error = None }, k))
}

/// Writes to tab `i`'s annotation file are refused while it can't be read or its item is gone
/// (spec 6): said in the reader's error, true when refused.
fn refused(s: &mut App, i: usize) -> bool {
    let Some(e) = mode(s, i).and_then(|m| m.shown.error.clone()) else { return false };
    s.edit.error = Some(t::library_couldnt_save_annotation(&e));
    true
}

// ---- Several views of one attachment (documents.rs) ----

pub fn drawn(s: &App, i: usize) -> Option<Drawn> {
    Some(mode(s, i)?.shown.clone())
}

pub fn take(s: &mut App, i: usize, drawn: Option<Drawn>) {
    if let (Some(d), Some(m)) = (drawn, mode_mut(s, i)) {
        let old = std::mem::replace(&mut m.shown, d).refs;
        renumbered(s, i, &old);
    }
}

/// Tab `i`'s document is at `path` now: its item moved, or it was saved as a copy.
pub fn renamed(s: &mut App, i: usize, path: &Path) {
    if mode(s, i).is_some() && attachment_of(path).is_some() {
        retarget::retarget(s, i, path.to_path_buf());
    } else {
        s.tabs[i].path = path.to_path_buf();
        s.tabs[i].edit.library = None;
    }
}

/// Read the file again; when it changed (or `force`), draw it again. A write of this tab's own
/// reads back the text it left, so it draws nothing.
fn reload(s: &mut App, i: usize, force: bool) {
    if mode(s, i).is_none_or(|m| m.shown.gone) {
        return;
    }
    if read(s, i, None) || force {
        // The pages' words are the same ones: what the person has selected, to mark or copy, stays.
        let was = (s.tabs[i].view.selection, s.tabs[i].second.as_ref().and_then(|v| v.selection));
        draw(s, i);
        let tab = &mut s.tabs[i];
        tab.view.selection = was.0;
        if let Some(v) = &mut tab.second {
            v.selection = was.1;
        }
    }
}

/// The file as it is now, taken in: the one place that reads it. True when what is drawn isn't
/// what it has any more, `own` aside: the annotation this tab just wrote, which the caller draws.
/// (An agent may have added another since the last look, and the look that follows sees nothing
/// new.)
fn read(s: &mut App, i: usize, own: Option<&str>) -> bool {
    let Some(m) = mode_mut(s, i) else { return false };
    let path = m.dir.join(ANNOTATION_FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            let e = errors::why_io(&path, e);
            if m.shown.error.replace(e.clone()).is_none() {
                s.edit.error = Some(t::library_couldnt_read_annotations(e));
            }
            return false;
        }
    };
    if text.as_deref() == m.shown.text.as_deref() && m.shown.error.is_none() {
        return false;
    }
    let parsed = text.as_deref().map_or_else(|| Ok(AnnotationFile::new()), AnnotationFile::parse);
    m.shown.text = text.map(Rc::from);
    let said = m.shown.error.take();
    let was = said.is_some();
    let mut rehidden = false;
    let list = match parsed {
        Ok(f) => {
            let hidden = f.hidden(&m.file);
            if !hidden.iter().eq(m.shown.hidden.iter()) {
                rehidden = true;
                m.shown.hidden = hidden.into_iter().map(str::to_string).collect();
                (m.reading_own, m.has_own, m.any_own) = (None, false, None);
            }
            f.annotations.into_iter().filter(|a| a.file() == Some(m.file.as_str())).collect()
        }
        // Spec 6: nothing is drawn and nothing written until it reads again; the list says so.
        Err(e) => {
            m.shown.error = Some(e);
            Rc::default()
        }
    };
    let old = std::mem::replace(&mut m.shown.list, list);
    let others = |a: &&Annotation| own.is_none() || a.id() != own;
    let changed = was || rehidden || m.shown.error.is_some() || !old.iter().filter(others).eq(m.shown.list.iter().filter(others));
    let now = m.shown.error.clone();
    match (said.map(t::library_couldnt_read_annotations), now.map(t::library_couldnt_read_annotations)) {
        (None, Some(e)) => s.edit.error = Some(e),
        // It reads again, or can't for another reason.
        (Some(before), now) if s.edit.error.as_ref() == Some(&before) => s.edit.error = now,
        _ => {}
    }
    changed
}

/// What tab `i` shows of its annotations, drawn again from `list`: the layer replaced, the
/// picked annotation kept if it's still there. Each is drawn on the page its page of the
/// attachment is now (`Layer`), so deleting, inserting or moving pages in the tab
/// moves the annotations with them.
fn draw(s: &mut App, i: usize) {
    // Another view drew them already, and they come with its edits (`take`).
    if s.shared.docs.taking() {
        return;
    }
    let t0 = rune::time::now();
    let Some(m) = mode(s, i) else { return };
    if m.shown.list.is_empty() && m.shown.hidden.is_empty() && s.tabs[i].edit.editor.as_ref().is_none_or(|e| e.doc.layer().is_empty()) {
        if let Some(m) = mode_mut(s, i) {
            (m.shown.refs, m.shown.layer) = (Rc::default(), false);
        }
        return;
    }
    let (file, mut list, hidden) = (m.file.clone(), Rc::clone(&m.shown.list), Rc::clone(&m.shown.hidden));
    if book::is(s, i) {
        let Some(placed) = book::place(s, i) else { return };
        list = placed;
    }
    let Some(ed) = crate::edit::editor_at(s, i) else { return };
    let layer = Layer::of(&ed.doc, &list, &file, &hidden.iter().map(String::as_str).collect::<Vec<_>>());
    let drawn = layer.lay(&mut ed.doc);
    let (map, n) = ((ed.doc.revision(), Placing::of(&ed.doc)), ed.doc.layer().len());
    let refs: Rc<[Known]> = drawn.into_iter().map(|d| (d.annot, d.id.into(), d.page)).collect();
    let Some(m) = mode_mut(s, i) else { return };
    let old = std::mem::replace(&mut m.shown.refs, refs);
    (m.shown.layer, m.shown.pages) = (n > 0, Some(map));
    renumbered(s, i, &old);
    crate::edit::show(s, i);
    if s.trace {
        super::trace(format_args!("{:>7.1} ms library annotations drawn: {n} in {:.1} ms", crate::app::process_ms(), t0.elapsed().as_secs_f32() * 1000.0));
    }
}

/// Tab `i`'s annotations are drawn as other objects than `old`: a layer's are numbered by their
/// place in the file. What this window holds of them goes on with the same annotation, by its id:
/// the one picked, and the text box being typed in. One that is gone isn't picked any more, and
/// what was typed in it is kept as a new box.
fn renumbered(s: &mut App, i: usize, old: &[Known]) {
    let Some(refs) = mode(s, i).map(|m| Rc::clone(&m.shown.refs)) else { return };
    let now = |page: usize, r: Ref| {
        let id = old.iter().find(|(x, ..)| *x == r).map(|(_, id, _)| id)?;
        let of = |on: Option<usize>| refs.iter().find(|(_, x, p)| x == id && on.is_none_or(|on| on == *p));
        of(Some(page)).or_else(|| of(None)).map(|(r, _, p)| (*p, *r))
    };
    if i == s.active
        && let Some((page, r)) = s.edit.mk.picked
        && EditDoc::in_layer(r)
    {
        s.edit.mk.picked = now(page, r);
    }
    let tab = s.tabs[i].id;
    if let Some(o) = s.edit.tb.open.as_mut().filter(|o| o.tab == tab)
        && let Some(r) = o.annot.filter(|r| EditDoc::in_layer(*r))
    {
        let at = now(o.page, r);
        o.page = at.map_or(o.page, |(p, _)| p);
        o.annot = at.map(|(_, r)| r);
    }
}

/// The pages moved, turned or were cropped since the layer was drawn (an edit or an undo): the
/// layer is drawn again on the pages as they are now. That is worked out only when the editor's
/// revision changed.
fn pages_moved(s: &mut App, i: usize) -> bool {
    let Some(rev) = s.tabs[i].edit.editor.as_ref().map(|e| e.doc.revision()) else { return false };
    let Some(m) = mode(s, i) else { return false };
    let Some((seen, placing)) = &m.shown.pages else { return false };
    if *seen == rev {
        return false;
    }
    let now = s.tabs[i].edit.editor.as_ref().map(|e| Placing::of(&e.doc));
    let moved = now.as_ref().is_some_and(|now| now != placing);
    if let (Some(m), Some(now)) = (mode_mut(s, i), now) {
        m.shown.pages = Some((rev, now));
    }
    moved
}

/// The page and object an annotation is drawn as, when it is.
pub fn drawn_as(s: &App, i: usize, id: &str) -> Option<(usize, Ref)> {
    mode(s, i)?.shown.refs.iter().find(|(_, x, _)| **x == *id).map(|(r, _, p)| (*p, *r))
}

/// The same on page `page`, for one of a book's that is on several.
fn drawn_on(s: &App, i: usize, id: &str, page: usize) -> Option<(usize, Ref)> {
    mode(s, i)?.shown.refs.iter().find(|(_, x, p)| **x == *id && *p == page).map(|(r, _, p)| (*p, *r)).or_else(|| drawn_as(s, i, id))
}

/// [`drawn_as`] for every annotation drawn in tab `i` at once, by id (the first object drawn
/// for each, as `drawn_as` finds): what a list of them all asks of each row.
pub fn drawn_all(s: &App, i: usize) -> HashMap<Rc<str>, (usize, Ref)> {
    let mut out = HashMap::new();
    for (r, id, p) in mode(s, i).map_or(&[][..], |m| &*m.shown.refs) {
        out.entry(Rc::clone(id)).or_insert((*p, *r));
    }
    out
}

/// Once a frame: tabs that left library mode (saved as a copy) or lost their layer (the editor
/// opened again) are put right, and files that changed are read again.
pub fn poll(s: &mut App) -> bool {
    edit_mode::poll(s);
    let mut changed = list::poll(s);
    for i in 0..s.tabs.len() {
        let tab = &mut s.tabs[i];
        if tab.edit.library.as_ref().is_some_and(|m| m.path != tab.path) {
            tab.edit.library = None;
            changed = true;
        }
        let Some(m) = &tab.edit.library else { continue };
        // Drawn again when the layer was dropped (the editor reopened) or the pages moved.
        let dropped = m.shown.layer && tab.doc.is_some() && tab.edit.editor.as_ref().is_none_or(|e| e.doc.layer().is_empty());
        if dropped || pages_moved(s, i) {
            draw(s, i);
            changed = true;
        }
        changed |= book::poll(s, i);
    }
    book::read_ahead(s);
    if !super::home(s) {
        if mode(s, s.active).is_some_and(|m| m.any_own.is_none()) {
            embedded::look_for_own(s, s.active);
        }
        embedded::take_any(s, s.active);
    }
    if s.edit.nt.open && !super::home(s) {
        if mode(s, s.active).is_some_and(|m| m.reading_own.is_none()) {
            embedded::read_own(s, s.active);
        }
        changed |= embedded::take_own(s, s.active) | follow_areas(s);
    }
    let shown = || s.tabs.iter().filter_map(|t| t.edit.library.as_ref()).map(|m| &m.path);
    if !shown().map(|p| p.as_os_str()).eq(s.library.tabs.attachments.iter().map(|p| p.as_os_str())) {
        let now: Vec<PathBuf> = shown().cloned().collect();
        watch::shows(s.id, &now);
        s.library.tabs.attachments = now;
    }
    let news = watch::FILES.changed();
    let rev = Some(s.library.backend.revision());
    if !news.is_empty() || s.library.tabs.rev != rev {
        retarget::check_moved(s);
        s.library.tabs.rev = rev;
    }
    for dir in news.iter().filter_map(|(file, _)| file.parent()) {
        changed |= written(s, dir);
    }
    if changed {
        s.mark_dirty();
    }
    changed
}

/// The pictures of the boxes in the list that is out (`areas`).
fn follow_areas(s: &mut App) -> bool {
    let density = s.scale.max(1.0);
    let Some(tab) = s.tabs.get_mut(s.active) else { return false };
    let Some(base) = tab.edit.editor.as_ref().map(|e| e.base.clone()).or_else(|| tab.doc.clone()) else { return false };
    tab.edit.library.as_mut().is_some_and(|m| m.areas.follow(&m.shown.list, &base, density))
}
