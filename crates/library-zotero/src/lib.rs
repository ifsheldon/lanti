//! Bringing a Zotero library into a project (spec 7.4): once, one way, nothing written to
//! Zotero's own data. [`found`] or [`at`] says where Zotero keeps a library, [`read`] reads its
//! database, [`plan()`] decides from that what each item becomes (its folder, key, entry, tags,
//! files' names) without touching the disk, and [`run`] writes the items, several at a time, each
//! whole or not at all; [`dry_run`] says what `run` would, and writes nothing.

mod entry;
mod error;
mod import;
mod marks;
mod names;
mod note;
mod plan;
mod source;

pub use error::{Error, ErrorKind, Result};
pub use import::{Outcome, Progress, ReadAt, Report, Status, dry_run, run};
pub use plan::{Options, Plan, Problem, ProblemKind, plan};
pub use source::{Data, Group, Library, Location, at, found, read};
