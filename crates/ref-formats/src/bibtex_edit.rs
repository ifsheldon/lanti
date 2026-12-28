//! Changes to someone's `.bib` file: only the bytes that change are written, so comments,
//! `@string`s, the order of fields and the layout stay, and a file kept in a repository gets a
//! diff of the lines that changed. (Lanti's own `ref.bib` is written whole, in one form:
//! [`Entry::to_canonical`](crate::bibtex::Entry::to_canonical).)
//!
//! Every function takes the text and what [`parse_loose`](crate::bibtex::parse_loose) read from
//! it, and gives the new text. What would make the file read as something else is an [`EditError`].

use crate::bibtex::{Keys, Loose, Part, Placed, Value, balanced, is_entry_type, is_field_name, is_key};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

/// Why a change can't be made.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditError {
    /// There is no entry at that place, or it was read from another text.
    NoSuchEntry,
    /// The entry has no field of this name.
    NoSuchField(String),
    /// No field can be called this ([`is_field_name`]).
    InvalidFieldName(String),
    /// No entry can be of this type ([`is_entry_type`]).
    InvalidEntryType(String),
    /// No entry can have this key ([`is_key`]).
    InvalidKey(String),
    /// The value's braces don't pair: it would end the entry early.
    UnbalancedBraces,
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::NoSuchEntry => write!(f, "there's no such entry in the file"),
            EditError::NoSuchField(name) => write!(f, "the entry has no field {name}"),
            EditError::InvalidFieldName(name) => write!(f, "{name:?} isn't a field's name"),
            EditError::InvalidEntryType(kind) => write!(f, "{kind:?} isn't a BibTeX entry type"),
            EditError::InvalidKey(key) => write!(f, "{key:?} isn't a citation key"),
            EditError::UnbalancedBraces => write!(f, "the value's braces don't pair"),
        }
    }
}

impl std::error::Error for EditError {}

/// The fields whose values name other entries of the file, one key or several with commas.
pub(crate) const REFERRING: &[&str] = &["crossref", "xref", "xdata", "related", "entryset"];

/// `text` with each span replaced, last to first so that the places before stay right.
fn replace(text: &str, mut changes: Vec<((usize, usize), String)>) -> String {
    changes.sort_by_key(|((a, _), _)| *a);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for ((a, b), new) in changes {
        // Two changes never overlap; were they to, the second is left out rather than text lost.
        let Some(before) = text.get(at..a) else { continue };
        out.push_str(before);
        out.push_str(&new);
        at = b;
    }
    out.push_str(text.get(at..).unwrap_or_default());
    out
}

fn keys(file: &Loose) -> Keys<'_> {
    Keys::new(file.entries.iter().map(|p| p.entry.key.as_str()).enumerate())
}

/// Every place where a field names an entry: which entry the field is of, the field, and the name
/// with where it is in `text`.
fn named<'a>(text: &'a str, file: &'a Loose) -> impl Iterator<Item = (usize, &'a str, (usize, &'a str))> {
    let fields = file.entries.iter().enumerate().flat_map(|(i, p)| p.entry.fields.iter().zip(&p.fields).map(move |(f, span)| (i, f, span)));
    fields.filter(|(_, f, _)| REFERRING.contains(&f.name.as_str()) && matches!(f.value.parts.as_slice(), [Part::Braced(_) | Part::Quoted(_)])).flat_map(move |(i, f, span)| {
        // Between the delimiters.
        let mut at = span.value.0 + 1;
        text.get(at..span.value.1.saturating_sub(1)).unwrap_or_default().split(',').map(move |one| {
            let from = at + (one.len() - one.trim_start().len());
            at += one.len() + 1;
            (i, f.name.as_str(), (from, one.trim()))
        })
    })
}

/// The entries that would name none once those at `gone` are taken out: which, and in which field.
/// Where another has the key too, that one is named then.
pub fn left_dangling<'a>(text: &'a str, file: &'a Loose, gone: &[usize]) -> Vec<(usize, &'a str)> {
    let gone: HashSet<usize> = gone.iter().copied().collect();
    let all = keys(file);
    let staying = Keys::new(file.entries.iter().enumerate().filter(|(i, _)| !gone.contains(i)).map(|(i, p)| (i, p.entry.key.as_str())));
    named(text, file).filter(|(i, _, (_, k))| !gone.contains(i) && all.find(k).is_some() && staying.find(k).is_none()).map(|(i, field, _)| (i, field)).collect()
}

