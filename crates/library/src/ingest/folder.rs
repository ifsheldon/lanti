//! A folder of PDFs and books, to be added whole: each folder in it that has some is a collection
//! (spec 7.1). Only looked through here; they are then added as any file is, copied, so the folder stays
//! as it was. It is no project and doesn't become one: a project is opened where it is.

use super::{AddOptions, Input, Request};
use crate::project::Project;
use crate::{Collection, Error, ErrorKind, FileKind, Result, collection};
use std::path::{Path, PathBuf};

/// What a folder has to add.
#[derive(Clone, Debug, Default)]
pub struct Found {
    /// The PDFs and books, those of one folder together, and the collection each folder is: its name and
    /// those above it below the folder looked through, as collections may be called.
    pub papers: Vec<(Collection, Vec<PathBuf>)>,
    /// Folders that couldn't be read, and why.
    pub unread: Vec<Error>,
    /// Folders in it that are projects: passed over.
    pub projects: Vec<PathBuf>,
}

impl Found {
    pub fn count(&self) -> usize {
        self.papers.iter().map(|(_, files)| files.len()).sum()
    }

    /// Its papers to be added as `opts` says, each to its folder's collection in the collection
    /// `under` (empty: the top), which is made with the first paper in it, as any is.
    pub fn requests(&self, under: &Collection, opts: &AddOptions) -> Vec<(Request, AddOptions)> {
        let of = |(below, files): &(Collection, Vec<PathBuf>)| {
            let opts = AddOptions { collection: under.iter().chain(&**below).cloned().collect(), ..opts.clone() };
            files.iter().map(|f| (Request { label: f.to_string_lossy().into_owned(), input: Input::Paper(f.clone()), lost: Vec::new() }, opts.clone())).collect::<Vec<_>>()
        };
        self.papers.iter().flat_map(of).collect()
    }
}

/// The PDFs and books in `dir` and the folders below it, by name, to be added to `project`. What is
/// hidden isn't looked at, nor folders that are links, projects (`marker` is in them) or `project`'s
/// own reference directories. `IsProject` when `dir` is a project, `InvalidArgument` when it is
/// in `project`'s library.
pub fn look(dir: &Path, project: &Project, marker: &str) -> Result<Found> {
    let real = dir.canonicalize().map_err(|e| Error::io(dir, e))?;
    if !real.is_dir() {
        return Err(Error::new(ErrorKind::InvalidArgument, format!("{} isn't a folder", dir.display())).at(dir));
    }
    if real.join(marker).is_file() {
        return Err(Error::new(ErrorKind::IsProject, format!("{} is a project, not a folder of papers", dir.display())).at(dir));
    }
    let own: Vec<PathBuf> = project.refs_dirs().into_iter().filter_map(|(_, r)| r.canonicalize().ok()).collect();
    if own.iter().any(|r| real.starts_with(r)) {
        return Err(Error::new(ErrorKind::InvalidArgument, format!("{} is in this project's library already", dir.display())).at(dir));
    }
    let mut found = Found::default();
    let mut todo = vec![(real, Collection::default())];
    while let Some((dir, here)) = todo.pop() {
        let entries = match std::fs::read_dir(&dir).and_then(Iterator::collect::<std::io::Result<Vec<_>>>) {
            Ok(entries) => entries,
            Err(e) if here.is_empty() => return Err(Error::io(&dir, e)),
            Err(e) => {
                found.unread.push(Error::io(&dir, e));
                continue;
            }
        };
        let (mut files, mut folders) = (Vec::new(), Vec::new());
        for e in entries {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                if path.join(marker).is_file() {
                    found.projects.push(path);
                } else if !own.contains(&path) {
                    folders.push((path, here.child(collection::folder(&name))));
                }
            } else if FileKind::of_name(&name).is_some() && path.is_file() {
                files.push(path);
            }
        }
        files.sort();
        folders.sort();
        if !files.is_empty() {
            found.papers.push((here, files));
        }
        todo.extend(folders.into_iter().rev());
    }
    Ok(found)
}
