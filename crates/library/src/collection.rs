//! Making and renaming a collection (spec 3: a collection is a folder below a reference
//! directory), the name checked as every system the project may be opened on would take it. The
//! command line makes one by putting something in it, and renames it (`lib collection rename`):
//! the links into it and out of it follow, which a folder renamed by hand breaks.

use crate::link::{self, Link};
use crate::project::Project;
use crate::{Error, Result, key};
use std::path::{Path, PathBuf};

/// Why a name can't be a collection's folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    Empty,
    /// `/ \ : * ? " < > |` or a control character: not in a folder name on every system.
    Character,
    /// Starts with a dot (hidden: a scan skips it), or ends with a dot or a space (Windows drops them).
    Edges,
    /// A name Windows keeps for devices (`con`, `aux`, `com1`…).
    Reserved,
    /// Longer than file systems take (255 bytes).
    TooLong,
    /// A folder or file of that name is beside it already (case ignored: macOS and Windows).
    Taken,
}

impl NameProblem {
    /// Said of `name`, for a caller that only checks ([`check_rename`]).
    pub fn error(self, name: &str) -> Error {
        let why = match self {
            NameProblem::Empty => "a collection needs a name",
            NameProblem::Character => "a folder name can't have / \\ : * ? \" < > | or control characters",
            NameProblem::Edges => "a folder name can't start with a dot or end with a dot or a space",
            NameProblem::Reserved => "Windows keeps this name for itself",
            NameProblem::TooLong => "the name is longer than file systems take (255 bytes)",
            NameProblem::Taken => "a collection, item or file of this name is there already",
        };
        Error::new(if self == NameProblem::Taken { "key_exists" } else { "invalid_argument" }, format!("{name:?}: {why}"))
    }
}

/// Whether `name` can be a folder's name on macOS, Linux and Windows alike.
pub fn check_name(name: &str) -> std::result::Result<(), NameProblem> {
    if name.is_empty() {
        return Err(NameProblem::Empty);
    }
    if name.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
        return Err(NameProblem::Character);
    }
    if name.starts_with('.') || name.ends_with('.') || name.ends_with(' ') || name.starts_with(' ') {
        return Err(NameProblem::Edges);
    }
    if key::is_reserved(name.trim_end()) {
        return Err(NameProblem::Reserved);
    }
    if name.len() > 255 {
        return Err(NameProblem::TooLong);
    }
    Ok(())
}

/// Whether a folder in `dir` is named `name`, case ignored.
fn taken_in(dir: &Path, name: &str) -> bool {
    std::fs::read_dir(dir).is_ok_and(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().to_lowercase() == name.to_lowercase()))
}

/// The folder of the collection `parts` (empty: a reference directory's top) where new things
/// go: in the first reference directory that has it, else the first. Refused through a link or
/// an item.
fn parent_dir(project: &Project, parts: &[String]) -> Result<PathBuf> {
    let dirs = project.refs_dirs();
    let rel = parts.join("/");
    let (_, refs) = dirs.iter().find(|(_, r)| !parts.is_empty() && r.join(&rel).is_dir()).or_else(|| dirs.first()).cloned().ok_or_else(|| Error::new("invalid_project", "the project has no reference directory"))?;
    if parts.is_empty() {
        return Ok(refs);
    }
    crate::ingest::refuse_symlinks(&refs, &rel)?;
    let dir = refs.join(&rel);
    if link::is_leaf(&dir) {
        return Err(Error::new("invalid_argument", format!("{} is an item, not a collection", dir.display())).at(&dir));
    }
    Ok(dir)
}

/// Check `name` for a new collection in the collection `parent` (empty: the top): its problem.
pub fn check_new(project: &Project, parent: &[String], name: &str) -> std::result::Result<(), NameProblem> {
    check_name(name)?;
    match parent_dir(project, parent) {
        Ok(dir) if taken_in(&dir, name) => Err(NameProblem::Taken),
        _ => Ok(()),
    }
}

/// Make the collection `name` in the collection `parent`: its folder.
pub fn create(project: &Project, parent: &[String], name: &str) -> Result<PathBuf> {
    check_name(name).map_err(|p| p.error(name))?;
    let dir = parent_dir(project, parent)?;
    if taken_in(&dir, name) {
        return Err(NameProblem::Taken.error(name));
    }
    std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let new = dir.join(name);
    #[expect(clippy::create_dir, reason = "one folder, made fresh: one already there must be an error")]
    std::fs::create_dir(&new).map_err(|e| Error::io(&new, e))?;
    Ok(new)
}

/// The folders of the collection `parts`, one per reference directory that has it.
fn folders(project: &Project, parts: &[String]) -> Vec<PathBuf> {
    let rel = parts.join("/");
    project.refs_dirs().into_iter().map(|(_, r)| r.join(&rel)).filter(|d| std::fs::symlink_metadata(d).is_ok_and(|m| m.is_dir()) && !link::is_leaf(d)).collect()
}

/// Check `name` as the new name of the collection `parts`: its problem. The same name in
/// another case is a rename (macOS and Windows show the change).
pub fn check_rename(project: &Project, parts: &[String], name: &str) -> std::result::Result<(), NameProblem> {
    check_name(name)?;
    let old = parts.last().map_or("", String::as_str);
    if old.to_lowercase() == name.to_lowercase() {
        return Ok(());
    }
    if folders(project, parts).iter().any(|d| d.parent().is_some_and(|p| taken_in(p, name))) { Err(NameProblem::Taken) } else { Ok(()) }
}

/// Rename the collection `parts` to `name` (its folder in every reference directory that has
/// it): the new collection path. Items keep their keys; their folders move with it, and the
/// links among `links` (the project's) into it and out of it are made right; those that couldn't
/// be, with why.
pub fn rename(project: &Project, links: &[Link], parts: &[String], name: &str) -> Result<(Vec<String>, Vec<link::Unlinked>)> {
    check_rename(project, parts, name).map_err(|p| p.error(name))?;
    let found = folders(project, parts);
    if found.is_empty() {
        return Err(Error::new("no_such_collection", format!("no collection {} in the project", parts.join("/"))));
    }
    let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
    for from in found {
        let to = from.with_file_name(name);
        // A change of case alone goes through another name: on macOS and Windows the two are one.
        let r = if from.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == name.to_lowercase()) {
            let via = from.with_file_name(format!(".{name}.renaming"));
            std::fs::rename(&from, &via).and_then(|()| std::fs::rename(&via, &to))
        } else {
            std::fs::rename(&from, &to)
        };
        if let Err(e) = r {
            // Put back the folders renamed before this one; the first error is what's reported.
            for (a, b) in done.into_iter().rev() {
                std::fs::rename(&b, &a).unwrap_or_default();
            }
            return Err(Error::io(&from, e));
        }
        done.push((from, to));
    }
    let mut out = parts.to_vec();
    if let Some(last) = out.last_mut() {
        *last = name.to_string();
    }
    Ok((out, link::relink(links, &done)))
}
