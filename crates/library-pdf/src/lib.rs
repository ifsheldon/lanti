//! The reference library's work that needs the PDF engine (`reader-core`), kept out of
//! `reader-library` so the library stays light: for now what the recogniser is sent from a
//! PDF; later the other page-level work the library needs (finding a quoted passage on a page
//! for an annotation). The CLI and the app use it alike.

pub mod recognize;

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
