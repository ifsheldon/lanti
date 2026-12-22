//! `lib`: the reference library's commands (`lanti-library` does the work; this turns its
//! results into output). The project is found as git finds a repository: from the current folder
//! up to one holding the marker file (`brand::PROJECT_FILE`); `--project DIR` names one,
//! `--global` takes the registry's global project. The registry is `projects.toml` in the app's
//! config folder, shared with the app (`RUNE_DIRS_ROOT` moves it, as it does the app's).

// The library crates' non-default lints (their Cargo.toml; docs/dev/rust.md), for our code in
// this shared app: upstream's modules beside it don't take them.
#![forbid(unsafe_code)]
#![warn(
    clippy::string_slice,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::unreachable,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::get_unwrap,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_lossless,
    clippy::cast_precision_loss,
    clippy::lossy_float_literal,
    clippy::float_cmp,
    clippy::needless_type_cast,
    clippy::unchecked_time_subtraction,
    clippy::let_underscore_must_use,
    clippy::map_err_ignore,
    clippy::significant_drop_tightening,
    clippy::significant_drop_in_scrutinee,
    clippy::rc_mutex,
    clippy::mutex_atomic,
    clippy::redundant_clone,
    clippy::assigning_clones,
    clippy::or_fun_call,
    clippy::format_push_string,
    clippy::cloned_instead_of_copied,
    clippy::clone_on_ref_ptr,
    clippy::implicit_clone,
    clippy::redundant_closure_for_method_calls,
    clippy::iter_over_hash_type,
    clippy::naive_bytecount,
    clippy::string_add,
    clippy::rc_buffer,
    clippy::large_types_passed_by_value,
    clippy::needless_collect,
    clippy::inefficient_to_string,
    clippy::verbose_file_reads,
    clippy::overly_complex_bool_expr,
    clippy::search_is_some,
    clippy::create_dir,
    clippy::filetype_is_file,
    clippy::path_buf_push_overwrite,
    clippy::infinite_loop,
    clippy::mem_forget,
    clippy::dbg_macro,
    clippy::allow_attributes,
    clippy::allow_attributes_without_reason
)]

pub mod annotate;
pub mod connector;
pub mod edit;
pub mod exchange;
pub mod file_schema;
pub mod import;
pub mod ingest;
pub mod item_ref;
pub mod ocr;
pub mod offered;
pub mod skill;
pub mod state_diag;
pub mod store;
pub mod transfer;

use crate::Global;
use crate::brand;
use crate::out::{BIN, Fail, emit, line, note, print_json};

/// What the library's own documents' schema names start with: `lanti.<name>/<n>`. Upstream's
/// are `reader.<name>/<n>`, and the ones this code shares with it (the error document, a PDF's
/// own annotations, OCR lines) keep that.
pub const SCHEMA_PREFIX: &str = "lanti.";

/// The schema name of one of the library's documents (`lib-list` -> `lanti.lib-list/1`).
pub fn schema(name: &str) -> String {
    format!("{SCHEMA_PREFIX}{name}/1")
}

/// Whether a short schema name is one of the library's: they all start with `lib-`.
pub fn own_schema(short: &str) -> bool {
    short.starts_with("lib-")
}
use clap::{Args, Subcommand};
use lanti_library::check::{CheckOptions, Severity};
use lanti_library::item::{ANNOTATION_FILE, ASSETS_DIR, BIB_FILE, LOCK_FILE, METADATA_FILE};
use lanti_library::project::{InitOptions, plan_init};
use lanti_library::columns::{Column, Date, DateRange};
use lanti_library::search::Filter;
use lanti_library::{Entry, Item, Library, Person, Project, Registry, check, dirs, fsio, item, key, rename, scan, search};
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Args, Debug)]
pub struct LibArgs {
    #[command(subcommand)]
    pub command: LibCommand,
}

/// Which project a command works on: flags every command takes (`Global`), for `lib` and for
/// `@KEY` arguments to the PDF commands alike.
#[derive(Args, Debug, Clone, Default)]
pub struct ProjectArgs {
    /// The project whose root is DIR, instead of the one the current folder is in.
    #[arg(long, global = true, value_name = "DIR", conflicts_with = "global_project")]
    pub project: Option<PathBuf>,
    /// The global project (the registry's), instead of the one the current folder is in.
    #[arg(long = "global", global = true)]
    pub global_project: bool,
}

#[derive(Subcommand, Debug)]
pub enum LibCommand {
    /// Make a project: the marker file and `refs/`, and add it to the projects the app knows. An existing project is an error that changes nothing.
    Init(InitArgs),
    /// List items by key, filtered by collection, tag, author or year.
    List(ListArgs),
    /// What the app's reading shelf shows: the papers being read, the last opened first, with the page each was left at; and the newest not opened yet.
    Shelf(ShelfArgs),
    /// Everything about one item: clean bibliographic fields, tags, attachments and whether each is on disk, annotations, the paths of its files.
    Show(ShowArgs),
    /// Search titles, authors, year, venue, tags and keys (every word must match; case and accents ignored).
    Search(SearchArgs),
    /// Report every problem in the project, each with a stable code; exits 1 when there are errors.
    Check(CheckArgs),
    /// The whole project's BibTeX: every item's entry, by key, in the canonical form.
    Bib(BibArgs),
    /// Rename an item's citation key: its folder, the files named after it, the BibTeX key, lock.toml and the annotations' file names, together.
    Rename(RenameArgs),
    /// Add papers: PDFs (recognised and resolved online), DOIs, arXiv ids, ISBNs, URLs of PDFs, BibTeX. A paper the project has already is reported, not added again.
    Add(crate::cmd::library_ingest::AddArgs),
    /// Download the files lock.toml lists that aren't on disk, and check their hashes.
    Fetch(crate::cmd::library_ingest::FetchArgs),
    /// Complete an item added while offline or not recognised: look it up again (recognising its PDF when its ref.bib names no identifier) and fill its ref.bib. Its citation key stays; the key the new data would give is reported.
    Complete(crate::cmd::library_ingest::CompleteArgs),
    /// Find an item's annotations again after its attachment changed: each that left its quote moves to where its quote and context match once, else is marked unlocated.
    Relocate(crate::cmd::library_annotate::RelocateArgs),
    /// An item's PDF with its annotations drawn on it, as a new file to send (--pdf); --embed-xfdf puts the annotations in it as data too.
    Export(exchange::LibExportArgs),
    /// Copy items and collections, whole: bibliography, attachments, annotations, assets, OCR. The copy is its own item from then on. In this project it gets a new key (a suffix); in another, a paper it has already is refused, and the key changes only if it is taken. To have one item in two collections, `link` it.
    Copy(transfer::TransferArgs),
    /// Move items and collections into another collection of this project, or into another project (with copy's rules). The key stays unless it is taken in the other project. Links to what moves follow it.
    Move(transfer::MoveArgs),
    /// Show items in another collection too, or in another project: one item, the same everywhere it shows. The collection gets a folder with a `link.toml` that says where the item is.
    Link(transfer::LinkArgs),
    /// Take items out of a collection without deleting them: a link goes; the item itself, if it is there, moves to where one of its links is, or to the top.
    Unlink(transfer::UnlinkArgs),
    /// Bring another reference manager's library into the project.
    Import(import::ImportArgs),
    /// Save papers from the browser: listen on this machine, for its own programs only, for what the browser extension sends, and add it to this project until stopped.
    Connector(connector::ConnectorArgs),
    /// Diagnostics for tests: the key an entry would get; reading and writing an item's files back.
    #[command(hide = true)]
    Diag(DiagArgs),
    #[command(hide = true, about = "Diagnostics for tests: the app-state store (reading positions, fetched BibTeX, tasks, searches).")] State(crate::cmd::state_diag::StateArgs),
}

