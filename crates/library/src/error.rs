use std::fmt;
use std::path::{Path, PathBuf};

/// A failed library operation: a stable plain-word `code` the CLI turns into its error code and
/// exit status, a message for people, and the file it is about when there is one.
#[derive(Debug, Clone)]
pub struct Error {
    /// `io`, `not_a_project`, `invalid_project`, `project_exists`, `inside_project`,
    /// `no_such_item`, `invalid_key`, `key_exists`, `unparseable`, `duplicate_key`,
    /// `no_global_project`, `invalid_registry`, `invalid_argument`, `no_such_annotation`.
    pub code: &'static str,
    pub message: String,
    pub path: Option<PathBuf>,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), path: None }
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
        Self::new("io", e.to_string()).at(path)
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
