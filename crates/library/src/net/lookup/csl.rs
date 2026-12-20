//! CSL-JSON (what doi.org answers for a DOI of an agency that has neither UNIXREF nor DataCite
//! JSON: JaLC, KISTI and others) to an item.
//!
//! A port of Zotero's "CSL JSON" import translator (`CSL JSON.js`), Copyright © 2022
//! Simon Kornblith and Sebastian Karcher, and of `Zotero.Utilities.Item.itemFromCSLJSON` (`utilities_item.js`),
//! Copyright © 2021 Corporation for Digital Scholarship. Licensed under the GNU Affero General
//! Public License, version 3 or later.

use super::item::{Creator, Item, creator_valid_for, field_valid, item_type, primary_creator};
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
    let end: Vec<i64> = parts.get(1).and_then(Value::as_array).map(|a| a.iter().map_while(int).collect()).unwrap_or_default();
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

/// `itemFromCSLJSON`.
fn from_csl(c: &Value) -> Item {
    let ty = zotero_type(c);
    let mut item = Item::new(ty);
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
    let mut item = from_csl(&first);
    fix_control_characters(&mut item);
    Some(item)
}

/// The DOI Content Negotiation translator's repair for CSL-JSON (10.1057/9780230391116.0016:
/// an en dash sent as escaped bytes): a field with C1 control characters is read again as
/// UTF-8 bytes. Where Zotero's `decodeURIComponent` would throw, the field is left as it is.
fn fix_control_characters(item: &mut Item) {
    let bad: Vec<(String, String)> = item.fields().filter(|(_, v)| v.chars().any(|c| ('\u{7f}'..='\u{9f}').contains(&c))).map(|(k, v)| (k.to_string(), v.to_string())).collect();
    for (k, v) in bad {
        if let Some(fixed) = super::crossref::redecode(&v) {
            item.set(&k, Some(fixed));
        }
    }
}
