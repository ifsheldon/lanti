//! What the library's commands share: finding the project, errors, and the parts of their
//! documents and lines that say an item.

use super::ProjectArgs;
use crate::brand;
use super::exits::{Exit, Own};
use crate::out::{BIN, Fail, about, err_line, note};
use lanti_library::columns::{Column, Date};
pub(super) use lanti_library::project::rel;
use lanti_library::item::{BIB_FILE, is_own_file};
use lanti_library::link::Unlinked;
use lanti_library::listing::short_people;
use lanti_library::transfer::{self, What};
use lanti_library::{Collection, Entry, Error, ErrorKind, Item, Library, Person, Project, Registry, bibtex_item, scan};
use schemars::JsonSchema;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Something that wasn't done, or was left out, by a command that went on all the same: said with
/// `--quiet` too, which drops notes only.
pub(super) fn warn(s: impl AsRef<str>) {
    err_line(&format!("warning: {}", s.as_ref()));
}

impl Fail {
    /// A failure of `kind`, with its word and exit status ([`super::exits`]).
    pub(crate) fn of(kind: impl Exit, message: impl Into<String>) -> Self {
        Self::new(kind.word(), kind.exit(), message)
    }

    pub(crate) fn is(&self, kind: impl Exit) -> bool {
        self.code == kind.word()
    }
}

/// The library's errors as the CLI's, with a hint where one helps.
pub(crate) fn fail(e: lanti_library::Error) -> Fail {
    let hint = match e.kind {
        _ if e.half_done => Some(format!("`{BIN} lib check` shows what is where")),
        ErrorKind::NotAProject => Some(format!("`{BIN} lib init` makes one here; --project DIR or --global picks another")),
        ErrorKind::NoSuchItem => Some(format!("`{BIN} lib list` lists the keys")),
        ErrorKind::DuplicateKey => Some(format!("`{BIN} lib check` lists the problems")),
        // Of the project's own files: `lib check` doesn't read one that was given.
        ErrorKind::Unparseable if e.path.as_deref().is_some_and(|p| is_own_file(p, brand::PROJECT_FILE)) => Some(format!("`{BIN} lib check` lists the problems")),
        ErrorKind::Encrypted => Some("give its password with --password-file PATH or --password-stdin".to_string()),
        ErrorKind::Changed => Some("run it again".to_string()),
        ErrorKind::Network | ErrorKind::Unavailable => Some("the network or the service failed: try again later".to_string()),
        _ => None,
    };
    let mut f = Fail::of(e.kind, e.message);
    if let Some(p) = &e.path {
        f = f.file(&p.to_string_lossy());
    }
    if let Some(h) = hint {
        f = f.hint(h);
    }
    f
}

/// What went wrong with one of several things, in its own result.
#[derive(Serialize, JsonSchema)]
pub struct ErrorDoc {
    pub(super) code: String,
    pub(super) message: String,
    /// The file or folder it is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<String>,
}

impl ErrorDoc {
    /// `f` in a result; the command ends with the first one's exit status ([`ended`]).
    pub(super) fn of(f: Fail, first_exit: &mut Option<u8>) -> Self {
        first_exit.get_or_insert(f.exit);
        ErrorDoc { code: f.code.into(), message: f.message, file: f.file, hint: f.hint }
    }

    /// The error on stderr, said of `name`.
    pub(super) fn say(&self, name: &str) {
        err_line(&format!("error[{}]: {}", self.code, about(name, &self.message)));
        if let Some(h) = &self.hint {
            err_line(&format!("  hint: {h}"));
        }
    }
}

/// The end of a command that has reported each thing that failed: the exit status is what is left
/// to give, and there is none when nothing did.
pub(super) fn ended(first_exit: Option<u8>) -> Result<(), Fail> {
    first_exit.map_or(Ok(()), |exit| Err(Fail { reported: true, ..Fail::new("failed", exit, "") }))
}

pub(super) fn registry_path() -> Option<PathBuf> {
    Registry::path(brand::BUNDLE_ID)
}

pub(crate) fn registry() -> Result<Registry, Fail> {
    let p = registry_path().ok_or_else(|| Fail::io("can't tell where the app's config folder is (HOME isn't set)"))?;
    Registry::load(&p).map_err(fail)
}

/// The project a command works on, with a warning for each thing wrong in its project file: what
/// isn't used of it may be what the person is after.
pub(crate) fn project(at: &ProjectArgs) -> Result<Project, Fail> {
    let p = find_project(at)?;
    for f in &p.config.faults {
        warn(format!("{}: {f}", brand::PROJECT_FILE));
    }
    Ok(p)
}

pub(super) fn find_project(at: &ProjectArgs) -> Result<Project, Fail> {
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
    let g = registry()?.global().ok_or_else(|| Fail::of(Own::NoGlobalProject, "no global project is set").hint(format!("`{BIN} lib init DIR --set-global` makes one")))?;
    Project::open(&g, brand::PROJECT_FILE).map_err(fail)
}

/// `--collection` where something is put: none is the top.
pub(super) fn given_collection(path: Option<&str>) -> Result<Collection, Fail> {
    Collection::parse(path.unwrap_or_default()).map_err(fail)
}

