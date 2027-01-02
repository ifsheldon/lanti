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

pub mod annotations;
pub mod bib;
pub mod check;
pub mod cite;
pub mod collection;
mod common;
pub mod connector;
pub mod default_app;
pub mod delete;
mod diag;
pub(crate) mod exits;
pub mod export;
pub mod file;
pub mod file_schema;
pub mod import;
pub mod ingest;
pub mod init;
pub mod item_ref;
pub mod list;
pub mod ocr;
pub mod offered;
pub mod paths;
pub mod merge;
pub mod relate;
pub mod rename;
pub mod show;
pub mod skill;
pub mod state_diag;
pub mod store;
pub mod style;
pub mod tag;
pub mod transfer;

use crate::Global;
use crate::out::Fail;
use clap::{Args, Subcommand};
pub(crate) use common::{ProjectDoc, fail, project, project_doc};
use common::{read_all, read_to_add};
use std::path::PathBuf;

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
    Init(init::InitArgs),
    /// List items by key, filtered by collection, tag, author, venue, type, reading status, dates and more.
    List(Box<list::ListArgs>),
    /// What the app's reading shelf shows: the papers being read, the last opened first, with the page each was left at; and the newest not opened yet.
    Shelf(list::ShelfArgs),
    /// Everything about one item: clean bibliographic fields, tags, attachments and whether each is on disk, annotations, the paths of its files.
    Show(show::ShowArgs),
    /// Search titles, authors, editors, year, venue, publisher, tags and keys (every word must match; case and accents ignored).
    Search(list::SearchArgs),
    /// Report every problem in the project, each with a stable code; exits 1 when there are errors.
    Check(check::CheckArgs),
    /// The project's bibliography, by key: every item's, those with the keys given, or a collection's; as BibTeX in the canonical form, or as RIS, CSL JSON or EndNote XML.
    Bib(bib::BibArgs),
    /// Items as citations or a list of references in a citation style: APA, IEEE, GB/T 7714 or any of some 11,000 others.
    Cite(cite::CiteArgs),
    /// The citation styles: find one, make one the project's, add your own, check a .csl file.
    Style(style::StyleArgs),
    /// Rename an item's citation key: its folder, the files named after it, the BibTeX key, lock.toml and the annotations' file names, together.
    Rename(rename::RenameArgs),
    /// Add papers and books: PDFs (recognised and resolved online), EPUBs, DOIs, arXiv ids, ISBNs, URLs of PDFs and EPUBs, reference files (BibTeX, RIS and the rest). A paper the project has already is reported, not added again.
    Add(ingest::AddArgs),
    /// Download the files lock.toml lists that aren't on disk, and check their hashes.
    Fetch(ingest::FetchArgs),
    /// Complete an item added while offline or not recognised: look it up again (recognising its PDF or book when its ref.bib names no identifier) and fill its ref.bib. Its citation key stays; the key the new data would give is reported.
    Complete(ingest::CompleteArgs),
    /// Find an item's annotations again after its attachment changed: each that left its quote moves to where its quote and context match once, else is marked unlocated.
    Relocate(annotations::relocate::RelocateArgs),
    /// An item's PDF with its annotations drawn on it, as a new file to send (--pdf); --embed-xfdf puts the annotations in it as data too.
    Export(export::ExportArgs),
    /// Copy items and collections, whole: bibliography, attachments, annotations, assets, OCR. The copy is its own item from then on. In this project it gets a new key (a suffix); in another, a paper it has already is refused, and the key changes only if it is taken. To have one item in two collections, `link` it.
    Copy(transfer::TransferArgs),
    /// Move items and collections into another collection of this project, or into another project (with copy's rules). The key stays unless it is taken in the other project. Links to what moves follow it.
    Move(transfer::MoveArgs),
    /// Show items in another collection too, or in another project: one item, the same everywhere it shows. The collection gets a folder with a `link.toml` that says where the item is.
    Link(transfer::LinkArgs),
    /// Take items out of a collection without deleting them: a link goes; the item itself, if it is there, moves to where one of its links is, or to the top.
    Unlink(transfer::UnlinkArgs),
    /// Delete items and collections: their folders go to the system's trash, where they can be taken back from. An item's links go with it; an item of the collection that is in another one too stays, there.
    Delete(delete::DeleteArgs),
    /// Rename a collection, with everything in it.
    Collection(collection::CollectionArgs),
    /// Tags of several items at once: give one to them, take it off, or rename or remove it in the whole project.
    Tag(tag::TagArgs),
    /// Relate items to each other: each shows the others beside it. The project file says which (`related`).
    Relate(relate::RelateArgs),
    /// Take back that items are related: those named, to each other; or one item, to every other.
    Unrelate(relate::UnrelateArgs),
    /// Make items that are one paper into one item: the most complete data, filled in from the others, with everyone's files, annotations, tags and collections. The originals go to the system's trash, whole.
    Merge(merge::MergeArgs),
    /// Bring a Zotero library, or a folder of PDFs and EPUBs, into the project.
    Import(import::ImportArgs),
    /// Reference files (.bib, .ris and the rest) as files: look into one, convert it, change its keys and fields. Needs no project, and adds nothing to one.
    File(file::FileArgs),
    /// Save papers from the browser: listen on this machine, for its own programs only, for what the browser extension sends, and add it to this project until stopped.
    Connector(connector::ConnectorArgs),
    /// Diagnostics for tests: the key an entry would get; reading and writing an item's files back.
    #[command(hide = true)]
    Diag(diag::DiagArgs),
    #[command(hide = true, about = "Diagnostics for tests: the app-state store (reading positions, fetched BibTeX, tasks, searches).")] State(state_diag::StateArgs),
}

