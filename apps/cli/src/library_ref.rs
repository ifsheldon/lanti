//! The reference library as the PDF commands see it (spec 11.1, 4.6, 6):
//!
//! - `@KEY` wherever a command takes a PDF's path names the item's main attachment,
//!   `<KEY>.pdf` (else its first PDF by name: `Item::main_attachment`); `@KEY/NAME` another of
//!   its attachments. The project is the one `lib` would
//!   use: `--project DIR`, `--global`, else the one the current folder is in. A file whose name
//!   starts with `@` is still reachable as `./@name.pdf`.
//! - A library attachment is never written: [`guard_write`], called from `confine::write`
//!   (which every write a command makes for its caller passes through), refuses a target that is
//!   one, named as `@KEY` or by its path.

use crate::brand;
use crate::cmd::library::{ProjectArgs, project};
use crate::out::{BIN, Fail};
use reader_library::item::{self, is_item_file};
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

/// The item `key` in the current project, read now.
pub fn item(key: &str) -> Result<(Project, Item), Fail> {
    let p = PROJECT.with(|c| project(&c.borrow()))?;
    let item = load(&p, key).map_err(|f| {
        if f.code == "no_such_item" { f.hint(format!("`{BIN} lib list` lists the keys; --project DIR or --global picks another project; a file whose name starts with @ is ./@{key}")) } else { f }
    })?;
    Ok((p, item))
}

/// The item `key` in `p`, read now: its folder found without reading the other items (a
/// 5000-item project is listed, not loaded: `scan::find_item_dir`), and `duplicate_key` when two
/// folders hold the key, so a command never picks one of them.
pub fn load(p: &Project, key: &str) -> Result<Item, Fail> {
    let dir = scan::find_item_dir(p, key).map_err(crate::cmd::library::fail)?;
    // Its reference directory and collection, from where it is: the longest of the project's
    // reference directories it is under, then the folders between.
    let rel: Vec<String> = dir.strip_prefix(&p.root).unwrap_or(&dir).components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let refs = p.config.refs.iter().filter(|r| rel.join("/").starts_with(&format!("{}/", r.trim_end_matches('/')))).max_by_key(|r| r.len()).cloned().unwrap_or_default();
    let skip = refs.split('/').filter(|s| !s.is_empty()).count();
    let collection = rel.get(skip..rel.len().saturating_sub(1)).map(<[String]>::to_vec).unwrap_or_default();
    Ok(Item::load(&dir, &refs, collection))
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
        // The main attachment (`Item::main_attachment`: `<KEY>.pdf`, else its first PDF by name),
        // the one the app opens from the row.
        None => match item.main_attachment() {
            Some(m) => m.to_string(),
            None => return Err(Fail::new("attachment_missing", 2, format!("{key} has no PDF")).hint(format!("`{BIN} lib show {key}` lists its attachments, @{key}/FILE names one; `{BIN} lib fetch {key}` downloads what lock.toml lists"))),
        },
    };
    if !item.files.contains(&name) {
        let listed = item.has_attachment(&name);
        let msg = if listed { format!("{key}'s attachment {name} isn't on disk") } else { format!("{key} has no attachment {name}") };
        let hint = if listed { format!("`{BIN} lib fetch {key}` downloads it") } else { format!("`{BIN} lib show {key}` lists its attachments; `{BIN} lib fetch {key}` downloads what lock.toml lists") };
        return Err(Fail::new("attachment_missing", 2, msg).hint(hint));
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
    let project = reader_library::Project::find(&dir, brand::PROJECT_FILE).ok();
    let item = Item::load(&dir, "", Vec::new());
    Some(Ok(ItemRef { project, item, file: name, path }))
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
