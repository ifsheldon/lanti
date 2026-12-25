//! Tagged-line formats (RIS's `TY  - JOUR`, Refer's `%A Name`, and MEDLINE's, RefWorks' and
//! Web of Science's kin): lines that each start with a tag, values that run on over the lines
//! after, and records that a start tag, an end tag or a blank line delimit. What differs between
//! them is a [`Grammar`]; this reads any of them into records of [`Field`]s, in order.
//!
//! The reading is RIS's (Zotero's `RISReader`, `RIS.js`, Copyright © 2006-2023 Simon Kornblith,
//! Aurimas Vinckevicus, Abe Jellinek; licensed under the GNU Affero General Public License,
//! version 3 or later): a line that doesn't start with a tag continues the value before it, or
//! is dropped when there is none; a start tag after other fields begins the next record even
//! without an end tag; an end tag with nothing before it is ignored.

use crate::item::Item;
use crate::pattern::re;
use regex::Regex;
use std::sync::OnceLock;

/// One tag and its value, as read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub tag: String,
    /// The value, its continuation lines joined on by the grammar's [`Grammar::join`].
    pub value: String,
    /// The lines it was read from, `\n` between them.
    pub raw: String,
}

/// What the join of a continuation line may look at.
#[derive(Clone, Copy, Debug)]
pub struct Context {
    /// The longest line read so far in the file, in characters (RIS guesses from it whether a
    /// line break was the author's or a wrap).
    pub max_line: usize,
    /// The length of the line before this one in the same value, in characters.
    pub last_line: usize,
}

/// A tagged-line format's rules.
#[derive(Clone, Copy, Debug)]
pub struct Grammar {
    /// The tag and the value of a line that starts a field; `None` for any other line.
    pub split: fn(&str) -> Option<(&str, &str)>,
    /// Tags that begin a record (RIS's `TY`): seen after other fields, they close the one before.
    pub start: &'static [&'static str],
    /// Tags that end a record and are not part of it (RIS's `ER`).
    pub end: &'static [&'static str],
    /// A blank line ends the record (Refer, MEDLINE); otherwise it is a continuation line.
    pub blank_ends: bool,
    /// White space at the start of every line is dropped before anything else (Refer).
    pub trim_start: bool,
    /// Add a continuation line to a field's value.
    pub join: fn(&mut Field, &str, Context),
    /// What a line is made into before it is read (RIS replaces U+2028 and U+2029 there).
    pub clean: fn(&str) -> std::borrow::Cow<'_, str>,
}

/// The line as it is.
pub fn unchanged(line: &str) -> std::borrow::Cow<'_, str> {
    std::borrow::Cow::Borrowed(line)
}

/// Join a continuation line with a line break.
pub fn join_newline(f: &mut Field, line: &str, _: Context) {
    f.value.push('\n');
    f.value.push_str(line);
}

/// Every record of `text` (lines split on `\n`), each its fields in order. End tags aren't kept;
/// start tags are.
pub fn read(text: &str, g: &Grammar) -> Vec<Vec<Field>> {
    let mut records: Vec<Vec<Field>> = Vec::new();
    let mut record: Vec<Field> = Vec::new();
    let mut field: Option<Field> = None;
    let mut ctx = Context { max_line: 0, last_line: 0 };
    // A field is done when the next one starts (or the record or the text ends): only then is
    // its tag acted on, as RIS's reader does.
    let finish = |field: Field, record: &mut Vec<Field>, records: &mut Vec<Vec<Field>>| {
        if g.end.contains(&field.tag.as_str()) {
            if !record.is_empty() {
                records.push(std::mem::take(record));
            }
            return;
        }
        if g.start.contains(&field.tag.as_str()) && !record.is_empty() {
            records.push(std::mem::take(record));
        }
        record.push(field);
    };
    for raw_line in text.split('\n') {
        let cleaned = (g.clean)(raw_line);
        let line = if g.trim_start { cleaned.trim_start() } else { &cleaned };
        if g.blank_ends && line.trim().is_empty() {
            if let Some(f) = field.take() {
                finish(f, &mut record, &mut records);
            }
            if !record.is_empty() {
                records.push(std::mem::take(&mut record));
            }
            continue;
        }
        let chars = line.chars().count();
        if let Some((tag, value)) = (g.split)(line) {
            if let Some(f) = field.take() {
                finish(f, &mut record, &mut records);
            }
            ctx.max_line = ctx.max_line.max(chars);
            field = Some(Field { tag: tag.to_string(), value: value.to_string(), raw: line.to_string() });
            ctx.last_line = chars;
        } else if let Some(f) = field.as_mut() {
            ctx.max_line = ctx.max_line.max(chars);
            (g.join)(f, line, ctx);
            f.raw.push('\n');
            f.raw.push_str(line);
            ctx.last_line = chars;
        }
        // Otherwise a line outside any field: dropped.
    }
    if let Some(f) = field.take() {
        finish(f, &mut record, &mut records);
    }
    if !record.is_empty() {
        records.push(record);
    }
    records
}