pub fn run(a: &LibArgs, g: &Global) -> Result<(), Fail> {
    let at = &g.project;
    match &a.command {
        LibCommand::Init(x) => init::init(x, at, g),
        LibCommand::List(x) => list::list(x, at, g),
        LibCommand::Shelf(x) => list::shelf(x, at, g),
        LibCommand::Show(x) => show::show(x, at, g),
        LibCommand::Search(x) => list::search_cmd(x, at, g),
        LibCommand::Check(x) => check::check_cmd(x, at, g),
        LibCommand::Bib(x) => bib::bib(x, at, g),
        LibCommand::Cite(x) => cite::run(x, at, g),
        LibCommand::Style(x) => style::run(x, at, g),
        LibCommand::Rename(x) => rename::rename_cmd(x, at, g),
        LibCommand::Add(x) => ingest::add(x, at, g),
        LibCommand::Fetch(x) => ingest::fetch(x, at, g),
        LibCommand::Complete(x) => ingest::complete(x, at, g),
        LibCommand::Relocate(x) => annotations::relocate::run(x, g),
        LibCommand::Export(x) => export::run(x, g),
        LibCommand::Copy(x) => transfer::copy(x, at, g),
        LibCommand::Move(x) => transfer::mv(x, at, g),
        LibCommand::Connector(x) => connector::run(x, at, g),
        LibCommand::Link(x) => transfer::link(x, at, g),
        LibCommand::Unlink(x) => transfer::unlink(x, at, g),
        LibCommand::Delete(x) => delete::run(x, at, g),
        LibCommand::Collection(x) => collection::run(x, at, g),
        LibCommand::Tag(x) => tag::run(x, at, g),
        LibCommand::Relate(x) => relate::relate(x, at, g),
        LibCommand::Unrelate(x) => relate::unrelate(x, at, g),
        LibCommand::Merge(x) => merge::run(x, at, g),
        LibCommand::Import(x) => import::run(x, at, g),
        LibCommand::File(x) => file::run(x, g),
        LibCommand::Diag(x) => diag::diag(x, at, g),
        LibCommand::State(x) => state_diag::run(x, at, g),
    }
}
