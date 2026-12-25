//! A library attachment's OCR result beside it ([`lanti_library_pdf::ocr`]) for the commands:
//! `ocr @KEY` keeps what it recognised there; every command that reads an item attachment's text
//! (`text`, `search`, `words`, `export`...) takes its words for the pages it has, joined to each
//! page's own text where the page has none (`Document::set_ocr`).

use super::common::{fail, warn};
use crate::library_ref;
use crate::out::Fail;
use lanti_library_pdf::ocr::{self, Keep, PageOcr};
use reader_core::Document;
use std::path::{Path, PathBuf};

/// The item folder and the name of the library attachment `name` (a path), when it is one.
fn attachment(name: &str) -> Option<(PathBuf, String)> {
    if name == "-" { None } else { library_ref::attachment_of(Path::new(name)) }
}

/// The attachment `name` (a path), when it is one beside which what is recognised is kept.
pub fn keep(name: &str, doc: &Document) -> Option<Keep> {
    let (dir, file) = attachment(name)?;
    let keep = Keep::of(&dir, &file, doc);
    if keep.is_none() {
        warn(format!("{name} is encrypted: what is recognised isn't kept beside it"));
    }
    keep
}

pub fn save(keep: &Keep, records: Vec<PageOcr>) -> Result<(), Fail> {
    // The item's own file, which `ocr` keeps; for an agent's server inside its roots.
    crate::confine::within(&ocr::beside(keep.dir(), keep.file()).to_string_lossy())?;
    keep.save(records).map_err(fail)
}

/// The OCR file's words joined to `doc`'s pages, when `name` is a library attachment that has
/// one. Lines that don't read are passed over, with a warning.
pub fn apply(doc: &Document, name: &str) {
    let Some((dir, file)) = attachment(name) else { return };
    match ocr::apply(doc, &dir, &file) {
        Ok(done) if done.unread > 0 => warn(format!("{}: {} of its lines can't be read and weren't used; recognise their pages again, then take those lines out", ocr::beside(&dir, &file).display(), done.unread)),
        Ok(_) => {}
        Err(e) => warn(format!("{name}: its OCR text wasn't used: {}", e.message)),
    }
}
