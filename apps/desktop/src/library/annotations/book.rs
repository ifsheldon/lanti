//! An attachment that is a book (EPUB) (spec 5.1). Its marks are kept by its text, so where they are
//! on the pages is worked out for each way the text is laid out (`lanti_library_pdf::book_marks`),
//! off the UI thread: here is what came of it. They are made, picked and drawn as a PDF's are, on a
//! sheet over the book (`reader_core::Document::sheet`), which is what its tab's editor has open.

use super::{Mode, draw, mode, mode_mut};
use crate::app::App;
use crate::library::backend::jobs::Job;
use lanti_library::Annotation;
use lanti_library_pdf::book_marks::{self, BookText, Place};
use reader_core::Document;
use reader_ops::edit::annots::Shape;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// How long a frame waits for the marks' places. All of them, for a layout just made, take 5 to
/// 1,000 ms: a book without many chapters marked shows them with its first frame. After a change
/// only its chapter is gone through again, about 5 ms, and what was made is to be picked at once.
const FIRST: Duration = Duration::from_millis(if cfg!(target_arch = "wasm32") { 0 } else { 30 });
const AGAIN: Duration = Duration::from_millis(if cfg!(target_arch = "wasm32") { 0 } else { 300 });

/// What the tools of a PDF can do on a book too: marks on its text and notes, and what goes with
/// them. Drawings, boxes and measurements have no place in text that is laid out again.
const COMMANDS: [&str; 11] = ["highlight", "underline", "squiggly", "strike-through", "note", "undo", "redo", "notes", "show-notes", "next-note", "previous-note"];

/// The text of a layout, and the file's marks on its pages.
#[derive(Clone)]
pub(super) struct Placed {
    text: Arc<BookText>,
    marks: Option<Marks>,
}

/// The records, and the same as marks on pages (`BookText::on_pages`).
type Marks = (Rc<[Annotation]>, Rc<[Annotation]>);

/// Marks being placed on a thread.
pub(super) struct Placing {
    on: u64,
    list: Rc<[Annotation]>,
    job: Job<Vec<Annotation>>,
}

/// Tab `i` shows an attachment that is a book.
pub(super) fn is(s: &App, i: usize) -> bool {
    mode(s, i).is_some() && s.tabs[i].doc.as_ref().is_some_and(book_marks::by_text)
}

/// The same of the tab in view: it isn't a PDF, but takes marks.
pub fn in_view(s: &App) -> bool {
    s.tab().is_some() && is(s, s.active)
}

/// Its marks can be made on tab `i`'s pages: until they are all known, which page a chapter starts
/// on is a guess.
pub fn takes_marks(s: &App, i: usize) -> bool {
    is(s, i) && crate::book_style::laid_out(&s.tabs[i])
}

/// Tab `i` is one whose marks aren't on its pages yet.
pub fn waits(s: &App, i: usize) -> bool {
    is(s, i) && (!takes_marks(s, i) || mode(s, i).is_some_and(|m| m.unplaced || m.placing.is_some()))
}

/// Whether command `id`, a PDF's, is there for the book in view, and can run.
pub fn offers(s: &App, id: &str) -> bool {
    COMMANDS.contains(&id) && in_view(s)
}

pub fn runs(s: &App, id: &str) -> bool {
    offers(s, id) && takes_marks(s, s.active)
}

/// The text of tab `i`'s pages as they are; `None` until they are all known.
pub(super) fn text(s: &mut App, i: usize) -> Option<Arc<BookText>> {
    if !takes_marks(s, i) {
        return None;
    }
    let tab = s.tabs.get(i)?;
    // Without its marks.
    let doc: Document = tab.edit.editor.as_ref().map(|e| e.base.clone()).or_else(|| tab.doc.clone())?;
    let m = mode_mut(s, i)?;
    if m.shown.book.as_ref().is_none_or(|b| b.text.document().id() != doc.id()) {
        m.shown.book = Some(Placed { text: Arc::new(BookText::of(&doc)), marks: None });
    }
    Some(Arc::clone(&m.shown.book.as_ref()?.text))
}

/// The marks of tab `i`'s file on its pages as they are, when they are known by now; `poll` draws
/// them when they come later.
pub(super) fn place(s: &mut App, i: usize) -> Option<Rc<[Annotation]>> {
    let text = text(s, i);
    let m = mode_mut(s, i)?;
    m.unplaced = text.is_none();
    let (text, file) = (text?, m.file.clone());
    let on = text.document().id();
    let before = m.shown.book.as_ref().and_then(|b| b.marks.clone());
    if let Some((_, marks)) = before.as_ref().filter(|(list, _)| **list == *m.shown.list) {
        return Some(Rc::clone(marks));
    }
    if m.placing.as_ref().is_none_or(|p| p.on != on || !Rc::ptr_eq(&p.list, &m.shown.list)) {
        let list = m.shown.list.to_vec();
        let was = before.as_ref().map(|(list, marks)| (list.to_vec(), marks.to_vec()));
        let work = move || match was {
            Some((was, marks)) => text.on_pages_after(&list, &file, &was, &marks),
            None => text.on_pages(&list, &file),
        };
        m.placing = Some(Placing { on, list: Rc::clone(&m.shown.list), job: Job::spawn("library-book-marks", work) });
    }
    came(m, if before.is_some() { AGAIN } else { FIRST }).then(|| m.shown.book.as_ref()?.marks.as_ref().map(|(_, marks)| Rc::clone(marks)))?
}

