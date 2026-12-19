//! The reference library, without a UI and without the network: a project is a folder with a
//! marker file and reference directories; a collection is a sub-folder; an item is a folder
//! holding `ref.bib` (and so a leaf: nothing below it is searched for items). The files on disk
//! are the truth; this crate reads them, checks them and changes them atomically, keeping what
//! it doesn't understand.
//!
//! The product's name never appears here: the caller passes the marker file's name
//! (`brand::PROJECT_FILE`) and the registry's path.
//!
//! What the app needs next is public: [`Item::load`] reloads one item when its files change,
//! [`item::write_bib`] and its siblings write one item's files, [`key::generate`] names a new
//! item, and [`AnnotationFile`] edits the annotation file line by line.

pub mod annotation;
pub mod bibtex;
pub mod check;
pub mod dirs;
mod error;
pub mod fsio;
pub mod item;
pub mod key;
pub mod latex;
pub mod lock;
pub mod metadata;
pub mod names;
pub mod project;
pub mod registry;
pub mod rename;
pub mod scan;
pub mod search;
pub mod time;

pub use annotation::{Annotation, AnnotationFile, Json};
pub use bibtex::Entry;
pub use error::{Error, Result};
pub use item::Item;
pub use lock::{Lock, LockEntry};
pub use metadata::Metadata;
pub use names::Person;
pub use project::Project;
pub use registry::Registry;
pub use scan::Library;
