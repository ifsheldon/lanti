//! Small edits of one item, as the app makes them in its details pane: a tag added or taken
//! off, a bibliographic field set. Each takes the item's lock ([`guard::item`]), reads the file it
//! changes from disk at that moment (an agent or a `git checkout` may have changed it since the
//! scan) and writes it back atomically, in the canonical form (spec 4.4, 4.5); an edit that changes
//! nothing writes nothing.

use crate::bibtex::{Entry, VENUES};
use crate::item::{read_bib, read_metadata, write_bib, write_metadata};
use crate::metadata::Metadata;
use crate::{Error, Result, guard, kind, latex};
use std::path::Path;

/// Change `metadata.toml` with `f`, which says whether there is something to write.
fn metadata(dir: &Path, f: impl FnOnce(&mut Metadata) -> bool) -> Result<()> {
    let _lock = guard::item(dir)?;
    let mut m = read_metadata(dir)?;
    if f(&mut m) { write_metadata(dir, &m) } else { Ok(()) }
}

/// Change `ref.bib`'s entry with `f`, which says whether there is something to write.
fn entry(dir: &Path, f: impl FnOnce(&mut Entry) -> Result<bool>) -> Result<()> {
    let _lock = guard::item(dir)?;
    let mut e = read_bib(dir)?.1;
    if f(&mut e)? { write_bib(dir, &e) } else { Ok(()) }
}

/// Add `tag` to the item in `dir` (trimmed; the file keeps its tags sorted and without
/// repeats). An empty tag is an error.
pub fn add_tag(dir: &Path, tag: &str) -> Result<()> {
    let tag = tag.trim();
    if tag.is_empty() {
        return Err(Error::new("invalid_argument", "a tag can't be empty"));
    }
    metadata(dir, |m| {
        let mut tags = m.tags();
        if tags.iter().any(|t| t == tag) {
            return false;
        }
        tags.push(tag.to_string());
        m.set_tags(&tags);
        true
    })
}

/// Take `tag` off the item in `dir`; nothing to do when it hasn't it.
pub fn remove_tag(dir: &Path, tag: &str) -> Result<()> {
    metadata(dir, |m| {
        let tags = m.tags();
        let kept: Vec<String> = tags.iter().filter(|t| *t != tag).cloned().collect();
        if kept.len() == tags.len() {
            return false;
        }
        m.set_tags(&kept);
        true
    })
}

/// Mark the item in `dir` as having a key made before its data was known (completion, when the
/// data names it otherwise), or take the mark away (the offer dismissed): `metadata.toml`'s
/// `provisional-key`.
pub fn set_provisional_key(dir: &Path, on: bool) -> Result<()> {
    metadata(dir, |m| {
        let changes = m.provisional_key() != on;
        m.set_provisional_key(on);
        changes
    })
}

/// The field the venue is kept in for this entry: the one [`Entry::venue`] reads it from, else
/// its kind's ([`kind::venue`]).
pub fn venue_field(e: &Entry) -> &'static str {
    VENUES.into_iter().find(|f| e.clean(f).is_some()).unwrap_or_else(|| kind::venue(&e.kind))
}

/// Make the item in `dir` a work of another kind (`article`, `book`…). Its fields stay, but for
/// the venue where the new kind keeps the same thing under another name: a paper's journal and
/// its proceedings, a book's publisher and a thesis's school.
pub fn set_kind(dir: &Path, kind: &str) -> Result<()> {
    if !kind::is_valid(kind) {
        return Err(Error::new("invalid_argument", format!("{kind:?} isn't a BibTeX entry type")));
    }
    entry(dir, |e| {
        if e.kind == kind {
            return Ok(false);
        }
        let (from, to) = (kind::venue(&e.kind), kind::venue(kind));
        let alike = [&["journal", "booktitle"][..], &["publisher", "school", "institution"]].iter().any(|g| g.contains(&from) && g.contains(&to));
        if alike && e.get(to).is_none() && let Some(f) = e.fields.iter_mut().find(|f| f.name == from) {
            f.name = to.to_string();
        }
        e.kind = kind.to_string();
        Ok(true)
    })
}

/// A field's text to edit: as the canonical `ref.bib` writes it (accents as characters; braces,
/// math and `\&` as written, since LaTeX needs them), empty when absent.
pub fn field_source(e: &Entry, field: &str) -> String {
    e.get(field).map_or_default(|v| latex::unescape(&v.latex()))
}

/// Text without what a page, a file or a paste may carry unseen: control characters (tabs and line
/// ends stay), which a terminal would obey, the byte-order mark, which hides at the start of a word
/// from every search, and the overrides that write what follows backwards. No reference has a use
/// for one; right-to-left titles need none of them.
pub(crate) fn without_controls(s: &mut String) {
    s.retain(|c| !(c.is_control() && !matches!(c, '\n' | '\r' | '\t') || matches!(c, '\u{feff}' | '\u{202d}' | '\u{202e}')));
}

/// Set `field` of the item in `dir` to `text` (its LaTeX, as `field_source` gives it), or take
/// it out when `text` is blank. The entry is written in the canonical form.
pub fn set_field(dir: &Path, field: &str, text: &str) -> Result<()> {
    let mut text = text.to_string();
    without_controls(&mut text);
    let field = field.to_ascii_lowercase();
    if !kind::is_field_name(&field) {
        return Err(Error::new("invalid_argument", format!("{field:?} isn't a BibTeX field name")));
    }
    let text = text.trim();
    entry(dir, |e| {
        if text.is_empty() {
            return Ok(e.remove(&field).is_some());
        }
        if e.get(&field).is_some() && field_source(e, &field) == text {
            return Ok(false);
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
        Ok(true)
    })
}
