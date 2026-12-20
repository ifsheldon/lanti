//! The reference library's work that needs the PDF engine (`reader-core`), kept out of
//! `reader-library` so the library stays light: what the recogniser is sent from a PDF
//! ([`recognize`]), where a quoted passage sits for an annotation ([`quote`]), and finding
//! annotations again after their attachment changed ([`relocate`]), and an annotation record as
//! the editor's markup operation and back ([`markup`]). The CLI and the app use it
//! alike.

pub mod markup;
pub mod quote;
pub mod recognize;
pub mod relocate;

use reader_library::ingest::PdfReader;
use reader_library::net::RecognizerInput;
use std::path::Path;

/// [`PdfReader`] on the engine.
pub struct PdfEngine;

impl PdfReader for PdfEngine {
    fn recognizer_input(&self, path: &Path, file_name: &str) -> Result<RecognizerInput, String> {
        recognize::input(path, file_name)
    }
}