/// Give entries new keys, by their place in `file.entries`, and the fields that name them the new
/// ones too. A key two entries share is the first one's, as BibTeX has it: the fields follow that
/// one.
pub fn rekey(text: &str, file: &Loose, new: &[(usize, String)]) -> Result<String, EditError> {
    if let Some((_, k)) = new.iter().find(|(_, k)| !is_key(k)) {
        return Err(EditError::InvalidKey(k.clone()));
    }
    if new.iter().any(|(i, _)| *i >= file.entries.len()) {
        return Err(EditError::NoSuchEntry);
    }
    let new: HashMap<usize, &str> = new.iter().filter(|(i, k)| file.entries.get(*i).is_some_and(|p| p.entry.key != *k)).map(|(i, k)| (*i, k.as_str())).collect();
    let mut changes: Vec<((usize, usize), String)> = new.iter().filter_map(|(i, k)| Some((file.entries.get(*i)?.key, (*k).to_string()))).collect();
    changes.extend(renaming(text, file, &new));
    Ok(replace(text, changes))
}

/// Take the entries at `gone` out, whatever named one of them naming the one at `kept` instead.
pub fn merge(text: &str, file: &Loose, kept: usize, gone: &[usize]) -> Result<String, EditError> {
    let kept = file.entries.get(kept).map(|p| p.entry.key.as_str()).ok_or(EditError::NoSuchEntry)?;
    let text = replace(text, renaming(text, file, &gone.iter().map(|i| (*i, kept)).collect()));
    // The same entries, further on where a longer key was written.
    Ok(remove_entries(&text, &crate::bibtex::parse_loose(&text), gone))
}

/// The changes that make the fields naming an entry of `new` name it by its new key.
fn renaming(text: &str, file: &Loose, new: &HashMap<usize, &str>) -> Vec<((usize, usize), String)> {
    let keys = keys(file);
    let changed = named(text, file).filter_map(|(_, _, (at, k))| Some((at, k, *new.get(&keys.find(k)?)?)));
    changed.filter(|(_, was, k)| was != k).map(|(at, was, k)| ((at, at + was.len()), k.to_string())).collect()
}

/// A value as it is written: its text in braces, or in the quotes the old one had, the lines ending as
/// the file's do.
fn written(value: &Value, quoted: bool, end: &str) -> String {
    let one = |p: &Part| match p {
        Part::Braced(t) | Part::Quoted(t) => {
            let t = t.replace("\r\n", "\n").replace('\r', "\n").replace('\n', end);
            if quoted && !t.contains('"') { format!("\"{t}\"") } else { format!("{{{t}}}") }
        }
        Part::Number(t) | Part::Macro(t) => t.clone(),
    };
    value.parts.iter().map(one).collect::<Vec<_>>().join(" # ")
}

/// The line end the text uses.
fn line_end(text: &str) -> &'static str {
    match text.split_once('\n') {
        Some((l, _)) if l.ends_with('\r') => "\r\n",
        None if text.contains('\r') => "\r",
        _ => "\n",
    }
}

/// Set one field of an entry to LaTeX text, adding it after the others when it isn't there, laid
/// out as the last one is.
pub fn set_field(text: &str, entry: &Placed, name: &str, value: &str) -> Result<String, EditError> {
    set_value(text, entry, name, &Value::text(value))
}

/// The same to a value that may have a macro in it (`month = jun`).
pub fn set_value(text: &str, entry: &Placed, name: &str, value: &Value) -> Result<String, EditError> {
    if !is_field_name(name) {
        return Err(EditError::InvalidFieldName(name.to_string()));
    }
    let sound = |p: &Part| match p {
        Part::Braced(t) | Part::Quoted(t) => balanced(t),
        Part::Number(t) | Part::Macro(t) => is_field_name(t) || t.bytes().all(|b| b.is_ascii_digit()),
    };
    if !value.parts.iter().all(sound) {
        return Err(EditError::UnbalancedBraces);
    }
    // Every place there is comes from the entry.
    with_field(text, entry, name, value).ok_or(EditError::NoSuchEntry)
}

