//! Zotero's names as files' and folders' names: collections, attachments, notes. Zotero lets a
//! name hold anything; these must be a folder's or a file's name on macOS, Linux and Windows
//! alike, and no two in one folder may differ in case only.

use lanti_library::key;
use std::collections::{HashMap, HashSet};
use unicode_normalization::UnicodeNormalization;

/// The longest name written, in bytes: file systems stop at 255, but Windows counts the whole
/// path (260), and a name this long says no more than its first part.
const MAX: usize = 120;

/// `s` as a name on every system: composed as one form, the characters none allows replaced or
/// dropped, no dot or space at its ends, cut to `max` bytes. Empty when nothing is left.
fn clean(s: &str, max: usize) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.nfc().peekable();
    while let Some(c) = chars.next() {
        let c = match c {
            '/' | '\\' | '|' => '-',
            ':' => {
                // `Attention: a survey` reads best as `Attention - a survey`, `5:30` as `5-30`.
                if !out.ends_with(' ') && chars.peek().is_some_and(|c| c.is_whitespace()) {
                    out.push(' ');
                }
                '-'
            }
            '"' => '\'',
            '<' | '>' | '*' | '?' => continue,
            c if c.is_control() || c.is_whitespace() => ' ',
            c => c,
        };
        if c != ' ' || !(out.ends_with(' ') || out.is_empty()) {
            out.push(c);
        }
    }
    let edge = |c: char| c == '.' || c == ' ';
    let s = out.trim_matches(edge);
    let s = s.get(..s.floor_char_boundary(max)).unwrap_or(s).trim_end_matches(edge);
    s.to_string()
}

/// A folder's name for a collection.
pub fn folder(name: &str) -> String {
    let s = clean(name, MAX);
    if s.is_empty() {
        return "Untitled".to_string();
    }
    if key::is_reserved(&s) { format!("{s}_") } else { s }
}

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
