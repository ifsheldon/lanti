//! A project: a folder with the marker file at its root (spec 2). The marker holds:
//!
//! ```toml
//! name = "My research"   # optional: how the app shows the project
//! refs = ["refs"]        # the reference directories, relative to the root
//! style = "apa"          # optional: how it is cited (`crate::cited`)
//! related = [            # optional: groups of items that are related (`crate::related`)
//!   ["bohm2022", "bohm2024"],
//! ]
//! ```
//! Without `refs` the reference directory is `refs`. [`crate::marker`] reads it, however much of it
//! can be read. The marker file's name comes from the caller
//! (the product's name is spelled in one place, `brand.rs`).

use crate::fsio::{read_opt, write_atomic};
pub use crate::marker::{DEFAULT_REFS, ProjectConfig};
use crate::{Error, ErrorKind, FileKind, Result, guard};
use std::path::{Path, PathBuf};
use toml_edit::DocumentMut;

#[derive(Clone, Debug)]
pub struct Project {
    /// Absolute.
    pub root: PathBuf,
    /// The marker file's name.
    pub marker: String,
    pub config: ProjectConfig,
}

/// `p` absolute, with no `..` left in it: the folders below are compared by name.
fn absolute(p: &Path) -> Result<PathBuf> {
    let abs = std::path::absolute(p).map_err(|e| Error::io(p, e))?;
    let up = abs.components().any(|c| c == std::path::Component::ParentDir);
    Ok(if up { abs.canonicalize().unwrap_or(abs) } else { abs })
}

/// `p` below `root` as documents and messages say it: `/` between folders on every system.
pub fn rel(root: &Path, p: &Path) -> String {
    p.trim_prefix(root).to_string_lossy().replace('\\', "/")
}

impl Project {
    /// The project whose root is `root`.
    pub fn open(root: &Path, marker: &str) -> Result<Project> {
        let root = absolute(root)?;
        let path = root.join(marker);
        let text = read_opt(&path)?.ok_or_else(|| Error::new(ErrorKind::NotAProject, format!("no {marker} in {}", root.display())).at(&root))?;
        Ok(Project { root, marker: marker.to_string(), config: ProjectConfig::parse(&text) })
    }

    /// The project at `root`, made there unless it is one already. One that is there must open.
    pub fn open_or_make(root: &Path, marker: &str) -> Result<Project> {
        if !root.join(marker).is_file() {
            plan_init(root, marker, &InitOptions::default())?.apply()?;
        }
        Project::open(root, marker)
    }

    /// The project `start` is in: the nearest folder from `start` up that holds the marker file,
    /// as git finds a repository.
    pub fn find(start: &Path, marker: &str) -> Result<Project> {
        let start = absolute(start)?;
        let mut at = Some(start.as_path());
        while let Some(dir) = at {
            if dir.join(marker).is_file() {
                return Project::open(dir, marker);
            }
            at = dir.parent();
        }
        Err(Error::new(ErrorKind::NotAProject, format!("no {marker} in {} or any folder above it", start.display())).at(&start))
    }

    pub fn marker_path(&self) -> PathBuf {
        self.root.join(&self.marker)
    }

    pub fn display_name(&self) -> String {
        self.config.name.clone().unwrap_or_else(|| self.root.file_name().map_or_default(|n| n.to_string_lossy().into_owned()))
    }

    /// An error (`InvalidProject`) when the marker file is wrong where it says the reference
    /// directories: there may be more of them. What adds must know them all, for it would put papers in
    /// the wrong one, and not see that the project has them; so must what is said to be everything.
    pub(crate) fn refs_known(&self) -> Result<()> {
        match self.config.faults.iter().find(|f| f.hides_refs) {
            Some(f) => Err(Error::new(ErrorKind::InvalidProject, format!("{}: {f}. Put it right first: the project may have reference directories it doesn't tell of", self.marker)).at(self.marker_path())),
            None => Ok(()),
        }
    }

    /// Each reference directory: its name as configured, and its path.
    pub fn refs_dirs(&self) -> Vec<(String, PathBuf)> {
        self.config.refs.iter().map(|r| (r.clone(), self.root.join(r))).collect()
    }
}

/// What `init` will do, worked out before anything is written.
#[derive(Clone, Debug)]
pub struct InitPlan {
    pub root: PathBuf,
    pub marker_path: PathBuf,
    marker_text: String,
    /// Folders to create (the root itself when it doesn't exist, and the reference directory).
    pub create_dirs: Vec<PathBuf>,
    pub gitignore: Option<GitignoreChange>,
}

