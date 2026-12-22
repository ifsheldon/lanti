//! CSL JSON to items: what doi.org answers for a DOI of an agency that has neither UNIXREF nor
//! DataCite JSON (JaLC, KISTI and others), and CSL JSON files (citeproc's, Zotero's and
//! Mendeley's export, pandoc's bibliographies).
//!
//! A port of Zotero's "CSL JSON" import translator (`CSL JSON.js`), Copyright © 2022
//! Simon Kornblith and Sebastian Karcher, and of `Zotero.Utilities.Item.itemFromCSLJSON` (`utilities_item.js`),
//! Copyright © 2021 Corporation for Digital Scholarship. Licensed under the GNU Affero General
//! Public License, version 3 or later.

use super::item::{Creator, Item, creator_valid_for, field_valid, item_type, primary_creator, str_to_date, unescape_html};
use super::schema::{CSL_DATES, CSL_NAMES, CSL_TEXT, CSL_TYPES};
use serde_json::Value;
use std::fmt::Write as _;

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The item type for a CSL type, with the translator's special cases that keep data a plain
/// mapping would lose.
fn zotero_type(c: &Value) -> &'static str {
    let has = |k: &str| c.get(k).is_some_and(|v| !v.is_null() && v != &Value::Bool(false) && v.as_str() != Some(""));
    let t = c.get("type").and_then(Value::as_str).unwrap_or("article");
    match t {
        "bill" if has("publisher") || has("number-of-volumes") => "hearing",
        "broadcast" if ["archive", "archive_location", "container-title", "event-place", "publisher", "publisher-place", "source"].iter().any(|k| has(k)) => {
            if has("author") && has("director") {
                "radioBroadcast"
            } else {
                "tvBroadcast"
            }
        }
        "book" if has("version") => "computerProgram",
        "song" if has("number") => "podcast",
        "motion_picture" if ["collection-title", "volume", "number-of-volumes", "ISBN"].iter().any(|k| has(k)) => "videoRecording",
        _ => CSL_TYPES.iter().find(|(k, _)| *k == t).and_then(|(_, v)| v.split(' ').next()).and_then(|ty| item_type(ty).map(|x| x.0)).unwrap_or("document"),
    }
}

/// A CSL date as Zotero stores it: the literal or raw text, an EDTF range, else `formatDate`'s
/// "March 28, 1997".
fn date(d: &Value) -> Option<String> {
    if let Some(s) = d.get("literal").or_else(|| d.get("raw")).and_then(text).filter(|s| !s.is_empty()) {
        return Some(s);
    }
    let parts = d.get("date-parts")?.as_array()?;
    let int = |v: &Value| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok()));
    let start: Vec<i64> = parts.first()?.as_array()?.iter().map_while(int).collect();
    let end: Vec<i64> = parts.get(1).and_then(Value::as_array).map_or_default(|a| a.iter().map_while(int).collect());
    let edtf = |p: &[i64]| -> Option<String> {
        let mut s = format!("{:04}", p[0]);
        for x in &p[1..p.len().min(3)] {
            write!(s, "-{x:02}").ok()?;
        }
        Some(s)
    };
    let circa = d.get("circa").is_some_and(|v| v.as_bool() == Some(true) || v.as_i64().is_some_and(|x| x != 0) || v.as_str().is_some_and(|s| !s.is_empty()));
    if d.get("season").is_none() && !start.is_empty() && (!end.is_empty() || circa) {
        let mut s = edtf(&start)?;
        if circa {
            s.push('~');
        }
        if !end.is_empty() {
            s = format!("{s}/{}", edtf(&end)?);
        }
        return Some(s);
    }
    let year = start.first().copied().filter(|&y| y != 0)?;
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let mut s = String::new();
    if let Some(name) = start.get(1).and_then(|&m| usize::try_from(m).ok()?.checked_sub(1)).and_then(|m| MONTHS.get(m)) {
        s.push_str(name);
        match start.get(2).filter(|&&x| x != 0) {
            Some(day) => write!(s, " {day}, ").ok()?,
            None => s.push(' '),
        }
    }
    s.push_str(&year.to_string());
    if let Some(season) = d.get("season").and_then(text) {
        s = format!("{season} {s}");
    }
    Some(s)
}

