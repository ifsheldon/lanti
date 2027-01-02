//! What a file a person reads here is: a PDF, or a book (EPUB). A file of an item is told by its
//! name, one on its way in by its bytes.

use crate::{Error, Result};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileKind {
    Pdf,
    Epub,
}

/// How much of the end of a file is looked through for the list of what an archive holds: that of
/// a book of a few thousand pictures takes half as much.
const LIST_BYTES: u64 = 1 << 20;

impl FileKind {
    /// In the order an item with one of each opens them: a PDF has the pages a citation names.
    pub const ALL: [FileKind; 2] = [FileKind::Pdf, FileKind::Epub];

    /// The extension of an attachment of the kind, without the dot.
    pub const fn ext(self) -> &'static str {
        match self {
            FileKind::Pdf => "pdf",
            FileKind::Epub => "epub",
        }
    }

    /// By a name's extension, in any case.
    pub fn of_name(name: &str) -> Option<FileKind> {
        let ext = Path::new(name).extension()?;
        FileKind::ALL.into_iter().find(|k| ext.eq_ignore_ascii_case(k.ext()))
    }

    /// By what is in it, whatever it is called: a PDF's header in its first kilobyte (where readers
    /// accept it); a ZIP archive that says it is a book, or holds the file every book starts from.
    /// An error when it can't be read: what the system says of it, not that it is neither, is then
    /// what to tell.
    pub fn of_file(path: &Path) -> Result<Option<FileKind>> {
        let of = || -> std::io::Result<Option<FileKind>> {
            let mut f = std::fs::File::open(path)?;
            let mut head = Vec::with_capacity(1024);
            // `read_to_end` reads on after a short read and an interrupted one.
            f.by_ref().take(1024).read_to_end(&mut head)?;
            if holds(&head, b"%PDF-") {
                return Ok(Some(FileKind::Pdf));
            }
            if !head.starts_with(b"PK\x03\x04") {
                return Ok(None);
            }
            if holds(&head, b"mimetypeapplication/epub+zip") {
                return Ok(Some(FileKind::Epub));
            }
            // Packed by hand, with its type elsewhere or compressed.
            let len = f.seek(SeekFrom::End(0))?;
            f.seek(SeekFrom::Start(len.saturating_sub(LIST_BYTES)))?;
            let mut tail = Vec::new();
            f.take(LIST_BYTES).read_to_end(&mut tail)?;
            Ok(holds(&tail, b"META-INF/container.xml").then_some(FileKind::Epub))
        };
        of().map_err(|e| Error::io(path, e))
    }
}

fn holds(bytes: &[u8], what: &[u8]) -> bool {
    bytes.windows(what.len()).any(|w| w == what)
}