fn with_field(text: &str, entry: &Placed, name: &str, value: &Value) -> Option<String> {
    let end = line_end(text);
    if let Some(i) = entry.entry.fields.iter().position(|f| f.name.eq_ignore_ascii_case(name)) {
        let quoted = matches!(entry.entry.fields[i].value.parts.as_slice(), [Part::Quoted(_)]);
        return Some(replace(text, vec![(entry.fields[i].value, written(value, quoted, end))]));
    }
    let (at, indent, equals) = match entry.fields.last() {
        Some(last) => {
            let before = text.get(..last.field.0)?;
            let indent = before.rsplit(['\n', '\r']).next().filter(|l| l.trim().is_empty()).map(str::to_string);
            // `name     = ` lined up with the others, when they are.
            let label = text.get(last.field.0..last.value.0)?;
            let equals = match label.split_once('=') {
                Some((n, after)) if n.ends_with("  ") => format!("{name:<w$}={after}", w = n.chars().count()),
                Some((n, after)) => format!("{name}{}={after}", n.get(n.trim_end().len()..).unwrap_or_default()),
                None => format!("{name} = "),
            };
            (last.field.1, indent, equals)
        }
        None => (entry.key.1, Some("  ".to_string()), format!("{name} = ")),
    };
    let mut new = String::from(",");
    match indent {
        Some(i) => write!(new, "{end}{i}").ok()?,
        // The whole entry on one line.
        None => new.push(' '),
    }
    new.push_str(&equals);
    new.push_str(&written(value, false, end));
    // An entry of its key alone closes on a line of its own.
    if entry.fields.is_empty() && !text.get(at..entry.span.1)?.contains('\n') {
        new.push_str(end);
    }
    Some(replace(text, vec![((at, at), new)]))
}

/// Make an entry another kind of work (`article`, `book`).
pub fn set_kind(text: &str, entry: &Placed, kind: &str) -> Result<String, EditError> {
    if !is_entry_type(kind) {
        return Err(EditError::InvalidEntryType(kind.to_string()));
    }
    with_kind(text, entry, kind).ok_or(EditError::NoSuchEntry)
}

fn with_kind(text: &str, entry: &Placed, kind: &str) -> Option<String> {
    let from = entry.span.0 + 1;
    let was = text.get(from..entry.key.0)?.split(['{', '(']).next()?;
    let word = was.trim();
    let at = from + was.find(word)?;
    Some(replace(text, vec![((at, at + word.len()), kind.to_string())]))
}

/// Take a field out, its line with it.
pub fn remove_field(text: &str, entry: &Placed, name: &str) -> Result<String, EditError> {
    let i = entry.entry.fields.iter().position(|f| f.name.eq_ignore_ascii_case(name)).ok_or_else(|| EditError::NoSuchField(name.to_string()))?;
    let gone = entry.fields.get(i).and_then(|f| with_its_line(text, f.field)).ok_or(EditError::NoSuchEntry)?;
    Ok(replace(text, vec![(gone, String::new())]))
}

/// Take the fields whose names `which` picks out of every entry, their lines with them.
pub fn remove_fields(text: &str, file: &Loose, which: impl Fn(&str) -> bool) -> String {
    let mut gone = Vec::new();
    for p in &file.entries {
        let fields: Vec<(bool, (usize, usize))> = p.entry.fields.iter().zip(&p.fields).map(|(f, span)| (which(&f.name), span.field)).collect();
        // Those one after another go as one: each takes a comma, and the last two would take the same.
        for run in fields.chunk_by(|a, b| a.0 == b.0) {
            if let [(true, (a, _)), ..] = run
                && let Some((_, (_, b))) = run.last()
            {
                gone.extend(with_its_line(text, (*a, *b)).map(|at| (at, String::new())));
            }
        }
    }
    replace(text, gone)
}

/// A field, or several one after another, with the line they are on and the comma that goes with them.
fn with_its_line(text: &str, (a, b): (usize, usize)) -> Option<(usize, usize)> {
    // From the end of what stands before it, so that its line's start goes too.
    let before = text.get(..a)?.trim_end();
    let rest = text.get(b..)?;
    let spaces = rest.len() - rest.trim_start().len();
    // `, name = {…}`: the comma after it goes, the one before stays; the last field without a
    // comma after it takes the one before.
    Some(if rest.trim_start().starts_with(',') {
        (before.len(), b + spaces + 1)
    } else if let Some(before) = before.strip_suffix(',') {
        (before.trim_end().len(), b)
    } else {
        (a, b)
    })
}

/// Take entries out, by their place in `file.entries`, each with the blank lines after it. A place that
/// is no entry's changes nothing.
pub fn remove_entries(text: &str, file: &Loose, which: &[usize]) -> String {
    let which: HashSet<usize> = which.iter().copied().collect();
    let changes = file
        .entries
        .iter()
        .enumerate()
        .filter(|(i, _)| which.contains(i))
        .map(|(_, p)| {
            let (a, mut b) = p.span;
            // Only what is blank to its line's end, and only when it began its line.
            if text.get(..a).is_some_and(|t| t.is_empty() || t.ends_with('\n')) {
                while let Some((line, _)) = text.get(b..).and_then(|r| r.split_once('\n'))
                    && line.trim().is_empty()
                {
                    b += line.len() + 1;
                }
            }
            ((a, b), String::new())
        })
        .collect();
    replace(text, changes)
}
