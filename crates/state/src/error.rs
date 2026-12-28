use std::fmt;
use std::path::{Path, PathBuf};

/// Why the store can't be used, or what was asked of it can't be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// What was given can't be: a hash, an offset, a zoom.
    InvalidArgument,
    /// The system said no.
    Io,
    /// Not a database, or not this store's, or a page of it doesn't read: move it aside and start
    /// again ([`Store::reset`](crate::Store::reset)).
    Corrupt,
    /// Another process kept it busy writing for longer than a statement waits, about two seconds.
    Locked,
    /// A newer build wrote it: leave it alone.
    NewerSchema,
    NoSuchTask,
    /// Any other failure inside the database engine.
    Engine,
}

impl ErrorKind {
    /// Its stable plain word.
    pub fn code(self) -> &'static str {
        match self {
            ErrorKind::InvalidArgument => "invalid_argument",
            ErrorKind::Io => "io",
            ErrorKind::Corrupt => "corrupt",
            ErrorKind::Locked => "locked",
            ErrorKind::NewerSchema => "newer_schema",
            ErrorKind::NoSuchTask => "no_such_task",
            ErrorKind::Engine => "engine",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
    pub path: Option<PathBuf>,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into(), path: None }
    }

    /// The kind's word ([`ErrorKind::code`]).
    pub fn code(&self) -> &'static str {
        self.kind.code()
    }

    pub(crate) fn at(mut self, path: &Path) -> Self {
        self.path = Some(path.to_path_buf());
        self
    }

    pub(crate) fn io(path: &Path, e: &std::io::Error) -> Self {
        Self::new(ErrorKind::Io, e.to_string()).at(path)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.path {
            Some(p) => write!(f, "{}: {}", p.display(), self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for Error {}
