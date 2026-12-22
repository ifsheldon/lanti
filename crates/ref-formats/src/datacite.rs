//! DataCite's JSON (what doi.org answers for a DataCite DOI: arXiv's, Zenodo's, most datasets')
//! to an item, for the lookup and for DataCite JSON files: one record, a list of them, or the
//! DataCite REST API's answer (`{"data": …}`, each record its `attributes`).
//!
//! A port of Zotero's "Datacite JSON" translator (`Datacite JSON.js`), Copyright © 2019 Philipp
//! Zumstein. Licensed under the GNU Affero General Public License, version 3 or later. The
//! descriptions other than the abstract become a note in a file's items; the lookup leaves them
//! out, as it keeps no notes.

use crate::item::{Creator, Item, clean_author};
use serde_json::Value;

/// The citeproc type DataCite gives → the item type (pre-kernel-4 records carry one).
const TYPES: &[(&str, &str)] = &[
    ("article", "preprint"),
    ("book", "book"),
    ("chapter", "bookSection"),
    ("article-journal", "journalArticle"),
    ("article-magazine", "magazineArticle"),
    ("article-newspaper", "newspaperArticle"),
    ("thesis", "thesis"),
    ("entry-encyclopedia", "encyclopediaArticle"),
    ("entry-dictionary", "dictionaryEntry"),
    ("paper-conference", "conferencePaper"),
    ("personal_communication", "letter"),
    ("manuscript", "manuscript"),
    ("interview", "interview"),
    ("motion_picture", "film"),
    ("graphic", "artwork"),
    ("webpage", "webpage"),
    ("report", "report"),
    ("bill", "bill"),
    ("legal_case", "case"),
    ("patent", "patent"),
    ("legislation", "statute"),
    ("map", "map"),
    ("post-weblog", "blogPost"),
    ("post", "forumPost"),
    ("song", "audioRecording"),
    ("speech", "presentation"),
    ("broadcast", "radioBroadcast"),
    ("dataset", "dataset"),
];

