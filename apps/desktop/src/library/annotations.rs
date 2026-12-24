//! A library attachment open in a tab (spec 5, 6): its annotations live in the item's
//! `annotation.jsonc`, written the moment one is added, changed or deleted, and the PDF is never
//! written. Everything else about the tab is the reader's.
//!
//! The file's annotations are drawn as the editor's own marks, so they look, pick, hover and
//! open as upstream's do: each becomes the markup operation the tools would make, laid over the
//! document as the editor's layer (`EditDoc::set_layer`), which undo replays around and saving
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

use crate::app::App;
use crate::windows;
use reader_i18n::t;
use lanti_library::annotate;
use lanti_library::item::{ANNOTATION_FILE, ASSETS_DIR};
use lanti_library::{Annotation, AnnotationFile, Json, whereabouts};
use lanti_library_pdf::markup::{self as records, PageMap, space_of};
use lanti_library_pdf::own;
use lanti_library_pdf::quote::context;
use reader_ops::edit::annots::Markup;
use reader_ops::edit::{EditDoc, Op, OpResult};
use reader_ops::pdf::Ref;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

/// A tab showing a library attachment.
pub struct Mode {
    /// The attachment, as the tab opened it: the tab is in library mode while its path is this.
    pub path: PathBuf,
    /// The item's folder, its key and the attachment's name in it.
    pub dir: PathBuf,
    pub key: String,
    pub file: String,
    pub shown: Drawn,
    /// The root of the project it is in, and the paths from there of the files with its bytes
    /// while it was in place, once that project was read: how it is found again (`check_moved`).
    root: Option<PathBuf>,
    copies: Option<Vec<PathBuf>>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The PDF's own annotations, once read, and what reads them (the attachment never changes, so
    /// again only when others are hidden: the ones known stay meanwhile).
    own: Option<Arc<[Own]>>,
    reading_own: Option<Arc<OnceLock<Arc<[Own]>>>>,
    /// Whether it has any, for the command that copies them: looked for on a thread as soon as the
    /// paper shows, `own` being read only for the list.
    any_own: Option<Arc<OnceLock<bool>>>,
    /// The list's comment being typed, and the name it's filtered by.
    pub typing: Option<super::annotation_list::Typing>,
    pub filter: Option<String>,
    /// The tools that change the PDF are out (`edit_mode`).
    pub tools: bool,
    /// What its boxes are drawn around, for the list.
    pub areas: super::areas::Areas,
}

/// What a tab shows of its annotations, for another view of the document to show the same
/// (documents.rs): the layer they are drawn as goes with the editor. What each view can undo stays
/// its own.
#[derive(Clone, Default)]
pub struct Drawn {
    /// This attachment's annotations as the file has them now (the file's order: by page, then
    /// top to bottom), and the file's text they were read from.
    pub list: Rc<[Annotation]>,
    text: Option<Rc<str>>,
    /// The PDF's own annotations that aren't shown, by the names the file has for them: they were
    /// brought into it (`AnnotationFile::hidden`).
    hidden: Rc<[String]>,
    /// Why the file can't be read (it doesn't parse, or is a newer version), or that the item's
    /// folder is gone: nothing is written to it then, and the list says so.
    pub error: Option<String>,
    /// The attachment isn't where the tab opened it (its folder renamed, moved or deleted from
    /// outside): looked for again, by its content hash, each time the library reads items.
    pub gone: bool,
    /// The layer's annotations.
    refs: Rc<[Known]>,
    /// Where the attachment's pages are in the edited document when the layer was last drawn,
    /// and the editor's revision then: deleting, inserting or moving pages draws it again.
    pages: Option<(u64, PageMap)>,
    /// There is a layer (one lost with its editor is drawn again).
    layer: bool,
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
}

impl Step {
    fn of(id: &str, before: Option<Annotation>, after: Option<Annotation>) -> Step {
        Step { id: id.to_string(), before, after, at: 0 }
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

/// Refuse to write `path` when it is a library attachment (spec 4.6: never changed once added):
/// every save and replace the app makes passes here (`files`).
pub fn guard(path: &Path) -> std::io::Result<()> {
    attachment_of(path).is_none().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::PermissionDenied, t::library_attachment_read_only()))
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
pub fn active(s: &App) -> bool {
    s.tab().is_some() && mode(s, s.active).is_some()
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
        any_own: None,
        typing: None,
        filter: None,
        tools: false,
        areas: super::areas::Areas::default(),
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
    (m.own, m.reading_own, m.any_own) = (None, None, None);
    // The document's own history starts again: what's left to undo here comes before all of it.
    for step in m.undo.iter_mut().chain(&mut m.redo) {
        step.at = 0;
    }
    let id = s.tabs[i].id;
    super::remember::reloaded(s, id);
    reload(s, i, true);
}

/// The annotation file of the item in `dir` was written by something else in this app.
pub(super) fn written(s: &mut App, dir: &Path) {
    for i in 0..s.tabs.len() {
        if mode(s, i).is_some_and(|m| m.dir == dir) {
            reload(s, i, false);
        }
    }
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
        m.shown = d;
    }
}

/// Tab `i`'s document is at `path` now: its item moved, or it was saved as a copy.
pub fn renamed(s: &mut App, i: usize, path: &Path) {
    if mode(s, i).is_some() && attachment_of(path).is_some() {
        retarget(s, i, path.to_path_buf());
    } else {
        s.tabs[i].path = path.to_path_buf();
        s.tabs[i].edit.library = None;
    }
}