/// What `arg` names in `lib`: with a `/` in it a collection; else the item of that key
/// (`@KEY` too), or the collection of that name at the top. One that is both is refused.
pub(super) fn what_named(lib: &Library, arg: &str) -> lanti_library::Result<What> {
    let invalid = |m: String| Error::new(ErrorKind::InvalidArgument, m);
    if arg.contains('/') {
        let parts = lib.collection(arg)?;
        if parts.is_empty() {
            return Err(invalid(format!("`{arg}` is the whole project: name the collections and items in it")));
        }
        return match transfer::check_collection(lib, &parts) {
            Err(e) if arg.starts_with('@') && e.kind == ErrorKind::NoSuchCollection => Err(invalid(format!("`{arg}` is a file of an item, and this takes items (KEY or @KEY) and collections"))),
            found => found.map(|()| What::Collection(parts)),
        };
    }
    let k = arg.trim_prefix('@');
    // What can't be a collection's path isn't one.
    let coll = lib.collection(arg).ok().filter(|c| lib.collections.contains(c));
    match (lib.is_taken(k), coll) {
        (true, Some(_)) => Err(invalid(format!("{arg} is both an item and a collection: `{arg}/` names the collection, `@{arg}` the item"))),
        (true, None) => Ok(What::Item(k.to_string())),
        (false, Some(c)) => Ok(What::Collection(c)),
        (false, None) => Err(match lib.find(k) {
            // A folder that can't be read: it may be in there.
            Err(e) if e.kind != ErrorKind::NoSuchItem => e,
            _ => Error::new(ErrorKind::NoSuchItem, format!("no item or collection {arg} in the project at {}", lib.project.root.display())),
        }),
    }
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
    /// What it is by Zotero's item types, which tell apart what BibTeX calls `misc`: `preprint`, `webpage`...
    pub(super) item_type: Option<&'static str>,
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
    pub(super) annotation_count: usize,
    /// The item's files that don't read (`lib check` says why).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) unreadable: Vec<String>,
}

pub(super) fn linked_in(i: &Item) -> Vec<String> {
    i.links.iter().map(Collection::to_string).collect()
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
        collection: i.collection.to_string(),
        linked_in: linked_in(i),
        outside: outside(i),
        kind: e.map(|e| e.kind.clone()),
        item_type: e.map(bibtex_item::type_of),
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
        annotation_count: i.annotation_count,
        unreadable: i.errors.iter().map(|e| e.file.clone()).collect(),
    }
}

/// A link, or a file beside a collection's items, that couldn't be copied, moved or made right; or the project file, when what is related there couldn't be, or another item's ref.bib, when its crossref couldn't be.
#[derive(Serialize, JsonSchema)]
pub struct BadLinkDoc {
    pub(super) path: String,
    pub(super) message: String,
}

impl BadLinkDoc {
    /// It is another item's `ref.bib`.
    fn is_crossref(&self) -> bool {
        Path::new(&self.path).ends_with(BIB_FILE)
    }
}

pub(super) fn bad_links(root: &Path, bad: &[Unlinked]) -> Vec<BadLinkDoc> {
    bad.iter().map(|(dir, e)| BadLinkDoc { path: rel(root, dir), message: e.message.clone() }).collect()
}

/// Warns of the links that couldn't be made right after what was asked for, which is done. That is
/// the command's exit status when nothing worse is (`bad_links`, 1): a script that looks at nothing
/// else hears of them, and doesn't take it for not done (3) and do it again.
pub(super) fn warn_of_links(bad: &[BadLinkDoc], dry_run: bool, first_exit: &mut Option<u8>) {
    for b in bad {
        let what = match b {
            _ if b.path == brand::PROJECT_FILE => "what is related in",
            _ if b.is_crossref() => "the crossref in",
            _ => "the link",
        };
        warn(format!("{what} {} {}: {}", b.path, if dry_run { "wouldn't be right" } else { "isn't right" }, b.message));
    }
    if !bad.is_empty() && first_exit.is_none() {
        let crossrefs = bad.iter().filter(|b| b.is_crossref()).count();
        let what = match bad.len() {
            _ if crossrefs > 0 && crossrefs < bad.len() => "what is above".to_string(),
            1 if crossrefs > 0 => "1 crossref".to_string(),
            1 => "1 link".to_string(),
            n if crossrefs > 0 => format!("{n} crossrefs"),
            n => format!("{n} links"),
        };
        warn(match dry_run {
            true => format!("the rest would be done, but {what} couldn't be put right (exit status 1)"),
            // It doesn't look at a crossref.
            false if crossrefs == bad.len() => format!("the rest is done, but {what} couldn't be put right (exit status 1)"),
            false => format!("the rest is done, but {what} couldn't be put right (exit status 1); `{BIN} lib check` lists the links that lead nowhere"),
        });
        *first_exit = Some(Own::BadLinks.exit());
    }
}

pub(super) fn item_line(i: &Item, width: usize) -> String {
    let e = i.bib.as_ref();
    format!("{:<width$}  {:<4}  {}  {}", i.key, e.and_then(Entry::year).unwrap_or_default(), e.map_or_default(short_people), e.and_then(Entry::title).unwrap_or_default())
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
        warn(format!("{}: {}; items in it aren't listed", x.path.display(), x.message));
    }
    lib
}
