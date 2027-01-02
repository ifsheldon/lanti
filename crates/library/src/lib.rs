//! The reference library, without a UI: a project is a folder with a
//! marker file and reference directories; a collection is a sub-folder; an item is a folder
//! holding `ref.bib` (and so a leaf: nothing below it is searched for items). The files on disk
//! are the truth; this crate reads them, checks them and changes them atomically, keeping what
//! it doesn't understand.
//!
//! The caller passes the marker file's name (`brand::PROJECT_FILE`) and the registry's path.
//!
//! What the app needs next is public: [`Item::load`] reloads one item when its files change,
//! [`item::write_bib`] and its siblings write one item's files, [`edit`] makes the details
//! pane's edits (a tag, a field), [`listing`] is what a table shows of each item and sorts by,
//! [`key::generate`] names a new item, and [`AnnotationFile`] edits the annotation file line by
//! line.
//!
//! The network is reached only through [`net`]'s three traits; [`ingest`] (adding papers,
//! fetching locked files) is written against them alone.

pub mod annotate;
pub mod annotation;
pub mod bibliography;
pub mod check;
pub mod cited;
pub mod collection;
pub mod combine;
pub mod color;
pub mod columns;
pub mod contents;
pub mod delete;
pub mod edit;
mod error;
pub mod facet;
mod file_kind;
pub mod foreign;
pub mod fsio;
pub mod guard;
pub mod hidden;
pub mod incoming;
pub mod index;
pub mod ingest;
pub mod item;
pub mod item_type;
pub mod kept;
pub mod key;
pub mod link;
pub mod listing;
pub mod lock;
pub mod look;
mod mark_kind;
pub mod marker;
pub mod metadata;
mod moving;
pub mod project;
pub mod reading;
pub mod reffile;
pub mod registry;
pub mod related;
pub mod rename;
mod run;
pub mod scan;
pub mod search;
pub mod shelf;
pub mod tags;
pub mod takeout;
pub mod time;
mod toml_list;
pub mod transfer;
pub mod tree;
pub mod whereabouts;
pub mod without;
pub mod xfdf;

// The reference formats' crate: BibTeX's parser and writer, its LaTeX and its names, as this
// crate's own modules have always been reached.
pub use ref_formats::{audit, bibtex, bibtex_item, bibtex_text, export, latex, names};

// The lookups' crate: what a paper is by its identifiers, and the network ingest goes through.
pub use lanti_lookup::{self as net, ids};

pub use annotation::{Annotation, AnnotationFile, Json};
pub use bibtex::Entry;
pub use collection::Collection;
pub use file_kind::FileKind;
pub use contents::Contents;
pub use error::{Error, ErrorKind, Result};
pub use item::Item;
pub use item_type::ItemType;
pub use kept::Kept;
pub use link::Link;
pub use lock::{Lock, LockEntry};
pub use mark_kind::MarkKind;
pub use metadata::Metadata;
pub use names::Person;
pub use project::Project;
pub use registry::Registry;
pub use run::Run;
pub use scan::Library;
pub use without::Without;
