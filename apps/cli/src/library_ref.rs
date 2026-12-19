//! The reference library as the PDF commands see it (spec 11.1, 4.6, 6):
//!
//! - `@KEY` wherever a command takes a PDF's path names the item's main attachment,
//!   `<KEY>.pdf`; `@KEY/NAME` another of its attachments. The project is the one `lib` would
//!   use: `--project DIR`, `--global`, else the one the current folder is in. A file whose name
//!   starts with `@` is still reachable as `./@name.pdf`.
//! - A library attachment is never written: [`guard_write`], called from `confine::write`
//!   (which every write a command makes for its caller passes through), refuses a target that is
//!   one, named as `@KEY` or by its path.

use crate::brand;
use crate::cmd::library::{ProjectArgs, project};
use crate::out::{BIN, Fail};
use reader_library::item::{BIB_FILE, is_item_file};
use reader_library::{Item, Project, scan};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

thread_local! {
    // Per thread: `batch` and `mcp` run jobs with different flags on their worker threads, each
    // dispatched (and its inputs resolved) on its own.
    static PROJECT: RefCell<ProjectArgs> = RefCell::new(ProjectArgs::default());
}

/// The project flags of the command being dispatched on this thread.
pub fn set_project(p: &ProjectArgs) {
    PROJECT.with(|c| *c.borrow_mut() = p.clone());
}

/// An attachment named by `@KEY[/NAME]`.
pub struct ItemRef {
    pub project: Project,
    pub item: Item,
    /// The attachment's file name in the item folder.
    pub file: String,
    pub path: PathBuf,
}

/// `@KEY` or `@KEY/NAME` split, or `None` for anything else.
pub fn parse(arg: &str) -> Option<(&str, Option<&str>)> {
    let rest = arg.strip_prefix('@')?;
    Some(match rest.split_once('/') {
        Some((k, f)) => (k, Some(f)),
        None => (rest, None),
    })
}

/// The item `key` in the current project, read now. Finds the folder without reading the
/// other items (a 5000-item project is listed, not loaded).
pub fn item(key: &str) -> Result<(Project, Item), Fail> {
    let p = PROJECT.with(|c| project(&c.borrow()))?;
    let mut problems = Vec::new();
    let found = scan::find_items(&p, &mut problems);
    let (refs, coll, dir) = found.iter().find(|(_, _, d)| d.file_name().is_some_and(|n| n == key)).ok_or_else(|| {
        Fail::new("no_such_item", 2, format!("no item {key} in the project at {}", p.root.display())).hint(format!("`{BIN} lib list` lists the keys; --project DIR or --global picks another project; a file whose name starts with @ is ./@{key}"))
    })?;
    let item = Item::load(dir, refs, coll.clone());
    Ok((p, item))
}

/// What `@KEY[/NAME]` names: the attachment, which must be on disk.
pub fn lookup(arg: &str) -> Result<ItemRef, Fail> {
    let (key, file) = parse(arg).ok_or_else(|| Fail::usage(format!("`{arg}` isn't @KEY or @KEY/FILE")))?;
    if key.is_empty() {
        return Err(Fail::usage(format!("`{arg}`: name an item, @KEY (a file whose name starts with @ is ./{arg})")));
    }
    let (project, item) = item(key)?;
    let name = match file {
        Some(f) if f.is_empty() || f.contains(['/', '\\']) || f.starts_with('.') || is_item_file(f) => {
            return Err(Fail::usage(format!("`{arg}`: {f:?} isn't an attachment's file name")).hint(format!("`{BIN} lib show {key}` lists its attachments")));
        }
        Some(f) => f.to_string(),
        None => format!("{key}.pdf"),
    };
    if !item.files.contains(&name) {
        let listed = item.has_attachment(&name);
        let msg = if listed { format!("{key}'s attachment {name} isn't on disk") } else { format!("{key} has no attachment {name}") };
        let hint = if listed { format!("`{BIN} lib fetch {key}` downloads it") } else { format!("`{BIN} lib show {key}` lists its attachments; `{BIN} lib fetch {key}` downloads what lock.toml lists") };
        return Err(Fail::new("attachment_missing", 2, msg).hint(hint));
    }
    let path = item.dir.join(&name);
    Ok(ItemRef { project, item, file: name, path })
}

/// A command's file argument as a path: `@KEY[/NAME]` resolved, anything else as given.
pub fn resolve(name: &str) -> Result<String, Fail> {
    if parse(name).is_none() {
        return Ok(name.to_string());
    }
    Ok(lookup(name)?.path.to_string_lossy().into_owned())
}

/// The item folder `path` is an attachment in, and its file name: a file directly in a folder
/// holding `ref.bib` (spec 2: that makes it an item), not one of the item's own files (spec 4.6:
/// every other file there is an attachment), inside a project (the marker file above it).
pub fn attachment_of(path: &Path) -> Option<(PathBuf, String)> {
    let real = path.canonicalize().ok()?;
    if !real.is_file() {
        return None;
    }
    let dir = real.parent()?;
    let name = real.file_name()?.to_string_lossy().into_owned();
    if name.starts_with('.') || is_item_file(&name) || !dir.join(BIB_FILE).is_file() {
        return None;
    }
    dir.ancestors().skip(1).any(|a| a.join(brand::PROJECT_FILE).is_file()).then(|| (dir.to_path_buf(), name))
}

/// Refuse to write `path` when it is a library attachment (spec 4.6: never changed once
/// added; 6: a page edit on one is saved as another file).
pub fn guard_write(path: &str) -> Result<(), Fail> {
    let found = if let Some((key, file)) = parse(path) {
        Some((key.to_string(), file.map_or(format!("{key}.pdf"), str::to_string)))
    } else {
        attachment_of(Path::new(path)).map(|(dir, name)| (dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), name))
    };
    match found {
        None => Ok(()),
        Some((key, name)) => Err(Fail::new("library_attachment", 2, format!("{key}'s attachment {name} is in the library, and a library attachment is never changed")).file(path).hint(format!(
            "write the result to another file with -o (the item's assets/ folder keeps it with the item); annotations go in its annotation.jsonc: `{BIN} annotate @{key} --quote TEXT`"
        ))),
    }
}
