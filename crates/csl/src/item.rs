//! An entry and a cite of it, read from CSL-JSON.

use serde_json::Value;

use crate::chars::parse_int;
use crate::dates::parse;
use crate::particles;
use crate::style::{Position, is_date, is_name};

/// A person's or an organisation's name.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Person {
    pub family: String,
    pub given: String,
    pub suffix: String,
    pub non_dropping: String,
    pub dropping: String,
    pub literal: String,
    /// `John Doe, III`: a comma stands before the suffix.
    pub comma_suffix: bool,
}

impl Person {
    pub fn read(v: &Value, particles: bool) -> Self {
        let s = |k: &str| v.get(k).map(text).unwrap_or_default();
        let set = |k: &str| v.get(k).is_some_and(truthy);
        let mut p = Self {
            family: s("family"),
            given: s("given"),
            suffix: s("suffix"),
            non_dropping: s("non-dropping-particle"),
            dropping: s("dropping-particle"),
            literal: s("literal"),
            comma_suffix: set("comma-suffix"),
        };
        let whole = v.get("parse-names").is_some_and(|v| !truthy(v));
        if whole {
            return p;
        }
        if !p.family.is_empty() && p.given.is_empty() && set("isInstitution") {
            p.literal = std::mem::take(&mut p.family);
        }
        if p.family.len() > 1 && p.family.starts_with('"') && p.family.ends_with('"') {
            p.family.pop();
            p.family.remove(0);
        } else if particles && p.non_dropping.is_empty() && !p.family.is_empty() && !p.given.is_empty() && !set("static-particles") {
            particles::parse(&mut p);
        }
        p
    }

    pub fn whole(&self) -> String {
        [&self.non_dropping, &self.family, &self.given, &self.dropping, &self.suffix, &self.literal].map(String::as_str).concat()
    }

    /// Whether it has a family name, and isn't an organisation.
    pub const fn is_person(&self) -> bool {
        !self.family.is_empty()
    }
}

/// A date, or the first and last of a range.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Date {
    pub from: [Option<i64>; 3],
    pub to: [Option<i64>; 3],
    /// In words, instead.
    pub literal: String,
    pub season: String,
    pub circa: bool,
}

impl Date {
    fn read(v: &Value) -> Self {
        let parts = v.get("date-parts").and_then(Value::as_array).filter(|p| !p.is_empty());
        let mut d = Self::default();
        if let Some(raw) = v.get("raw").filter(|_| parts.is_none()) {
            return parse(&text(raw));
        }
        let read = |p: &Value| {
            let mut out = [None; 3];
            for (o, v) in out.iter_mut().zip(p.as_array().into_iter().flatten()) {
                *o = parse_int(&text(v));
            }
            out
        };
        if let Some(parts) = parts {
            d.from = parts.first().map(read).unwrap_or_default();
            d.to = parts.get(1).map(read).unwrap_or_default();
        } else {
            for (i, k) in ["year", "month", "day"].into_iter().enumerate() {
                if let (Some(f), Some(t)) = (d.from.get_mut(i), d.to.get_mut(i)) {
                    *f = v.get(k).and_then(|v| parse_int(&text(v)));
                    *t = v.get(format!("{k}_end")).and_then(|v| parse_int(&text(v)));
                }
            }
        }
        d.literal = v.get("literal").map(text).unwrap_or_default();
        d.season = v.get("season").map(text).unwrap_or_default();
        d.circa = v.get("circa").is_some_and(truthy);
        d
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// An entry. Its fields are few, and are looked through one after another.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Item {
    /// Its place among the engine's entries.
    pub index: usize,
    pub id: String,
    pub kind: String,
    pub language: Option<String>,
    fields: Vec<(String, String)>,
    dates: Vec<(String, Date)>,
    names: Vec<(String, Vec<Person>)>,
    /// The title before its subtitle, what joins them, and the subtitle.
    pub split: Option<[String; 3]>,
}

fn find<'a, T>(list: &'a [(String, T)], k: &str) -> Option<&'a T> {
    list.iter().find(|(x, _)| x == k).map(|(_, v)| v)
}

fn set<T>(list: &mut Vec<(String, T)>, k: &str, v: T) {
    match list.iter_mut().find(|(x, _)| x == k) {
        Some((_, old)) => *old = v,
        None => list.push((k.to_owned(), v)),
    }
}

impl Item {
    /// Reads CSL-JSON; `particles`: `van` is still to be told from a family name.
    pub fn read(v: &Value, particles: bool) -> Self {
        let mut out = Self::default();
        let Some(o) = v.as_object() else { return out };
        for (k, v) in o {
            let bare = k.strip_prefix("alt-").unwrap_or(k);
            if k == "id" {
                out.id = text(v);
            } else if k == "type" {
                out.kind = text(v);
            } else if is_date(bare) {
                let d = Date::read(v);
                if v.is_object() {
                    out.dates.push((k.clone(), d));
                }
            } else if let Some(list) = v.as_array().filter(|_| is_name(bare)) {
                if !list.is_empty() {
                    out.names.push((k.clone(), list.iter().map(|p| Person::read(p, particles)).collect()));
                }
            } else {
                let t = text(v);
                if !t.is_empty() {
                    out.fields.push((k.clone(), t));
                }
            }
        }
        if let Some(l) = out.text("language").map(str::to_owned) {
            // `en<de`: in English, from German.
            let lang = match l.split_once(['<', '>']) {
                Some((a, b)) => if l.contains('<') && l.find('<') < l.find('>').or(Some(usize::MAX)) { a } else { b }.to_owned(),
                None => l,
            };
            set(&mut out.fields, "language", lang.clone());
            out.language = Some(lang).filter(|l| !l.is_empty());
        }
        if let Some(p) = out.text("page") {
            let end = p.char_indices().find(|(i, c)| matches!(c, '&' | '-' | '\u{2013}') || *c == ',' && p.get(i + 1..).is_some_and(|r| r.starts_with(' '))).map_or(p.len(), |(i, _)| i);
            let first = p.get(..end).unwrap_or_default().trim_end();
            let first = if first.ends_with('\\') { p } else { first }.to_owned();
            out.fields.push(("page-first".to_owned(), first));
        }
        out.note_fields();
        if out.text("title-short").is_none() && let Some(s) = out.text("shortTitle").map(str::to_owned) {
            out.set("title-short", s);
        }
        if out.text("container-title-short").is_none() && let Some(s) = out.text("journalAbbreviation").map(str::to_owned) {
            out.set("container-title-short", s);
        }
        out
    }