#[derive(Args, Debug)]
pub struct InitArgs {
    /// The project's folder (made if it isn't there); the current folder by default.
    #[arg(value_name = "DIR")]
    pub path: Option<PathBuf>,
    /// The project's display name.
    #[arg(long)]
    pub name: Option<String>,
    /// Add one rule to .gitignore that ignores PDFs under the reference directory.
    #[arg(long)]
    pub gitignore: bool,
    /// Make it the global project as well.
    #[arg(long)]
    pub set_global: bool,
    /// Report what would be made, but write nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct ListArgs {
    /// Only this collection and those under it (`transformers/vision`).
    #[arg(long, value_name = "PATH")]
    pub collection: Option<String>,
    /// Only items with this tag (repeat: all of them).
    #[arg(long = "tag", value_name = "TAG")]
    pub tags: Vec<String>,
    /// Only items with an author or editor whose name contains this (case and accents ignored).
    #[arg(long, value_name = "TEXT")]
    pub author: Option<String>,
    /// Only items from this year or range: 2017, 2015-2018, 2015-, -2018.
    #[arg(long, value_name = "YEARS", allow_hyphen_values = true)]
    pub year: Option<String>,
    /// Only items published in this time: 2017, 2017-06..2018-03, 2017-06-12.., ..2018 (compared as closely as the item's date is known).
    #[arg(long, value_name = "DATES")]
    pub date: Option<String>,
    /// Only items added to the project in this time (UTC, written as --date).
    #[arg(long, value_name = "DATES")]
    pub added: Option<String>,
    /// Only items whose ref.bib or metadata.toml last changed in this time (the files' own times, UTC).
    #[arg(long, value_name = "DATES")]
    pub modified: Option<String>,
    /// Only items whose `urldate` (when the web address was looked at) is in this time.
    #[arg(long, value_name = "DATES")]
    pub accessed: Option<String>,
    /// Only items whose paper was last opened in the app in this time (UTC, by the app's state store; an error without one).
    #[arg(long, value_name = "DATES")]
    pub last_read: Option<String>,
    /// Only items the app shows as unread (by the app's state store; an error without one).
    #[arg(long)]
    pub unread: bool,
}

#[derive(Args, Debug)]
pub struct ShowArgs {
    /// The item's citation key.
    pub key: String,
}

#[derive(Args, Debug)]
pub struct ShelfArgs {
    /// Every project in the registry, the one read in last first, as the app shows them.
    #[arg(long)]
    pub all_projects: bool,
}

#[derive(Args, Debug)]
pub struct SearchArgs {
    /// Words that must all appear.
    #[arg(required = true, num_args = 1..)]
    pub words: Vec<String>,
    /// Search every project in the registry, not just this one.
    #[arg(long)]
    pub all_projects: bool,
}

#[derive(Args, Debug)]
pub struct CheckArgs {
    /// Don't read attachments to compare their hashes with lock.toml (fast).
    #[arg(long)]
    pub no_hash: bool,
}

#[derive(Args, Debug)]
pub struct BibArgs {
    /// Write it to this file (atomically) instead of stdout; `-` is stdout.
    #[arg(short, long, value_name = "PATH")]
    pub output: Option<String>,
}

