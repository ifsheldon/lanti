//! Where an attachment went when its file isn't in place any more: its item's folder renamed or
//! moved outside the app (spec 10). Only its bytes are left to know it by, and one paper can be in
//! a project twice, so what the project had before counts too.

use crate::Library;
use std::path::{Path, PathBuf};

/// The attachments in the project with these bytes (`hash`, as `lock.toml` records it) that are on
/// disk, by their paths from its root. The items it only links to are another project's.
pub fn copies(lib: &Library, hash: &str) -> Vec<PathBuf> {
    let root = &lib.project.root;
    let held = lib.items.iter().filter(|it| !it.outside).flat_map(|it| it.lock.iter().filter(|e| !e.is_asset() && e.hash.as_deref() == Some(hash)).map(|e| it.dir.join(&e.name)));
    held.filter(|p| p.is_file()).filter_map(|p| p.strip_prefix(root).ok().map(Path::to_path_buf)).collect()
}

/// Where the attachment went, given the [`copies`] there were while it was in place: the one copy
/// that is new since. `None` when none is, and when several are, as nothing tells them apart.
pub fn went(lib: &Library, hash: &str, before: &[PathBuf]) -> Option<PathBuf> {
    let mut new = copies(lib, hash).into_iter().filter(|p| !before.contains(p));
    let found = new.next()?;
    new.next().is_none().then_some(found)
}
