//! Reference files read into Zotero-shaped items, and items written as BibTeX.
//!
//! Ports of Zotero's translators and of the parts of its translate framework they run on
//! (each file names what it was ported from and carries its copyright line); the BibTeX parser
//! and the canonical writer are Lanti's own. No network, no files of its own, no UI.

pub mod bibtex;
pub mod csl;
pub mod export;
pub mod item;
pub mod latex;
pub mod names;
mod pattern;
pub mod schema;
