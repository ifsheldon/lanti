//! An item's annotations on the pages `render` draws.

use crate::cmd::library::common::{fail, warn};
use crate::cmd::library::item_ref;
use crate::input::Input;
use crate::out::{BIN, Fail};
use lanti_library::{AnnotationFile, annotate};
use lanti_library::item::ANNOTATION_FILE;
use lanti_library_pdf::book_marks::{self, BookText};
use lanti_library_pdf::markup::Layer;
use reader_core::Document;
use reader_ops::edit::EditDoc;

/// What `render` draws of a library attachment's annotation file.
pub struct Drawn {
    /// The document with them drawn; `None` when the file doesn't read (the PDF renders as it is).
    pub doc: Option<Document>,
    /// How many were drawn on each page.
    per_page: Vec<usize>,
    /// Why none were: the file doesn't read, or is a newer version's (spec 6: said, nothing drawn).
    pub error: Option<String>,
}

impl Drawn {
    /// How many were drawn on page `p` (0-based).
    pub fn on(&self, p: usize) -> usize {
        self.per_page.get(p).copied().unwrap_or(0)
    }
}

/// Why an item's annotation file can't be used, as a note: what reads it says so and draws or
/// lists nothing from it, and never writes it (spec 6).
pub(crate) fn unreadable_note(e: lanti_library::Error) -> String {
    let file = e.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| ANNOTATION_FILE.to_string());
    format!("{file} can't be used, so its annotations are left out: {} (`{BIN} lib check` lists the problems)", e.message)
}

/// A library attachment's document with its annotation file's annotations drawn on it, as the
/// app shows them (the same `lanti_library_pdf::markup::Layer`;
/// unlocated ones left out), and how many each page got. `None` for any other input, and when
/// the file has none to draw: the PDF renders as it is. A file that doesn't read is a note on
/// stderr and `error`, and the PDF renders as it is.
pub fn drawn(input: &Input, password: Option<&str>) -> Result<Option<Drawn>, Fail> {
    if item_ref::attachment_of(std::path::Path::new(&input.name)).is_some() && book_marks::by_text(input.doc()?) {
        return in_book(input);
    }
    let laid = match laid(input, || crate::cmd::edit::open(input, password)) {
        Ok(l) => l,
        Err(Unread::Command(e)) => return Err(e),
        Err(Unread::Annotations(msg)) => return Ok(Some(Drawn { doc: None, per_page: Vec::new(), error: Some(msg) })),
    };
    let Some((ed, per_page)) = laid else { return Ok(None) };
    let o = ed.overlay().map_err(Fail::from)?;
    let doc = input.doc()?.with_overlay(o).map_err(Fail::from)?;
    Ok(Some(Drawn { doc: Some(doc), per_page, error: None }))
}

/// The same of a book.
fn in_book(input: &Input) -> Result<Option<Drawn>, Fail> {
    let (found, file) = match marks_of(input) {
        Ok(Some(f)) => f,
        Ok(None) => return Ok(None),
        Err(msg) => return Ok(Some(Drawn { doc: None, per_page: Vec::new(), error: Some(msg) })),
    };
    let doc = crate::input::settle(input.doc()?.clone())?;
    let text = BookText::of(&doc);
    let mut per_page = vec![0; doc.page_count()];
    let on = |a: &lanti_library::Annotation| a.page().and_then(|p| usize::try_from(p).ok()?.checked_sub(1));
    for page in text.on_pages(&found.annotations, &file).iter().filter_map(on) {
        per_page[page] += 1;
    }
    Ok(Some(Drawn { doc: Some(text.with_marks(&found.annotations, &file).map_err(fail)?), per_page, error: None }))
}

/// A library attachment's annotation file, when it has any annotations for it, and the attachment's
/// name. A file that doesn't read is a note on stderr, and is why.
fn marks_of(input: &Input) -> Result<Option<(AnnotationFile, String)>, String> {
    if input.name == "-" {
        return Ok(None);
    }
    let Some((dir, file)) = item_ref::attachment_of(std::path::Path::new(&input.name)) else { return Ok(None) };
    let found = annotate::read(&dir).map_err(|e| {
        let msg = unreadable_note(e);
        warn(&msg);
        msg
    })?;
    let any = !found.hidden(&file).is_empty() || found.annotations.iter().any(|a| a.file() == Some(file.as_str()));
    Ok(any.then_some((found, file)))
}

/// The same laid over `ed`, the attachment opened to be read: its measurements and marks are
/// among the document's then. A file that doesn't read is a note on stderr, and why is given.
pub fn lay(input: &Input, ed: &mut EditDoc) -> Result<Option<String>, Fail> {
    match laid(input, || Ok(ed.clone())) {
        Ok(Some((with, _))) => *ed = with,
        Ok(None) => {}
        Err(Unread::Annotations(why)) => return Ok(Some(why)),
        Err(Unread::Command(e)) => return Err(e),
    }
    Ok(None)
}

/// Why nothing was laid.
enum Unread {
    /// The annotation file doesn't read (said on stderr).
    Annotations(String),
    Command(Fail),
}

fn laid(input: &Input, open: impl FnOnce() -> Result<EditDoc, Fail>) -> Result<Option<(EditDoc, Vec<usize>)>, Unread> {
    let Some((found, file)) = marks_of(input).map_err(Unread::Annotations)? else { return Ok(None) };
    let hidden = found.hidden(&file);
    let mut ed = open().map_err(Unread::Command)?;
    let mut per_page = vec![0; ed.page_count()];
    for mark in Layer::of(&ed, &found.annotations, &file, &hidden).lay(&mut ed) {
        per_page[mark.page] += 1;
    }
    Ok(Some((ed, per_page)))
}
