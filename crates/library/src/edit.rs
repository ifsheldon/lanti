//! Small edits of one item, as the app makes them in its details pane: a tag added or taken
//! off, a bibliographic field set. Each reads the file it changes from disk at that moment (an
//! agent or a `git checkout` may have changed it since the scan) and writes it back atomically,
//! in the canonical form (spec 4.4, 4.5); an edit that changes nothing writes nothing.

use crate::bibtex::Entry;
use crate::item::{BIB_FILE, METADATA_FILE, write_bib, write_metadata};
use crate::latex;
use crate::metadata::Metadata;
use crate::{Error, Result};
use crate::fsio::read_opt;
use std::path::Path;

fn read_metadata(dir: &Path) -> Result<Metadata> {
    let path = dir.join(METADATA_FILE);
    match read_opt(&path)? {
        Some(s) => Metadata::parse(&s).map_err(|e| Error::new("unparseable", e).at(&path)),
        None => Ok(Metadata::new()),
    }
}

fn read_entry(dir: &Path) -> Result<Entry> {
    let path = dir.join(BIB_FILE);
    let s = read_opt(&path)?.ok_or_else(|| Error::new("unparseable", "missing").at(&path))?;
    Entry::parse_one(&s).map_err(|e| Error::new("unparseable", e.to_string()).at(&path))
}

/// Add `tag` to the item in `dir` (trimmed; the file keeps its tags sorted and without
/// repeats). An empty tag is an error.
pub fn add_tag(dir: &Path, tag: &str) -> Result<()> {
    let tag = tag.trim();
    if tag.is_empty() {
        return Err(Error::new("invalid_argument", "a tag can't be empty"));
    }
    let mut m = read_metadata(dir)?;
    let mut tags = m.tags();
    if tags.iter().any(|t| t == tag) {
        return Ok(());
    }
    tags.push(tag.to_string());
    m.set_tags(&tags);
    write_metadata(dir, &m)
}

/// Take `tag` off the item in `dir`; nothing to do when it hasn't it.
pub fn remove_tag(dir: &Path, tag: &str) -> Result<()> {
    let mut m = read_metadata(dir)?;
    let tags = m.tags();
    if !tags.iter().any(|t| t == tag) {
        return Ok(());
    }
    let kept: Vec<String> = tags.into_iter().filter(|t| t != tag).collect();
    m.set_tags(&kept);
    write_metadata(dir, &m)
}

/// Mark the item in `dir` as having a key made before its data was known (completion, when the
/// data names it otherwise), or take the mark away (the offer dismissed): `metadata.toml`'s
/// `provisional-key`.
pub fn set_provisional_key(dir: &Path, on: bool) -> Result<()> {
    let mut m = read_metadata(dir)?;
    if m.provisional_key() == on {
        return Ok(());
    }
    m.set_provisional_key(on);
    write_metadata(dir, &m)
}

/// The field the venue is kept in for this entry: the one it has (`journal`, then `booktitle`),
/// else by its type (`booktitle` for papers in proceedings and chapters, `journal` otherwise).
pub fn venue_field(e: &Entry) -> &'static str {
    if e.get("journal").is_some() {
        "journal"
    } else if e.get("booktitle").is_some() || matches!(e.kind.as_str(), "inproceedings" | "conference" | "incollection" | "inbook") {
        "booktitle"
    } else {
        "journal"
    }
}

/// A field's text to edit: as the canonical `ref.bib` writes it (accents as characters; braces,
/// math and `\&` as written, since LaTeX needs them), empty when absent.
pub fn field_source(e: &Entry, field: &str) -> String {
    e.get(field).map(|v| latex::unescape(&v.latex())).unwrap_or_default()
}

/// Set `field` of the item in `dir` to `text` (its LaTeX, as `field_source` gives it), or take
/// it out when `text` is blank. The entry is written in the canonical form.
pub fn set_field(dir: &Path, field: &str, text: &str) -> Result<()> {
    let field = field.to_ascii_lowercase();
    if field.is_empty() || !field.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return Err(Error::new("invalid_argument", format!("{field:?} isn't a BibTeX field name")));
    }
    let text = text.trim();
    let mut e = read_entry(dir)?;
    if text.is_empty() {
        if e.remove(&field).is_none() {
            return Ok(());
        }
    } else {
        if e.get(&field).is_some() && field_source(&e, &field) == text {
            return Ok(());
        }
        // Braces must balance, or the file wouldn't parse again.
        let mut depth = 0i32;
        for c in text.chars() {
            depth += match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            };
            if depth < 0 {
                break;
            }
        }
        if depth != 0 {
            return Err(Error::new("invalid_argument", "the braces { } don't balance"));
        }
        e.set(&field, text);
    }
    write_bib(dir, &e)
}
