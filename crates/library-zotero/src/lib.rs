//! Bringing a Zotero library into a project (spec 7.4): once, one way, nothing written to
//! Zotero's own data. [`source`] reads Zotero's database, [`plan`] decides from it what each
//! item becomes (its folder, key, entry, tags, files' names) without touching the disk, and
//! [`import`] writes the items, several at a time, each whole or not at all.

pub mod entry;
pub mod import;
pub mod marks;
pub mod names;
pub mod note;
pub mod plan;
pub mod source;

pub use import::{Outcome, Progress, ReadAt, Report, Status, dry_run, run};
pub use plan::{Options, Plan, Problem, plan};
pub use source::{Data, Location, found, read};
