//! What is kept of items outside the project's files, by project and key: the BibTeX last fetched
//! (spec 7.3), in the app's state store (spec 8). An operation says in its result what became of it,
//! and whoever ran the operation hands that to the store (`lanti_state::Store::keep`): none has to
//! know which operations those are.

use std::path::{Path, PathBuf};

/// An item, by its project's root and its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Of {
    pub project: PathBuf,
    pub key: String,
}

impl Of {
    pub fn new(project: &Path, key: &str) -> Of {
        Of { project: project.to_path_buf(), key: key.to_string() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    /// A lookup gave this BibTeX for the item.
    Fetched(Of, String),
    /// The item has another key now, or is in another project.
    Moved { from: Of, to: Of },
    /// There is a copy of the item.
    Copied { from: Of, to: Of },
    /// The item was deleted.
    Gone(Of),
}