/// A JSON value as JavaScript would put it into a string field (`2021` → `"2021"`).
fn s(v: &Value) -> Option<String> {
    match v {
        Value::String(x) => Some(x.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn str_of(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(s)
}

/// One creator or contributor: family and given name, else a personal name to split, else an
/// institution. `key` is how JavaScript would have serialised the object, for the translator's
/// removal of duplicates (`JSON.stringify`), which tells the three shapes apart.
fn person(c: &Value, kind: &str, comma: bool) -> (Creator, String) {
    let family = str_of(c, "familyName").filter(|x| !x.is_empty());
    let given = str_of(c, "givenName").filter(|x| !x.is_empty());
    let name = str_of(c, "name");
    if let (Some(f), Some(g)) = (&family, &given) {
        let key = format!("L{f}\u{0}F{g}\u{0}{kind}");
        return (Creator::person(Some(g.clone()), Some(f.clone()), kind), key);
    }
    if c.get("nameType").and_then(Value::as_str) == Some("Personal") {
        let cr = clean_author(name.as_deref().unwrap_or_default(), kind, comma);
        let key = format!("C{}\u{0}{}\u{0}{kind}", cr.first.clone().unwrap_or_else(|| "\u{1}".into()), cr.last.clone().unwrap_or_default());
        return (cr, key);
    }
    let key = format!("I{}\u{0}{kind}", name.clone().unwrap_or_else(|| "\u{1}".into()));
    (Creator::institution(name, kind), key)
}

/// The lookup's item for doi.org's answer: [`record`] without its note.
pub fn import(text: &str) -> Option<Item> {
    let data: Value = serde_json::from_str(text).ok()?;
    let mut item = record(&data);
    item.notes.clear();
    Some(item)
}

/// `doImport` on one record.
pub fn record(data: &Value) -> Item {
    let types = data.get("types").cloned().unwrap_or(Value::Null);
    let mut ty = "journalArticle";
    if let Some(t) = types.get("citeproc").and_then(Value::as_str).and_then(|c| TYPES.iter().find(|(k, _)| *k == c)) {
        ty = t.1;
    }
    if types.get("schemaOrg").and_then(Value::as_str).is_some_and(|s| ["softwaresourcecode", "softwareapplication", "mobileapplication", "videogame", "webapplication"].contains(&s.to_lowercase().as_str())) {
        ty = "computerProgram";
    }
    if types.get("resourceTypeGeneral").and_then(Value::as_str) == Some("BookChapter") {
        ty = "bookSection";
    }
    let mut item = Item::new(ty);
    item.source = crate::audit::json_leaves(data);
    let (mut title, mut alternate) = (String::new(), String::new());
    for t in data.get("titles").and_then(Value::as_array).into_iter().flatten() {
        let Some(text) = str_of(t, "title").filter(|x| !x.is_empty()) else { continue };
        match t.get("titleType").and_then(Value::as_str) {
            None => title = format!("{text}{title}"),
            Some(k) if k.eq_ignore_ascii_case("subtitle") => title = format!("{title}: {text}"),
            Some(_) if alternate.is_empty() => alternate = text,
            Some(_) => {}
        }
    }
    item.set("title", Some(if title.is_empty() { alternate } else { title }));
    let mut people: Vec<(Creator, String)> = Vec::new();
    for c in data.get("creators").and_then(Value::as_array).into_iter().flatten() {
        people.push(person(c, "author", true));
    }
    for c in data.get("contributors").and_then(Value::as_array).into_iter().flatten() {
        let role = match c.get("contributorType").and_then(Value::as_str).map(str::to_lowercase).as_deref() {
            Some("editor") => "editor",
            Some("producer") => "producer",
            _ => "contributor",
        };
        // Zotero splits a contributor's personal name without its comma rule.
        people.push(person(c, role, false));
    }
    match data.get("publisher") {
        Some(p @ Value::Object(_)) => item.set("publisher", str_of(p, "name")),
        Some(p) => item.set("publisher", s(p)),
        None => {}
    }
    if let Some(dates) = data.get("dates").and_then(Value::as_array) {
        let mut by: Vec<(String, String)> = Vec::new();
        for d in dates {
            if let (Some(k), Some(v)) = (str_of(d, "dateType"), str_of(d, "date")) {
                match by.iter_mut().find(|(x, _)| *x == k) {
                    Some(slot) => slot.1 = v,
                    None => by.push((k, v)),
                }
            }
        }
        let get = |k: &str| by.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone()).filter(|v| !v.is_empty());
        let date = ["Issued", "Updated", "Available", "Accepted", "Submitted", "Created"].iter().find_map(|k| get(k)).or_else(|| data.get("publicationYear").and_then(s));
        item.set("date", date);
    }
    item.set("DOI", str_of(data, "doi"));
    item.set("url", str_of(data, "url"));
    item.set("language", str_of(data, "language"));
    for subject in data.get("subjects").and_then(Value::as_array).into_iter().flatten() {
        // A missing or empty subject is dropped when Zotero cleans the tags.
        if let Some(t) = str_of(subject, "subject").filter(|t| !t.is_empty()) {
            item.tags.push(t);
        }
    }
    if let Some(f) = data.get("formats").and_then(Value::as_array) {
        item.set("medium", Some(f.iter().map(|x| s(x).unwrap_or_default()).collect::<Vec<_>>().join(",")));
    }
    if let Some(sz) = data.get("sizes").and_then(Value::as_array) {
        let joined = sz.iter().map(|x| s(x).unwrap_or_default()).collect::<Vec<_>>().join(", ");
        item.set("pages", Some(joined.clone()));
        item.set("artworkSize", Some(joined));
    }
    if let Some(r) = data.get("rightsList").and_then(Value::as_array) {
        item.set("rights", Some(r.iter().map(|x| str_of(x, "rights").unwrap_or_default()).collect::<Vec<_>>().join(", ")));
    }
    let mut note = String::new();
    for d in data.get("descriptions").and_then(Value::as_array).into_iter().flatten() {
        if d.get("descriptionType").and_then(Value::as_str) == Some("Abstract") {
            item.set("abstractNote", str_of(d, "description"));
        } else {
            // JavaScript writes a missing value as "undefined".
            let (kind, text) = (str_of(d, "descriptionType").unwrap_or_else(|| "undefined".into()), str_of(d, "description").unwrap_or_else(|| "undefined".into()));
            note.extend(["<h2>", &kind, "</h2>\n", &text]);
        }
    }
    if !note.is_empty() {
        item.notes.push(note);
    }
    if let Some(c) = data.get("container").filter(|c| c.is_object()) {
        if c.get("type").and_then(Value::as_str) == Some("Series") {
            item.set("publicationTitle", str_of(c, "title"));
            item.set("volume", str_of(c, "volume"));
            let pages = format!("{}{}", str_of(c, "firstPage").unwrap_or_default(), str_of(c, "lastPage").unwrap_or_default());
            if !item.has("pages") && !pages.is_empty() {
                item.set("pages", Some(pages));
            }
        }
        if let (Some(id), Some(kind)) = (str_of(c, "identifier").filter(|x| !x.is_empty()), str_of(c, "identifierType").filter(|x| !x.is_empty())) {
            match kind.as_str() {
                "ISSN" => item.set("ISSN", Some(id)),
                "ISBN" => item.set("ISBN", Some(id)),
                _ => {}
            }
        }
    }
    // A container per Metadata Kernel 4.4: the first related item it is published in.
    if let Some(c) = data.get("relatedItems").and_then(Value::as_array).into_iter().flatten().find(|c| c.get("relationType").and_then(Value::as_str) == Some("IsPublishedIn")) {
        item.set("volume", str_of(c, "volume"));
        match c.get("titles") {
            Some(Value::Array(a)) if !a.is_empty() => item.set("publicationTitle", str_of(&a[0], "title")),
            Some(t @ Value::Object(_)) => item.set("publicationTitle", str_of(t, "title")),
            None | Some(Value::Null | Value::Bool(false)) => {}
            Some(Value::String(t)) if t.is_empty() => {}
            // Anything else has no `title` to read: the field is cleared, as in JavaScript.
            Some(_) => item.set("publicationTitle", None::<String>),
        }
        if let Some(rid) = c.get("relatedItemIdentifier").filter(|v| v.is_object()) {
            match rid.get("relatedItemIdentifierType").and_then(Value::as_str) {
                Some("ISSN") => item.set("ISSN", str_of(rid, "relatedItemIdentifier")),
                Some("ISBN") => item.set("ISBN", str_of(rid, "relatedItemIdentifier")),
                _ => {}
            }
        }
        item.set("issue", str_of(c, "issue"));
        if let Some(y) = c.get("publicationYear").and_then(s).filter(|y| !y.is_empty() && y != "0") {
            item.set("date", Some(y));
        }
        let (first, last) = (str_of(c, "firstPage").filter(|x| !x.is_empty()), str_of(c, "lastPage").filter(|x| !x.is_empty()));
        item.set("pages", Some(match (&first, &last) {
            (Some(a), Some(b)) => format!("{a}-{b}"),
            _ => format!("{}{}", first.unwrap_or_default(), last.unwrap_or_default()),
        }));
        item.set("edition", str_of(c, "edition"));
        for contributor in c.get("contributor").and_then(Value::as_array).into_iter().flatten() {
            let role = if contributor.get("contributorType").and_then(Value::as_str) == Some("Editor") { "editor" } else { "contributor" };
            people.push(person(contributor, role, true));
        }
    }
    for r in data.get("relatedIdentifiers").and_then(Value::as_array).into_iter().flatten() {
        let kind = r.get("relatedIdentifierType").and_then(Value::as_str);
        if !item.has("ISSN") && kind == Some("ISSN") {
            item.set("ISSN", str_of(r, "relatedIdentifier"));
        }
        if !item.has("ISBN") && kind == Some("ISBN") {
            item.set("ISBN", str_of(r, "relatedIdentifier"));
        }
    }
    // Duplicates (one person in several roles) removed, as the translator does by comparing
    // the creators' JSON.
    let mut seen = std::collections::HashSet::new();
    for (c, key) in people {
        if seen.insert(key) {
            item.creators.push(c);
        }
    }
    item
}

pub const FORMAT: crate::Format = crate::Format { id: "datacite-json", name: "DataCite JSON", extensions: &["json"], detect, reader: crate::Reader::Text(read) };

/// `detectImport`'s test on one record: a DataCite schema version, or an agency named DataCite.
fn is_record(v: &Value) -> bool {
    let schema = v.get("schemaVersion").and_then(Value::as_str).is_some_and(|s| s.starts_with("http://datacite.org/schema/"));
    let agency = match v.get("agency") {
        Some(Value::String(a)) => a.to_lowercase().contains("datacite"),
        _ => false,
    };
    schema || agency
}

/// The records of a JSON text: one, an array, or the REST API's `data` (one or an array, each
/// record its `attributes`). `None` when it isn't JSON of one of those shapes.
fn records(text: &str) -> Option<Vec<Value>> {
    let v: Value = serde_json::from_str(text).ok()?;
    let attributes = |x: Value| match x {
        Value::Object(mut o) if !is_record(&Value::Object(o.clone())) && o.get("attributes").is_some_and(Value::is_object) => o.remove("attributes").unwrap_or_default(),
        x => x,
    };
    match v {
        Value::Array(a) => Some(a),
        Value::Object(mut o) if !o.contains_key("schemaVersion") && o.get("data").is_some_and(|d| d.is_object() || d.is_array()) => match o.remove("data") {
            Some(Value::Array(a)) => Some(a.into_iter().map(attributes).collect()),
            Some(d) => Some(vec![attributes(d)]),
            None => None,
        },
        o @ Value::Object(_) => Some(vec![o]),
        _ => None,
    }
}

/// `detectImport`, on every record: all of them DataCite's is a signature (above CSL JSON's
/// claim, since a DataCite record can carry a CSL-looking `type`); some of them, a weaker claim
/// whose other records then can't be read.
fn detect(src: &crate::Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    if !text.trim_start().starts_with(['[', '{']) || !(text.contains("datacite") || text.contains("DataCite") || text.contains("Datacite")) {
        return 0;
    }
    let Some(all) = records(text) else { return 0 };
    let n = all.iter().filter(|v| is_record(v)).count();
    if n == 0 {
        0
    } else if n == all.len() {
        98
    } else {
        60
    }
}

/// Every record of a DataCite JSON file; one that isn't DataCite's can't be read.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    records(text).unwrap_or_default().iter().map(|v| if is_record(v) { Ok(record(v)) } else { Err("it isn't a DataCite record".to_string()) }).collect()
}
