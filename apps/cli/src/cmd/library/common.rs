//! What the library's commands share: finding the project, errors, and the parts of their
//! documents and lines that say an item.

use super::ProjectArgs;
use crate::brand;
use crate::out::{BIN, Fail, note};
use lanti_library::columns::{Column, Date};
use lanti_library::link::Unlinked;
use lanti_library::{Entry, Item, Library, Person, Project, Registry, dirs, scan};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The exit status of an error code of the library's commands (the reference library's, the state
/// store's and the CLI's own about items), from the table `commands` documents (`meta.rs`): 1 for
/// answers (it is there already; no source knows it; the bytes aren't the ones recorded), 2 for
/// what the arguments got wrong, 3 for I/O and a store kept busy, 4 for files that don't read, 5
/// for a password, 8 when the network or an online service failed (try again later), 6 for the
/// rest.
pub(crate) fn exit_for(code: &str) -> u8 {
    crate::meta::exit_of(code)
}

/// The library's errors as the CLI's, with [`exit_for`]'s status and a hint where one helps.
pub(crate) fn fail(e: lanti_library::Error) -> Fail {
    let exit = exit_for(e.code);
    let hint = match e.code {
        "not_a_project" => Some(format!("`{BIN} lib init` makes one here; --project DIR or --global picks another")),
        "no_such_item" => Some(format!("`{BIN} lib list` lists the keys")),
        "duplicate_key" | "unparseable" => Some(format!("`{BIN} lib check` lists the problems")),
        "encrypted" => Some("give its password with --password-file PATH or --password-stdin".to_string()),
        "network" | "unavailable" => Some("the network or the service failed: try again later".to_string()),
        _ => None,
    };
    let mut f = Fail::new(e.code, exit, e.message);
    if let Some(p) = &e.path {
        f = f.file(&p.to_string_lossy());
    }
    if let Some(h) = hint {
        f = f.hint(h);
    }
    f
}

pub(super) fn no_such_collection(p: &Project, parts: &[String]) -> Fail {
    fail(lanti_library::Error::new("no_such_collection", format!("no collection {} in the project at {}", parts.join("/"), p.root.display())))
}

pub(super) fn registry_path() -> Option<PathBuf> {
    dirs::app_config_dir(brand::BUNDLE_ID).map(|d| d.join("projects.toml"))
}

pub(crate) fn registry() -> Result<Registry, Fail> {
    let p = registry_path().ok_or_else(|| Fail::io("can't tell where the app's config folder is (HOME isn't set)"))?;
    Registry::load(&p).map_err(fail)
}

pub(crate) fn project(at: &ProjectArgs) -> Result<Project, Fail> {
    if let Some(p) = &at.project {
        return Project::open(p, brand::PROJECT_FILE).map_err(fail);
    }
    if at.global_project {
        return global_project();
    }
    let cwd = std::env::current_dir().map_err(|e| Fail::io(e.to_string()))?;
    Project::find(&cwd, brand::PROJECT_FILE).map_err(fail)
}

pub(super) fn global_project() -> Result<Project, Fail> {
    let g = registry()?.global().ok_or_else(|| Fail::new("no_global_project", 2, "no global project is set").hint(format!("`{BIN} lib init DIR --set-global` makes one")))?;
    Project::open(&g, brand::PROJECT_FILE).map_err(fail)
}

/// `p` relative to the project's root, `/`-separated on every system.
pub(super) fn rel(root: &Path, p: &Path) -> String {
    p.trim_prefix(root).to_string_lossy().replace('\\', "/")
}

