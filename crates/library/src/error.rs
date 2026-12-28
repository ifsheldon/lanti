use lanti_lookup::{NetError, NetErrorKind};
use std::fmt;
use std::path::{Path, PathBuf};

/// What went wrong, for the caller to tell one from another. Each has a stable plain word
/// ([`ErrorKind::code`]), which the CLI and the browser extension are told; two that differ only to
/// a caller may share one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// What was asked for can't be: the message says what of it.
    InvalidArgument,
    /// A value whose braces `{ }` don't pair, which a `.bib` can't hold.
    UnbalancedBraces,
    /// The system said no ([`Error::os_error`]), or what it gave can't be right.
    Io,
    /// A file isn't what it has to be.
    Unparseable,

    /// No project at that place, or above it.
    NotAProject,
    /// There is a project there already.
    ProjectExists,
    /// It is a project, where a folder of something else was to be.
    IsProject,
    /// It is inside another project's reference directory.
    InsideProject,
    /// Another program kept changing it for longer than is waited.
    ProjectBusy,
    /// The project file can't be gone by.
    InvalidProject,
    /// The list of projects doesn't read.
    InvalidRegistry,

    NoSuchItem,
    NoSuchCollection,
    /// The name is another item's, collection's or file's.
    KeyExists,
    /// It can't be a citation key.
    InvalidKey,
    /// Several folders hold the key.
    DuplicateKey,
    /// The project has the paper already.
    Duplicate,
    /// It is another project's, here by a link.
    OutsideProject,
    NotInCollection,
    /// A collection can't go into itself.
    IntoItself,
    /// The link leads to no item.
    LinkBroken,
    LinkFailed,

    /// It isn't what it was when it was read, or when it was last looked at.
    Changed,
    /// The file is marked read-only.
    ReadOnlyFile,
    /// The system's trash didn't take it.
    Trash,
    /// The caller stopped it.
    Cancelled,

    /// The item isn't one that waits to be completed.
    NotIncomplete,
    /// `lock.toml` lists the attachment, and it isn't on disk.
    AttachmentMissing,
    /// `lock.toml` says of no address the file could be fetched from.
    NoUrl,
    /// The bytes aren't those `lock.toml` lists.
    HashMismatch,
    /// The recogniser doesn't know the paper, or there is nothing to ask it with.
    Unrecognized,
    /// The PDF has no text: a scan.
    NoText,
    NoSuchAnnotation,
    InvalidXfdf,

    // What asking a service comes to (`NetErrorKind`).
    /// It couldn't be reached.
    Network,
    /// No service knows it.
    NotFound,
    /// The service refused, or answered what can't be read.
    Rejected,
    /// More than is taken.
    TooLarge,
    /// This build has no network.
    Unavailable,
    /// The person switched it off.
    SwitchedOff,

    // What a PDF comes to, for those that read one for the library.
    NotAPdf,
    /// It is one, and its text can't be read.
    Unreadable,
    InvalidPdf,
    /// The file ends before any of its pages.
    Truncated,
    /// Its password is missing or wrong.
    Encrypted,
    PageOutOfRange,
    RenderFailed,
    Unsupported,
    /// More work than is given to one file.
    Limit,

    /// A mistake in this program: what it was doing broke off.
    Internal,
}

impl ErrorKind {
    /// Its word.
    pub fn code(self) -> &'static str {
        match self {
            ErrorKind::InvalidArgument | ErrorKind::UnbalancedBraces => "invalid_argument",
            ErrorKind::Io => "io",
            ErrorKind::Unparseable => "unparseable",
            ErrorKind::NotAProject => "not_a_project",
            ErrorKind::ProjectExists => "project_exists",
            ErrorKind::IsProject => "is_project",
            ErrorKind::InsideProject => "inside_project",
            ErrorKind::ProjectBusy => "project_busy",
            ErrorKind::InvalidProject => "invalid_project",
            ErrorKind::InvalidRegistry => "invalid_registry",
            ErrorKind::NoSuchItem => "no_such_item",
            ErrorKind::NoSuchCollection => "no_such_collection",
            ErrorKind::KeyExists => "key_exists",
            ErrorKind::InvalidKey => "invalid_key",
            ErrorKind::DuplicateKey => "duplicate_key",
            ErrorKind::Duplicate => "duplicate",
            ErrorKind::OutsideProject => "outside_project",
            ErrorKind::NotInCollection => "not_in_collection",
            ErrorKind::IntoItself => "into_itself",
            ErrorKind::LinkBroken => "link_broken",
            ErrorKind::LinkFailed => "link_failed",
            ErrorKind::Changed => "changed",
            ErrorKind::ReadOnlyFile => "read_only_file",
            ErrorKind::Trash => "trash",
            ErrorKind::Cancelled => "cancelled",
            ErrorKind::NotIncomplete => "not_incomplete",
            ErrorKind::AttachmentMissing => "attachment_missing",
            ErrorKind::NoUrl => "no_url",
            ErrorKind::HashMismatch => "hash_mismatch",
            ErrorKind::Unrecognized => "unrecognized",
            ErrorKind::NoText => "no_text",
            ErrorKind::NoSuchAnnotation => "no_such_annotation",
            ErrorKind::InvalidXfdf => "invalid_xfdf",
            ErrorKind::Network => "network",
            ErrorKind::NotFound => "not_found",
            ErrorKind::Rejected => "rejected",
            ErrorKind::TooLarge => "too_large",
            ErrorKind::Unavailable => "unavailable",
            ErrorKind::SwitchedOff => "switched_off",
            ErrorKind::NotAPdf => "not_a_pdf",
            ErrorKind::Unreadable => "unreadable",
            ErrorKind::InvalidPdf => "invalid_pdf",
            ErrorKind::Truncated => "truncated",
            ErrorKind::Encrypted => "encrypted",
            ErrorKind::PageOutOfRange => "page_out_of_range",
            ErrorKind::RenderFailed => "render_failed",
            ErrorKind::Unsupported => "unsupported",
            ErrorKind::Limit => "limit",
            ErrorKind::Internal => "internal",
        }
    }
}

