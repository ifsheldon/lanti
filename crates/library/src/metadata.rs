//! `metadata.toml`: what BibTeX has no place for and rarely changes (spec 4.5).
//!
//! ```toml
//! tags = ["attention", "nlp"]
//! track = ["notes.md", "talk-.*\\.mp4"]
//! added = 2026-12-20T10:00:00Z
//! ```
//! - `tags`: the item's tags (sorted and without repeats when this crate writes them);
//! - `track`: assets whose bytes go into `lock.toml`. Each entry is a path inside `assets/`
//!   (`/`-separated); it also counts as a regular expression matched against the whole path, so
//!   `talk-.*\.mp4` tracks every talk. A name that isn't a valid expression matches only itself.
//! - `added`: when the item came in, written once (a TOML date-time, UTC).
//! - `incomplete = true`: ingest couldn't tell what the item is, or couldn't fetch its
//!   bibliographic data (no network); `ref.bib` holds only what was known. Taken away when the
//!   data is filled in.
//! - `provisional-key = true`: the citation key was made before the item's data was known (from
//!   the file name), and the data came later (`lib complete`, Try again). The app offers the key
//!   the data gives (spec 4.1: never applied by itself) until the item is renamed or the offer is
//!   dismissed, which takes the marker away. Without it a key is the person's choice and nothing
//!   is offered: a key may be cited already.
//! - `zotero`: the link to the item this one was imported from (`zotero://select/…`), so that
//!   importing the same library again passes it over. A list of links once several were merged
//!   ([`crate::combine`]): each of them would come back otherwise.
//! - `zotero-left`: what that import couldn't bring, a table of Zotero's key of each file and the
//!   path it is to have here (`<key>.pdf` for the item's own PDF, whatever its key is by then).
//!   One of the files beside a saved page's has its path there after the key (`ABCD2345/a.png`).
//!   Importing again brings those that can be had by then, and nothing else; the table goes with
//!   the last of them.
//!
//! Edits go through `toml_edit`: comments, order and keys this version doesn't know stay.

use crate::toml_list;
use regex::{Regex, RegexBuilder};
use std::collections::BTreeMap;
use toml_edit::{Array, DocumentMut, InlineTable, Item, Value};

/// The file may be someone else's, and is read for every list: `\w{60}`, a hundred and fifty times
/// over, took it 22 s. A real expression stays below this (`\w+_\w+_\w+\.png` needs most of it)
/// and compiles in under a millisecond.
const MOST_COMPILED: usize = 256 << 10;
const MOST_TRACKED: usize = 1_000;

#[derive(Clone, Debug)]
pub struct Metadata {
    doc: DocumentMut,
}

fn strings(doc: &DocumentMut, key: &str) -> Result<Vec<String>, String> {
    match doc.get(key) {
        None => Ok(Vec::new()),
        Some(Item::Value(Value::Array(a))) => a.iter().map(|v| v.as_str().map(str::to_string).ok_or_else(|| format!("{key} must be a list of text"))).collect(),
        Some(_) => Err(format!("{key} must be a list of text")),
    }
}

impl Default for Metadata {
    fn default() -> Self {
        Self::new()
    }
}

impl Metadata {
    /// Empty: no file yet.
    fn new() -> Self {
        Self { doc: DocumentMut::new() }
    }

    /// A new item's file: empty `tags` and `track` (so people and agents see where they go)
    /// and `added`.
    pub fn for_new_item(added_utc: &str) -> Self {
        let mut m = Self::new();
        m.set_tags(&[]);
        m.set_track(&[]);
        m.set_added_once(added_utc);
        m
    }

    /// Reads and checks the file: `tags` and `track` lists of text, `added` a date-time or text.
    pub fn parse(src: &str) -> Result<Self, String> {
        let doc: DocumentMut = src.parse().map_err(|e: toml_edit::TomlError| e.message().to_string())?;
        strings(&doc, "tags")?;
        let track = strings(&doc, "track")?;
        if track.len() > MOST_TRACKED {
            return Err(format!("track lists more than {MOST_TRACKED} files: name them by a regular expression"));
        }
        for t in &track {
            if !crate::fsio::is_safe_relative(t) && expression(t).is_none() {
                return Err(format!("track: {t:?} is neither a path inside assets/ nor a regular expression, or it is too large a one"));
            }
        }
        match doc.get("added") {
            None | Some(Item::Value(Value::Datetime(_) | Value::String(_))) => {}
            Some(_) => return Err("added must be a date-time".into()),
        }
        Ok(Self { doc })
    }

    /// Whether the file has this key.
    pub fn has(&self, key: &str) -> bool {
        self.doc.contains_key(key)
    }

    pub fn tags(&self) -> Vec<String> {
        strings(&self.doc, "tags").unwrap_or_default()
    }

    pub fn track(&self) -> Vec<String> {
        strings(&self.doc, "track").unwrap_or_default()
    }

    /// When the item came in, as written (`2026-12-20T10:00:00Z`).
    pub fn added(&self) -> Option<String> {
        match self.doc.get("added")? {
            Item::Value(Value::Datetime(d)) => Some(d.value().to_string()),
            Item::Value(Value::String(s)) => Some(s.value().clone()),
            _ => None,
        }
    }

