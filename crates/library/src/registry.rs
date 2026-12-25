//! The projects the app knows (spec 8: app state that rarely changes, as text): a small TOML
//! file, `projects.toml` in the app's config folder ([`Registry::path`]).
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
//!
//! The app and every command write the one file, so it is only changed by [`Registry::change`],
//! which reads it again under a lock.

use crate::fsio::{self, read_opt};
use crate::link::same_dir;
use crate::{Error, Result, dirs, guard};
use std::path::{Path, PathBuf};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table};

#[derive(Clone, Debug)]
pub struct Registry {
    doc: DocumentMut,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownProject {
    pub path: PathBuf,
    pub name: Option<String>,
}

impl Registry {
    /// Where the app `app_id` and the commands keep it; `None` without a home folder.
    pub fn path(app_id: &str) -> Option<PathBuf> {
        dirs::app_config_dir(app_id).map(|d| d.join("projects.toml"))
    }

    /// Read the file at `path`; empty when it isn't there.
    pub fn load(path: &Path) -> Result<Registry> {
        let doc = match read_opt(path)? {
            Some(s) => s.parse::<DocumentMut>().map_err(|e| Error::new("invalid_registry", e.message().to_string()).at(path))?,
            None => DocumentMut::new(),
        };
        if doc.get("project").is_some_and(|p| p.as_array_of_tables().is_none()) || doc.get("global").is_some_and(|g| g.as_str().is_none()) {
            return Err(Error::new("invalid_registry", "expected global = \"PATH\" and [[project]] tables").at(path));
        }
        Ok(Registry { doc })
    }

    /// The only way to change the file at `path`: it is read again, changed by `f` and written
    /// back while no one else can ([`guard::beside`]). What `f` returns; its error, or a file
    /// that doesn't read, leaves the file as it was. A copy read before and written after lost
    /// what others added meanwhile (12 `lib init` at once, one project listed).
    pub fn change<T>(path: &Path, f: impl FnOnce(&mut Registry) -> Result<T>) -> Result<T> {
        let _held = guard::beside(path)?;
        let mut r = Registry::load(path)?;
        let before = r.doc.to_string();
        let out = f(&mut r)?;
        let after = r.doc.to_string();
        if after != before {
            fsio::save(path, after.as_bytes())?;
        }
        Ok(out)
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

    /// The project at `path` as the file has it: one folder can be spelled in two ways, through a
    /// link or in other letter case, and is one project.
    fn known(&self, path: &Path) -> Option<PathBuf> {
        let all = self.projects();
        all.iter().find(|p| p.path == path).or_else(|| all.iter().find(|p| same_dir(&p.path, path))).map(|p| p.path.clone())
    }

    /// Add a project at the end (its path made absolute); `false` when it is known already.
    pub fn add(&mut self, path: &Path, name: Option<&str>) -> Result<bool> {
        let path = std::path::absolute(path).map_err(|e| Error::io(path, e))?;
        if self.known(&path).is_some() {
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

    /// Make a project the global one, adding it when it isn't known.
    pub fn set_global(&mut self, path: &Path) -> Result<()> {
        let path = std::path::absolute(path).map_err(|e| Error::io(path, e))?;
        self.add(&path, None)?;
        // As the list spells it: whoever looks for it there finds it.
        let path = self.known(&path).unwrap_or(path);
        let global = toml_edit::value(path.to_string_lossy().as_ref());
        if self.doc.contains_key("global") {
            self.doc.insert("global", global);
        } else {
            // `global` first in the file, above the tables.
            let mut fresh = DocumentMut::new();
            fresh.insert("global", global);
            for (k, v) in self.doc.iter() {
                fresh.insert(k, v.clone());
            }
            self.doc = fresh;
        }
        Ok(())
    }
}
