//! A library attachment's OCR result beside it ([`lanti_library_pdf::ocr`]) for the commands:
//! `ocr @KEY` keeps what it recognised there; every command that reads an item attachment's text
//! (`text`, `search`, `words`, `export`...) takes its words for the pages it has, joined to each
//! page's own text where the page has none (`Document::set_ocr`).

use crate::cmd::library::fail;
use crate::library_ref;
use crate::out::{Fail, note};
use lanti_library::Error;
use lanti_library_pdf::ocr::{self, PageOcr};
use reader_core::Document;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The item folder and the name of the library attachment `name` (a path), when it is one.
fn attachment(name: &str) -> Option<(PathBuf, String)> {
    if name == "-" { None } else { library_ref::attachment_of(Path::new(name)) }
}

/// The attachment a document is, as it was before its pages were recognised.
pub struct Keep {
    dir: PathBuf,
    file: String,
    was: Option<(u64, SystemTime)>,
}

impl Keep {
    /// The attachment `name` (a path), when it is one whose text may be kept: that of an encrypted
    /// one would be there for whoever hasn't got its password.
    pub fn of(name: &str, doc: &Document) -> Option<Keep> {
        let (dir, file) = attachment(name)?;
        if doc.is_encrypted() {
            note(format!("{name} is encrypted: what is recognised isn't kept beside it"));
            return None;
        }
        let was = now(&dir, &file);
        Some(Keep { dir, file, was })
    }

    /// Keep `records` in its OCR file, unless it was replaced or moved meanwhile: recognising a
    /// scan takes minutes, and another file's pages have other words.
    pub fn save(self, records: Vec<PageOcr>) -> Result<(), Fail> {
        // The item's own file, which this command keeps; for an agent's server inside its roots.
        crate::confine::within(&ocr::beside(&self.dir, &self.file).to_string_lossy())?;
        if self.was.is_none() || now(&self.dir, &self.file) != self.was {
            return Err(fail(Error::new("changed", "it was replaced or moved meanwhile: what was recognised isn't kept beside it").at(self.dir.join(&self.file))).hint("run it again"));
        }
        ocr::save(&self.dir, &self.file, records).map_err(fail)
    }
}

/// The size and time of `file` in `dir`, as the app tells one from another in its place too.
fn now(dir: &Path, file: &str) -> Option<(u64, SystemTime)> {
    let m = std::fs::metadata(dir.join(file)).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// The OCR file's words joined to `doc`'s pages, when `name` is a library attachment that has
/// one. Lines that don't read are passed over, with a warning.
pub fn apply(doc: &Document, name: &str) {
    let Some((dir, file)) = attachment(name) else { return };
    match ocr::apply(doc, &dir, &file) {
        Ok(done) if done.unread > 0 => crate::out::err_line(&format!("warning: {}: {} of its lines can't be read and weren't used; recognise their pages again, then take those lines out", ocr::beside(&dir, &file).display(), done.unread)),
        Ok(_) => {}
        Err(e) => crate::out::err_line(&format!("warning: {name}: its OCR text wasn't used: {}", e.message)),
    }
}
