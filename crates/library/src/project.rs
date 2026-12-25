//! A project: a folder with the marker file at its root (spec 2). The marker holds two things:
//!
//! ```toml
//! name = "My research"   # optional: how the app shows the project
//! refs = ["refs"]        # the reference directories, relative to the root
//! ```
//! Without `refs` the reference directory is `refs`. The marker file's name comes from the caller
//! (the product's name is spelled in one place, `brand.rs`).

use crate::fsio::{is_safe_relative, read_opt, write_atomic};
use crate::{Error, Result, guard};
use std::path::{Path, PathBuf};
use toml_edit::{DocumentMut, Item, Value};

pub const DEFAULT_REFS: &str = "refs";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectConfig {
    pub name: Option<String>,
    /// Relative to the root, `/`-separated.
    pub refs: Vec<String>,
}

impl ProjectConfig {
    pub fn parse(src: &str) -> std::result::Result<Self, String> {
        let doc: DocumentMut = src.parse().map_err(|e: toml_edit::TomlError| e.message().to_string())?;
        let name = match doc.get("name") {
            None => None,
            Some(i) => Some(i.as_str().ok_or("name must be text")?.to_string()),
        };
        let refs = match doc.get("refs") {
            None => vec![DEFAULT_REFS.to_string()],
            Some(Item::Value(Value::Array(a))) => {
                let mut refs = Vec::new();
                for v in a.iter() {
                    let r = v.as_str().ok_or("refs must be a list of folder paths")?.trim_end_matches('/').to_string();
                    if !is_safe_relative(&r) {
                        return Err(format!("refs: {r:?} must be a folder inside the project"));
                    }
                    if !refs.contains(&r) {
                        refs.push(r);
                    }
                }
                refs
            }
            Some(_) => return Err("refs must be a list of folder paths".into()),
        };
        Ok(Self { name, refs })
    }

    /// The marker file's text for a new project.
    fn to_toml(&self) -> String {
        let mut doc = DocumentMut::new();
        if let Some(n) = &self.name {
            doc.insert("name", toml_edit::value(n.as_str()));
        }
        doc.insert("refs", toml_edit::value(self.refs.iter().map(String::as_str).collect::<toml_edit::Array>()));
        doc.to_string()
    }
}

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
        let text = read_opt(&path)?.ok_or_else(|| Error::new("not_a_project", format!("no {marker} in {}", root.display())).at(&root))?;
        let config = ProjectConfig::parse(&text).map_err(|e| Error::new("invalid_project", e).at(&path))?;
        Ok(Project { root, marker: marker.to_string(), config })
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
        Err(Error::new("not_a_project", format!("no {marker} in {} or any folder above it", start.display())).at(&start))
    }

    pub fn marker_path(&self) -> PathBuf {
        self.root.join(&self.marker)
    }

    pub fn display_name(&self) -> String {
        self.config.name.clone().unwrap_or_else(|| self.root.file_name().map_or_default(|n| n.to_string_lossy().into_owned()))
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
    pub marker_text: String,
    /// Folders to create (the root itself when it doesn't exist, and the reference directory).
    pub create_dirs: Vec<PathBuf>,
    pub gitignore: Option<GitignoreChange>,
}

#[derive(Clone, Debug)]
pub struct GitignoreChange {
    pub path: PathBuf,
    pub rule: String,
    /// The rule is in the file already: nothing to write.
    pub present: bool,
    pub new_text: String,
}

#[derive(Clone, Debug, Default)]
pub struct InitOptions {
    pub name: Option<String>,
    /// Write one rule to `.gitignore` that ignores PDFs under the reference directories.
    pub gitignore: bool,
}

/// The `.gitignore` rule for PDFs under `refs` (one rule; a project made by `init` has one
/// reference directory).
fn gitignore_rule(refs: &str) -> String {
    format!("/{refs}/**/*.pdf")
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
        return Err(Error::new("invalid_argument", format!("{} isn't a folder", root.display())).at(&root));
    }
    if let Some(parent) = root.parent()
        && let Ok(outer) = Project::find(parent, marker)
        && outer.refs_dirs().iter().any(|(_, d)| root.starts_with(d))
    {
        return Err(Error::new("inside_project", format!("{} is inside the reference directory of the project at {}", root.display(), outer.root.display())).at(&root));
    }
    let config = ProjectConfig { name: opts.name.clone(), refs: vec![DEFAULT_REFS.to_string()] };
    let mut create_dirs = Vec::new();
    if !root.exists() {
        create_dirs.push(root.clone());
    }
    let refs = root.join(DEFAULT_REFS);
    if !refs.is_dir() {
        create_dirs.push(refs);
    }
    let gitignore = opts.gitignore.then(|| ignoring(&root)).transpose()?;
    Ok(InitPlan { marker_path, marker_text: config.to_toml(), create_dirs, gitignore, root })
}

/// The `.gitignore` of `root` with the rule for the PDFs in it.
fn ignoring(root: &Path) -> Result<GitignoreChange> {
    let path = root.join(".gitignore");
    let rule = gitignore_rule(DEFAULT_REFS);
    let mut new_text = read_opt(&path)?.unwrap_or_default();
    let present = new_text.lines().any(|l| l.trim() == rule);
    if !present {
        if !new_text.is_empty() && !new_text.ends_with('\n') {
            new_text.push('\n');
        }
        new_text.push_str(&rule);
        new_text.push('\n');
    }
    Ok(GitignoreChange { path, rule, present, new_text })
}

fn already(root: &Path, marker: &Path) -> Error {
    Error::new("project_exists", format!("{} is a project already", root.display())).at(marker)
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