// ---- Following the item when its folder moves ----

/// The item folder `from` is `to` now (its key renamed here: `rename::RenamePlan`), its files
/// renamed by `moves` (old name, new name): every tab showing one of its files goes on there,
/// with its view, its undo and its place as they were.
pub fn moved(s: &mut App, from: &Path, to: &Path, moves: &[(String, String)]) {
    for i in 0..s.tabs.len() {
        let Ok(rel) = s.tabs[i].path.strip_prefix(from) else { continue };
        let name = rel.to_string_lossy().into_owned();
        let name = moves.iter().find(|(a, _)| *a == name).map_or(name, |(_, b)| b.clone());
        retarget(s, i, to.join(name));
    }
}

/// Tab `i` shows the file at `path` now, the same bytes under another name: its path, its title
/// when that's the file's name, its library mode and its remembered place follow; the document,
/// already read, stays open as it is.
fn retarget(s: &mut App, i: usize, path: PathBuf) {
    let tab = &mut s.tabs[i];
    let was = tab.edit.library.as_ref().is_some_and(|m| m.path == tab.path);
    let old = std::mem::replace(&mut tab.path, path.clone());
    if old.file_name().is_some_and(|n| n.to_string_lossy() == tab.title) {
        tab.title = path.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    }
    let id = tab.id;
    let place = was.then(|| attachment_of(&path)).flatten();
    if let (Some((dir, file)), Some(m)) = (&place, tab.edit.library.as_mut()) {
        m.path.clone_from(&path);
        m.dir.clone_from(dir);
        m.key = dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
        m.file.clone_from(file);
        (m.root, m.copies) = (root_of(dir), None);
        (m.shown.error, m.shown.gone, m.shown.text) = (None, false, None);
    } else if was {
        tab.edit.library = None;
    }
    super::remember::moved(s, id, &old, &path);
    // What another app writes there now is what the tab follows.
    #[cfg(feature = "fs")]
    s.watcher.follow(&mut s.tabs[i], crate::files::watch::Stamp::read(&path));
    if place.is_some() {
        reload(s, i, true);
        s.library.tabs.rev = None;
    }
    s.mark_dirty();
}

/// Tabs whose attachment isn't where they opened it (its folder renamed or moved from outside,
/// by `lib rename` or a file manager): followed to where it went in its own project, known by its
/// content hash (`whereabouts`); otherwise the tab says its item is gone and writes nothing, until
/// it is back. Runs when an open project's items are read again, and when the watcher sees a tab's
/// files change.
fn check_moved(s: &mut App) {
    // `Mode::root` is the real path; an open project's root may be spelled otherwise.
    let projects: Vec<_> = s.library.back.projects().into_iter().filter_map(|(root, data)| Some((root.canonicalize().ok()?, data))).collect();
    for i in 0..s.tabs.len() {
        let Some(m) = mode(s, i) else { continue };
        let hash = super::remember::tab_hash(s, s.tabs[i].id);
        let known = m.root.as_ref().and_then(|r| projects.iter().find(|(root, _)| root == r)).zip(hash);
        if m.path.exists() {
            let copies = known.map(|((_, data), hash)| whereabouts::copies(&data.lib, hash));
            let back = m.shown.gone;
            let Some(m) = mode_mut(s, i) else { continue };
            if copies.is_some() {
                m.copies = copies;
            }
            if back {
                (m.shown.error, m.shown.gone, m.shown.text) = (None, false, None);
                reload(s, i, true);
                s.mark_dirty();
            }
            continue;
        }
        let went = known.zip(m.copies.as_ref()).and_then(|(((root, data), hash), before)| Some(root.join(whereabouts::went(&data.lib, hash, before)?)));
        if let Some(path) = went {
            retarget(s, i, path);
            continue;
        }
        let Some(m) = mode_mut(s, i).filter(|m| !m.shown.gone) else { continue };
        m.shown.gone = true;
        m.shown.error = Some(t::library_item_gone().to_string());
        m.shown.list = Rc::default();
        m.shown.text = None;
        draw(s, i);
        s.mark_dirty();
    }
}

/// Items moved by a paste (`clip`), (from, to) folders: the tabs on their files follow them, in
/// another project too (`check_moved` looks only in the one they were in).
pub fn follow(s: &mut App, moves: &[(PathBuf, PathBuf)]) {
    for i in 0..s.tabs.len() {
        let path = s.tabs[i].path.clone();
        if path.exists() {
            continue;
        }
        if let Some(to) = moves.iter().find_map(|(from, to)| path.strip_prefix(from).ok().map(|rest| to.join(rest))) {
            retarget(s, i, to);
        }
    }
}

/// The items in `dirs` went to the trash: the tabs showing their files close.
pub fn trashed(s: &mut App, dirs: &[PathBuf]) {
    let ids: Vec<u64> = s.tabs.iter().filter(|t| dirs.iter().any(|d| t.path.starts_with(d))).map(|t| t.id).collect();
    for id in ids {
        // A comment being typed there goes with its item: it doesn't hold the tab open.
        if let Some(m) = s.tabs.iter_mut().find(|t| t.id == id).and_then(|t| t.edit.library.as_mut()) {
            m.typing = None;
        }
        s.close_tab_id(id);
    }
}