impl From<NetErrorKind> for ErrorKind {
    fn from(k: NetErrorKind) -> Self {
        match k {
            NetErrorKind::Network => ErrorKind::Network,
            NetErrorKind::NotFound => ErrorKind::NotFound,
            NetErrorKind::Rejected => ErrorKind::Rejected,
            NetErrorKind::TooLarge => ErrorKind::TooLarge,
            NetErrorKind::Unavailable => ErrorKind::Unavailable,
            NetErrorKind::SwitchedOff => ErrorKind::SwitchedOff,
            NetErrorKind::Disk => ErrorKind::Io,
        }
    }
}

/// A failed library operation: what went wrong, a message for people, and the file it is about when
/// there is one.
#[derive(Debug, Clone)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
    pub path: Option<PathBuf>,
    /// The system's own number for it, when the system said no (`io::Error::raw_os_error`).
    pub os_error: Option<i32>,
    /// It stopped half way and couldn't be undone: the project has to be looked through for what is
    /// where.
    pub half_done: bool,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into(), path: None, os_error: None, half_done: false }
    }

    /// The kind's word ([`ErrorKind::code`]).
    pub fn code(&self) -> &'static str {
        self.kind.code()
    }

    pub fn at(mut self, path: impl AsRef<Path>) -> Self {
        self.path = Some(path.as_ref().to_path_buf());
        self
    }

    /// The message with what else went wrong after it (a clean-up that failed too).
    pub(crate) fn also(mut self, more: impl fmt::Display) -> Self {
        self.message = format!("{}; {more}", self.message);
        self
    }

    /// Undoing what was done before it went wrong failed as well, as `more` says.
    pub(crate) fn half_done(self, more: impl fmt::Display) -> Self {
        Self { half_done: true, ..self.also(more) }
    }

    /// Of an item's own file that has to be read before anything is done with the item.
    pub(crate) fn fix_first(self) -> Self {
        Self { message: format!("{}; fix it first", self.message), ..self }
    }

    pub fn io(path: impl AsRef<Path>, e: std::io::Error) -> Self {
        Self { os_error: e.raw_os_error(), ..Self::new(ErrorKind::Io, e.to_string()).at(path) }
    }

    /// The system doesn't let this program at the file or folder, whatever its reason.
    pub fn is_denied(&self) -> bool {
        self.os_error.is_some_and(|n| std::io::Error::from_raw_os_error(n).kind() == std::io::ErrorKind::PermissionDenied)
    }

    /// It is macOS's privacy protection that keeps the program out (Documents, Desktop, Downloads,
    /// other volumes), which the person can lift in System Settings: it says EPERM, where a
    /// folder's own permissions say EACCES.
    pub fn is_privacy(&self) -> bool {
        const EPERM: i32 = 1;
        cfg!(target_os = "macos") && self.os_error == Some(EPERM)
    }

    /// Another program has the file open and doesn't share it, as many do on Windows: a sharing or
    /// a lock violation (32, 33). A new version put in the file's place is refused as if for want of
    /// permission instead ([`Error::is_denied`] says so too), so the file is asked.
    pub fn is_in_use(&self) -> bool {
        cfg!(windows) && (matches!(self.os_error, Some(32 | 33)) || (self.is_denied() && self.path.as_deref().is_some_and(held)))
    }
}

/// Whether the file at `path` can't be replaced for another program's having it open: asked for
/// the right to delete it, which changes nothing, the system says so.
#[cfg(windows)]
fn held(path: &Path) -> bool {
    const DELETE: u32 = 0x0001_0000;
    let mut o = std::fs::OpenOptions::new();
    std::os::windows::fs::OpenOptionsExt::access_mode(&mut o, DELETE);
    o.open(path).is_err_and(|e| e.raw_os_error() == Some(32))
}

#[cfg(not(windows))]
fn held(_: &Path) -> bool {
    false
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

impl From<NetError> for Error {
    fn from(e: NetError) -> Self {
        Error { os_error: e.os_error, ..Error::new(e.kind.into(), e.message) }
    }
}