/// One CSL item of a file: [`from_csl`], and what a lookup's answer hasn't: when its address was
/// looked at, and its keywords (which Zotero doesn't read; [`write`] writes them).
fn from_file(c: &Value) -> Item {
    let mut item = from_csl(c);
    // Pandoc's files, and Zotero's without Better BibTeX, have the key as `id`; Zotero's own ids
    // are addresses, and a number names nothing.
    if let Some(id) = c.get("id").and_then(Value::as_str)
        && !item.has("citationKey")
        && id.contains(|c: char| c.is_ascii_alphabetic())
        && !id.contains(|c: char| c.is_whitespace() || matches!(c, '/' | ',' | '{' | '}' | '"' | '#' | '%' | '\\'))
    {
        item.set("citationKey", Some(id));
    }
    item.set("accessDate", c.get("accessed").and_then(date));
    if let Some(k) = c.get("keyword").and_then(text) {
        let by = if k.contains(';') { ';' } else { ',' };
        item.tags = k.split(by).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect();
    }
    item
}

/// `itemFromCSLJSON`: one CSL item as a Zotero item.
pub fn from_csl(c: &Value) -> Item {
    let ty = zotero_type(c);
    let mut item = Item::new(ty);
    item.source = crate::audit::json_leaves(c);
    let mut c = c.clone();
    if ["audioRecording", "presentation", "videoRecording"].contains(&ty)
        && let Some(obj) = c.as_object_mut()
        && let Some(place) = obj.remove("event-place")
    {
        obj.insert("publisher-place".into(), place);
    }
    for (var, fields) in CSL_TEXT {
        let Some(v) = c.get(*var) else { continue };
        for field in fields.split(' ') {
            // A base field counts as valid when the type has a field standing for it; it is
            // still stored under the base name, as Zotero does here.
            let valid = field_valid(field, ty) || item_type(ty).is_some_and(|t| t.1.split(' ').any(|f| f.split_once('>').is_some_and(|(_, b)| b == field)));
            if valid {
                item.set(field, text(v));
                break;
            }
        }
    }
    let mut done: Vec<&str> = Vec::new();
    for (zotero, csl) in CSL_NAMES {
        if done.contains(csl) {
            continue;
        }
        done.push(csl);
        let Some(names) = c.get(*csl).and_then(Value::as_array) else { continue };
        let kind = if creator_valid_for(zotero, ty) { *zotero } else { primary_creator(ty) };
        for n in names {
            let family = n.get("family").and_then(text).filter(|s| !s.is_empty());
            let given = n.get("given").and_then(text).filter(|s| !s.is_empty());
            if family.is_some() || given.is_some() {
                item.creators.push(Creator::person(Some(given.unwrap_or_default()), Some(family.unwrap_or_default()), kind));
            } else if let Some(lit) = n.get("literal").and_then(text).filter(|s| !s.is_empty()) {
                item.creators.push(Creator::institution(Some(lit), kind));
            }
        }
    }
    for (var, field) in CSL_DATES {
        let Some(d) = c.get(*var) else { continue };
        let valid = field_valid(field, ty) || item_type(ty).is_some_and(|t| t.1.split(' ').any(|f| f.split_once('>').is_some_and(|(_, b)| b == *field)));
        if valid && *var != "accessed" {
            item.set(field, date(d));
        }
    }
    item
}

/// The first item of a CSL-JSON reply (an object or an array of them); one without a type is
/// read as an article, as the translator does for agencies that leave it out.
pub fn import(text: &str) -> Option<Item> {
    let v: Value = serde_json::from_str(text).ok()?;
    let mut first = match v {
        Value::Array(mut a) if !a.is_empty() => a.remove(0),
        o @ Value::Object(_) => o,
        _ => return None,
    };
    if let Some(obj) = first.as_object_mut()
        && obj.get("type").is_none_or(|t| t.is_null() || t.as_str() == Some(""))
    {
        obj.insert("type".into(), Value::String("article".into()));
    }
    Some(from_csl(&first))
}

/// The CSL types the translator's `detectImport` accepts (CSL 1.0.2's, wider than
/// [`CSL_TYPES`]: an item of a type that has no Zotero type of its own is a document).
const DETECT_TYPES: &[&str] = &[
    "article", "article-journal", "article-magazine", "article-newspaper", "bill", "book", "broadcast", "chapter", "classic", "collection", "dataset", "document", "entry", "entry-dictionary", "entry-encyclopedia", "event", "figure", "graphic", "hearing", "interview", "legal_case", "legislation", "manuscript", "map", "motion_picture", "musical_score", "pamphlet", "paper-conference", "patent", "performance", "personal_communication", "periodical", "post", "post-weblog", "regulation", "report", "review", "review-book", "song", "speech", "standard", "thesis", "treaty", "webpage",
];

