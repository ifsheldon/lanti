//! How a project is cited (spec 17.1): its marker file names a citation style, and whoever has the
//! project cites in that one.
//!
//! ```toml
//! style = "apa"      # a style's id, or the path of a `.csl` file in the project
//! locale = "en-GB"   # the language, for a style that has none of its own
//! ```
//! Which styles there are isn't known here. The caller has the name; and where the others who have
//! the project lack that style, its text, which becomes a file beside the marker.

use crate::marker::{Marker, Wrong};
use crate::project::Project;
use crate::{Result, Run, fsio};
use std::mem::DropGuard;
use std::path::{Path, PathBuf};
use toml_edit::{DocumentMut, Item, RawString, Value};

/// What the marker file says of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cited {
    pub style: Option<String>,
    pub locale: Option<String>,
}

/// A style's file, and what is in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleFile {
    pub path: PathBuf,
    text: String,
}

/// What was changed: enough to take it back ([`undo`]).
#[derive(Clone, Debug)]
pub struct Change {
    pub before: Cited,
    pub now: Cited,
    /// The style's file, when it was put into the project for this.
    pub file: Option<StyleFile>,
    /// The marker file, as it was and as it was left.
    was: String,
    left: String,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.before == self.now && self.file.is_none()
    }
}

/// `to` from now on. `text`: the style's, where not everyone who has the project has it; it goes into
/// the file `to.style` names, beside the marker, or into another of that name with a number.
/// `InvalidProject` when the marker file has to be put right by hand first.
pub fn set(project: &Project, mut to: Cited, text: Option<&str>, run: Run) -> Result<Change> {
    let marker = Marker::hold(project, run)?;
    let mut file = None;
    if let (Some(name), Some(text)) = (&mut to.style, text) {
        let (there, new) = place(&project.root, name, text);
        file = new.then(|| StyleFile { path: project.root.join(&there), text: text.to_owned() });
        *name = there;
    }
    let before = marker.config.cited.clone();
    if to == before && file.is_none() {
        return Ok(Change { now: before.clone(), before, file, was: String::new(), left: String::new() });
    }
    let mut doc = edit(&marker)?;
    write(&mut doc, &to);
    let left = marker.text_of(&doc);
    // The file first, for the marker names none that isn't there; and gone again when that isn't written.
    let made = file.as_ref().filter(|_| run.is_real());
    if let Some(f) = made {
        fsio::write_new(&f.path, f.text.as_bytes())?;
    }
    let made = DropGuard::new(made, |f| f.into_iter().for_each(take_away));
    marker.save(&left)?;
    DropGuard::dismiss(made);
    Ok(Change { before, now: to, file, was: marker.text, left })
}

/// `done` taken back, unless something else was said since; what the marker file says now.
pub fn undo(project: &Project, done: &Change) -> Result<Cited> {
    let marker = Marker::hold(project, Run::Real)?;
    if marker.config.cited != done.now {
        return Ok(marker.config.cited);
    }
    if marker.text == done.left {
        // To the letter.
        marker.save(&done.was)?;
    } else {
        let mut doc = edit(&marker)?;
        write(&mut doc, &done.before);
        marker.save(&marker.text_of(&doc))?;
    }
    done.file.iter().for_each(take_away);
    Ok(done.before.clone())
}

fn edit(marker: &Marker) -> Result<DocumentMut> {
    marker.edit(|w| matches!(w, Wrong::Text(_)), "choose its style")
}

/// The name of the file beside the marker that has `text`, or is to: `name`, unless that is something
/// else. And whether it is new.
fn place(root: &Path, name: &str, text: &str) -> (String, bool) {
    let stem = name.strip_suffix(".csl").unwrap_or(name);
    let mut names = std::iter::once(name.to_owned()).chain((2_u32..).map(|n| format!("{stem}-{n}.csl")));
    let found = names.find_map(|n| {
        let path = root.join(&n);
        match path.symlink_metadata() {
            Err(_) => Some((n, true)),
            // Not a link: a project's style is in its own folder.
            Ok(m) => (m.is_file() && fsio::read_opt(&path).is_ok_and(|t| t.as_deref() == Some(text))).then_some((n, false)),
        }
    });
    found.unwrap_or_else(|| (name.to_owned(), true))
}

/// The file put there is gone, unless somebody changed it. Left behind it is one that nothing names:
/// no reason to call undone what was done, or the other way round.
fn take_away(f: &StyleFile) {
    if fsio::read_opt(&f.path).is_ok_and(|t| t.as_ref() == Some(&f.text)) {
        std::fs::remove_file(&f.path).unwrap_or_default();
    }
}

fn write(doc: &mut DocumentMut, to: &Cited) {
    for (key, value) in [("style", &to.style), ("locale", &to.locale)] {
        match value {
            Some(v) => put(doc, key, v),
            None => take(doc, key),
        }
    }
}

fn put(doc: &mut DocumentMut, key: &str, text: &str) {
    if let Some(v) = doc.get_mut(key).and_then(Item::as_value_mut) {
        let decor = v.decor().clone();
        *v = Value::from(text);
        *v.decor_mut() = decor;
        return;
    }
    doc.insert(key, toml_edit::value(text));
    // Which stays last ([`crate::marker`]).
    if let Some((k, v)) = doc.remove_entry("related") {
        doc.insert_formatted(&k, v);
    }
}

/// `key` gone, but for the comments above it: they go to what comes next. They may be about the whole file.
fn take(doc: &mut DocumentMut, key: &str) {
    let next = doc.iter().map(|(k, _)| k.to_owned()).skip_while(|k| k != key).nth(1);
    let Some((k, _)) = doc.remove_entry(key) else { return };
    let Some(above) = k.leaf_decor().prefix().and_then(RawString::as_str).filter(|p| p.contains('#')) else { return };
    let with = |before: Option<&RawString>| format!("{above}{}", before.and_then(RawString::as_str).unwrap_or_default());
    match next.as_deref().filter(|n| doc.get(n).is_some_and(Item::is_value)).and_then(|n| doc.key_mut(n)) {
        Some(mut k) => {
            let words = with(k.leaf_decor().prefix());
            k.leaf_decor_mut().set_prefix(words);
        }
        None => {
            let words = with(Some(doc.trailing()));
            doc.set_trailing(words);
        }
    }
}