    /// Replace a list. The key keeps its comments, the value its spacing and trailing comment,
    /// and an item that stays keeps the way it was written (`"a\\b"` or `'a\b'`). One the person
    /// laid out over several lines keeps its lines, order and comments ([`toml_list`]);
    /// the same list leaves the file as it is.
    fn set_list(&mut self, key: &str, items: &[String]) {
        let old = self.doc.get(key).and_then(Item::as_array);
        if old.is_some_and(|a| a.iter().map(Value::as_str).eq(items.iter().map(|i| Some(i.as_str())))) {
            return;
        }
        let arr = old.and_then(|a| toml_list::changed(a, items.len(), |v| items.iter().position(|i| Some(i.as_str()) == v.as_str()), |i| Value::from(items.get(i).map_or_default(String::as_str)))).unwrap_or_else(|| {
            let mut arr = Array::new();
            for it in items {
                match old.and_then(|a| a.iter().find(|v| v.as_str() == Some(it.as_str()))) {
                    Some(v) => arr.push_formatted(v.clone()),
                    None => arr.push(it.as_str()),
                }
            }
            arr.fmt();
            arr
        });
        match self.doc.get_mut(key) {
            Some(Item::Value(v)) => {
                let decor = v.decor().clone();
                *v = Value::Array(arr);
                *v.decor_mut() = decor;
            }
            _ => {
                self.doc.insert(key, Item::Value(Value::Array(arr)));
            }
        }
    }

    pub fn set_tags(&mut self, tags: &[String]) {
        let mut t: Vec<String> = tags.iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
        t.sort();
        t.dedup();
        self.set_list("tags", &t);
    }

    pub fn set_track(&mut self, patterns: &[String]) {
        self.set_list("track", patterns);
    }

    /// Set `added` unless it is there already; whether it was set.
    pub(crate) fn set_added_once(&mut self, utc: &str) -> bool {
        if self.doc.contains_key("added") {
            return false;
        }
        self.set_added(utc);
        true
    }

    pub(crate) fn set_added(&mut self, utc: &str) {
        let mut v = match utc.parse::<toml_edit::Datetime>() {
            Ok(d) => Value::from(d),
            Err(_) => Value::from(utc),
        };
        match self.doc.get_mut("added") {
            Some(Item::Value(old)) => {
                *v.decor_mut() = old.decor().clone();
                *old = v;
            }
            _ => drop(self.doc.insert("added", Item::Value(v))),
        }
    }

    /// Ingest left the item to be completed.
    pub(crate) fn incomplete(&self) -> bool {
        self.doc.get("incomplete").and_then(Item::as_bool).unwrap_or(false)
    }

    pub fn set_incomplete(&mut self, on: bool) {
        if on {
            self.doc.insert("incomplete", toml_edit::value(true));
        } else {
            self.doc.remove("incomplete");
        }
    }

    /// The key was made before the item's data was known: see the module's notes.
    pub(crate) fn provisional_key(&self) -> bool {
        self.doc.get("provisional-key").and_then(Item::as_bool).unwrap_or(false)
    }

    pub fn set_provisional_key(&mut self, on: bool) {
        if on {
            self.doc.insert("provisional-key", toml_edit::value(true));
        } else {
            self.doc.remove("provisional-key");
        }
    }

    /// The items in Zotero this one was imported from: their `zotero://select/…` links.
    pub fn zotero(&self) -> Vec<&str> {
        match self.doc.get("zotero") {
            Some(Item::Value(Value::Array(a))) => a.iter().filter_map(Value::as_str).collect(),
            i => i.and_then(Item::as_str).into_iter().collect(),
        }
    }

    pub fn set_zotero(&mut self, links: &[&str]) {
        match links {
            [] => drop(self.doc.remove("zotero")),
            [one] => drop(self.doc.insert("zotero", toml_edit::value(*one))),
            several => drop(self.doc.insert("zotero", toml_edit::value(several.iter().copied().collect::<Array>()))),
        }
    }

    /// The files its import from Zotero is still to bring: Zotero's key of each, and its path here.
    pub fn zotero_left(&self) -> BTreeMap<String, String> {
        let t = self.doc.get("zotero-left").and_then(Item::as_table_like);
        t.map_or_default(|t| t.iter().filter_map(|(k, v)| Some((k.to_string(), v.as_str()?.to_string()))).collect())
    }

    pub fn set_zotero_left(&mut self, left: &BTreeMap<String, String>) {
        if left.is_empty() {
            self.doc.remove("zotero-left");
            return;
        }
        let table: InlineTable = left.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        self.doc.insert("zotero-left", toml_edit::value(table));
    }
}

fn expression(p: &str) -> Option<Regex> {
    RegexBuilder::new(p).size_limit(MOST_COMPILED).build().ok()
}

/// Whether a path inside `assets/` is tracked by these `track` patterns, compiled once.
pub fn tracker(track: &[String]) -> impl Fn(&str) -> bool + use<> {
    // Wrapped to match the whole path only when the entry is an expression by itself: `x)|(.*`
    // isn't, yet wrapped it becomes `^(?:x)|(.*)$`, which matches everything. Such an entry
    // is a path, matched as written.
    let pats: Vec<(String, Option<Regex>)> = track.iter().map(|p| (p.clone(), expression(p).and_then(|_| expression(&format!("^(?:{p})$"))))).collect();
    move |path: &str| pats.iter().any(|(p, r)| p == path || r.as_ref().is_some_and(|r| r.is_match(path)))
}

impl std::fmt::Display for Metadata {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.doc)
    }
}