/// Read the file again; when it changed (or `force`), draw it again. A write of this tab's own
/// reads back the text it left, so it draws nothing.
fn reload(s: &mut App, i: usize, force: bool) {
    if mode(s, i).is_none_or(|m| m.shown.gone) {
        return;
    }
    if read(s, i, None) || force {
        draw(s, i);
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
            m.shown.error = Some(super::why::why_io(&path, e));
            return false;
        }
    };
    if text.as_deref() == m.shown.text.as_deref() && m.shown.error.is_none() {
        return false;
    }
    let parsed = text.as_deref().map_or_else(|| Ok(AnnotationFile::new()), AnnotationFile::parse);
    m.shown.text = text.map(Rc::from);
    let was = m.shown.error.take().is_some();
    let mut rehidden = false;
    let list = match parsed {
        Ok(f) => {
            let hidden = f.hidden(&m.file);
            if !hidden.iter().eq(m.shown.hidden.iter()) {
                rehidden = true;
                m.shown.hidden = hidden.into_iter().map(str::to_string).collect();
                (m.reading_own, m.any_own) = (None, None);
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
    was || rehidden || m.shown.error.is_some() || !old.iter().filter(others).eq(m.shown.list.iter().filter(others))
}

/// What tab `i` shows of its annotations, drawn again from `list`: the layer replaced, the
/// picked annotation kept if it's still there. Each is drawn on the page its page of the
/// attachment is now (`records::layer_ops`), so deleting, inserting or moving pages in the tab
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
    let (file, list, hidden) = (m.file.clone(), Rc::clone(&m.shown.list), Rc::clone(&m.shown.hidden));
    let Some(ed) = crate::edit::editor_at(s, i) else { return };
    let ops = records::layer_ops(&ed.doc, &list, &file, &hidden.iter().map(String::as_str).collect::<Vec<_>>());
    let pages: Vec<usize> = ops.iter().map(|(_, op)| if let Op::AddMarkup { page, .. } = op { *page } else { 0 }).collect();
    let (ids, ops): (Vec<String>, Vec<Op>) = ops.into_iter().unzip();
    let n = ops.len();
    let results = match ed.doc.set_layer(ops) {
        Ok(r) => r,
        Err(e) => {
            s.edit.error = Some(t::library_couldnt_save_annotation(e));
            return;
        }
    };
    let map = (ed.doc.revision(), PageMap::of(&ed.doc));
    let refs: Rc<[Known]> = results.into_iter().zip(ids).zip(pages).filter_map(|((r, id), page)| match r {
        Ok(OpResult::Annot(r)) => Some((r, id.into(), page)),
        _ => None,
    }).collect();
    let Some(m) = mode_mut(s, i) else { return };
    let old = std::mem::replace(&mut m.shown.refs, Rc::clone(&refs));
    (m.shown.layer, m.shown.pages) = (n > 0, Some(map));
    // The picked annotation by its id: objects are numbered by their place in the file.
    if i == s.active
        && let Some((page, r)) = s.edit.mk.picked
        && EditDoc::in_layer(r)
    {
        let id = old.iter().find(|(x, ..)| *x == r).map(|(_, id, _)| id);
        s.edit.mk.picked = id.and_then(|id| refs.iter().find(|(_, x, p)| x == id && *p == page).or_else(|| refs.iter().find(|(_, x, _)| x == id))).map(|(r, _, p)| (*p, *r));
    }
    crate::edit::show(s, i);
    if s.trace {
        super::trace(format_args!("{:>7.1} ms library annotations drawn: {n} in {:.1} ms", crate::app::process_ms(), t0.elapsed().as_secs_f32() * 1000.0));
    }
}

/// The pages moved since the layer was drawn (an edit or an undo deleted, inserted or moved
/// some): the layer is drawn again on the pages they are now. The map is worked out only when
/// the editor's revision changed.
fn pages_moved(s: &mut App, i: usize) -> bool {
    let Some(rev) = s.tabs[i].edit.editor.as_ref().map(|e| e.doc.revision()) else { return false };
    let Some(m) = mode(s, i) else { return false };
    let Some((seen, map)) = &m.shown.pages else { return false };
    if *seen == rev {
        return false;
    }
    let now = s.tabs[i].edit.editor.as_ref().map(|e| PageMap::of(&e.doc));
    let moved = now.as_ref().is_some_and(|now| !now.same(map));
    if let (Some(m), Some(now)) = (mode_mut(s, i), now) {
        m.shown.pages = Some((rev, now));
    }
    moved
}

// ---- The tools' operations ----

/// What `intercept` did with an operation.
pub enum Routed {
    /// It was an annotation's: written to the file (or refused), and this is its result.
    Done(Option<OpResult>),
    /// Not one: it goes into the history as on any document.
    Pass(Box<Op>),
}

/// An operation the tools made on tab `i`: in library mode, a mark, note or ink stroke added,
/// changed or deleted goes to the file; a change to the PDF's own annotations is refused.
pub fn intercept(s: &mut App, i: usize, op: Op) -> Routed {
    if mode(s, i).is_none() {
        return Routed::Pass(Box::new(op));
    }
    match op {
        // A mark on a page the attachment doesn't have (inserted from another file, or blank)
        // has no place in its file: it is the edited copy's, like any page edit.
        Op::AddMarkup { page, markup, .. } if original_page(s, i, page).is_some() => Routed::Done(add(s, i, page, markup)),
        Op::EditMarkup { page, annot, markup, date } if EditDoc::in_layer(annot) => Routed::Done(edit(s, i, page, annot, markup, date)),
        Op::DeleteAnnots { items } => {
            let (ours, rest): (Vec<_>, Vec<_>) = items.into_iter().partition(|(_, r)| EditDoc::in_layer(*r));
            let (theirs, rest): (Vec<_>, Vec<_>) = rest.into_iter().partition(|(_, r)| !r.is_new());
            if !theirs.is_empty() {
                s.edit.error = Some(t::library_attachment_read_only().to_string());
            }
            // By their ids: deleting one may draw the rest again, as other objects.
            let ids: Vec<Rc<str>> = ours.into_iter().filter_map(|(_, r)| id_of(s, i, r)).collect();
            for id in ids {
                remove(s, i, &id);
            }
            if rest.is_empty() { Routed::Done(None) } else { pass(s, i, Op::DeleteAnnots { items: rest }) }
        }
        Op::EditMarkup { annot, .. } | Op::SetAnnotRect { annot, .. } | Op::TurnStamp { annot, .. } | Op::StampOpacity { annot, .. } if !annot.is_new() || EditDoc::in_layer(annot) => {
            s.edit.error = Some(t::library_attachment_read_only().to_string());
            Routed::Done(None)
        }
        op => pass(s, i, op),
    }
}

/// An edit of the document's own: what this module could redo goes with what the history could.
fn pass(s: &mut App, i: usize, op: Op) -> Routed {
    if let Some(m) = mode_mut(s, i) {
        m.redo.clear();
    }
    Routed::Pass(Box::new(op))
}

/// Writes a change to annotation `id` to tab `i`'s file and takes in the file as that left it: every
/// change this tab makes to it comes through here. It can be undone from here, and ends what could
/// be redone (here and in the history). `None` when it wasn't written, with why said.
fn change<T>(s: &mut App, i: usize, write: impl FnOnce(&Path) -> lanti_library::Result<T>, step: impl FnOnce(T) -> Step) -> Option<Redraw> {
    if refused(s, i) {
        return None;
    }
    let done = match write(&mode(s, i)?.dir) {
        Ok(d) => d,
        Err(e) => {
            s.edit.error = Some(t::library_couldnt_save_annotation(super::why::why(&e)));
            return None;
        }
    };
    s.edit.error = None;
    let at = s.tabs[i].edit.editor.as_mut().map_or(0, |e| {
        e.doc.forget_redo();
        e.doc.history().len()
    });
    let step = Step { at, ..step(done) };
    let others = read(s, i, Some(&step.id));
    let m = mode_mut(s, i)?;
    m.redo.clear();
    m.undo.push(step);
    Some(if others || rearranged(s, i) { Redraw::All } else { Redraw::One })
}

/// What of the layer a change leaves to be drawn.
#[derive(PartialEq, Eq)]
enum Redraw {
    /// The annotation that was changed, on the page it's on.
    One,
    /// Everything: something else in the file changed too, or the annotation may show on more than
    /// one page (they aren't the attachment's in its order).
    All,
}

/// Tab `i`'s pages aren't the attachment's in its order.
fn rearranged(s: &App, i: usize) -> bool {
    s.tabs.get(i).and_then(|t| t.edit.editor.as_ref()).is_some_and(|e| !PageMap::of(&e.doc).identity())
}

/// The layer gets `op` too, and shows it: what the file now has, drawn without drawing the rest
/// again. `known` puts right which object is which annotation, before the other views of the
/// document are handed it (`edit::show`).
fn push(s: &mut App, i: usize, op: Op, known: impl FnOnce(&mut Vec<Known>, &OpResult)) -> Option<OpResult> {
    let r = crate::edit::editor_at(s, i)?.doc.push_layer(op);
    if let (Ok(r), Some(m)) = (&r, mode_mut(s, i)) {
        let mut refs = m.shown.refs.to_vec();
        known(&mut refs, r);
        (m.shown.refs, m.shown.layer) = (refs.into(), true);
    }
    crate::edit::show(s, i);
    r.inspect_err(|e| s.edit.error = Some(t::cant_show_edit(e))).ok()
}

/// The attachment's page shown as page `page` of tab `i`'s edited document.
fn original_page(s: &App, i: usize, page: usize) -> Option<usize> {
    match s.tabs.get(i)?.edit.editor.as_ref() {
        Some(ed) => PageMap::of(&ed.doc).original(page),
        None => Some(page),
    }
}

/// Add a mark made on page `page` of the edited document: the file gets it on the attachment's
/// page that is, placed by that page as it is shown now (its crop and rotation).
fn add(s: &mut App, i: usize, page: usize, mut markup: Markup) -> Option<OpResult> {
    let t0 = rune::time::now();
    let file = mode(s, i)?.file.clone();
    let ed = crate::edit::editor_at(s, i)?;
    let map = PageMap::of(&ed.doc);
    let (original, space) = (map.original(page)?, space_of(&ed.doc, page)?);
    // A mark on text records the text (spec 5): the selection's, which it was made from.
    let quote = if records::on_text(&markup.shape) { selected_text(s, i, page) } else { None };
    // Spec 5.1: the name in Settings, if the person gave one; none, no `by`.
    let name = super::user_name();
    let created = lanti_library::time::now_utc();
    markup.author = name;
    let a = records::record(&file, original, &markup, &space, quote, &created);
    let mut id = String::new();
    let redraw = change(s, i, |dir| annotate::insert(dir, a), |done| {
        id = done.annotation.id().unwrap_or_default().to_string();
        Step::of(&id, None, Some(done.annotation))
    })?;
    if s.trace {
        super::trace(format_args!("{:>7.1} ms library annotation {id} written in {:.1} ms", crate::app::process_ms(), t0.elapsed().as_secs_f32() * 1000.0));
    }
    super::tour::marked();
    if redraw == Redraw::All {
        draw(s, i);
        return drawn_as(s, i, &id).map(|(_, r)| OpResult::Annot(r));
    }
    let op = records::add_op(page, markup, &id, created);
    push(s, i, op, |refs, r| {
        if let OpResult::Annot(r) = r {
            refs.push((*r, id.into(), page));
        }
    })
}

/// The selected text on `page` of tab `i`, with its context: what a mark made from it quotes.
fn selected_text(s: &App, i: usize, page: usize) -> Option<(String, String, String)> {
    let tab = s.tabs.get(i)?;
    let sel = tab.view.selection?;
    let tp = tab.doc.as_ref()?.text_page(page).ok()?;
    let mut range = sel.page_range(page, tp.chars.len())?;
    // A selection dragged past a word takes the space after it; the quote is the words.
    let blank = |i: usize| tp.chars.get(i).is_none_or(|c| c.c.is_whitespace());
    while range.start < range.end && blank(range.start) {
        range.start += 1;
    }
    while range.end > range.start && blank(range.end - 1) {
        range.end -= 1;
    }
    Some(context(&tp, range))
}

fn id_of(s: &App, i: usize, r: Ref) -> Option<Rc<str>> {
    mode(s, i)?.shown.refs.iter().find(|(x, _, _)| *x == r).map(|(_, id, _)| Rc::clone(id))
}

fn edit(s: &mut App, i: usize, page: usize, annot: Ref, markup: Markup, date: String) -> Option<OpResult> {
    if refused(s, i) {
        return None;
    }
    let id = id_of(s, i, annot)?;
    let before = mode(s, i)?.shown.list.iter().find(|a| a.id() == Some(&*id))?.clone();
    let space = space_of(&crate::edit::editor_at(s, i)?.doc, page)?;
    let mut after = before.clone();
    records::update(&mut after, &markup, &space);
    if after == before {
        return Some(OpResult::None);
    }
    // The list may be up to a watcher's poll (250 ms) behind another key's change, which stays.
    let write = |dir: &Path| annotate::merge(dir, &id, &before, &after, &lanti_library::time::now_utc());
    let redraw = change(s, i, write, |_| Step::of(&id, Some(before.clone()), Some(after.clone())))?;
    if redraw == Redraw::All {
        draw(s, i);
        return Some(OpResult::None);
    }
    push(s, i, Op::EditMarkup { page, annot, markup, date }, |_, _| {})
}

// ---- From the list ----

/// Set or clear an annotation's comment (the list's edit). False when it wasn't written, with
/// why said.
pub fn set_comment(s: &mut App, i: usize, id: &str, comment: &str) -> bool {
    let comment = comment.trim();
    let write = |dir: &Path| {
        let mut before = None;
        let done = annotate::modify(dir, id, &lanti_library::time::now_utc(), |a| {
            before = Some(a.clone());
            match comment {
                "" => a.unset("comment"),
                c => a.set("comment", Json::Str(c.to_string())),
            }
        })?;
        Ok((before, done.annotation))
    };
    let done = change(s, i, write, |(before, after)| Step::of(id, before, Some(after)));
    if done.is_some() {
        // The words show on the page too (its marker, its card).
        draw(s, i);
    }
    done.is_some()
}

/// Delete an annotation: one not drawn (unlocated) too.
pub fn remove(s: &mut App, i: usize, id: &str) {
    let at = drawn_as(s, i, id);
    let Some(redraw) = change(s, i, |dir| annotate::remove(dir, id, false), |done| Step::of(id, Some(done.annotation), None)) else { return };
    if i == s.active && at.is_some() && s.edit.mk.picked == at {
        s.edit.mk.picked = None;
    }
    match at {
        _ if redraw == Redraw::All => draw(s, i),
        Some((page, r)) => {
            push(s, i, Op::DeleteAnnots { items: vec![(page, r)] }, |refs, _| refs.retain(|(x, ..)| *x != r));
        }
        None => s.mark_dirty(),
    }
}

/// The page and object an annotation is drawn as, when it is.
pub fn drawn_as(s: &App, i: usize, id: &str) -> Option<(usize, Ref)> {
    mode(s, i)?.shown.refs.iter().find(|(_, x, _)| **x == *id).map(|(r, _, p)| (*p, *r))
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

/// The PDF's own annotations, by page, once read (`poll` reads them when the list first shows).
pub fn own(s: &App, i: usize) -> Option<Arc<[Own]>> {
    mode(s, i)?.own.clone()
}

/// Whether the PDF has annotations of its own to copy; false until that's known.
pub fn has_own(s: &App, i: usize) -> bool {
    mode(s, i).and_then(|m| m.any_own.as_ref()?.get().copied()).unwrap_or(false)
}

/// The PDF as it was opened, and those of its annotations that aren't shown.
fn base_of(s: &App, i: usize) -> Option<(reader_core::Document, Rc<[String]>)> {
    let tab = s.tabs.get(i)?;
    let base = tab.edit.editor.as_ref().map(|e| e.base.clone()).or_else(|| tab.doc.clone())?;
    Some((base, mode(s, i).map_or_default(|m| Rc::clone(&m.shown.hidden))))
}

/// Whether the list shows it: not a link, a form field, a reply or something that plays.
fn listed(a: &reader_core::outline::PageAnnot) -> bool {
    a.reply_to.is_none() && !a.is_media() && !matches!(a.subtype.as_str(), "Link" | "Widget" | "Popup")
}

/// Look for the PDF's own annotations on a thread (`has_own`).
fn look_for_own(s: &mut App, i: usize) {
    let Some((base, hidden)) = base_of(s, i) else { return };
    let found = Arc::new(OnceLock::new());
    if let Some(m) = mode_mut(s, i) {
        m.any_own = Some(Arc::clone(&found));
    }
    let hidden: Vec<String> = hidden.to_vec();
    let spawned = crate::background::spawn("library-own-annotations", move || {
        let hidden = own::hidden_places(&base, &hidden.iter().map(String::as_str).collect::<Vec<_>>());
        // `has_markup` first: it is cheap, and most pages have none.
        let any = (0..base.page_count()).any(|p| base.has_markup(p) && base.annots(p).iter().any(|a| !hidden.contains(&(p, a.index)) && listed(a)));
        if found.set(any).is_ok() && any {
            windows::wake();
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("couldn't look for the PDF's own annotations: {e}");
    }
}

/// Read the PDF's own annotations for the list, on a thread: each one's page is read for its text.
fn read_own(s: &mut App, i: usize) {
    let Some((base, hidden)) = base_of(s, i) else { return };
    let read = Arc::new(OnceLock::new());
    if let Some(m) = mode_mut(s, i) {
        m.reading_own = Some(Arc::clone(&read));
    }
    let hidden: Vec<String> = hidden.to_vec();
    let to = Arc::clone(&read);
    let spawned = crate::background::spawn("library-read-own-annotations", move || {
        let hidden = own::hidden_places(&base, &hidden.iter().map(String::as_str).collect::<Vec<_>>());
        let mut out = Vec::new();
        for p in 0..base.page_count() {
            let list = base.annots(p);
            let shown: Vec<_> = list.iter().filter(|a| !hidden.contains(&(p, a.index)) && listed(a)).cloned().collect();
            if shown.is_empty() {
                continue;
            }
            let tp = shown.iter().any(reader_core::outline::PageAnnot::text_mark).then(|| base.text_page(p).ok()).flatten();
            out.extend(shown.into_iter().map(|a| Own { page: p, quote: tp.as_ref().and_then(|tp| reader_core::notes::quote(tp, &a)), annot: a }));
        }
        if to.set(Arc::from(out)).is_ok() {
            windows::wake();
        }
    });
    // Without them the list still has the file's.
    if let Err(e) = spawned {
        tracing::warn!("couldn't read the PDF's own annotations: {e}");
        drop(read.set(Arc::default()));
    }
}

/// What `read_own` read, once it's in. True when it just came.
fn take_own(s: &mut App, i: usize) -> bool {
    let Some(m) = mode_mut(s, i) else { return false };
    let Some(read) = m.reading_own.as_ref().and_then(|r| r.get()).filter(|r| m.own.as_ref().is_none_or(|o| !Arc::ptr_eq(o, r))) else { return false };
    m.own = Some(Arc::clone(read));
    true
}

// ---- Undo and redo ----

/// Undo takes this module's last step back next: it came after this view's last in the history.
pub fn can_undo(s: &App) -> bool {
    let last = s.tabs.get(s.active).and_then(|t| t.edit.editor.as_ref()).map_or(0, |e| e.doc.last_step());
    mode(s, s.active).and_then(|m| m.undo.last()).is_some_and(|st| st.at >= last)
}

pub fn can_redo(s: &App) -> bool {
    let next = s.tabs.get(s.active).and_then(|t| t.edit.editor.as_ref()).and_then(|e| e.doc.next_step());
    mode(s, s.active).and_then(|m| m.redo.last()).is_some_and(|st| next.is_none_or(|n| st.at <= n))
}

/// Undo, when it's an annotation's turn: the file gets the annotation back as it was. True when
/// it was this module's step.
pub fn undo(s: &mut App) -> bool {
    step(s, true)
}

pub fn redo(s: &mut App) -> bool {
    step(s, false)
}

fn step(s: &mut App, back: bool) -> bool {
    let i = s.active;
    if !(if back { can_undo(s) } else { can_redo(s) }) {
        return false;
    }
    if refused(s, i) {
        return true;
    }
    let Some(m) = mode_mut(s, i) else { return false };
    let Some(st) = (if back { m.undo.pop() } else { m.redo.pop() }) else { return false };
    let (from, to) = if back { (st.after.as_ref(), st.before.as_ref()) } else { (st.before.as_ref(), st.after.as_ref()) };
    match annotate::put(&m.dir, &st.id, from, to) {
        Ok(()) => {
            if back { m.redo.push(st) } else { m.undo.push(st) }
            s.edit.mk.picked = None;
            reload(s, i, true);
        }
        Err(e) => {
            if back { m.undo.push(st) } else { m.redo.push(st) }
            s.edit.error = Some(t::library_couldnt_save_annotation(super::why::why(&e)));
        }
    }
    true
}

// ---- Saving a page edit as a copy ----

/// Where Save As starts for tab `i`'s document: the item's `assets/` and `<key>-edited.pdf`
/// (spec 6).
pub fn copy_place(s: &App, i: usize) -> Option<(String, PathBuf)> {
    let m = mode(s, i)?;
    // A folder that's gone isn't made again by saving into it.
    if m.shown.gone {
        return None;
    }
    Some((format!("{}-edited.pdf", m.key), m.dir.join(ASSETS_DIR)))
}

/// Save As's dialog for tab `i`, then `then` with the place picked, or `cancelled`: for an attachment it starts
/// in the item's `assets/`. A dialog can't start in a folder that isn't there, so a missing
/// `assets/` is made for it, and taken away again when the dialog is cancelled or the copy went
/// elsewhere and left it empty: the item gets the folder only with a copy in it.
///
/// [`ask_copy`] is the same for a copy that has a name and a title of its own (a signed one).
#[cfg(not(feature = "fs"))]
pub fn ask_save(_: &App, _: usize, tx: &mut rune::Tx, o: rune::FileDialogOptions, then: impl FnOnce(&mut App, crate::files::Target, &mut rune::Tx) + 'static, cancelled: impl FnOnce(&mut App) + 'static) {
    // No library on the web: there is no item folder to start in.
    crate::files::ask_save_or(tx, o, then, cancelled);
}

#[cfg(feature = "fs")]
pub fn ask_save(s: &App, i: usize, tx: &mut rune::Tx, o: rune::FileDialogOptions, then: impl FnOnce(&mut App, crate::files::Target, &mut rune::Tx) + 'static, cancelled: impl FnOnce(&mut App) + 'static) {
    let o = match copy_place(s, i) {
        Some((name, _)) => rune::FileDialogOptions { title: t::library_save_edited_copy().into(), file_name: Some(name), ..o },
        None => o,
    };
    ask_in_assets(s, i, tx, o, then, cancelled);
}

#[cfg(feature = "fs")]
pub fn ask_copy(s: &App, i: usize, tx: &mut rune::Tx, o: rune::FileDialogOptions, then: impl FnOnce(&mut App, crate::files::Target, &mut rune::Tx) + 'static) {
    ask_in_assets(s, i, tx, o, then, |_| {});
}

#[cfg(feature = "fs")]
fn ask_in_assets(s: &App, i: usize, tx: &mut rune::Tx, o: rune::FileDialogOptions, then: impl FnOnce(&mut App, crate::files::Target, &mut rune::Tx) + 'static, cancelled: impl FnOnce(&mut App) + 'static) {
    let Some((_, dir)) = copy_place(s, i) else {
        return crate::files::ask_save_or(tx, o, then, cancelled);
    };
    let made = !dir.exists() && std::fs::create_dir_all(&dir).is_ok();
    let o = rune::FileDialogOptions { directory: Some(dir.clone()), ..o };
    let tidy = {
        let dir = dir.clone();
        move || {
            // Tidying only: an empty `assets/` left behind is harmless, and the save already said
            // what happened to the copy.
            if made
                && std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_none())
                && let Err(e) = std::fs::remove_dir(&dir)
            {
                tracing::debug!("couldn't remove the empty {}: {e}", dir.display());
            }
        }
    };
    tx.save_file(o, move |s: &mut App, result, tx| {
        match result {
            // A copy going into the folder keeps it: the save may be put off (text still being
            // recognised) and write after this returns.
            Ok(Some(path)) if path.starts_with(&dir) => then(s, path, tx),
            Ok(Some(path)) => {
                then(s, path, tx);
                tidy();
            }
            _ => {
                tidy();
                cancelled(s);
            }
        }
    });
}

/// Tab `i`, an attachment, was saved to `to`: it goes on as that copy, opened again, its edits
/// written into it (the file's annotations, drawn over its pages, with them) and its history
/// starting again. True when it was an attachment.
pub fn leaving(s: &App, i: usize, to: &Path) -> bool {
    mode(s, i).is_some_and(|m| m.path != to)
}

// ---- Watching the file ----

/// A file's size and modified time; `None` when there is none.
type Stamp = Option<(u64, SystemTime)>;

/// The files open tabs show (each attachment and its item's annotation file), as last seen, and
/// which of them each window shows.
#[derive(Default)]
struct Watched {
    /// `None` until the watcher has looked since a tab began to show it: its first look counts as a
    /// change, so nothing written between the tab reading the file and that look is missed.
    files: HashMap<PathBuf, Option<Stamp>>,
    shown: HashMap<windows::Id, Vec<PathBuf>>,
    running: bool,
}

static WATCHED: LazyLock<Mutex<Watched>> = LazyLock::new(Mutex::default);

/// The folders whose file changed: each window reads again what it shows.
static CHANGED: windows::Post<PathBuf> = windows::Post::new();

/// How often the watcher looks: a change an agent makes shows within this. A `stat` a file, a
/// few microseconds, so polling costs nothing measurable and needs no platform watcher.
const EVERY: Duration = Duration::from_millis(250);

fn stamp(path: &Path) -> Stamp {
    std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
}

/// What a window's tabs were last looked at for.
#[derive(Default)]
pub struct Followed {
    /// The attachments they show.
    attachments: Vec<PathBuf>,
    /// The revision of the open projects' items (`Back::revision`) at the last `check_moved`.
    rev: Option<u64>,
}

/// Window `id` shows these attachments: they and their annotation files are watched, and only what
/// some window shows is. The attachment is for its going, renamed or moved from outside
/// (`check_moved`).
fn shows(id: windows::Id, attachments: &[PathBuf]) {
    let files: Vec<PathBuf> = attachments.iter().flat_map(|a| [a.with_file_name(ANNOTATION_FILE), a.clone()]).collect();
    let mut w = WATCHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Watched { files: all, shown, running } = &mut *w;
    let before = shown.remove(&id).unwrap_or_default();
    for f in files.iter().filter(|f| !before.contains(f)) {
        all.insert(f.clone(), None);
    }
    if !files.is_empty() {
        shown.insert(id, files);
    }
    all.retain(|f, _| shown.values().any(|of| of.contains(f)));
    if all.is_empty() || std::mem::replace(running, true) {
        return;
    }
    drop(w);
    // It runs as long as the app: stopping it would cost a check every 250 ms for nothing.
    #[expect(clippy::infinite_loop, reason = "the watcher lives as long as the app does; the process ending stops it")]
    let spawned = crate::background::spawn("annotation-watch", || {
        loop {
            std::thread::sleep(EVERY);
            // The files are stat'ed with the lock let go: the UI takes it every frame, and a
            // stat on a slow or network file system can take long.
            let files: Vec<(PathBuf, Option<Stamp>)> = {
                let w = WATCHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                let files = w.files.iter().map(|(f, seen)| (f.clone(), *seen)).collect();
                drop(w);
                files
            };
            let now: Vec<(PathBuf, Stamp)> = files.into_iter().filter_map(|(f, seen)| {
                let now = stamp(&f);
                (seen != Some(now)).then_some((f, now))
            }).collect();
            if now.is_empty() {
                continue;
            }
            let mut w = WATCHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            for (file, stamp) in now {
                // Still watched (the tab may have closed meanwhile).
                let Some(seen) = w.files.get_mut(&file) else { continue };
                *seen = Some(stamp);
                if let Some(dir) = file.parent() {
                    CHANGED.send(dir.to_path_buf());
                }
            }
            // Woken with the lock let go: the UI takes it as soon as it wakes.
            drop(w);
            windows::wake();
        }
    });
    // No thread: changes made from outside show at the next open instead of live, and the next
    // open tries again. Nothing the person did failed, so it isn't put in front of them.
    if let Err(e) = spawned {
        tracing::warn!("couldn't start watching annotation files for outside changes: {e}");
        WATCHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).running = false;
    }
}

pub fn window_closed(id: windows::Id) {
    shows(id, &[]);
}

/// Once a frame: tabs that left library mode (saved as a copy) or lost their layer (the editor
/// opened again) are put right, and files that changed are read again.
pub fn poll(s: &mut App) -> bool {
    super::edit_mode::poll(s);
    let mut changed = super::annotation_list::poll(s);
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
    }
    if !s.library.shown && mode(s, s.active).is_some_and(|m| m.any_own.is_none()) {
        look_for_own(s, s.active);
    }
    if s.edit.nt.open && !s.library.shown {
        if mode(s, s.active).is_some_and(|m| m.reading_own.is_none()) {
            read_own(s, s.active);
        }
        changed |= take_own(s, s.active) | follow_areas(s);
    }
    let shown = || s.tabs.iter().filter_map(|t| t.edit.library.as_ref()).map(|m| &m.path);
    if !shown().map(|p| p.as_os_str()).eq(s.library.tabs.attachments.iter().map(|p| p.as_os_str())) {
        let now: Vec<PathBuf> = shown().cloned().collect();
        shows(s.id, &now);
        s.library.tabs.attachments = now;
    }
    let news = CHANGED.take();
    let rev = Some(s.library.back.revision());
    if !news.is_empty() || s.library.tabs.rev != rev {
        check_moved(s);
        s.library.tabs.rev = rev;
    }
    for dir in news {
        for i in 0..s.tabs.len() {
            if mode(s, i).is_some_and(|m| m.dir == dir) {
                reload(s, i, false);
                changed = true;
            }
        }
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

/// Whether annotation `index` on page `page` of the tab in view is one of a library
/// attachment's own (read-only), rather than one its annotation file draws.
pub fn own_at(s: &App, page: usize, index: usize) -> bool {
    if mode(s, s.active).is_none() {
        return false;
    }
    match s.tab().and_then(|t| t.edit.editor.as_ref()) {
        Some(ed) => reader_ops::edit::annots::at(&ed.doc, page, index).is_none_or(|r| !EditDoc::in_layer(r)),
        None => true,
    }
}

/// Whether the annotation `r` on tab `i` is the PDF's own (read-only in library mode, so it isn't
/// picked to be moved or changed).
pub fn read_only(s: &App, i: usize, r: Ref) -> bool {
    !r.is_new() && mode(s, i).is_some()
}