#[derive(Clone, Debug)]
pub struct GitignoreChange {
    pub path: PathBuf,
    pub rule: String,
    /// The rules are in the file already: nothing to write.
    pub present: bool,
    new_text: String,
}

#[derive(Clone, Debug, Default)]
pub struct InitOptions {
    pub name: Option<String>,
    /// Write rules to `.gitignore` that ignore the PDFs and books under the reference directories.
    pub gitignore: bool,
}

/// The `.gitignore` rules for the PDFs and books under `refs`, a line each (a project made by `init`
/// has one reference directory).
fn gitignore_rule(refs: &str) -> String {
    FileKind::ALL.map(|k| format!("/{refs}/**/*.{}", k.ext())).join("\n")
}

/// The marker file's text for a new project.
fn marker_text(name: Option<&str>) -> String {
    let mut doc = DocumentMut::new();
    if let Some(n) = name {
        doc.insert("name", toml_edit::value(n));
    }
    doc.insert("refs", toml_edit::value([DEFAULT_REFS].into_iter().collect::<toml_edit::Array>()));
    doc.to_string()
}

/// Plan a new project at `root`. An error when the marker is there already (the project exists)
/// or `root` lies inside another project's reference directory (it would be a collection).
pub fn plan_init(root: &Path, marker: &str, opts: &InitOptions) -> Result<InitPlan> {
    let root = absolute(root)?;
    let marker_path = root.join(marker);
    if marker_path.exists() {
        return Err(already(&root, &marker_path));
    }
    if root.exists() && !root.is_dir() {
        return Err(Error::new(ErrorKind::InvalidArgument, format!("{} isn't a folder", root.display())).at(&root));
    }
    if let Some(parent) = root.parent()
        && let Ok(outer) = Project::find(parent, marker)
        && outer.refs_dirs().iter().any(|(_, d)| root.starts_with(d))
    {
        return Err(Error::new(ErrorKind::InsideProject, format!("{} is inside the reference directory of the project at {}", root.display(), outer.root.display())).at(&root));
    }
    let mut create_dirs = Vec::new();
    if !root.exists() {
        create_dirs.push(root.clone());
    }
    let refs = root.join(DEFAULT_REFS);
    if !refs.is_dir() {
        create_dirs.push(refs);
    }
    let gitignore = opts.gitignore.then(|| ignoring(&root)).transpose()?;
    Ok(InitPlan { marker_path, marker_text: marker_text(opts.name.as_deref()), create_dirs, gitignore, root })
}

/// The `.gitignore` of `root` with the rules for the PDFs and books in it.
fn ignoring(root: &Path) -> Result<GitignoreChange> {
    let path = root.join(".gitignore");
    let rule = gitignore_rule(DEFAULT_REFS);
    let mut new_text = read_opt(&path)?.unwrap_or_default();
    let missing: Vec<&str> = rule.lines().filter(|r| !new_text.lines().any(|l| l.trim() == *r)).collect();
    let present = missing.is_empty();
    if !present {
        if !new_text.is_empty() && !new_text.ends_with('\n') {
            new_text.push('\n');
        }
        for r in missing {
            new_text.extend([r, "\n"]);
        }
    }
    Ok(GitignoreChange { path, rule, present, new_text })
}

fn already(root: &Path, marker: &Path) -> Error {
    Error::new(ErrorKind::ProjectExists, format!("{} is a project already", root.display())).at(marker)
}

impl InitPlan {
    /// Makes it. Under the project's lock, and looked at again there: another may have made it since
    /// the plan was, and this would write over its name.
    pub fn apply(&self) -> Result<()> {
        std::fs::create_dir_all(&self.root).map_err(|e| Error::io(&self.root, e))?;
        let _held = guard::projects([self.root.as_path()])?;
        if self.marker_path.exists() {
            return Err(already(&self.root, &self.marker_path));
        }
        for d in &self.create_dirs {
            std::fs::create_dir_all(d).map_err(|e| Error::io(d, e))?;
        }
        if self.gitignore.is_some() {
            let g = ignoring(&self.root)?;
            if !g.present {
                write_atomic(&g.path, g.new_text.as_bytes())?;
            }
        }
        // The marker last: a project that is there is whole.
        write_atomic(&self.marker_path, self.marker_text.as_bytes())
    }
}
