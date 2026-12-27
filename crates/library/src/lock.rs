//! `lock.toml`: machine-written; which bytes each attachment and each tracked asset is, and
//! where a missing one can be fetched from (spec 4.6).
//!
//! ```toml
//! [[file]]
//! name = "vaswani2017attention.pdf"
//! hash = "blake3:5d41402abc4b2a76b9719d911017c592…"
//! url = "https://arxiv.org/pdf/1706.03762"
//!
//! [[file]]
//! name = "assets/talk.mp4"
//! hash = "blake3:…"
//! ```
//! `name` is the path inside the item folder (`/`-separated): an attachment at the top, a tracked
//! asset under `assets/`. `hash` names its algorithm; `url` is optional. Entries this crate adds
//! go attachments first, then assets, each by name. Edits go through `toml_edit`, so a key this
//! version doesn't know stays.

use crate::fsio::is_safe_relative;
use std::path::Path;
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, Value};

pub const HASH_PREFIX: &str = "blake3:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockEntry {
    pub name: String,
    pub hash: Option<String>,
    pub url: Option<String>,
}

impl LockEntry {
    /// Under `assets/`: a tracked asset, not an attachment.
    pub(crate) fn is_asset(&self) -> bool {
        is_asset(&self.name)
    }
}

pub fn is_asset(name: &str) -> bool {
    name.strip_prefix(crate::item::ASSETS_DIR).is_some_and(|rest| rest.starts_with('/'))
}

#[derive(Clone, Debug, Default)]
pub struct Lock {
    doc: DocumentMut,
}

/// Whether `h` is a content hash as this crate writes it: `blake3:` and 64 lowercase hex digits.
pub fn is_hash(h: &str) -> bool {
    h.strip_prefix(HASH_PREFIX).is_some_and(|hex| hex.len() == 64 && hex.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)))
}

fn text(t: &Table, k: &str) -> Option<String> {
    t.get(k).and_then(Item::as_str).map(str::to_string)
}

impl Lock {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads and checks the file: `[[file]]` tables, each with a safe relative `name` (no `..`),
    /// at most once, a `blake3:<64 hex>` `hash` and a text `url` when they're there.
    pub fn parse(src: &str) -> Result<Self, String> {
        let doc: DocumentMut = src.parse().map_err(|e: toml_edit::TomlError| e.message().to_string())?;
        let lock = Self { doc };
        let mut seen = std::collections::HashSet::new();
        match lock.doc.get("file") {
            None => {}
            Some(Item::ArrayOfTables(a)) => {
                for t in a.iter() {
                    let name = t.get("name").and_then(Item::as_str).ok_or("each [[file]] needs a name")?;
                    if !is_safe_relative(name) {
                        return Err(format!("{name:?} isn't a path inside the item folder"));
                    }
                    if !seen.insert(name) {
                        return Err(format!("{name} is listed twice"));
                    }
                    match t.get("hash") {
                        None => {}
                        Some(h) if h.as_str().is_some_and(is_hash) => {}
                        Some(_) => return Err(format!("{name}: hash must be {HASH_PREFIX}<64 hex digits>")),
                    }
                    if t.get("url").is_some_and(|u| u.as_str().is_none()) {
                        return Err(format!("{name}: url must be text"));
                    }
                }
            }
            Some(_) => return Err("file must be [[file]] tables".into()),
        }
        Ok(lock)
    }

    fn tables(&self) -> impl Iterator<Item = &Table> {
        self.doc.get("file").and_then(Item::as_array_of_tables).into_iter().flat_map(|a| a.iter())
    }

    pub fn entries(&self) -> Vec<LockEntry> {
        self.tables().filter_map(|t| Some(LockEntry { name: text(t, "name")?, hash: text(t, "hash"), url: text(t, "url") })).collect()
    }

    pub fn get(&self, name: &str) -> Option<LockEntry> {
        self.entries().into_iter().find(|e| e.name == name)
    }

    /// Rename entries: `f` gives a name's new name, or `None` to leave it. Only the names'
    /// text changes. How many changed.
    pub(crate) fn rename(&mut self, f: impl Fn(&str) -> Option<String>) -> usize {
        let mut n = 0;
        if let Some(a) = self.doc.get_mut("file").and_then(Item::as_array_of_tables_mut) {
            for t in a.iter_mut() {
                let Some(new) = text(t, "name").and_then(|old| f(&old)) else { continue };
                if let Some(Item::Value(v)) = t.get_mut("name") {
                    let decor = v.decor().clone();
                    *v = Value::from(new);
                    *v.decor_mut() = decor;
                    n += 1;
                }
            }
        }
        n
    }

    /// Add an entry, or update the hash and url of the one with its name.
    pub fn upsert(&mut self, e: &LockEntry) {
        // A value that stays is left as written; one that changes keeps its key's comments.
        let set = |t: &mut Table, k: &str, v: &Option<String>| match v {
            Some(v) => match t.get_mut(k) {
                Some(Item::Value(old)) if old.as_str() == Some(v.as_str()) => {}
                Some(Item::Value(old)) => {
                    let decor = old.decor().clone();
                    *old = Value::from(v.as_str());
                    *old.decor_mut() = decor;
                }
                _ => {
                    t.insert(k, toml_edit::value(v.as_str()));
                }
            },
            None => {
                t.remove(k);
            }
        };
        if !self.doc.contains_key("file") {
            self.doc.insert("file", Item::ArrayOfTables(ArrayOfTables::new()));
        }
        let Some(a) = self.doc.get_mut("file").and_then(Item::as_array_of_tables_mut) else { return };
        if let Some(t) = a.iter_mut().find(|t| text(t, "name").as_deref() == Some(e.name.as_str())) {
            set(t, "hash", &e.hash);
            set(t, "url", &e.url);
            return;
        }
        let mut t = Table::new();
        t.insert("name", toml_edit::value(e.name.as_str()));
        set(&mut t, "hash", &e.hash);
        set(&mut t, "url", &e.url);
        // Attachments, then assets, each by name; a blank line between tables.
        let order = |n: &str| (is_asset(n), n.to_string());
        let at = a.iter().position(|o| text(o, "name").is_some_and(|n| order(&n) > order(&e.name))).unwrap_or(a.len());
        let mut tables: Vec<Table> = a.iter().cloned().collect();
        tables.insert(at, t);
        let mut fresh = ArrayOfTables::new();
        for (i, mut t) in tables.into_iter().enumerate() {
            if i > 0 && t.decor().prefix().is_none_or(|p| p.as_str().is_none_or(str::is_empty)) {
                t.decor_mut().set_prefix("\n");
            }
            fresh.push(t);
        }
        *a = fresh;
    }

    pub fn remove(&mut self, name: &str) -> bool {
        let Some(a) = self.doc.get_mut("file").and_then(Item::as_array_of_tables_mut) else { return false };
        let before = a.len();
        a.retain(|t| text(t, "name").as_deref() != Some(name));
        a.len() != before
    }
}

impl std::fmt::Display for Lock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.doc)
    }
}

/// `blake3:<hex>` of a file's bytes, read in pieces (attachments can be large).
pub fn hash_file(path: &Path) -> std::io::Result<String> {
    let mut h = blake3::Hasher::new();
    h.update_reader(crate::fsio::open(path)?.0)?;
    Ok(hash_text(&h.finalize()))
}

pub fn hash_bytes(bytes: &[u8]) -> String {
    hash_text(&blake3::hash(bytes))
}

/// A content hash as `lock.toml` has it.
pub(crate) fn hash_text(h: &blake3::Hash) -> String {
    format!("{HASH_PREFIX}{}", h.to_hex())
}
