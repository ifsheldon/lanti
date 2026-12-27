//! Citations and bibliographies in the styles of the CSL project, as Zotero writes them.
//!
//! A port of citeproc-js by Frank Bennett (CPAL 1.0 or AGPL 3), whose names stand in the comments.

mod blob;
mod case;
mod chars;
mod cite;
mod dates;
mod disambig;
mod engine;
mod format;
mod item;
mod locale;
mod markup;
mod names;
mod nodes;
mod numbers;
mod particles;
mod punct;
mod queue;
mod registry;
mod style;
mod title;

pub use cite::{Bibliography, Citation, Part, nothing};
pub use engine::{Engine, Options, Shorten, Words};
pub use format::Format;
pub use numbers::locator;
pub use item::{Cite, Date, Item, Person};
pub use locale::primary;
pub use style::{Error, Head, Position, head, missing_macros};
