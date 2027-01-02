//! The reference library's work that needs the PDF engine (`reader-core`), kept out of
//! `lanti-library` so the library stays light. For adding papers: what the recogniser is sent from
//! a PDF (`recognize`), which version of an arXiv paper it is ([`stamp`]) what was recognised
//! on its scanned pages ([`ocr`]) and what a book says of itself ([`book`]). For annotations: where a quoted passage sits ([`quote`]), a
//! page's two spaces ([`space`]), a record as the editor draws it and back ([`markup`]), where one in a
//! book is on its pages ([`book_marks`]) and where other programs' places in one are ([`cfi`]), a PDF's own
//! as records ([`own`]), bringing marks in and sending them out ([`exchange`]), and finding them again
//! after their attachment changed ([`relocate`]). The CLI and the app use it alike.
//!
//! [`preview`], what a link inside a PDF leads to, knows nothing of the library and works on any
//! PDF. It is here because it is ours: the reader's crates are upstream's, and another crate for one
//! module would have the same two users.

mod align;
pub mod book;
pub mod book_marks;
pub mod cfi;
pub mod exchange;
pub mod markup;
pub mod ocr;
pub mod own;
pub mod preview;
pub mod quote;
mod recognize;
pub mod relocate;
pub mod space;
pub mod stamp;

use book::NoFonts;
use lanti_library::{Error, ErrorKind, Run};
use lanti_library::ingest::{FirstLook, PaperReader, Relocated};
use std::path::Path;

/// The engine's error as the library's, under the same word.
fn of_engine(e: reader_core::Error) -> Error {
    use reader_core::ErrorKind as Of;
    let kind = match e.kind {
        Of::Io => ErrorKind::Io,
        // The errors of formats other than PDF go to the nearest word, here and below: none is built in, so none comes yet.
        Of::InvalidPdf | Of::InvalidDocument => ErrorKind::InvalidPdf,
        Of::Truncated => ErrorKind::Truncated,
        Of::Encrypted => ErrorKind::Encrypted,
        Of::PageOutOfRange => ErrorKind::PageOutOfRange,
        Of::InvalidArgument => ErrorKind::InvalidArgument,
        Of::Cancelled => ErrorKind::Cancelled,
        Of::Render | Of::IncompleteRender => ErrorKind::RenderFailed,
        Of::Unsupported | Of::DrmProtected | Of::FormatDisabled => ErrorKind::Unsupported,
        Of::Limit => ErrorKind::Limit,
        Of::Changed => ErrorKind::Changed,
    };
    Error::new(kind, e.message)
}

/// [`PaperReader`] on the engine.
pub struct Engine;

impl PaperReader for Engine {
    /// One open for both. The stamp is looked for in page 1's plain text layer, as fast as it
    /// gets; reading page 1 with styles instead, to reuse it for the recogniser, made `lib add`
    /// of a stamped 2 MB arXiv paper 12.4 → 16.2 ms to save 1.3 ms on a paper without a stamp.
    fn first_look(&self, path: &Path, file_name: &str) -> Result<FirstLook, String> {
        if book::is_book(path) {
            return book::of_itself(path).map(|b| FirstLook::Book(Box::new(b)));
        }
        let doc = reader_core::Document::open(path).map_err(|e| e.message)?;
        if doc.page_count() > 0
            && let Some(s) = doc.text_page(0).ok().and_then(|tp| stamp::find(&tp))
        {
            return Ok(FirstLook::Stamp(s));
        }
        Ok(FirstLook::Input(recognize::from_document(&doc, file_name)))
    }

    fn relocate(&self, dir: &Path) -> lanti_library::Result<Relocated> {
        relocate::relocate_item(dir, None, Run::Real).map(relocate::ItemRelocation::counts)
    }

    fn place_in_book(&self, dir: &Path, name: &str) -> lanti_library::Result<()> {
        relocate::place_in_book(dir, name)
    }
}