pub(super) fn path_str(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[derive(Serialize, JsonSchema)]
pub struct ProjectDoc {
    /// Absolute.
    pub(super) root: String,
    /// The display name: the marker's `name`, else the folder's.
    pub(super) name: String,
}

pub(crate) fn project_doc(p: &Project) -> ProjectDoc {
    ProjectDoc { root: path_str(&p.root), name: p.display_name() }
}

#[derive(Serialize, JsonSchema)]
pub struct PersonDoc {
    pub(super) family: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(super) given: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(super) von: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(super) suffix: String,
}

pub(super) fn people(ps: &[Person]) -> Vec<PersonDoc> {
    ps.iter().map(|p| PersonDoc { family: p.family.clone(), given: p.given.clone(), von: p.von.clone(), suffix: p.suffix.clone() }).collect()
}

/// One item in a list.
#[derive(Serialize, JsonSchema)]
pub struct ItemSummary {
    pub(super) key: String,
    /// The folder, relative to the project root.
    pub(super) path: String,
    /// The reference directory it is in.
    pub(super) refs: String,
    /// Collection folders, `/`-separated; empty at the top.
    pub(super) collection: String,
    /// The other collections it is in, by links.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) linked_in: Vec<String>,
    /// Another project's item, here by a link: its own folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) outside: Option<String>,
    /// The BibTeX entry type.
    #[serde(rename = "type")]
    pub(super) kind: Option<String>,
    pub(super) title: Option<String>,
    pub(super) authors: Vec<PersonDoc>,
    pub(super) year: Option<String>,
    pub(super) venue: Option<String>,
    pub(super) tags: Vec<String>,
    pub(super) added: Option<String>,
    /// When it was published, as closely as `ref.bib` says (`2017`, `2017-06`, `2017-06-12`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) date: Option<String>,
    /// When `ref.bib` or `metadata.toml` last changed on disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) modified: Option<String>,
    /// `lib list` only: when its main attachment was last opened in the app, by the app's state
    /// store.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) last_read: Option<String>,
    /// Ingest left it to be completed (metadata.toml's `incomplete`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) incomplete: bool,
    /// `lib list` only: the reading status the app shows, by the main attachment (`read`,
    /// `unread`, `reading`). Absent without the app's state store, and for an item whose main
    /// attachment lock.toml doesn't hash (the app shows none either).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) status: Option<&'static str>,
    /// Attachments on disk.
    pub(super) attachments: usize,
    pub(super) annotations: usize,
    /// The item's files that don't read (`lib check` says why).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) unreadable: Vec<String>,
}

pub(super) fn linked_in(i: &Item) -> Vec<String> {
    i.links.iter().map(|c| c.join("/")).collect()
}

pub(super) fn outside(i: &Item) -> Option<String> {
    i.outside.then(|| path_str(&i.dir))
}

pub(super) fn summary(i: &Item) -> ItemSummary {
    let e = i.bib.as_ref();
    ItemSummary {
        key: i.key.clone(),
        path: i.rel_dir(),
        refs: i.refs.clone(),
        collection: i.collection_path(),
        linked_in: linked_in(i),
        outside: outside(i),
        kind: e.map(|e| e.kind.clone()),
        title: e.and_then(Entry::title),
        authors: e.map_or_default(|e| people(&e.authors())),
        year: e.and_then(Entry::year),
        venue: e.and_then(Entry::venue),
        tags: i.tags.clone(),
        added: i.added.clone(),
        date: Column::Date.date(i, None).map(Date::text),
        modified: i.modified.map(lanti_library::time::format_utc),
        last_read: None,
        incomplete: i.incomplete,
        status: None,
        attachments: i.attachments().iter().filter(|a| a.on_disk).count(),
        annotations: i.annotation_count,
        unreadable: i.errors.iter().map(|e| e.file.clone()).collect(),
    }
}

/// A link that couldn't be copied, moved or made right.
#[derive(Serialize, JsonSchema)]
pub struct BadLinkDoc {
    path: String,
    message: String,
}

pub(super) fn bad_links(root: &Path, bad: &[Unlinked]) -> Vec<BadLinkDoc> {
    bad.iter().map(|(dir, e)| BadLinkDoc { path: rel(root, dir), message: e.message.clone() }).collect()
}

pub(super) fn note_bad_links(bad: &[BadLinkDoc]) {
    for b in bad {
        note(format!("warning: the link {} isn't right: {}", b.path, b.message));
    }
}

fn short_authors(i: &Item) -> String {
    let a = i.bib.as_ref().map_or_default(Entry::authors);
    // A Chinese name reads whole (张三); a Western one by its family name.
    let n = |p: &Person| if p.family.chars().next().is_some_and(lanti_library::names::is_han) { p.display() } else { p.family.clone() };
    match a.len() {
        0 => String::new(),
        1 => n(&a[0]),
        2 => format!("{} and {}", n(&a[0]), n(&a[1])),
        _ => format!("{} et al.", n(&a[0])),
    }
}

pub(super) fn item_line(i: &Item, width: usize) -> String {
    let e = i.bib.as_ref();
    format!("{:<width$}  {:<4}  {}  {}", i.key, e.and_then(Entry::year).unwrap_or_default(), short_authors(i), e.and_then(Entry::title).unwrap_or_default())
}

/// The whole project read, with a note for each folder whose items it can't list: an empty or a
/// short list isn't taken for all there is.
pub(super) fn read_all(p: &Project) -> Library {
    let lib = read_to_add(p);
    for x in lib.problems.iter().filter(|x| x.made_by_adding) {
        note(format!("{}: {}; adding a paper makes it", x.path.display(), x.message));
    }
    lib
}

/// `read_all` for a command that puts items in: a folder it is about to make isn't worth a note.
pub(super) fn read_to_add(p: &Project) -> Library {
    let lib = scan::scan(p);
    for x in lib.problems.iter().filter(|x| x.hides_items() && !x.made_by_adding) {
        note(format!("{}: {}; items in it aren't listed", x.path.display(), x.message));
    }
    lib
}
