//! The projects the app knows (spec 8: app state that rarely changes, as text): a small TOML
//! file whose path the caller gives (`projects.toml` in the app's config folder).
//!
//! ```toml
//! global = "/home/me/Papers"
//!
//! [[project]]
//! path = "/home/me/Papers"
//!
//! [[project]]
//! path = "/home/me/code/thesis"
//! name = "Thesis"
//! ```
//! The order of the `[[project]]` tables is the order the app shows them in. Edits go through
//! `toml_edit`, keeping comments and keys this version doesn't know.

use crate::fsio::{read_opt, write_atomic};
use crate::{Error, Result};
use std::path::{Path, PathBuf};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table};

#[derive(Clone, Debug)]
pub struct Registry {
    path: PathBuf,
    doc: DocumentMut,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownProject {
    pub path: PathBuf,
    pub name: Option<String>,
}

impl Registry {
    /// Read the file at `path`; empty when it isn't there.
    pub fn load(path: &Path) -> Result<Registry> {
        let doc = match read_opt(path)? {
            Some(s) => s.parse::<DocumentMut>().map_err(|e| Error::new("invalid_registry", e.message().to_string()).at(path))?,
            None => DocumentMut::new(),
        };
        if doc.get("project").is_some_and(|p| p.as_array_of_tables().is_none()) || doc.get("global").is_some_and(|g| g.as_str().is_none()) {
            return Err(Error::new("invalid_registry", "expected global = \"PATH\" and [[project]] tables").at(path));
        }
        Ok(Registry { path: path.to_path_buf(), doc })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn projects(&self) -> Vec<KnownProject> {
        self.doc
            .get("project")
            .and_then(Item::as_array_of_tables)
            .into_iter()
            .flat_map(|a| a.iter())
            .filter_map(|t| Some(KnownProject { path: PathBuf::from(t.get("path")?.as_str()?), name: t.get("name").and_then(Item::as_str).map(str::to_string) }))
            .collect()
    }

    pub fn global(&self) -> Option<PathBuf> {
        self.doc.get("global").and_then(Item::as_str).map(PathBuf::from)
    }

    /// Add a project at the end (its path made absolute); `false` when it is known already.
    pub fn add(&mut self, path: &Path, name: Option<&str>) -> Result<bool> {
        let path = std::path::absolute(path).map_err(|e| Error::io(path, e))?;
        if self.projects().iter().any(|p| p.path == path) {
            return Ok(false);
        }
        if !self.doc.contains_key("project") {
            self.doc.insert("project", Item::ArrayOfTables(ArrayOfTables::new()));
        }
        let Some(a) = self.doc.get_mut("project").and_then(Item::as_array_of_tables_mut) else { return Ok(false) };
        let mut t = Table::new();
        t.insert("path", toml_edit::value(path.to_string_lossy().as_ref()));
        if let Some(n) = name {
            t.insert("name", toml_edit::value(n));
        }
        if !a.is_empty() {
            t.decor_mut().set_prefix("\n");
        }
        a.push(t);
        Ok(true)
    }

    /// Forget a project (and that it was the global one); `false` when it wasn't known.
    pub fn remove(&mut self, path: &Path) -> bool {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        if self.global().as_deref() == Some(path.as_path()) {
            self.doc.remove("global");
        }
        let Some(a) = self.doc.get_mut("project").and_then(Item::as_array_of_tables_mut) else { return false };
        let before = a.len();
        a.retain(|t| t.get("path").and_then(Item::as_str).map(Path::new) != Some(path.as_path()));
        a.len() != before
    }

    /// Make a project the global one, adding it when it isn't known.
    pub fn set_global(&mut self, path: &Path) -> Result<()> {
        let path = std::path::absolute(path).map_err(|e| Error::io(path, e))?;
        self.add(&path, None)?;
        // `global` first in the file, above the tables.
        let mut fresh = DocumentMut::new();
        fresh.insert("global", toml_edit::value(path.to_string_lossy().as_ref()));
        for (k, v) in self.doc.iter() {
            if k != "global" {
                fresh.insert(k, v.clone());
            }
        }
        if self.doc.contains_key("global") {
            self.doc.insert("global", toml_edit::value(path.to_string_lossy().as_ref()));
        } else {
            self.doc = fresh;
        }
        Ok(())
    }

    pub fn save(&self) -> Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        write_atomic(&self.path, self.doc.to_string().as_bytes())
    }
}
