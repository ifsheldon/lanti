//! The reference library as the PDF commands see it (spec 11.1, 4.6, 6):
//!
//! - `@KEY` wherever a command takes a PDF's path names the item's main attachment,
//!   `<KEY>.pdf` (else its first PDF by name, else the same of its books: `Item::main_attachment`); `@KEY/NAME` another of
//!   its attachments. The project is the one `lib` would
//!   use: `--project DIR`, `--global`, else the one the current folder is in. A file whose name
//!   starts with `@` is still reachable as `./@name.pdf`.
//! - A library attachment is never written, nor a file the library keeps itself (`ref.bib`,
//!   the project file): [`guard_write`], called from `confine::write` (which every write a
//!   command makes for its caller passes through), refuses a target that is one, named as
//!   `@KEY` or by its path.

use super::exits::Own;
use crate::brand;
use crate::cmd::library::{ProjectArgs, project};
use crate::out::{BIN, Fail};
use lanti_library::item::{self, is_item_file};
use lanti_library::{Collection, ErrorKind, Item, Project, scan};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

thread_local! {
    // Per thread: `batch` and `mcp` run jobs with different flags on their worker threads, each
    // dispatched (and its inputs resolved) on its own.
    static PROJECT: RefCell<ProjectArgs> = RefCell::new(ProjectArgs::default());
}

/// The project flags of the command being dispatched on this thread.
pub fn set_project(p: &ProjectArgs) {
    PROJECT.set(p.clone());
}

