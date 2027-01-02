//! The documents open in the app, each one however many tabs show it, in one window or several
//! (spec 10). A tab is a view: where it is, its zoom, what's selected. The document
//! (its edits, what's saved, its name) is here as it last was, numbered. A view that changes it
//! hands it back at once (`publish`, from `edit::show`), and one about to change it, or drawing
//! the next frame, first takes up what the others did (`adopt`). All of it happens on the UI
//! thread, one after another, so no view ever edits an older document than the last.
//!
//! The tab's own fields (`Tab::doc`, `TabEdit::editor`) stay where the rest of the app reads
//! them: they are this view's copy, cheap to make (the pages, the sources and the drawn objects
//! are shared).
//!
//! What only one of a document's views may do (journal its edits, save them by itself, follow its
//! file) is done by the one open longest ([`keeps`]).

use crate::app::App;
use crate::edit::Editor;
use crate::edit::reload::Reload;
use crate::edit::text_edit::Manual;
use crate::library::hooks::Drawn;
use crate::windows::Id as Window;
use reader_core::Document;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Every document a tab shows.
#[derive(Default)]
pub struct Documents {
    all: RefCell<BTreeMap<u64, Entry>>,
    next: Cell<u64>,
    /// A view is taking up another's changes: what that shows is no change of its own.
    taking: Cell<bool>,
}

struct Entry {
    /// The tabs showing it, the one open longest first.
    views: Vec<(Window, u64)>,
    /// Grows with every change.
    rev: u64,
    now: Now,
    /// The view something is being typed in, which isn't in the document yet.
    #[cfg(feature = "fs")]
    typing: Option<(Window, u64)>,
}

/// A document as it is now.
#[derive(Clone)]
struct Now {
    path: PathBuf,
    title: String,
    /// As opened, or as the last save that wrote it whole left it: what its edits are made over.
    base: Document,
    /// With its edits: every view shows the same one, so its pages are drawn and read once.
    shown: Document,
    editor: Option<Editor>,
    revs: u64,
    signed: bool,
    untitled: bool,
    discarded: bool,
    damaged: Option<crate::repair::Damaged>,
    /// It has scripts.
    scripts: bool,
    drawn: Option<Drawn>,
    /// Areas marked for redaction and not applied yet, and text blocks split and joined by hand.
    redact: Vec<(usize, [f64; 4])>,
    manual: Vec<Manual>,
}

/// A tab's hold on its document: which, and the change it last saw.
#[derive(Clone, Copy)]
pub struct Link {
    id: u64,
    rev: u64,
    /// What this view's copy was then: another change of its own is handed over by `poll`, if
    /// nothing did sooner.
    mark: Mark,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Mark {
    shown: u64,
    edits: u64,
    saved: u64,
    flags: [bool; 4],
    pending: [usize; 2],
}

impl Mark {
    fn of(s: &App, i: usize) -> Option<Mark> {
        let t = s.tabs.get(i)?;
        let e = &t.edit;
        Some(Mark {
            shown: t.doc.as_ref()?.id(),
            edits: e.rev(),
            saved: e.editor.as_ref().map_or(0, Editor::saved_mark),
            flags: [e.signed, e.untitled, e.discarded, t.damaged.is_some()],
            pending: [e.redact.len(), s.edit.te.manual.get(&t.id).map_or(0, Vec::len)],
        })
    }
}

impl Now {
    fn of(s: &App, i: usize) -> Option<Now> {
        let t = s.tabs.get(i)?;
        let shown = t.doc.clone()?;
        Some(Now {
            path: t.path.clone(),
            title: t.title.clone(),
            base: t.edit.editor.as_ref().map_or_else(|| shown.clone(), |e| e.base.clone()),
            shown,
            editor: t.edit.editor.clone(),
            revs: t.edit.revs(),
            signed: t.edit.signed,
            untitled: t.edit.untitled,
            discarded: t.edit.discarded,
            damaged: t.damaged.clone(),
            scripts: t.js.present,
            drawn: crate::library::hooks::tab_drawn(s, i),
            redact: t.edit.redact.clone(),
            manual: s.edit.te.manual.get(&t.id).cloned().unwrap_or_default(),
        })
    }