#[derive(Args, Debug)]
pub struct RenameArgs {
    /// The current key.
    pub old: String,
    /// The new key.
    pub new: String,
    /// Check and report every change, but make none.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args, Debug)]
pub struct DiagArgs {
    #[command(subcommand)]
    pub command: DiagCommand,
}

#[derive(Subcommand, Debug)]
pub enum DiagCommand {
    /// The citation key a BibTeX entry would get in this project (the first entry of FILE, or of stdin).
    Key {
        file: Option<PathBuf>,
        /// The attachment's original file name, the last resort for a key.
        #[arg(long)]
        file_name: Option<String>,
    },
    /// Ask the resolver for an identifier: the BibTeX as it came and in the canonical form
    /// (`doi`, `arxiv` or `isbn`, then the identifier; arXiv's own DOIs stay DOIs here).
    Resolve { kind: String, id: String },
    /// arXiv's stamp up page 1's margin of a PDF: the paper and version it says it is, if any.
    Stamp { file: PathBuf },
    /// Read an item's files and write them back through the library: which come out different.
    Roundtrip {
        dir: PathBuf,
        /// Write the results to the files.
        #[arg(long)]
        write: bool,
    },
}

/// The exit status of every error code the library's commands give (the reference library's,
/// the state store's and the CLI's own about items), one table for all of them, as `commands`
/// documents it (`meta.rs`): 1 for answers (it is there already; no source knows it; the bytes
/// aren't the ones recorded), 2 for what the arguments got wrong, 3 for I/O and a store kept busy,
/// 4 for files that don't read, 5 for a password, 8 when the network or an online service failed
/// (try again later), 6 for the rest.
pub(crate) fn exit_for(code: &str) -> u8 {
    match code {
        "skill_exists" | "duplicate" | "other_version" | "not_found" | "hash_mismatch" | "no_url" | "unrecognized" | "no_text" => 1,
        "not_a_project" | "project_exists" | "inside_project" | "no_such_item" | "invalid_key" | "key_exists" | "no_global_project" | "invalid_argument" | "no_such_annotation" | "not_incomplete" | "read_only" | "not_in_annotation_file" | "library_attachment" | "attachment_missing" | "quote_not_found" | "quote_ambiguous" | "page_out_of_range" | "no_such_task" | "no_such_collection" | "not_in_collection" | "outside_project" | "into_itself" | "no_zotero" | "no_such_library" => 2,
        "io" | "locked" | "zotero_busy" => 3,
        "unparseable" | "invalid_project" | "invalid_registry" | "duplicate_key" | "not_a_pdf" | "unreadable" | "invalid_pdf" | "truncated" | "corrupt" | "newer_schema" | "unsupported_zotero" | "invalid_xfdf" => 4,
        "encrypted" => 5,
        "network" | "unavailable" | "rejected" | "too_large" => 8,
        _ => 6,
    }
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

fn registry_path() -> Option<PathBuf> {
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
        let g = registry()?.global().ok_or_else(|| Fail::new("no_global_project", 2, "no global project is set").hint(format!("`{BIN} lib init DIR --set-global` makes one")))?;
        return Project::open(&g, brand::PROJECT_FILE).map_err(fail);
    }
    let cwd = std::env::current_dir().map_err(|e| Fail::io(e.to_string()))?;
    Project::find(&cwd, brand::PROJECT_FILE).map_err(fail)
}

fn path_str(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[derive(Serialize, JsonSchema)]
pub struct ProjectDoc {
    /// Absolute.
    root: String,
    /// The display name: the marker's `name`, else the folder's.
    name: String,
}

pub(crate) fn project_doc(p: &Project) -> ProjectDoc {
    ProjectDoc { root: path_str(&p.root), name: p.display_name() }
}

#[derive(Serialize, JsonSchema)]
pub struct PersonDoc {
    family: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    given: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    von: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    suffix: String,
}

fn people(ps: &[Person]) -> Vec<PersonDoc> {
    ps.iter().map(|p| PersonDoc { family: p.family.clone(), given: p.given.clone(), von: p.von.clone(), suffix: p.suffix.clone() }).collect()
}

/// One item in a list.
#[derive(Serialize, JsonSchema)]
pub struct ItemSummary {
    key: String,
    /// The folder, relative to the project root.
    path: String,
    /// The reference directory it is in.
    refs: String,
    /// Collection folders, `/`-separated; empty at the top.
    collection: String,
    /// The other collections it is in, by links.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    linked_in: Vec<String>,
    /// Another project's item, here by a link: its own folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    outside: Option<String>,
    /// The BibTeX entry type.
    #[serde(rename = "type")]
    kind: Option<String>,
    title: Option<String>,
    authors: Vec<PersonDoc>,
    year: Option<String>,
    venue: Option<String>,
    tags: Vec<String>,
    added: Option<String>,
    /// When it was published, as closely as `ref.bib` says (`2017`, `2017-06`, `2017-06-12`).
    #[serde(skip_serializing_if = "Option::is_none")]
    date: Option<String>,
    /// When `ref.bib` or `metadata.toml` last changed on disk.
    #[serde(skip_serializing_if = "Option::is_none")]
    modified: Option<String>,
    /// `lib list` only: when its main attachment was last opened in the app, by the app's state
    /// store.
    #[serde(skip_serializing_if = "Option::is_none")]
    last_read: Option<String>,
    /// Ingest left it to be completed (metadata.toml's `incomplete`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    incomplete: bool,
    /// `lib list` only: the reading status the app shows, by the main attachment (`read`,
    /// `unread`, `reading`). Absent without the app's state store, and for an item whose main
    /// attachment lock.toml doesn't hash (the app shows none either).
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<&'static str>,
    /// Attachments on disk.
    attachments: usize,
    annotations: usize,
    /// The item's files that don't read (`lib check` says why).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unreadable: Vec<String>,
}

fn linked_in(i: &Item) -> Vec<String> {
    i.links.iter().map(|c| c.join("/")).collect()
}

fn outside(i: &Item) -> Option<String> {
    i.outside.then(|| path_str(&i.dir))
}

fn summary(i: &Item) -> ItemSummary {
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

fn item_line(i: &Item, width: usize) -> String {
    let e = i.bib.as_ref();
    format!("{:<width$}  {:<4}  {}  {}", i.key, e.and_then(Entry::year).unwrap_or_default(), short_authors(i), e.and_then(Entry::title).unwrap_or_default())
}

pub fn run(a: &LibArgs, g: &Global) -> Result<(), Fail> {
    let at = &g.project;
    match &a.command {
        LibCommand::Init(x) => init(x, at, g),
        LibCommand::List(x) => list(x, at, g),
        LibCommand::Shelf(x) => shelf(x, at, g),
        LibCommand::Show(x) => show(x, at, g),
        LibCommand::Search(x) => search_cmd(x, at, g),
        LibCommand::Check(x) => check_cmd(x, at, g),
        LibCommand::Bib(x) => bib(x, at, g),
        LibCommand::Rename(x) => rename_cmd(x, at, g),
        LibCommand::Add(x) => crate::cmd::library_ingest::add(x, at, g),
        LibCommand::Fetch(x) => crate::cmd::library_ingest::fetch(x, at, g),
        LibCommand::Complete(x) => crate::cmd::library_ingest::complete(x, at, g),
        LibCommand::Relocate(x) => crate::cmd::library_annotate::relocate_cmd(x, g),
        LibCommand::Export(x) => exchange::lib_export(x, g),
        LibCommand::Copy(x) => transfer::copy(x, at, g),
        LibCommand::Move(x) => transfer::mv(x, at, g),
        LibCommand::Connector(x) => connector::run(x, at, g),
        LibCommand::Link(x) => transfer::link(x, at, g),
        LibCommand::Unlink(x) => transfer::unlink(x, at, g),
        LibCommand::Import(x) => import::run(x, at, g),
        LibCommand::Diag(x) => diag(x, at, g),
        LibCommand::State(x) => crate::cmd::state_diag::run(x, at, g),
    }
}

// init

#[derive(Serialize, JsonSchema)]
pub struct GitignoreDoc {
    path: String,
    rule: String,
    /// Whether the rule was (or would be) added; false when it was there already.
    added: bool,
}

/// `lanti.lib-init/1`
#[derive(Serialize, JsonSchema)]
pub struct LibInitDoc {
    schema: String,
    root: String,
    /// The marker file.
    marker: String,
    /// Its reference directories.
    refs: Vec<String>,
    /// Folders made.
    created: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gitignore: Option<GitignoreDoc>,
    /// The registry file the project was added to (none when the config folder is unknown).
    registry: Option<String>,
    /// Made the global project.
    global: bool,
    dry_run: bool,
}

fn init(a: &InitArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    if at.project.is_some() || at.global_project {
        return Err(Fail::usage("lib init takes the new project's folder as its argument, not --project or --global"));
    }
    let root = match &a.path {
        Some(p) => p.clone(),
        None => std::env::current_dir().map_err(|e| Fail::io(e.to_string()))?,
    };
    let plan = plan_init(&root, brand::PROJECT_FILE, &InitOptions { name: a.name.clone(), gitignore: a.gitignore }).map_err(fail)?;
    // The registry is read before anything is written, so a broken one changes nothing.
    let reg = match registry_path() {
        Some(p) => Some(Registry::load(&p).map_err(fail)?),
        None => {
            note("the app's config folder is unknown (HOME isn't set): the project isn't added to the known projects");
            None
        }
    };
    if a.set_global && reg.is_none() {
        return Err(Fail::io("can't set the global project: the app's config folder is unknown (HOME isn't set)"));
    }
    if !a.dry_run {
        plan.apply().map_err(fail)?;
        if let Some(mut r) = reg.clone() {
            r.add(&plan.root, a.name.as_deref()).map_err(fail)?;
            if a.set_global {
                r.set_global(&plan.root).map_err(fail)?;
            }
            r.save().map_err(fail)?;
        }
    }
    let doc = LibInitDoc {
        schema: schema("lib-init"),
        root: path_str(&plan.root),
        marker: path_str(&plan.marker_path),
        refs: vec![lanti_library::project::DEFAULT_REFS.to_string()],
        created: plan.create_dirs.iter().map(|d| path_str(d)).collect(),
        gitignore: plan.gitignore.as_ref().map(|c| GitignoreDoc { path: path_str(&c.path), rule: c.rule.clone(), added: !c.present }),
        registry: reg.as_ref().map(|r| path_str(r.path())),
        global: a.set_global,
        dry_run: a.dry_run,
    };
    if g.json {
        return print_json(&doc);
    }
    let verb = if a.dry_run { "would make" } else { "made" };
    line(format!("{verb} a project at {}", doc.root))?;
    line(format!("  {}", doc.marker))?;
    for d in &doc.created {
        line(format!("  {d}/"))?;
    }
    if let Some(gi) = &doc.gitignore {
        line(format!("  {}: {} {}", gi.path, gi.rule, if gi.added { "added" } else { "(there already)" }))?;
    }
    Ok(())
}

// list and search

/// `lanti.lib-list/1`
#[derive(Serialize, JsonSchema)]
pub struct LibListDoc {
    schema: String,
    project: ProjectDoc,
    count: usize,
    /// By key.
    items: Vec<ItemSummary>,
}

fn list(a: &ListArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let mut dates = Vec::new();
    if let Some(y) = &a.year {
        dates.push((Column::Year, DateRange::parse_years(y).ok_or_else(|| Fail::usage(format!("--year {y}: give a year or a range (2017, 2015-2018, 2015-, -2018)")))?));
    }
    for (name, column, given) in [("date", Column::Date, &a.date), ("added", Column::Added, &a.added), ("modified", Column::Modified, &a.modified), ("accessed", Column::Accessed, &a.accessed), ("last-read", Column::LastRead, &a.last_read)] {
        if let Some(d) = given {
            dates.push((column, DateRange::parse(d).ok_or_else(|| Fail::usage(format!("--{name} {d}: give a date or a range (2017, 2017-06, 2017-06-12, 2017-06..2018, 2017-06.., ..2018)")))?));
        }
    }
    let filter = Filter { collection: a.collection.clone(), tags: a.tags.clone(), author: a.author.clone(), dates };
    let p = project(at)?;
    let lib = read_all(&p);
    // The reading status, when the app's state store is there: wanted by --unread, else only
    // reported (without it the items list all the same).
    let statuses = match crate::library_state::Statuses::read(&[&p.root]) {
        Ok(s) => Some(s),
        Err(e) if a.unread || a.last_read.is_some() => return Err(e.hint("--unread and --last-read need what the app keeps of reading; without them the items list without it")),
        Err(_) => None,
    };
    let status = |i: &Item| statuses.as_ref().and_then(|s| s.of(i));
    let last_read = |i: &Item| statuses.as_ref().and_then(|s| s.last_read(i));
    let items: Vec<&Item> = lib.items.iter().filter(|i| filter.matches(i, last_read) && (!a.unread || status(i) == Some(lanti_state::ReadingStatus::Unread))).collect();
    if g.json {
        let summaries = items.iter().map(|i| ItemSummary { status: status(i).map(lanti_state::ReadingStatus::as_str), last_read: last_read(i).map(lanti_library::time::format_utc), ..summary(i) }).collect();
        return print_json(&LibListDoc { schema: schema("lib-list"), project: project_doc(&p), count: items.len(), items: summaries });
    }
    let width = items.iter().map(|i| i.key.len()).max().unwrap_or(0);
    let mut out = String::new();
    for i in &items {
        out.push_str(&item_line(i, width));
        out.push('\n');
    }
    emit(out.as_bytes())
}

/// `lanti.lib-shelf/1`
#[derive(Serialize, JsonSchema)]
pub struct LibShelfDoc {
    schema: String,
    /// The rows of the shelf: the project read in last first. One project's own, or with
    /// `--all-projects` every one that has a paper to show.
    projects: Vec<ShelfRow>,
}

#[derive(Serialize, JsonSchema)]
pub struct ShelfRow {
    project: ProjectDoc,
    /// When any of its papers was last opened (UTC).
    #[serde(skip_serializing_if = "Option::is_none")]
    last_read: Option<String>,
    /// Being read, the last opened first.
    reading: Vec<ShelfItem>,
    /// Not opened yet, the last added first.
    next: Vec<ShelfItem>,
}

#[derive(Serialize, JsonSchema)]
pub struct ShelfItem {
    #[serde(flatten)]
    item: ItemSummary,
    /// The page (from 1) the paper was left at.
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<u32>,
}

/// The app's reading shelf, by the library's own rule (`lanti_library::shelf`).
fn shelf(a: &ShelfArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    use lanti_library::shelf::{Paper, Stage};
    use lanti_state::ReadingStatus;
    let projects = if a.all_projects {
        // One that can't be read has no row, as in the app.
        registry()?.projects().iter().filter_map(|kp| Project::open(&kp.path, brand::PROJECT_FILE).inspect_err(|e| note(format!("{}: {e}", kp.path.display()))).ok()).collect()
    } else {
        vec![project(at)?]
    };
    let mut kept = crate::library_state::Statuses::read(&projects.iter().map(|p| p.root.as_path()).collect::<Vec<_>>())?;
    let mut shelves = Vec::new();
    for p in &projects {
        let lib = read_all(p);
        kept.look_at(&p.root);
        let papers = lanti_library::shelf::on_disk(&lib.items).map(|(index, i)| Paper {
            index,
            stage: kept.of(i).map(|s| match s {
                ReadingStatus::Unread => Stage::Unread,
                ReadingStatus::Reading => Stage::Reading,
                ReadingStatus::Read => Stage::Read,
            }),
            last_read: kept.last_read(i),
            added: i.added.as_deref(),
        });
        let made = lanti_library::shelf::shelf(papers);
        shelves.push((lib, made));
    }
    let shelves = if a.all_projects { lanti_library::shelf::stand(shelves) } else { shelves };
    if g.json {
        let mut rows = Vec::new();
        for (lib, made) in &shelves {
            kept.look_at(&lib.project.root);
            let item = |&n: &usize| {
                let i = &lib.items[n];
                ShelfItem { item: ItemSummary { status: kept.of(i).map(ReadingStatus::as_str), last_read: kept.last_read(i).map(lanti_library::time::format_utc), ..summary(i) }, page: kept.page(i) }
            };
            rows.push(ShelfRow { project: project_doc(&lib.project), last_read: made.last_read.map(lanti_library::time::format_utc), reading: made.reading.iter().map(item).collect(), next: made.next.iter().map(item).collect() });
        }
        return print_json(&LibShelfDoc { schema: schema("lib-shelf"), projects: rows });
    }
    let mut out = String::new();
    for (lib, made) in &shelves {
        let width = made.reading.iter().chain(&made.next).map(|&n| lib.items[n].key.len()).max().unwrap_or(0);
        for (title, list) in [("Reading", &made.reading), ("Up next", &made.next)] {
            if list.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push('\n');
            }
            if a.all_projects {
                out.extend([&lib.project.display_name(), ": "]);
            }
            out.push_str(title);
            out.push('\n');
            for &n in list {
                let i = &lib.items[n];
                let page = kept.page(i).map_or_default(|p| format!("  (page {p})"));
                out.extend(["  ", &item_line(i, width), &page, "\n"]);
            }
        }
    }
    emit(out.as_bytes())
}

#[derive(Serialize, JsonSchema)]
pub struct SearchProject {
    root: String,
    name: Option<String>,
    /// Why it couldn't be searched (moved, deleted).
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct SearchHit {
    /// The project's root.
    project: String,
    #[serde(flatten)]
    item: ItemSummary,
}

/// `lanti.lib-search/1`
#[derive(Serialize, JsonSchema)]
pub struct LibSearchDoc {
    schema: String,
    words: Vec<String>,
    /// The projects searched, in the registry's order.
    projects: Vec<SearchProject>,
    count: usize,
    /// By project, then by key.
    items: Vec<SearchHit>,
}

fn search_cmd(a: &SearchArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let mut projects = Vec::new();
    let mut libs: Vec<Library> = Vec::new();
    if a.all_projects {
        for kp in registry()?.projects() {
            match Project::open(&kp.path, brand::PROJECT_FILE) {
                Ok(p) => {
                    projects.push(SearchProject { root: path_str(&p.root), name: Some(p.display_name()), error: None });
                    libs.push(read_all(&p));
                }
                Err(e) => {
                    note(format!("{}: {e}", kp.path.display()));
                    projects.push(SearchProject { root: path_str(&kp.path), name: kp.name.clone(), error: Some(e.message) });
                }
            }
        }
    } else {
        let p = project(at)?;
        projects.push(SearchProject { root: path_str(&p.root), name: Some(p.display_name()), error: None });
        libs.push(read_all(&p));
    }
    let hits: Vec<(&Library, &Item)> = libs.iter().flat_map(|l| l.items.iter().filter(|i| search::matches(i, &a.words)).map(move |i| (l, i))).collect();
    if g.json {
        let items = hits.iter().map(|(l, i)| SearchHit { project: path_str(&l.project.root), item: summary(i) }).collect();
        return print_json(&LibSearchDoc { schema: schema("lib-search"), words: a.words.clone(), projects, count: hits.len(), items });
    }
    let width = hits.iter().map(|(_, i)| i.key.len()).max().unwrap_or(0);
    let mut out = String::new();
    for (l, i) in &hits {
        if a.all_projects {
            out.push_str(&l.project.display_name());
            out.push_str(": ");
        }
        out.push_str(&item_line(i, width));
        out.push('\n');
    }
    emit(out.as_bytes())
}

// show

#[derive(Serialize, JsonSchema)]
pub struct AttachmentDoc {
    name: String,
    /// The main attachment, what `@KEY` names: `<key>.pdf`, else the item's first PDF by name.
    primary: bool,
    on_disk: bool,
    /// Listed in lock.toml.
    locked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    path: String,
}

#[derive(Serialize, JsonSchema)]
pub struct AssetDoc {
    /// Inside assets/, `/`-separated.
    name: String,
    /// metadata.toml's `track` matches it.
    tracked: bool,
    /// Listed in lock.toml.
    locked: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct AnnotationCount {
    count: usize,
    unlocated: usize,
}

/// The item's files (absolute paths; none when the file isn't there).
#[derive(Serialize, JsonSchema)]
pub struct FilesDoc {
    dir: String,
    bib: String,
    metadata: Option<String>,
    lock: Option<String>,
    annotations: Option<String>,
    assets: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct FileErrorDoc {
    file: String,
    message: String,
}

/// `lanti.lib-show/1`
#[derive(Serialize, JsonSchema)]
pub struct LibShowDoc {
    schema: String,
    project: ProjectDoc,
    key: String,
    /// The folder, relative to the project root.
    path: String,
    refs: String,
    collection: String,
    /// The other collections it is in, by links.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    linked_in: Vec<String>,
    /// Another project's item, here by a link: its own folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    outside: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    title: Option<String>,
    authors: Vec<PersonDoc>,
    editors: Vec<PersonDoc>,
    year: Option<String>,
    venue: Option<String>,
    /// Every BibTeX field as plain text (LaTeX resolved), by name.
    fields: BTreeMap<String, String>,
    tags: Vec<String>,
    /// metadata.toml's tracked asset patterns.
    track: Vec<String>,
    added: Option<String>,
    /// Ingest left it to be completed (metadata.toml's `incomplete`).
    incomplete: bool,
    attachments: Vec<AttachmentDoc>,
    assets: Vec<AssetDoc>,
    annotations: AnnotationCount,
    files: FilesDoc,
    /// Files that don't read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unreadable: Vec<FileErrorDoc>,
}

fn show(a: &ShowArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let i = &crate::library_ref::load(&p, &a.key)?;
    let e = i.bib.as_ref();
    let exists = |name: &str| {
        let path = i.dir.join(name);
        path.exists().then(|| path_str(&path))
    };
    let locked: Vec<&str> = i.lock.iter().map(|e| e.name.as_str()).collect();
    let tracks = lanti_library::metadata::tracker(&i.track);
    let doc = LibShowDoc {
        schema: schema("lib-show"),
        project: project_doc(&p),
        key: i.key.clone(),
        path: i.rel_dir(),
        refs: i.refs.clone(),
        collection: i.collection_path(),
        linked_in: linked_in(i),
        outside: outside(i),
        kind: e.map(|e| e.kind.clone()),
        title: e.and_then(Entry::title),
        authors: e.map_or_default(|e| people(&e.authors())),
        editors: e.map_or_default(|e| people(&e.editors())),
        year: e.and_then(Entry::year),
        venue: e.and_then(Entry::venue),
        fields: e.map_or_default(|e| e.fields.iter().map(|f| (f.name.clone(), f.value.clean())).collect()),
        tags: i.tags.clone(),
        track: i.track.clone(),
        added: i.added.clone(),
        incomplete: i.incomplete,
        attachments: i.attachments().into_iter().map(|a| AttachmentDoc { path: path_str(&i.dir.join(&a.name)), name: a.name, primary: a.primary, on_disk: a.on_disk, locked: a.locked, hash: a.hash, url: a.url }).collect(),
        assets: i.assets().into_iter().map(|n| AssetDoc { tracked: tracks(&n), locked: locked.contains(&format!("{ASSETS_DIR}/{n}").as_str()), name: n }).collect(),
        annotations: AnnotationCount { count: i.annotation_count, unlocated: i.unlocated_count },
        files: FilesDoc { dir: path_str(&i.dir), bib: path_str(&i.dir.join(BIB_FILE)), metadata: exists(METADATA_FILE), lock: exists(LOCK_FILE), annotations: exists(ANNOTATION_FILE), assets: exists(ASSETS_DIR) },
        unreadable: i.errors.iter().map(|e| FileErrorDoc { file: e.file.clone(), message: e.message.clone() }).collect(),
    };
    if g.json {
        return print_json(&doc);
    }
    let names = |ps: &[PersonDoc]| ps.iter().map(|p| if p.given.is_empty() { p.family.clone() } else { format!("{}, {}", p.family, p.given) }).collect::<Vec<_>>().join("; ");
    let mut out = vec![format!("{}  ({})", doc.key, doc.path)];
    let mut field = |k: &str, v: Option<String>| {
        if let Some(v) = v.filter(|v| !v.is_empty()) {
            out.push(format!("{k:<12}{v}"));
        }
    };
    field("type", doc.kind.clone());
    field("title", doc.title.clone());
    field("authors", Some(names(&doc.authors)));
    field("editors", Some(names(&doc.editors)));
    field("year", doc.year.clone());
    field("venue", doc.venue.clone());
    field("collection", Some(doc.collection.clone()));
    field("linked in", Some(doc.linked_in.join(", ")));
    field("outside", doc.outside.clone());
    field("tags", Some(doc.tags.join(", ")));
    field("added", doc.added.clone());
    field("incomplete", doc.incomplete.then(|| "yes: ingest couldn't fetch its bibliographic data".to_string()));
    for a in &doc.attachments {
        field("attachment", Some(format!("{}{}{}", a.name, if a.on_disk { "" } else { " (not on disk)" }, if a.locked { "" } else { " (not in lock.toml)" })));
    }
    for s in &doc.assets {
        field("asset", Some(format!("{}{}", s.name, if s.tracked { " (tracked)" } else { "" })));
    }
    field("annotations", Some(format!("{}{}", doc.annotations.count, if doc.annotations.unlocated > 0 { format!(" ({} unlocated)", doc.annotations.unlocated) } else { String::new() })));
    for u in &doc.unreadable {
        field("unreadable", Some(format!("{}: {}", u.file, u.message)));
    }
    for l in out {
        line(l)?;
    }
    Ok(())
}

// check

#[derive(Serialize, JsonSchema)]
pub struct ProblemDoc {
    /// Errors: `unparseable`, `key_mismatch`, `invalid_key`, `duplicate_key`, `hash_mismatch`, `annotation_invalid`, `annotation_unknown_file`, `unreadable`. Warnings: `file_missing`, `annotation_unlocated`, `asset_not_locked`, `attachment_not_locked`, `refs_missing`, `refs_nested`, `reserved_key`, `link_broken`, `link_outside`, `link_key_mismatch`.
    code: String,
    /// `error` or `warning`.
    severity: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    /// The file or folder, relative to the project root.
    path: String,
    message: String,
}

/// `lanti.lib-check/1`
#[derive(Serialize, JsonSchema)]
pub struct LibCheckDoc {
    schema: String,
    project: ProjectDoc,
    items: usize,
    errors: usize,
    warnings: usize,
    /// Whether attachments were hashed (not with --no-hash).
    hashes: bool,
    /// By path, then code.
    problems: Vec<ProblemDoc>,
}

/// The whole project read, with a note for each folder whose items it can't list: an empty or a
/// short list isn't taken for all there is.
fn read_all(p: &Project) -> Library {
    let lib = read_to_add(p);
    for x in lib.problems.iter().filter(|x| x.made_by_adding) {
        note(format!("{}: {}; adding a paper makes it", x.path.display(), x.message));
    }
    lib
}

/// `read_all` for a command that puts items in: a folder it is about to make isn't worth a note.
fn read_to_add(p: &Project) -> Library {
    let lib = scan::scan(p);
    for x in lib.problems.iter().filter(|x| x.hides_items() && !x.made_by_adding) {
        note(format!("{}: {}; items in it aren't listed", x.path.display(), x.message));
    }
    lib
}

fn check_cmd(a: &CheckArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let lib = scan::scan(&p);
    let problems = check::check(&lib, CheckOptions { hashes: !a.no_hash });
    let errors = problems.iter().filter(|p| p.severity == Severity::Error).count();
    let doc = LibCheckDoc {
        schema: schema("lib-check"),
        project: project_doc(&p),
        items: lib.items.len(),
        errors,
        warnings: problems.len() - errors,
        hashes: !a.no_hash,
        problems: problems.iter().map(|p| ProblemDoc { code: p.code.to_string(), severity: p.severity.as_str().to_string(), key: p.key.clone(), path: p.path.clone(), message: p.message.clone() }).collect(),
    };
    if g.json {
        print_json(&doc)?;
    } else {
        for pr in &doc.problems {
            line(format!("{}[{}] {}: {}", pr.severity, pr.code, pr.path, pr.message))?;
        }
        line(format!("{} items, {} errors, {} warnings", doc.items, doc.errors, doc.warnings))?;
    }
    if errors > 0 {
        // Reported above; only the exit status is left.
        return Err(Fail { reported: true, ..Fail::new("problems_found", 1, "") });
    }
    Ok(())
}

// bib

/// `lanti.lib-bib/1`
#[derive(Serialize, JsonSchema)]
pub struct LibBibDoc {
    schema: String,
    project: ProjectDoc,
    entries: usize,
    /// Items left out: their ref.bib doesn't read, or they are another project's, linked here, and aren't there.
    skipped: Vec<String>,
    /// The file written, with -o.
    output: Option<String>,
    /// The BibTeX, without -o.
    #[serde(skip_serializing_if = "Option::is_none")]
    bib: Option<String>,
}

fn bib(a: &BibArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let lib = read_all(&p);
    let (text, skipped) = lib.export_bib().map_err(fail)?;
    for s in &skipped {
        note(format!("left out {}: its {BIB_FILE} doesn't read", s.key));
    }
    let lost = lib.lost_outside();
    for k in &lost {
        note(format!("left out {k}: it is linked from another project, and isn't there"));
    }
    let to_file = a.output.as_deref().filter(|o| *o != "-");
    if let Some(o) = to_file {
        // The guard first: `-o refs/k/k.pdf` must not turn a library attachment into BibTeX.
        crate::confine::write(o)?;
        fsio::write_atomic(Path::new(o), text.as_bytes()).map_err(fail)?;
    }
    let entries = lib.items.len() - skipped.len();
    if g.json {
        return print_json(&LibBibDoc { schema: schema("lib-bib"), project: project_doc(&p), entries, skipped: skipped.iter().map(|i| i.key.as_str()).chain(lost).map(str::to_string).collect(), output: to_file.map(str::to_string), bib: to_file.is_none().then_some(text) });
    }
    match to_file {
        Some(o) => {
            note(format!("wrote {entries} entries to {o}"));
            Ok(())
        }
        None => emit(text.as_bytes()),
    }
}

// rename

#[derive(Serialize, JsonSchema)]
pub struct MoveDoc {
    from: String,
    to: String,
}

/// `lanti.lib-rename/1`
#[derive(Serialize, JsonSchema)]
pub struct LibRenameDoc {
    schema: String,
    old: String,
    new: String,
    /// The folder before and after.
    from: String,
    to: String,
    /// Files in the folder renamed.
    moves: Vec<MoveDoc>,
    /// Files in the folder rewritten (ref.bib always).
    writes: Vec<String>,
    dry_run: bool,
}

fn rename_cmd(a: &RenameArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    let p = project(at)?;
    let lib = read_all(&p);
    let plan = rename::plan(&lib, &a.old, &a.new).map_err(fail)?;
    if !a.dry_run {
        for (dir, e) in plan.apply().map_err(fail)? {
            note(format!("warning: the link {} isn't right: {}", dir.display(), e.message));
        }
        // What the app's state store keeps of the item follows its key (spec 8).
        crate::library_state::Remember::default().renamed(&p.root, &plan.old, &plan.new);
    }
    let doc = LibRenameDoc {
        schema: schema("lib-rename"),
        old: plan.old.clone(),
        new: plan.new.clone(),
        from: path_str(&plan.from),
        to: path_str(&plan.to),
        moves: plan.moves.iter().map(|(f, t)| MoveDoc { from: f.clone(), to: t.clone() }).collect(),
        writes: plan.writes.iter().map(|(f, _)| f.clone()).collect(),
        dry_run: a.dry_run,
    };
    if g.json {
        return print_json(&doc);
    }
    line(format!("{} {} -> {}", if a.dry_run { "would rename" } else { "renamed" }, doc.old, doc.new))?;
    for m in &doc.moves {
        line(format!("  {} -> {}", m.from, m.to))?;
    }
    for w in &doc.writes {
        line(format!("  {w} rewritten"))?;
    }
    Ok(())
}

// diag (hidden: drives the key rule and the files' write paths in tests)

fn diag(a: &DiagArgs, at: &ProjectArgs, g: &Global) -> Result<(), Fail> {
    match &a.command {
        DiagCommand::Key { file, file_name } => {
            let src = match file {
                Some(f) => std::fs::read_to_string(f).map_err(|e| Fail::io(e.to_string()).file(&f.to_string_lossy()))?,
                None => std::io::read_to_string(std::io::stdin()).map_err(|e| Fail::io(e.to_string()))?,
            };
            let parsed = lanti_library::bibtex::parse_file(&src).map_err(|e| Fail::new("unparseable", 4, e.to_string()))?;
            let entry = parsed.entries.first();
            // Collisions against the project when there is one (a key is unique project-wide).
            let lib = if at.project.is_some() || at.global_project { Some(read_all(&project(at)?)) } else { std::env::current_dir().ok().and_then(|d| Project::find(&d, brand::PROJECT_FILE).ok()).map(|p| read_all(&p)) };
            let base = key::base(entry, file_name.as_deref());
            let k = key::generate(entry, file_name.as_deref(), |k| lib.as_ref().is_some_and(|l| l.is_taken(k)));
            if g.json {
                return print_json(&serde_json::json!({"schema": schema("lib-diag-key"), "key": k, "base": base}));
            }
            line(k)
        }
        DiagCommand::Resolve { kind, id } => {
            use lanti_library::ids::{self, Identifier};
            let parsed = match kind.as_str() {
                "doi" => ids::parse_doi(id).map(Identifier::Doi),
                "arxiv" => ids::parse_arxiv(id).map(Identifier::Arxiv),
                "isbn" => ids::parse_isbn(id).map(Identifier::Isbn),
                _ => return Err(Fail::usage(format!("{kind}: not doi, arxiv or isbn"))),
            };
            let parsed = parsed.ok_or_else(|| Fail::usage(format!("not a {kind}: {id}")))?;
            let net = lanti_library::net::Net::from_env();
            let r = net.resolver.resolve(&parsed).map_err(|e| Fail::new(e.kind.code(), exit_for(e.kind.code()), e.message))?;
            let mut e = Entry::parse_one(&r.bibtex).map_err(|e| Fail::new("unparseable", 4, e.to_string()))?;
            e.key = "key".into();
            let canonical = e.to_canonical();
            if g.json {
                return print_json(&serde_json::json!({"schema": schema("lib-diag-resolve"), "bibtex": r.bibtex, "canonical": canonical}));
            }
            line(canonical.trim_end())
        }
        DiagCommand::Stamp { file } => {
            let s = lanti_library_pdf::stamp::read(file);
            if g.json {
                let stamp = s.as_ref().map(|s| serde_json::json!({"id": s.id, "version": s.version, "date": s.date}));
                return print_json(&serde_json::json!({"schema": schema("lib-diag-stamp"), "stamp": stamp}));
            }
            line(s.map(|s| format!("arXiv:{} {}", s.versioned(), s.date)).unwrap_or_else(|| "no stamp".into()))
        }
        DiagCommand::Roundtrip { dir, write } => {
            let mut results = Vec::new();
            let read = |name: &str| fsio::read_opt(&dir.join(name)).map_err(fail);
            if let Some(s) = read(BIB_FILE)? {
                let e = Entry::parse_one(&s).map_err(|e| Fail::new("unparseable", 4, e.to_string()))?;
                let out = e.to_canonical();
                if *write {
                    item::write_bib(dir, &e).map_err(fail)?;
                }
                results.push((BIB_FILE, out == s));
            }
            if let Some(s) = read(METADATA_FILE)? {
                let mut m = lanti_library::Metadata::parse(&s).map_err(|e| Fail::new("unparseable", 4, e))?;
                if m.has("tags") {
                    m.set_tags(&m.tags());
                }
                if m.has("track") {
                    m.set_track(&m.track());
                }
                if *write {
                    item::write_metadata(dir, &m).map_err(fail)?;
                }
                results.push((METADATA_FILE, m.to_string() == s));
            }
            if let Some(s) = read(LOCK_FILE)? {
                let mut l = lanti_library::Lock::parse(&s).map_err(|e| Fail::new("unparseable", 4, e))?;
                for e in l.entries() {
                    l.upsert(&e);
                }
                if *write {
                    item::write_lock(dir, &l).map_err(fail)?;
                }
                results.push((LOCK_FILE, l.to_string() == s));
            }
            if let Some(s) = read(ANNOTATION_FILE)? {
                let af = lanti_library::AnnotationFile::parse(&s).map_err(|e| Fail::new("unparseable", 4, e))?;
                if *write {
                    item::write_annotations(dir, &af).map_err(fail)?;
                }
                results.push((ANNOTATION_FILE, af.to_string() == s));
            }
            if g.json {
                let files: serde_json::Map<String, serde_json::Value> = results.iter().map(|(f, same)| (f.to_string(), serde_json::json!({"identical": same}))).collect();
                return print_json(&serde_json::json!({"schema": schema("lib-diag-roundtrip"), "files": files}));
            }
            for (f, same) in results {
                line(format!("{f}: {}", if same { "identical" } else { "changed" }))?;
            }
            Ok(())
        }
    }
}