/// CSL JSON files: an array of items or one item.
pub const FORMAT: crate::Format = crate::Format { id: "csl-json", name: "CSL JSON", extensions: &["json"], detect, reader: crate::Reader::Text(read) };

fn has_csl_type(v: &Value) -> bool {
    v.get("type").and_then(Value::as_str).is_some_and(|t| DETECT_TYPES.contains(&t) || CSL_TYPES.iter().any(|(c, _)| *c == t))
}

/// The items of a JSON text that is an array of objects or one object; `None` otherwise.
fn items(text: &str) -> Option<Vec<Value>> {
    match serde_json::from_str(text).ok()? {
        Value::Array(a) => Some(a),
        o @ Value::Object(_) => Some(vec![o]),
        _ => None,
    }
}

/// `detectImport`: JSON whose every item is an object with a CSL type. Ours also claims, less
/// surely, JSON where only some are: those others are then records that can't be read, instead
/// of the whole file being refused.
fn detect(src: &crate::Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    // Not JSON's start: not worth parsing.
    if !text.trim_start().starts_with(['[', '{']) {
        return 0;
    }
    let Some(all) = items(text) else { return 0 };
    let typed = all.iter().filter(|v| has_csl_type(v)).count();
    if typed == 0 {
        0
    } else if typed == all.len() {
        95
    } else {
        60
    }
}

/// Every item of a CSL JSON file (`doImport`: `itemFromCSLJSON` on each). An item that isn't an
/// object with a CSL type is a record that can't be read; the translator would refuse the file.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    items(text)
        .unwrap_or_default()
        .iter()
        .map(|v| if has_csl_type(v) { Ok(from_file(v)) } else { Err("it isn't an object with a CSL type".to_string()) })
        .collect()
}

/// A date as CSL has it: its parts, or its text when it has no year.
fn write_date(s: &str) -> Value {
    let d = str_to_date(s);
    let Some(year) = d.year.and_then(|y| y.parse::<i64>().ok()) else { return serde_json::json!({ "literal": s }) };
    let mut parts = vec![year];
    if let Some(m) = d.month {
        parts.push(i64::from(m) + 1);
        parts.extend(d.day.map(i64::from));
    }
    serde_json::json!({ "date-parts": [parts] })
}

/// `itemToCSLJSON` for one item ([`Item::to_write`]), its citation key both `id` and
/// `citation-key`. Unlike Zotero's, every ISBN is kept and the keywords are written; notes, which
/// CSL has no place of their own for, follow `extra` in `note`.
pub fn write(item: &Item) -> Value {
    let ty = item.item_type.as_str();
    let mut out = serde_json::Map::new();
    out.insert("id".into(), item.get("citationKey").unwrap_or_default().into());
    out.insert("type".into(), CSL_TYPES.iter().find(|(_, z)| z.split(' ').any(|z| z == ty)).map_or("document", |(c, _)| c).into());
    for (var, fields) in CSL_TEXT.iter().filter(|(v, _)| *v != "shortTitle") {
        if let Some(v) = fields.split(' ').find_map(|f| item.get(f).or_else(|| item.legacy(f))) {
            out.insert((*var).to_string(), v.into());
        }
    }
    let primary = primary_creator(ty);
    for c in &item.creators {
        let name = |v: &Option<String>| v.clone().unwrap_or_default();
        let who = if c.single || c.first.as_deref().is_none_or(str::is_empty) { serde_json::json!({ "literal": name(&c.last) }) } else { serde_json::json!({ "family": name(&c.last), "given": name(&c.first) }) };
        let Some(role) = CSL_NAMES.iter().find(|(z, _)| *z == c.kind).map(|(_, r)| *r).or_else(|| (c.kind == primary).then_some("author")) else { continue };
        if let Value::Array(list) = out.entry(role).or_insert_with(|| Value::Array(Vec::new())) {
            list.push(who);
        }
    }
    for (var, field) in CSL_DATES {
        if let Some(d) = item.get(field).or_else(|| item.legacy(field)) {
            out.insert((*var).to_string(), write_date(d));
        }
    }
    if !item.tags.is_empty() {
        let by = if item.tags.iter().any(|t| t.contains(',')) { "; " } else { ", " };
        out.insert("keyword".into(), item.tags.join(by).into());
    }
    if !item.notes.is_empty() {
        let notes = item.get("extra").map(str::to_string).into_iter().chain(item.notes.iter().map(|n| unescape_html(n))).collect::<Vec<_>>();
        out.insert("note".into(), notes.join("\n\n").into());
    }
    Value::Object(out)
}
