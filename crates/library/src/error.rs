use lanti_lookup::NetError;
use std::fmt;
use std::path::{Path, PathBuf};

/// A failed library operation: a stable plain-word `code` the CLI turns into its error code and
/// exit status, a message for people, and the file it is about when there is one.
#[derive(Debug, Clone)]
pub struct Error {
    /// One of those the CLI's table of exit statuses lists (`exit_codes`, `apps/cli/src/meta.rs`):
    /// a new one goes in there.
    pub code: &'static str,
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
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), path: None, os_error: None, half_done: false }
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
        Self { os_error: e.raw_os_error(), ..Self::new("io", e.to_string()).at(path) }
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
        Error { os_error: e.os_error, ..Error::new(e.kind.code(), e.message) }
    }
}