    fn dirty(&self) -> bool {
        (self.untitled && !self.discarded) || self.editor.as_ref().is_some_and(Editor::dirty)
    }
}

impl Documents {
    /// A view is taking up another's changes.
    pub fn taking(&self) -> bool {
        self.taking.get()
    }

    fn views(&self, id: u64) -> usize {
        self.all.borrow().get(&id).map_or(0, |e| e.views.len())
    }

    /// The document open from `path`.
    fn at(&self, path: &Path) -> Option<u64> {
        self.all.borrow().iter().find(|(_, e)| e.now.path == path).map(|(id, _)| *id)
    }

    /// The windows with a view of the document open from `path`.
    pub fn windows_at(&self, path: &Path) -> Vec<Window> {
        self.all.borrow().values().filter(|e| e.now.path == path).flat_map(|e| e.views.iter().map(|v| v.0)).collect()
    }

    /// Window `w` closed: its views go.
    pub fn window_closed(&self, w: Window) {
        let mut all = self.all.borrow_mut();
        all.values_mut().for_each(|e| e.views.retain(|v| v.0 != w));
        all.retain(|_, e| !e.views.is_empty());
    }
}

/// Another tab, here or in another window, shows tab `i`'s document.
pub fn shared(s: &App, i: usize) -> bool {
    link(s, i).is_some_and(|l| s.shared.docs.views(l.id) > 1)
}

/// Another window has a view of tab `i`'s document: closing this one loses nothing.
pub fn in_another_window(s: &App, i: usize) -> bool {
    link(s, i).is_some_and(|l| s.shared.docs.all.borrow().get(&l.id).is_some_and(|e| e.views.iter().any(|v| v.0 != s.id)))
}

/// The documents that other windows show. What the app keeps of a page, it keeps for all windows: one
/// that rests lets go of none of theirs (`rest::trim_idle`).
pub fn elsewhere(s: &App) -> Vec<Document> {
    s.shared.docs.all.borrow().values().filter(|e| e.views.iter().any(|v| v.0 != s.id)).map(|e| e.now.shown.clone()).collect()
}

/// Tabs `i` and `j` of this window show one document.
pub fn same(s: &App, i: usize, j: usize) -> bool {
    i == j || link(s, i).is_some_and(|a| link(s, j).is_some_and(|b| a.id == b.id))
}

/// Tab `i` does for its document what only one view may (it has no other, or it's the first).
pub fn keeps(s: &App, i: usize) -> bool {
    let Some(l) = link(s, i) else { return true };
    let id = s.tabs[i].id;
    s.shared.docs.all.borrow().get(&l.id).is_none_or(|e| e.views.first() == Some(&(s.id, id)))
}

/// As [`keeps`], going by windows: this one asks about the document's changes when the app quits.
pub fn kept_here(s: &App, i: usize) -> bool {
    link(s, i).is_none_or(|l| s.shared.docs.all.borrow().get(&l.id).is_none_or(|e| e.views.first().is_some_and(|v| v.0 == s.id)))
}

/// Whether another document, with unsaved changes, is open from `path` in any window.
pub fn unsaved_at(s: &App, i: usize, path: &Path) -> bool {
    let mine = link(s, i).map(|l| l.id);
    s.shared.docs.all.borrow().iter().any(|(id, e)| e.now.path == path && e.now.dirty() && mine != Some(*id))
}

fn link(s: &App, i: usize) -> Option<Link> {
    s.tabs.get(i)?.edit.open
}

/// Tab `id`, just made for the file at `path`, shows the document already open from it, as it
/// is now. False when none is: the file is read then.
pub fn open_here(s: &mut App, id: u64, path: &Path) -> bool {
    let Some(doc) = s.shared.docs.at(path) else { return false };
    let Some(base) = s.shared.docs.all.borrow().get(&doc).map(|e| e.now.base.clone()) else { return false };
    // Its annotations are drawn already: they come with the edits (`take`).
    s.shared.docs.taking.set(true);
    s.on_opened(crate::app::Opened::shared(id, base));
    s.shared.docs.taking.set(false);
    let Some(i) = s.tabs.iter().position(|t| t.id == id) else { return false };
    #[cfg(feature = "fs")]
    {
        s.tabs[i].inbox = None;
    }
    let page = s.tabs[i].view.current_page(s.viewport);
    // Its open scripts ran in the view that opened it.
    crate::js::joined(&mut s.tabs[i], page);
    join(s, i, doc);
    if s.tabs[i].edit.editor.is_none() {
        fill(s, i);
    }
    crate::outline::loaded(s, id);
    crate::edit::sync_panel(s);
    true
}

/// What the opening worker reads for a document opened from its file, for one that wasn't.
fn fill(s: &mut App, i: usize) {
    let tab = &mut s.tabs[i];
    let Some(doc) = tab.doc.clone() else { return };
    tab.outline = crate::app::outline_rows(&doc.outline());
    tab.outline_loaded = true;
    if doc.info().has_form {
        tab.edit.fields = crate::edit::forms::load(&doc, &tab.path).0;
    }
}

/// Tab `tab`, a view by `link`, closed.
pub fn closed(s: &App, tab: u64, link: Option<Link>) {
    let Some(l) = link else { return };
    let mut all = s.shared.docs.all.borrow_mut();
    if let Some(e) = all.get_mut(&l.id) {
        e.views.retain(|v| *v != (s.id, tab));
        if e.views.is_empty() {
            all.remove(&l.id);
        } else {
            // What it kept for the document is another's to keep now.
            crate::windows::wake();
        }
    }
}

/// Tab `tab` has come to this window from another.
pub fn moved(s: &App, tab: u64) {
    for e in s.shared.docs.all.borrow_mut().values_mut() {
        e.views.iter_mut().filter(|v| v.1 == tab).for_each(|v| v.0 = s.id);
        #[cfg(feature = "fs")]
        e.typing.iter_mut().filter(|v| v.1 == tab).for_each(|v| v.0 = s.id);
    }
}

/// Tab `i` is a view of document `doc` from here on.
fn join(s: &mut App, i: usize, doc: u64) {
    let Some(mark) = Mark::of(s, i) else { return };
    let view = (s.id, s.tabs[i].id);
    {
        let mut all = s.shared.docs.all.borrow_mut();
        let Some(e) = all.get_mut(&doc) else { return };
        e.views.push(view);
    }
    s.tabs[i].edit.open = Some(Link { id: doc, rev: 0, mark });
    adopt(s, i);
    // The others' undo takes only their own steps now: they hear of it as of a change.
    crate::windows::wake();
}

/// Once a frame, before anything else looks at the tabs: documents opened since are listed, tabs
/// closed since taken off, and what other views did is taken up. True when the view changed.
pub fn poll(s: &mut App) -> bool {
    let docs = std::rc::Rc::clone(&s.shared.docs);
    let me = s.id;
    {
        let mut all = docs.all.borrow_mut();
        let open: Vec<u64> = all.keys().copied().collect();
        for (id, e) in all.iter_mut() {
            // One whose document went into this one (`publish`) hasn't heard yet: it stays.
            e.views.retain(|v| v.0 != me || s.tabs.iter().any(|t| t.id == v.1 && t.edit.open.is_some_and(|l| l.id == *id || !open.contains(&l.id))));
        }
        all.retain(|_, e| !e.views.is_empty());
    }
    let mut changed = false;
    for i in 0..s.tabs.len() {
        if s.tabs[i].start || s.tabs[i].doc.is_none() {
            continue;
        }
        let Some(l) = s.tabs[i].edit.open else {
            // Opened from its file: a document of its own, or, when the file is open already (two
            // tabs of it in the session), another view of that one.
            match docs.at(&s.tabs[i].path).filter(|_| !s.tabs[i].edit.dirty()) {
                Some(doc) => {
                    join(s, i, doc);
                    changed = true;
                }
                None => list(s, i),
            }
            continue;
        };
        if adopt(s, i) {
            changed = true;
        } else if Mark::of(s, i).is_some_and(|m| m != l.mark) || docs.all.borrow().get(&l.id).is_some_and(|e| e.now.path != s.tabs[i].path) {
            publish(s, i);
        }
        alone(s, i);
        follow(s, i);
        typing(s, i);
    }
    changed
}

/// Note whether something is being typed in tab `i`.
#[cfg(not(feature = "fs"))]
fn typing(_: &App, _: usize) {}

#[cfg(feature = "fs")]
fn typing(s: &App, i: usize) {
    let Some(l) = link(s, i) else { return };
    let view = (s.id, s.tabs[i].id);
    let on = crate::edit::has_uncommitted_in(s, view.1);
    if let Some(e) = s.shared.docs.all.borrow_mut().get_mut(&l.id) {
        if on {
            e.typing = Some(view);
        } else if e.typing == Some(view) {
            e.typing = None;
        }
    }
}

/// Something is being typed in another view of tab `i`'s document.
#[cfg(feature = "fs")]
pub fn typed_elsewhere(s: &App, i: usize) -> bool {
    let me = (s.id, s.tabs[i].id);
    link(s, i).is_some_and(|l| s.shared.docs.all.borrow().get(&l.id).is_some_and(|e| e.typing.is_some_and(|v| v != me && e.views.contains(&v))))
}

/// Tab `i`'s document, opened by it, is listed.
fn list(s: &mut App, i: usize) {
    let (Some(now), Some(mark)) = (Now::of(s, i), Mark::of(s, i)) else { return };
    let docs = &s.shared.docs;
    let id = docs.next.get() + 1;
    docs.next.set(id);
    docs.all.borrow_mut().insert(id, Entry { views: vec![(s.id, s.tabs[i].id)], rev: 1, now,
        #[cfg(feature = "fs")]
        typing: None,
    });
    s.tabs[i].edit.open = Some(Link { id, rev: 1, mark });
}

/// Undo takes the steps of tab `i` alone while its document has other views, and any step when
/// it has none.
pub fn alone(s: &mut App, i: usize) {
    let alone = !shared(s, i);
    let id = s.tabs[i].id;
    if let Some(ed) = s.tabs[i].edit.editor.as_mut() {
        ed.doc.edited_by(id, alone);
    }
}

/// Only one view follows the file: two reading it again after another app wrote it would show two
/// documents.
#[cfg(feature = "fs")]
fn follow(s: &mut App, i: usize) {
    if !shared(s, i) {
        return;
    }
    let keeps = keeps(s, i);
    let tab = &mut s.tabs[i];
    if keeps && tab.inbox.is_none() {
        s.watcher.follow(tab, crate::files::watch::Stamp::read(&tab.path));
    } else if !keeps {
        tab.inbox = None;
    }
}

#[cfg(not(feature = "fs"))]
fn follow(_: &mut App, _: usize) {}

/// Tab `i` changed its document: every other view takes it up.
pub fn publish(s: &mut App, i: usize) {
    // Changed since Don't Save was said to it: closing asks about it again.
    if let Some(id) = s.tabs.get(i).map(|t| t.id) {
        s.edit.discarding.retain(|t| *t != id);
    }
    let docs = std::rc::Rc::clone(&s.shared.docs);
    let Some(l) = link(s, i).filter(|_| !docs.taking.get()) else { return };
    alone(s, i);
    let (Some(now), Some(mark)) = (Now::of(s, i), Mark::of(s, i)) else { return };
    let (rev, views) = {
        let mut all = docs.all.borrow_mut();
        // Saved over a file another window shows: its views show this document now, as the file
        // is this one's (`edit::save` asked nothing of theirs only when they had nothing unsaved).
        let over: Vec<u64> = all.iter().filter(|(id, e)| **id != l.id && e.now.path == now.path).map(|(id, _)| *id).collect();
        let theirs: Vec<(Window, u64)> = over.iter().filter_map(|id| all.remove(id)).flat_map(|e| e.views).collect();
        let Some(e) = all.get_mut(&l.id) else { return };
        e.views.extend(theirs);
        e.now = now;
        e.rev += 1;
        (e.rev, e.views.len())
    };
    s.tabs[i].edit.open = Some(Link { id: l.id, rev, mark });
    if views < 2 {
        return;
    }
    // Those in this window at once: their pages' pixels went to the new document with this one's.
    for j in 0..s.tabs.len() {
        if j != i && same(s, i, j) {
            adopt(s, j);
        }
    }
    crate::windows::wake();
}

/// Take up what other views did to tab `i`'s document since it last looked. True when it did.
pub fn adopt(s: &mut App, i: usize) -> bool {
    let docs = std::rc::Rc::clone(&s.shared.docs);
    if docs.taking.get() {
        return false;
    }
    let Some(l) = link(s, i) else { return false };
    let view = (s.id, s.tabs[i].id);
    let found = {
        let all = docs.all.borrow();
        // Its document went into another (a save over its file).
        let (id, e) = match all.get(&l.id) {
            Some(e) => (l.id, e),
            None => match all.iter().find(|(_, e)| e.views.contains(&view)) {
                Some((id, e)) => (*id, e),
                None => return false,
            },
        };
        if id == l.id && e.rev == l.rev {
            return false;
        }
        (id, e.rev, e.now.clone())
    };
    let (id, rev, now) = found;
    s.edit.discarding.retain(|t| *t != view.1);
    docs.taking.set(true);
    take(s, i, now);
    docs.taking.set(false);
    if let Some(i) = s.tabs.iter().position(|t| t.id == view.1)
        && let Some(mark) = Mark::of(s, i)
    {
        s.tabs[i].edit.open = Some(Link { id, rev, mark });
        alone(s, i);
    }
    true
}

/// Tab `i` shows the document as it is now, where it was.
fn take(s: &mut App, i: usize, now: Now) {
    let Now { path, title, base, shown, editor, revs, signed, untitled, discarded, damaged, scripts, drawn, redact, manual } = now;
    let mine = s.tabs[i].edit.editor.as_ref().map(|e| (e.base.id(), e.saved_mark())).or_else(|| s.tabs[i].doc.as_ref().map(|d| (d.id(), 0)));
    if s.tabs[i].path != path {
        crate::library::hooks::tab_renamed(s, i, &path);
        // The view that follows the file is to follow this one (`follow`).
        #[cfg(feature = "fs")]
        {
            s.tabs[i].inbox = None;
        }
    }
    s.tabs[i].title = title;
    let other = mine.is_none_or(|(id, _)| id != base.id());
    if other {
        // Read again after another app wrote it, or a save started it over, or a book laid out anew.
        crate::library::hooks::tab_lays_out(s, i);
        s.tabs[i].edit.editor = None;
        Reload::of(base, &path).apply(s, i);
        let page = s.tabs[i].view.current_page(s.viewport);
        crate::js::joined(&mut s.tabs[i], page);
    }
    let saved = editor.as_ref().map(Editor::saved_mark);
    let tab = &mut s.tabs[i];
    tab.edit.set_revs(revs);
    tab.edit.redact = redact;
    tab.js.present |= scripts;
    let id = tab.id;
    crate::edit::text_edit::take_manual(&mut s.edit.te, id, manual);
    let tab = &mut s.tabs[i];
    (tab.edit.signed, tab.edit.untitled, tab.edit.discarded, tab.damaged) = (signed, untitled, discarded, damaged);
    // The file as the save left it is no other app's change.
    #[cfg(feature = "fs")]
    if other || saved.is_some_and(|m| mine.is_none_or(|(_, was)| was != m)) {
        tab.inbox = None;
    }
    #[cfg(not(feature = "fs"))]
    let _ = saved;
    if let Some(ed) = editor {
        let keys = tab.edit.editor.take().map_or_else(|| ed.first_keys(), Editor::into_keys);
        tab.edit.editor = Some(ed.with_keys(keys));
        crate::library::hooks::tab_draws(s, i, drawn);
        crate::edit::draw(s, i, Some(shown));
        crate::edit::clamp_selection_of(s, i);
    } else {
        s.tabs[i].edit.editor = None;
    }
    s.mark_dirty();
}

#[cfg(all(test, feature = "fs"))]
mod tests {
    use super::*;
    use crate::edit::{self, apply, redo, undo};
    use reader_ops::edit::annots::Markup;
    use reader_ops::edit::annots::Shape;
    use reader_ops::edit::{Op, Pick};

