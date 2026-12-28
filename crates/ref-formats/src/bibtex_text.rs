//! The fields of an entry as a person reads and types them, who need not know how BibTeX writes them:
//! [`shown`] gives a field's text, without braces or commands, and [`typed`] what the entry has to have
//! once that text was changed. Whatever the person left is as it was written.

use crate::bibtex::{Entry, Part, Value, named_lines};
use crate::bibtex_edit::REFERRING;
use crate::bibtex_item::CASE_PROTECTED;
use crate::date::{MONTHS, MONTHS_SHORT};
use crate::text::{in_common, is_dash};
use crate::{latex, names};

/// How the text of a field is written.
enum Kind {
    /// Names, `and` between them.
    Names,
    Address,
    /// An identifier, a path or other entries' keys: as they are.
    Raw,
    /// One of BibTeX's own macros (`jun`), whose words are the style's.
    Month,
    /// Numbers with dashes between them.
    Pages,
    /// Text in lines that say something each ([`named_lines`]).
    Lines,
    /// Text. `capitals`: a style may make them small.
    Prose { capitals: bool },
}

impl Kind {
    fn of(field: &str) -> Kind {
        match field {
            "author" | "editor" | "editora" | "editorb" | "editorc" | "translator" | "bookauthor" | "director" | "collaborator" | "contributor" | "holder" | "commentator" | "annotator" | "introduction" | "foreword" | "afterword" | "shortauthor" | "shorteditor" => Kind::Names,
            "url" => Kind::Address,
            "doi" | "eprint" | "file" => Kind::Raw,
            f if REFERRING.contains(&f) => Kind::Raw,
            "month" => Kind::Month,
            "pages" => Kind::Pages,
            "note" => Kind::Lines,
            f => Kind::Prose { capitals: CASE_PROTECTED.contains(&f) },
        }
    }
}

/// The text of the field `name`, empty where `e` hasn't got it. The year is its date's where it has
/// no other.
pub fn shown(e: &Entry, name: &str) -> String {
    let name = name.to_ascii_lowercase();
    match e.get(&name) {
        Some(v) => value_shown(&name, v),
        None if name == "year" => e.year().unwrap_or_default(),
        None => String::new(),
    }
}

/// The text of a value of the field `name`, in lowercase.
pub fn value_shown(name: &str, v: &Value) -> String {
    let tex = v.latex();
    match Kind::of(name) {
        Kind::Names => names::shown(&tex),
        Kind::Address | Kind::Raw => latex::plain(&tex),
        Kind::Month => {
            let said = |p: &Part| match p {
                Part::Macro(m) => month(m).map_or_else(|| m.clone(), |i| MONTHS[i].to_string()),
                Part::Braced(t) | Part::Quoted(t) | Part::Number(t) => t.clone(),
            };
            latex::clean(&v.parts.iter().map(said).collect::<String>())
        }
        Kind::Lines => named_lines(&tex).iter().map(|l| latex::clean(l)).collect::<Vec<_>>().join("\n"),
        Kind::Pages | Kind::Prose { .. } => latex::clean(&tex),
    }
}

/// What `e` has to have once a person made `now` of the text [`shown`] gives for the field `name`:
/// the fields to set, or to take out where they have no value. None when nothing changes.
pub fn typed(e: &Entry, name: &str, now: &str) -> Vec<(String, Option<Value>)> {
    let name = name.to_ascii_lowercase();
    let now = now.trim();
    let was = shown(e, &name);
    if now == was {
        return Vec::new();
    }
    let change = |name: &str, v: Option<Value>| (name.to_string(), v);
    // The year may be the date's: `2017-06-12`.
    if name == "year" && let Some(date) = e.get("date").map(Value::latex) {
        let year = |s: &str| s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit());
        let turned = (year(&was) && year(now) && date.contains(&was)).then(|| Value::text(date.replacen(&was, now, 1)));
        let own = value(&name, e.get("year"), now);
        return match (e.get("year"), turned) {
            (None, Some(date)) => vec![change("date", Some(date))],
            (Some(_), Some(date)) => vec![change("year", own), change("date", Some(date))],
            (Some(_), None) if own.is_some() => vec![change("year", own)],
            (_, None) => vec![change("year", own), change("date", None)],
        };
    }
    vec![change(&name, value(&name, e.get(&name), now))]
}

/// The value of the field `name`, in lowercase, that a person who read `was` typed `now` for: none for no
/// text.
pub fn value(name: &str, was: Option<&Value>, now: &str) -> Option<Value> {
    let now = now.trim();
    if let Some(was) = was.filter(|v| value_shown(name, v) == now) {
        return Some(was.clone());
    }
    let was = was.map(Value::latex).unwrap_or_default();
    let text = match Kind::of(name) {
        _ if now.is_empty() => return None,
        Kind::Names => names::retyped(&was, now),
        Kind::Address => latex::escape_url(now),
        Kind::Raw => now.to_string(),
        Kind::Month => match month(now) {
            Some(i) => return Some(Value { parts: vec![Part::Macro(MONTHS_SHORT[i].to_string())] }),
            None => latex::escape(now),
        },
        Kind::Pages => {
            // Any dash, or several, is BibTeX's for a range.
            let parts: Vec<&str> = now.split(is_dash).map(str::trim).filter(|p| !p.is_empty()).collect();
            latex::escape(&parts.join("--"))
        }
        Kind::Lines => retyped_lines(&was, now),
        Kind::Prose { capitals } => latex::retyped(&was, now, capitals),
    };
    Some(Value::text(text)).filter(|v| !v.latex().is_empty())
}

/// The month someone means: `June`, `jun.`, `6`, `06`, `6月`.
fn month(text: &str) -> Option<usize> {
    let t = text.trim_end_matches(['.', '月']).to_lowercase();
    let named = || MONTHS.iter().position(|m| t.len() > 2 && m.to_lowercase().starts_with(&t) || t == "sept" && *m == "September");
    match t.parse::<usize>() {
        Ok(n) => (1..=12).contains(&n).then(|| n - 1),
        Err(_) => named(),
    }
}

/// Text in lines, each as it was where it wasn't changed.
fn retyped_lines(was: &str, now: &str) -> String {
    let old = named_lines(was);
    let new: Vec<&str> = now.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let read: Vec<String> = old.iter().map(|l| latex::clean(l)).collect();
    let left = in_common(&read.iter().map(String::as_str).collect::<Vec<_>>(), &new);
    let mut out: Vec<String> = Vec::with_capacity(new.len());
    let mut at = 0;
    for (i, line) in new.iter().enumerate() {
        // The old line that this one was, or is in the place of.
        let was = match left.iter().position(|to| *to == Some(i)) {
            Some(same) => {
                at = same;
                old.get(same)
            }
            None => old.get(at).filter(|_| left.get(at).is_some_and(Option::is_none)),
        };
        at += 1;
        out.push(latex::retyped(was.map_or("", String::as_str), line, false));
    }
    out.join("\n")
}