/// The marks being placed are, or are within `at_most`: kept, when they are still of this layout.
fn came(m: &mut Mode, at_most: Duration) -> bool {
    let Some(found) = m.placing.as_ref().and_then(|p| p.job.wait(at_most)) else { return false };
    let (Some(p), Some(book)) = (m.placing.take(), m.shown.book.as_mut()) else { return false };
    if p.on != book.text.document().id() {
        return false;
    }
    let marks: Rc<[Annotation]> = found.unwrap_or_else(|e| {
        tracing::warn!("couldn't find the places of a book's marks: {e}");
        Vec::new()
    }).into();
    let mut pages: HashMap<String, usize> = p.list.iter().filter_map(|a| Some((a.id()?.to_string(), book.text.first_page(u32::try_from(a.chapter()?).ok()?)?))).collect();
    for a in marks.iter().rev() {
        if let (Some(id), Some(page)) = (a.id(), page_of(a)) {
            pages.insert(id.to_string(), page);
        }
    }
    book.marks = Some((p.list, marks));
    m.shown.pages_of = Some(Rc::new(pages));
    true
}

/// A mark's page, from 0.
fn page_of(a: &Annotation) -> Option<usize> {
    usize::try_from(a.page()?.checked_sub(1)?).ok()
}

/// The page each of tab `i`'s marks starts on, by id, when it is a book's: as they last were known,
/// while the text is laid out anew. One that isn't there is at its chapter's start.
pub fn pages(s: &App, i: usize) -> Option<Rc<HashMap<String, usize>>> {
    is(s, i).then(|| mode(s, i)?.shown.pages_of.clone()).map(Option::unwrap_or_default)
}

/// Mark `id` as it is on page `page` of tab `i`.
pub(super) fn on_page(s: &App, i: usize, id: &str, page: usize) -> Option<Annotation> {
    let (_, marks) = mode(s, i)?.shown.book.as_ref()?.marks.as_ref()?;
    marks.iter().find(|a| a.id() == Some(id) && page_of(a) == Some(page)).cloned()
}

/// Where a mark made on page `page` of tab `i` goes: on all that is selected, when it was made from
/// that, for each chapter; else on what is under it.
pub(super) fn places(s: &mut App, i: usize, page: usize, shape: &Shape, on_text: bool) -> Vec<Place> {
    let Some(text) = text(s, i) else { return Vec::new() };
    let selected = s.tabs.get(i).and_then(|t| t.view.selection).filter(|sel| {
        let (a, b) = sel.range();
        on_text && !sel.is_empty() && (a.page..=b.page).contains(&page)
    });
    match selected {
        Some(sel) => {
            let (a, b) = sel.range();
            text.between((a.page, a.index), (b.page, b.index))
        }
        None => text.of_shape(page, shape).into_iter().collect(),
    }
}

/// Tab `i`'s pages are about to go for others: the words in an open note's bubble are written while the
/// note is still on them. They were lost when the text's size was changed.
pub fn lays_out(s: &mut App, i: usize) {
    if i == s.active && is(s, i) {
        crate::edit::markup::close_bubble(s);
    }
}

/// The text of the pages tab `i`'s marks are drawn on, also while others are being made.
pub(super) fn drawn_text(s: &App, i: usize) -> Option<Arc<BookText>> {
    Some(Arc::clone(&mode(s, i)?.shown.book.as_ref()?.text))
}

/// Tab `i`'s text is laid out anew: the sheet went with the old pages, and its marks are drawn on
/// these.
pub fn laid_out(s: &mut App, i: usize) {
    if !is(s, i) {
        return;
    }
    let tab = &mut s.tabs[i];
    if tab.edit.editor.is_some() {
        let revs = tab.edit.rev() + 1;
        tab.edit.editor = None;
        tab.edit.set_revs(revs);
    }
    if let Some(m) = mode_mut(s, i) {
        (m.shown.refs, m.shown.layer, m.shown.pages) = (Rc::default(), false, None);
        for step in m.undo.iter_mut().chain(&mut m.redo) {
            step.at = 0;
        }
    }
    if i == s.active {
        s.edit.mk.picked = None;
    }
    draw(s, i);
}

/// Once a frame: marks that had to wait for their places, or for the pages, are drawn. True when
/// they were.
pub(super) fn poll(s: &mut App, i: usize) -> bool {
    let ready = takes_marks(s, i);
    let Some(m) = mode_mut(s, i).filter(|_| ready) else { return false };
    if !m.unplaced && !came(m, Duration::ZERO) {
        return false;
    }
    draw(s, i);
    true
}

/// Once a frame: while words are being selected in the book in view, their chapter is read, so that
/// marking them doesn't wait for it (0.7 ms a page).
pub(super) fn read_ahead(s: &mut App) {
    let i = s.active;
    let Some(page) = s.tab().and_then(|t| t.view.selection).filter(|sel| !sel.is_empty()).map(|sel| sel.range().0.page) else { return };
    if !takes_marks(s, i) {
        return;
    }
    let Some(text) = text(s, i).filter(|t| !t.knows(page)) else { return };
    let Some(m) = mode_mut(s, i) else { return };
    if m.reading.as_ref().is_none_or(|job| job.poll().is_some()) {
        m.reading = Some(Job::spawn("library-book-text", move || text.read_ahead(page)));
    }
}
