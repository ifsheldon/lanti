use std::fmt;
use std::path::{Path, PathBuf};

/// A failed library operation: a stable plain-word `code` the CLI turns into its error code and
/// exit status, a message for people, and the file it is about when there is one.
#[derive(Debug, Clone)]
pub struct Error {
    /// `io`, `not_a_project`, `invalid_project`, `project_exists`, `inside_project`,
    /// `no_such_item`, `invalid_key`, `key_exists`, `unparseable`, `duplicate_key`,
    /// `no_global_project`, `invalid_registry`, `invalid_argument`, `no_such_annotation`,
    /// `read_only_file`.
    pub code: &'static str,
    pub message: String,
    pub path: Option<PathBuf>,
    /// The system's own number for it, when the system said no (`io::Error::raw_os_error`).
    pub os_error: Option<i32>,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), path: None, os_error: None }
    }

    pub fn at(mut self, path: impl AsRef<Path>) -> Self {
        self.path = Some(path.as_ref().to_path_buf());
        self
    }

    /// The message with what else went wrong after it (a clean-up that failed too).
    pub fn also(mut self, more: impl fmt::Display) -> Self {
        self.message = format!("{}; {more}", self.message);
        self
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