/// An attachment named by `@KEY[/NAME]`.
pub struct ItemRef {
    /// `None` for an item folder outside any project (`item::attachment_of`).
    pub project: Option<Project>,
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

/// An argument that is an item, not one of its files, for clap: `KEY`, or `@KEY` as the PDF
/// commands take it (a key never starts with `@`).
pub fn key_arg(arg: &str) -> Result<String, String> {
    match parse(arg) {
        None => Ok(arg.to_string()),
        Some((key, None)) if !key.is_empty() => Ok(key.to_string()),
        Some(_) => Err("this takes an item: KEY or @KEY".to_string()),
    }
}

/// The item `key` in the current project, read now.
pub fn item(key: &str) -> Result<(Project, Item), Fail> {
    let p = PROJECT.with_borrow(project)?;
    let item = load(&p, key)?;
    Ok((p, item))
}

/// The item `key` in `p`, read now: its folder found without reading the other items (a
/// 5000-item project is listed, not loaded: `scan::find_item`), and `duplicate_key` when two
/// folders hold the key, so a command never picks one of them.
pub fn load(p: &Project, key: &str) -> Result<Item, Fail> {
    scan::find_item(p, key).map_err(crate::cmd::library::fail)
}

/// What `@KEY[/NAME]` names: the attachment, which must be on disk.
pub fn lookup(arg: &str) -> Result<ItemRef, Fail> {
    let (key, file) = parse(arg).ok_or_else(|| Fail::usage(format!("`{arg}` isn't @KEY or @KEY/FILE")))?;
    if key.is_empty() {
        return Err(Fail::usage(format!("`{arg}`: name an item, @KEY (a file whose name starts with @ is ./{arg})")));
    }
    let (project, item) = item(key).map_err(|f| {
        if f.is(ErrorKind::NoSuchItem) { f.hint(format!("`{BIN} lib list` lists the keys; --project DIR or --global picks another project; a file whose name starts with @ is ./{arg}")) } else { f }
    })?;
    let name = match file {
        Some(f) if f.is_empty() || f.contains(['/', '\\']) || f.starts_with('.') || is_item_file(f) => {
            return Err(Fail::usage(format!("`{arg}`: {f:?} isn't an attachment's file name")).hint(format!("`{BIN} lib show {key}` lists its attachments")));
        }
        Some(f) => f.to_string(),
        // The main attachment (`Item::main_attachment`: `<KEY>.pdf`, else its first PDF by name, else a book),
        // the one the app opens from the row.
        None => match item.main_attachment() {
            Some(m) => m.to_string(),
            None => return Err(Fail::of(ErrorKind::AttachmentMissing, format!("{key} has no PDF or EPUB")).hint(format!("`{BIN} lib show {key}` lists its attachments, @{key}/FILE names one; `{BIN} lib fetch {key}` downloads what lock.toml lists"))),
        },
    };
    if !item.files.contains(&name) {
        let listed = item.has_attachment(&name);
        let msg = if listed { format!("{key}'s attachment {name} isn't on disk") } else { format!("{key} has no attachment {name}") };
        let hint = if listed { format!("`{BIN} lib fetch {key}` downloads it") } else { format!("`{BIN} lib show {key}` lists its attachments; `{BIN} lib fetch {key}` downloads what lock.toml lists") };
        return Err(Fail::of(ErrorKind::AttachmentMissing, msg).hint(hint));
    }
    let path = item.dir.join(&name);
    Ok(ItemRef { project: Some(project), item, file: name, path })
}

/// A command's file argument as a path: `@KEY[/NAME]` resolved, anything else as given.
pub fn resolve(name: &str) -> Result<String, Fail> {
    if parse(name).is_none() {
        return Ok(name.to_string());
    }
    Ok(lookup(name)?.path.to_string_lossy().into_owned())
}

/// The item folder `path` is an attachment in, and its file name (`item::attachment_of`).
pub fn attachment_of(path: &Path) -> Option<(PathBuf, String)> {
    item::attachment_of(path, brand::PROJECT_FILE)
}

/// The item and attachment `arg` names: `@KEY[/FILE]`, or a path to a library attachment, in a
/// project (the current one, as the flags pick it) or an item folder on its own. `None` when it
/// is neither.
pub fn item_ref(arg: &str) -> Option<Result<ItemRef, Fail>> {
    if parse(arg).is_some() {
        return Some(lookup(arg));
    }
    let (dir, name) = attachment_of(Path::new(arg))?;
    let path = dir.join(&name);
    // Read where it is: the folder is the item whichever project (if any) it is in, and finding
    // it in a project's listing would read every item folder's name.
    let project = lanti_library::Project::find(&dir, brand::PROJECT_FILE).ok();
    let item = Item::load(&dir, "", Collection::default());
    Some(Ok(ItemRef { project, item, file: name, path }))
}

/// Refuse to write `path` when it is a library attachment (spec 4.6: never changed once
/// added; 6: a page edit on one is saved as another file), or a file the library keeps itself
/// (`item::is_own_file`): written over by a command's output, an item loses its bibliography or
/// its annotations, and the project itself.
pub fn guard_write(path: &str) -> Result<(), Fail> {
    let (key, name) = if let Some((key, file)) = parse(path) {
        let i = item(key).ok().map(|(_, i)| i);
        match i.as_ref().and_then(|i| Some((i, file.or_else(|| i.main_attachment())?))) {
            Some((i, name)) if i.has_attachment(name) => (i.key.clone(), name.to_string()),
            _ => return Err(Fail::usage(format!("`{path}` names a library item, not a file to write")).hint(format!("a file whose name starts with @ is ./{path}"))),
        }
    } else if let Some((dir, name)) = attachment_of(Path::new(path)) {
        (dir.file_name().map_or_default(|n| n.to_string_lossy().into_owned()), name)
    } else if item::is_own_file(Path::new(path), brand::PROJECT_FILE) {
        return Err(Fail::of(Own::LibraryFile, "the library keeps this file itself, and an output would replace what is in it or make another thing of its folder").file(path).hint("choose another file for the output"));
    } else if let Some(key) = item::main_at(Path::new(path), brand::PROJECT_FILE) {
        return Err(Fail::of(Own::LibraryAttachment, format!("a file of that name would be {key}'s own, and only adding it makes one that")).file(path).hint(format!("`{BIN} lib add FILE --to {key}` gives the item its PDF or book; else choose another name for the output")));
    } else {
        return Ok(());
    };
    // As the item is named on its own: `annotate add` given it beside other files refuses it.
    let at = if name == format!("{key}.pdf") { format!("@{key}") } else { format!("@{key}/{name}") };
    Err(Fail::of(Own::LibraryAttachment, format!("{key}'s attachment {name} is in the library, and a library attachment is never changed")).file(path).hint(format!(
        "write the result to another file with -o (the item's assets/ folder keeps it with the item); annotations go in its annotation.jsonc when it is given on its own: `{BIN} annotate add {at} --page P --type highlight --box X,Y,W,H`, or `{BIN} annotate {at} --quote TEXT`"
    )))
}
