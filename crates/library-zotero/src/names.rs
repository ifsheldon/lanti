//! Zotero's names as files' and folders' names: collections, attachments, notes. Zotero lets a
//! name hold anything; these must be a folder's or a file's name on macOS, Linux and Windows
//! alike, and no two in one folder may differ in case only.

use lanti_library::collection::{NAME_MAX as MAX, clean};
use lanti_library::key;
pub use lanti_library::collection::folder;
use std::collections::{HashMap, HashSet};

/// A file's name split before its extension: a short one of letters and digits.
pub fn split(name: &str) -> (&str, &str) {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && (1..=10).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) => (stem, ext),
        _ => (name, ""),
    }
}

/// A file's name, its extension kept when the rest is cut.
pub fn file(name: &str) -> String {
    let (stem, ext) = split(name.trim());
    let stem = clean(stem, MAX);
    let stem = if stem.is_empty() { "file".to_string() } else { stem };
    let stem = if key::is_reserved(&stem) { format!("{stem}_") } else { stem };
    if ext.is_empty() { stem } else { format!("{stem}.{ext}") }
}

/// The names one folder has, compared without case.
#[derive(Clone, Debug, Default)]
pub struct Taken {
    names: HashSet<String>,
    /// The last number given to a name: a thousand notes with one title don't each count from 2.
    last: HashMap<String, usize>,
}

impl Taken {
    pub fn has(&self, name: &str) -> bool {
        self.names.contains(&name.to_lowercase())
    }

    pub fn add(&mut self, name: &str) {
        self.names.insert(name.to_lowercase());
    }

    /// `name`, or `name 2`, `name 3`… (before the extension) when it is taken: taken from now on.
    pub fn free(&mut self, name: &str) -> String {
        let mut out = name.to_string();
        if self.has(name) {
            let (stem, ext) = split(name);
            let mut n = self.last.get(&name.to_lowercase()).copied().unwrap_or(1);
            while self.has(&out) {
                n += 1;
                out = if ext.is_empty() { format!("{stem} {n}") } else { format!("{stem} {n}.{ext}") };
            }
            self.last.insert(name.to_lowercase(), n);
        }
        self.add(&out);
        out
    }
}
