//! Small edits of one item, as the app makes them in its details pane: a tag added or taken
//! off, a bibliographic field set. Each takes the item's lock ([`guard::item`]), reads the file it
//! changes from disk at that moment (an agent or a `git checkout` may have changed it since the
//! scan) and writes it back atomically, in the canonical form (spec 4.4, 4.5); an edit that changes
//! nothing writes nothing.

use crate::bibtex::{Entry, VENUES, Value, is_entry_type, is_field_name, parse_loose};
use crate::item::{BIB_FILE, read_bib, read_metadata, write_bib, write_metadata};
use crate::metadata::Metadata;
use crate::tags::Change;
use crate::{Error, ErrorKind, Result, bibtex_text, fsio, guard, key, kind, latex};
use ref_formats::bibtex_edit;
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
    retag(dir, &Change::add(tag)?).map(drop)
}

/// Take `tag` off the item in `dir`; nothing to do when it hasn't it.
pub fn remove_tag(dir: &Path, tag: &str) -> Result<()> {
    retag(dir, &Change::remove(tag)).map(drop)
}

/// Change the tags of the item in `dir`. What was done to it: nothing, when it was so already.
pub(crate) fn retag(dir: &Path, change: &Change) -> Result<Change> {
    let mut done = Change::default();
    metadata(dir, |m| {
        let (new, tags) = change.on(&m.tags());
        done = new;
        if done.is_empty() {
            return false;
        }
        m.set_tags(&tags);
        true
    })?;
    Ok(done)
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
    if !is_entry_type(kind) {
        return Err(Error::new(ErrorKind::InvalidArgument, format!("{kind:?} isn't a BibTeX entry type")));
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

/// The fields that name another entry by its key.
const NAMING: [&str; 2] = ["crossref", "xref"];

/// Whether `e` names the entry `key` as the one it is in.
pub(crate) fn names(e: &Entry, key: &str) -> bool {
    NAMING.iter().any(|f| e.clean(f).is_some_and(|k| key::same(&k, key)))
}

/// The item in `dir` names the entry `new` where it named `old`. It isn't the item that was asked about,
/// so its `ref.bib` keeps every other byte, whoever wrote it.
pub(crate) fn name_anew(dir: &Path, old: &str, new: &str) -> Result<()> {
    let _lock = guard::item(dir)?;
    let was = read_bib(dir)?.0;
    let mut text = was.clone();
    for field in NAMING {
        // Read anew for each: what the one before changed moved the places after it.
        let file = parse_loose(&text);
        if let Some(e) = file.entries.first().filter(|e| e.entry.clean(field).is_some_and(|k| key::same(&k, old))) {
            text = bibtex_edit::set_field(&text, e, field, new).map_err(|e| Error::new(ErrorKind::Unparseable, e.to_string()).at(dir.join(BIB_FILE)))?;
        }
    }
    if text == was { Ok(()) } else { fsio::write_atomic(&dir.join(BIB_FILE), text.as_bytes()) }
}

/// A field as the canonical `ref.bib` writes it (accents as characters; braces, math and `\&` as
/// written, since LaTeX needs them), empty when absent. For a program: a person reads and types it as
/// [`bibtex_text::shown`] has it.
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

/// `text` (LaTeX) as the field `field` can have it: trimmed, `None` when nothing is left. An error
/// when an entry can't have such a field or the file wouldn't read again.
pub(crate) fn checked_field(field: &str, text: &str) -> Result<Option<String>> {
    if !is_field_name(field) {
        return Err(Error::new(ErrorKind::InvalidArgument, format!("{field:?} isn't a BibTeX field name")));
    }
    let mut text = text.to_string();
    without_controls(&mut text);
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
        return Err(Error::new(ErrorKind::UnbalancedBraces, "the braces { } don't balance"));
    }
    Ok(Some(text.trim().to_string()).filter(|t| !t.is_empty()))
}

/// What `e` has to have once a person made `text` of a field's ([`bibtex_text::shown`]): the fields to
/// set, or to take out where they have no value. An error when an entry can't have such a field, or
/// text that is kept as it is typed, an identifier's, would end it early.
pub fn typed(e: &Entry, field: &str, text: &str) -> Result<Vec<(String, Option<Value>)>> {
    // Its name, before its text is looked at.
    checked_field(field, "")?;
    let mut text = text.to_string();
    without_controls(&mut text);
    let changes = bibtex_text::typed(e, field, &text);
    for (name, value) in &changes {
        checked_field(name, &value.as_ref().map(Value::latex).unwrap_or_default())?;
    }
    Ok(changes)
}

/// Set `field` of the item in `dir` to what a person made of its text, or take it out when that is
/// blank ([`typed`]). The entry is written in the canonical form.
pub fn set_field(dir: &Path, field: &str, text: &str) -> Result<()> {
    entry(dir, |e| {
        let changes = typed(e, field, text)?;
        let any = !changes.is_empty();
        for (name, value) in changes {
            match value {
                Some(v) => e.put(&name, v),
                None => drop(e.remove(&name)),
            }
        }
        Ok(any)
    })
}