    /// Fields written in the note, as `original-date: 1990` (`parseNoteFieldHacks`).
    fn note_fields(&mut self) {
        let Some(note) = self.text("note").filter(|n| n.contains(':')).map(str::to_owned) else { return };
        let lines = note_lines(&note);
        let mut names: Vec<(String, Vec<Person>)> = Vec::new();
        let mut kept: Vec<&str> = Vec::new();
        let mut open = true;
        for (i, line) in lines.iter().enumerate() {
            let field = if open { note_field(line) } else { None };
            let Some((k, v)) = field else {
                open = open && (i == 0 || line.trim().is_empty());
                kept.push(line);
                continue;
            };
            let bare = k.strip_prefix("alt-").unwrap_or(k);
            if k == "type" {
                v.clone_into(&mut self.kind);
            } else if is_date(bare) {
                let mut d = parse(v);
                // Only what follows on the year without a gap, and a range whose ends are as exact.
                let len = d.from.iter().take_while(|p| p.is_some_and(|p| p != 0)).count();
                let end = d.to.iter().take(len).take_while(|p| p.is_some_and(|p| p != 0)).count();
                for p in d.from.iter_mut().skip(len) {
                    *p = None;
                }
                for p in d.to.iter_mut().skip(if end == len { len } else { 0 }) {
                    *p = None;
                }
                set(&mut self.dates, k, d);
            } else if self.has(k) {
                kept.push(line);
            } else if is_name(bare) {
                let parts: Vec<&str> = v.split("||").map(str::trim).collect();
                let p = match parts.as_slice() {
                    [one] => Person { literal: (*one).to_owned(), ..Person::default() },
                    [family, given] => {
                        let mut p = Person { family: (*family).to_owned(), given: (*given).to_owned(), ..Person::default() };
                        particles::parse(&mut p);
                        p
                    }
                    _ => continue,
                };
                match names.iter_mut().find(|(x, _)| x == k) {
                    Some((_, l)) => l.push(p),
                    None => names.push((k.to_owned(), vec![p])),
                }
            } else {
                self.fields.push((k.to_owned(), v.to_owned()));
            }
        }
        self.names.extend(names);
        let rest = kept.join("\n");
        set(&mut self.fields, "note", rest.trim().to_owned());
        self.fields.retain(|(_, v)| !v.is_empty());
    }

    pub fn text(&self, k: &str) -> Option<&str> {
        find(&self.fields, k).map(String::as_str)
    }

    pub fn set(&mut self, k: &str, v: String) {
        set(&mut self.fields, k, v);
    }

    pub fn date(&self, k: &str) -> Option<&Date> {
        find(&self.dates, k)
    }

    pub fn people(&self, k: &str) -> &[Person] {
        find(&self.names, k).map_or(&[], Vec::as_slice)
    }

    /// Every list of names, by what the people did.
    pub fn kinds_of_people(&self) -> impl Iterator<Item = (&str, &[Person])> {
        self.names.iter().map(|(k, p)| (k.as_str(), p.as_slice()))
    }

    /// Whether the entry has the field, whatever is in it.
    pub fn has(&self, k: &str) -> bool {
        self.text(k).is_some() || self.date(k).is_some() || !self.people(k).is_empty()
    }
}

/// The lines of a note, a field written as `{:key: value}` on a line of its own.
fn note_lines(note: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in note.split('\n') {
        let mut rest = line;
        while let Some((before, after)) = rest.split_once("{:")
            && let Some((field, tail)) = after.split_once('}')
            && note_field(field).is_some()
            && (before.trim().is_empty() || out.is_empty())
        {
            if !before.is_empty() || out.is_empty() {
                out.push(before.to_owned());
            }
            out.push(field.trim().to_owned());
            rest = tail;
        }
        out.push(rest.to_owned());
    }
    out
}

fn note_field(line: &str) -> Option<(&str, &str)> {
    let (k, v) = line.split_once(':')?;
    let small = k.bytes().all(|b| matches!(b, b'-' | b'_' | b'a'..=b'z'));
    let v = v.trim();
    (!k.is_empty() && (small || k.bytes().all(|b| b.is_ascii_uppercase())) && !v.is_empty() && !v.contains('}')).then_some((k, v))
}

/// An entry as a citation names it.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Cite {
    pub item: usize,
    pub position: Position,
    /// Its last note isn't far back.
    pub near: bool,
    /// The number of the note that cites it first.
    pub first_note: Option<usize>,
    pub locator: String,
    pub label: String,
    pub prefix: String,
    pub suffix: String,
    pub suppress_author: bool,
    pub author_only: bool,
    pub locator_date: Option<Date>,
}
