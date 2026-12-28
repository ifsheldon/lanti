use lanti_library::Error as Library;
use std::fmt;
use std::path::{Path, PathBuf};

/// What is wrong with Zotero's library, or with what was asked of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// No library of Zotero's at that place.
    NoZotero,
    /// Zotero kept writing to it.
    Busy,
    /// A version of Zotero wrote it that this can't read.
    Unsupported,
    /// Its database is damaged, or isn't one.
    Damaged,
    /// The database can't be read, as its engine says.
    Io,
    /// It has no library, its own or a group's, of that name.
    NoSuchLibrary,
}

impl ErrorKind {
    /// Its stable plain word.
    pub fn code(self) -> &'static str {
        match self {
            ErrorKind::NoZotero => "no_zotero",
            ErrorKind::Busy => "zotero_busy",
            ErrorKind::Unsupported => "unsupported_zotero",
            ErrorKind::Damaged => "unparseable",
            ErrorKind::Io => "io",
            ErrorKind::NoSuchLibrary => "no_such_library",
        }
    }
}

/// Why nothing was imported.
#[derive(Clone, Debug)]
pub enum Error {
    Zotero { kind: ErrorKind, message: String, path: Option<PathBuf> },
    /// The library it goes into, or a file, refused.
    Library(Library),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub(crate) fn zotero(kind: ErrorKind, message: impl Into<String>, path: Option<&Path>) -> Self {
        Self::Zotero { kind, message: message.into(), path: path.map(Path::to_path_buf) }
    }

    pub(crate) fn io(path: &Path, e: std::io::Error) -> Self {
        Self::Library(Library::io(path, e))
    }

    /// What is wrong with Zotero's library; `None` when it is something else that is.
    pub fn kind(&self) -> Option<ErrorKind> {
        match self {
            Self::Zotero { kind, .. } => Some(*kind),
            Self::Library(_) => None,
        }
    }
}

impl From<Library> for Error {
    fn from(e: Library) -> Self {
        Self::Library(e)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zotero { message, path: Some(p), .. } => write!(f, "{}: {message}", p.display()),
            Self::Zotero { message, path: None, .. } => f.write_str(message),
            Self::Library(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}
