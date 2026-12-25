//! The reference library's work that needs the PDF engine (`reader-core`), kept out of
//! `lanti-library` so the library stays light: what the recogniser is sent from a PDF
//! ([`recognize`]), where a quoted passage sits for an annotation ([`quote`]), and finding
//! annotations again after their attachment changed ([`relocate`]), an annotation record as
//! the editor's markup operation and back ([`markup`]), a PDF's own annotations as records ([`own`]), what a
//! link inside a PDF leads to, for its preview ([`preview`]), which version of an arXiv paper a file is
//! ([`stamp`]), and what was recognised on an attachment's scanned pages ([`ocr`]). The CLI and the app use
//! it alike.

pub mod markup;
pub mod ocr;
pub mod own;
pub mod preview;
pub mod quote;
pub mod recognize;
pub mod relocate;
pub mod stamp;

use lanti_library::ingest::{FirstLook, PdfReader, Relocated};
use std::path::Path;

/// [`PdfReader`] on the engine.
pub struct PdfEngine;

impl PdfReader for PdfEngine {
    /// One open for both. The stamp is looked for in page 1's plain text layer, as fast as it
    /// gets; reading page 1 with styles instead, to reuse it for the recogniser, made `lib add`
    /// of a stamped 2 MB arXiv paper 12.4 → 16.2 ms to save 1.3 ms on a paper without a stamp.
    fn first_look(&self, path: &Path, file_name: &str) -> Result<FirstLook, String> {
        let doc = reader_core::Document::open(path).map_err(|e| e.message)?;
        if doc.page_count() > 0
            && let Some(s) = doc.text_page(0).ok().and_then(|tp| stamp::find(&tp))
        {
            return Ok(FirstLook::Stamp(s));
        }
        Ok(FirstLook::Input(recognize::from_document(&doc, file_name)))
    }

    fn relocate(&self, dir: &Path) -> lanti_library::Result<Relocated> {
        relocate::relocate_item(dir, false, |p| relocate::open_attachment(p, None)).map(relocate::ItemRelocation::counts)
    }
}