    fn note(s: &mut App, page: usize, words: &str) {
        let markup = Markup { shape: Shape::Note([50.0, 50.0]), color: [1.0, 0.9, 0.2], opacity: 1.0, contents: Some(words.into()), ..Default::default() };
        assert!(apply(s, Op::AddMarkup { page, markup, id: words.into(), date: "2026-12-22T00:00:00Z".into() }).is_some(), "{:?}", s.edit.error);
    }

    /// The notes' words and the first page's turn, as tab 0 shows them.
    fn shown(s: &App) -> (Vec<String>, bool) {
        let doc = s.tabs[0].doc.as_ref().unwrap();
        let mut words: Vec<String> = (0..doc.page_count()).flat_map(|p| doc.annots(p).iter().filter_map(|a| a.contents.clone()).collect::<Vec<_>>()).collect();
        words.sort();
        let size = doc.page_sizes()[0];
        (words, size.w > size.h)
    }

    /// One PDF in two windows is one document: an edit, a save and Don't Save in either show in
    /// both, each window's undo takes back its own steps, and only the last one closing asks.
    #[test]
    fn one_document_in_two_windows() {
        let dir = std::env::temp_dir().join(format!("reader-two-windows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.pdf");
        std::fs::write(&path, reader_ops::edit::blank_pdf(200.0, 300.0)).unwrap();
        let mut a = crate::app::init_headless();
        a.tabs.clear();
        a.open_path(path.clone());
        poll(&mut a);
        note(&mut a, 0, "a1");
        // Opened in the second window with the change not saved yet.
        let mut b = crate::app::beside(&a);
        b.open_path(path.clone());
        assert_eq!(shown(&b).0, ["a1"]);
        assert!(b.tabs[0].edit.dirty());

        apply(&mut b, Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();
        // Not looked again yet: the edit is made on the turned page all the same.
        note(&mut a, 0, "a2");
        poll(&mut b);
        let both = |a: &App, b: &App| {
            assert_eq!(shown(a), shown(b));
            assert_eq!(a.tabs[0].edit.dirty(), b.tabs[0].edit.dirty());
            shown(a)
        };
        let is = |words: &[&str], turned: bool| (words.iter().map(|w| (*w).to_string()).collect::<Vec<_>>(), turned);
        assert_eq!(both(&a, &b), is(&["a1", "a2"], true));

        // Each takes back its own last step, whatever the other did after.
        undo(&mut b);
        poll(&mut a);
        assert_eq!(both(&a, &b), is(&["a1", "a2"], false));
        assert!(!edit::can_undo(&b) && edit::can_redo(&b) && !edit::can_redo(&a));
        redo(&mut b);
        poll(&mut a);
        undo(&mut a);
        undo(&mut a);
        poll(&mut b);
        assert_eq!(both(&a, &b), is(&[], true));
        redo(&mut a);
        poll(&mut b);
        assert_eq!(both(&a, &b), is(&["a1"], true));

        // Saved in one is saved in both; undone past it in the other, neither is.
        assert!(edit::save(&mut a, 0, None), "{:?}", a.edit.error);
        poll(&mut b);
        assert!(!a.tabs[0].edit.dirty() && !b.tabs[0].edit.dirty());
        undo(&mut b);
        poll(&mut a);
        assert_eq!(both(&a, &b), is(&["a1"], false));
        assert!(a.tabs[0].edit.dirty());

        // A page one added and the other wrote on can't go from under it.
        let source = std::sync::Arc::new(reader_ops::edit::source(std::sync::Arc::new(reader_ops::Bytes::Owned(reader_ops::edit::blank_pdf(200.0, 300.0))), None, None, 1).unwrap());
        let ed = edit::editor(&mut b).unwrap();
        let source = ed.doc.add_source(source);
        let picks: Vec<Pick> = ed.doc.picks().into_iter().chain([Pick { source, page: 0, rotate: 0 }]).collect();
        apply(&mut b, Op::SetPages { picks, options: Default::default() }).unwrap();
        poll(&mut a);
        note(&mut a, 1, "a3");
        undo(&mut b);
        assert!(b.edit.error.is_some());
        poll(&mut a);
        assert_eq!(both(&a, &b), is(&["a1", "a3"], false));

        // Closing one asks nothing and loses nothing; the other asks.
        a.close_tab(0);
        assert!(a.tabs.is_empty() && a.edit.closing.is_none());
        poll(&mut b);
        assert_eq!(shown(&b).0, ["a1", "a3"]);
        b.close_tab(0);
        assert!(b.edit.closing.is_some() && b.tabs.len() == 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