/// MEDLINE's and Ovid's tag line, `^[A-Z0-9]+\s*-`: the tag, and what follows the first `-`.
pub(crate) fn dashed(line: &str) -> Option<(&str, &str)> {
    let end = line.find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit()))?;
    let (tag, rest) = line.split_at_checked(end).filter(|(tag, _)| !tag.is_empty())?;
    Some((tag, rest.trim_start().strip_prefix('-')?))
}

/// Every record as an item, its type for `finish` to say: `process` for each field in turn, with
/// what is held back for the end in `H`.
pub(crate) fn items<H: Default>(text: &str, g: &Grammar, process: fn(&mut Item, &mut H, &Field), finish: fn(Item, H) -> Item) -> Vec<Result<Item, String>> {
    read(text, g)
        .into_iter()
        .map(|record| {
            let mut item = Item::new("");
            item.source = source(&record);
            let mut held = H::default();
            for f in &record {
                process(&mut item, &mut held, f);
            }
            Ok(finish(item, held))
        })
        .collect()
}

/// A record's fields as they are, for [`crate::audit`].
pub fn source(record: &[Field]) -> Vec<(String, String)> {
    record.iter().map(|f| (f.tag.clone(), f.value.clone())).collect()
}

/// What RIS's and RefWorks' translators hold back until every tag of a record is read.
#[derive(Default)]
pub(crate) struct Held {
    pub publication_title: Option<String>,
    num_pages: Option<String>,
    end_page: Option<String>,
}

impl Held {
    /// The last page: it joins the first, or is the page count beside a range that is whole.
    pub fn last_page(&mut self, item: &mut Item, value: String) {
        match item.get("pages") {
            Some(p) if !p.contains('-') => item.set("pages", Some(format!("{p}-{value}"))),
            Some(_) => self.num_pages = Some(value),
            // Kept for when the first page comes after it.
            None => self.end_page = Some(value),
        }
    }

    /// The values held back put in place.
    pub fn put(self, item: &mut Item) {
        for (field, value) in [("publicationTitle", self.publication_title), ("numPages", self.num_pages)] {
            if value.is_some() && !item.has(field) {
                item.set(field, value);
            }
        }
        if let Some(end) = self.end_page {
            match item.get("pages") {
                None => item.set("pages", Some(end)),
                Some(p) if !p.contains('-') => item.set("pages", Some(format!("{p}-{end}"))),
                Some(_) if !item.has("numPages") => item.set("numPages", Some(end)),
                Some(_) => {}
            }
        }
    }
}

/// The translators' last repairs. Nature and others give only the abbreviation; EndNote sometimes
/// only the short title; one keyword is perhaps several with commas.
pub(crate) fn repair(item: &mut Item) {
    for (field, short) in [("publicationTitle", "journalAbbreviation"), ("title", "shortTitle")] {
        if !item.has(field)
            && let Some(s) = item.get(short).map(str::to_string)
        {
            item.set(field, Some(s));
        }
    }
    if let [one] = item.tags.as_slice() {
        static COMMA: OnceLock<Regex> = OnceLock::new();
        item.tags = split_tags(re(&COMMA, r"\s*(?:,\s*)+"), one);
    }
}

/// A value cut into keywords at every `by`, without an empty one at either end.
pub(crate) fn split_tags(by: &Regex, value: &str) -> Vec<String> {
    let mut tags: Vec<String> = by.split(value).map(str::to_string).collect();
    if tags.first().is_some_and(String::is_empty) {
        tags.remove(0);
    }
    if tags.last().is_some_and(String::is_empty) {
        tags.pop();
    }
    tags
}
