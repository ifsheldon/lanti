//! Changes to someone's `.bib` file: only the bytes that change are written, so comments,
//! `@string`s, the order of fields and the layout stay, and a file kept in a repository gets a
//! diff of the lines that changed. (Lanti's own `ref.bib` is written whole, in one form:
//! [`Entry::to_canonical`](crate::bibtex::Entry::to_canonical).)
//!
//! Every function takes the text and what [`parse_loose`](crate::bibtex::parse_loose) read from
//! it, and gives the new text.

use crate::bibtex::{Keys, Loose, Part, Placed};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

/// The fields whose values name other entries of the file, one key or several with commas.
const REFERRING: &[&str] = &["crossref", "xref", "xdata", "related", "entryset"];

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
pub fn rekey(text: &str, file: &Loose, new: &[(usize, String)]) -> String {
    let new: HashMap<usize, &str> = new.iter().filter(|(i, k)| file.entries.get(*i).is_some_and(|p| p.entry.key != *k)).map(|(i, k)| (*i, k.as_str())).collect();
    let mut changes: Vec<((usize, usize), String)> = new.iter().filter_map(|(i, k)| Some((file.entries.get(*i)?.key, (*k).to_string()))).collect();
    changes.extend(renaming(text, file, &new));
    replace(text, changes)
}

/// Take the entries at `gone` out, whatever named one of them naming the one at `kept` instead.
pub fn merge(text: &str, file: &Loose, kept: usize, gone: &[usize]) -> String {
    let Some(kept) = file.entries.get(kept).map(|p| p.entry.key.as_str()) else { return text.to_string() };
    let text = replace(text, renaming(text, file, &gone.iter().map(|i| (*i, kept)).collect()));
    // The same entries, further on where a longer key was written.
    remove_entries(&text, &crate::bibtex::parse_loose(&text), gone)
}

/// The changes that make the fields naming an entry of `new` name it by its new key.
fn renaming(text: &str, file: &Loose, new: &HashMap<usize, &str>) -> Vec<((usize, usize), String)> {
    let keys = keys(file);
    let changed = named(text, file).filter_map(|(_, _, (at, k))| Some((at, k, *new.get(&keys.find(k)?)?)));
    changed.filter(|(_, was, k)| was != k).map(|(at, was, k)| ((at, at + was.len()), k.to_string())).collect()
}

/// A value as it is written: in braces, or in the quotes the old one had, its lines ending as the
/// text's do. `None` when its braces don't pair: it would end the entry early.
fn written(value: &str, quoted: bool, end: &str) -> Option<String> {
    let mut depth = 0usize;
    for b in value.bytes() {
        match b {
            b'{' => depth += 1,
            b'}' => depth = depth.checked_sub(1)?,
            _ => {}
        }
    }
    let value = value.replace("\r\n", "\n").replace('\r', "\n").replace('\n', end);
    (depth == 0).then(|| if quoted && !value.contains('"') { format!("\"{value}\"") } else { format!("{{{value}}}") })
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
/// out as the last one is. `None` when the value's braces don't pair.
pub fn set_field(text: &str, entry: &Placed, name: &str, value: &str) -> Option<String> {
    let end = line_end(text);
    if let Some(i) = entry.entry.fields.iter().position(|f| f.name.eq_ignore_ascii_case(name)) {
        let quoted = matches!(entry.entry.fields[i].value.parts.as_slice(), [Part::Quoted(_)]);
        return Some(replace(text, vec![(entry.fields[i].value, written(value, quoted, end)?)]));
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
    new.push_str(&written(value, false, end)?);
    // An entry of its key alone closes on a line of its own.
    if entry.fields.is_empty() && !text.get(at..entry.span.1)?.contains('\n') {
        new.push_str(end);
    }
    Some(replace(text, vec![((at, at), new)]))
}

/// Make an entry another kind of work (`article`, `book`). `None` when it isn't found.
pub fn set_kind(text: &str, entry: &Placed, kind: &str) -> Option<String> {
    let from = entry.span.0 + 1;
    let was = text.get(from..entry.key.0)?.split(['{', '(']).next()?;
    let word = was.trim();
    let at = from + was.find(word)?;
    Some(replace(text, vec![((at, at + word.len()), kind.to_string())]))
}

/// Take a field out, its line with it.
pub fn remove_field(text: &str, entry: &Placed, name: &str) -> Option<String> {
    let i = entry.entry.fields.iter().position(|f| f.name.eq_ignore_ascii_case(name))?;
    let (a, b) = entry.fields[i].field;
    // From the end of what stands before it, so that its line's start goes too.
    let before = text.get(..a)?;
    let from = before.trim_end().len();
    // `, name = {…}`: the comma after it goes, the one before stays; the last field without a
    // comma after it takes the one before.
    let rest = text.get(b..)?;
    let spaces = rest.len() - rest.trim_start().len();
    let after = rest.trim_start().starts_with(',');
    let change = if after {
        (from, b + spaces + 1)
    } else if before.trim_end().ends_with(',') {
        (from - 1, b)
    } else {
        (a, b)
    };
    Some(replace(text, vec![(change, String::new())]))
}

/// Take entries out, by their place in `file.entries`, each with the blank lines after it.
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
