//! OpenAlex JSON: a work as OpenAlex's API gives it (`/works/W…`), a page of works
//! (`{"results": […]}`), or a list of works.
//!
//! A port of Zotero's "OpenAlex JSON" import translator (`OpenAlex JSON.js`), Copyright © 2024
//! Sebastian Karcher. Licensed under the GNU Affero General Public License, version 3 or later.
//! The open-access PDF the work names is kept as a link; nothing is fetched.

use crate::item::{Attachment, Item, clean_author, clean_doi};
use crate::utilities::capitalize_title;
use crate::{Format, Reader, Source};
use serde_json::Value;

pub const FORMAT: Format = Format { id: "openalex-json", name: "OpenAlex JSON", extensions: &["json"], detect, reader: Reader::Text(read) };

/// OpenAlex's work types → item types; any other is a document.
const TYPES: &[(&str, &str)] = &[
    ("article", "journalArticle"),
    ("book", "book"),
    ("book-chapter", "bookSection"),
    ("dissertation", "thesis"),
    ("other", "document"),
    ("report", "report"),
    ("paratext", "document"),
    ("dataset", "dataset"),
    ("reference-entry", "encyclopediaArticle"),
    ("standard", "standard"),
    ("editorial", "journalArticle"),
    ("letter", "journalArticle"),
    ("peer-review", "document"),
    ("erratum", "journalArticle"),
    ("grant", "manuscript"),
    ("preprint", "preprint"),
    ("review", "journalArticle"),
    ("libguides", "encyclopediaArticle"),
    ("supplementary-materials", "journalArticle"),
    ("retraction", "journalArticle"),
];

fn is_work(v: &Value) -> bool {
    v.get("ids").and_then(|i| i.get("openalex")).is_some_and(|o| !o.is_null() && o != &Value::Bool(false) && o.as_str() != Some(""))
}

/// The works of a JSON text: one, a page's `results`, or an array (ours).
fn works(text: &str) -> Option<Vec<Value>> {
    match serde_json::from_str(text).ok()? {
        Value::Array(a) => Some(a),
        Value::Object(mut o) if !is_work(&Value::Object(o.clone())) && o.get("results").is_some_and(Value::is_array) => match o.remove("results") {
            Some(Value::Array(a)) => Some(a),
            _ => None,
        },
        o @ Value::Object(_) => Some(vec![o]),
        _ => None,
    }
}

/// `detectImport`: a work with an OpenAlex id, or a page whose first result has one (ours: an
/// array whose first work has one). A work also has a `type` CSL JSON knows (`article`, `book`),
/// so the claim is above CSL JSON's.
fn detect(src: &Source) -> u8 {
    let Some(text) = src.text else { return 0 };
    if !text.trim_start().starts_with(['[', '{']) || !text.contains("openalex") {
        return 0;
    }
    match works(text) {
        Some(w) if w.first().is_some_and(is_work) => 99,
        _ => 0,
    }
}

/// Every work of an OpenAlex file (`doImport`); one without an OpenAlex id can't be read.
pub fn read(text: &str) -> Vec<Result<Item, String>> {
    works(text).unwrap_or_default().iter().map(|w| if w.is_object() { Ok(work(w)) } else { Err("it isn't an OpenAlex work".to_string()) }).collect()
}

fn s(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(x) => Some(x.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// What the answer says of the work itself, for [`crate::audit`]: most of it is OpenAlex's own
/// counting and sorting of it (a thousand values a work), which no reference file holds.
fn source(data: &Value) -> Vec<(String, String)> {
    const OF_THE_WORK: &[&str] = &["title", "publication_date", "language", "doi", "biblio", "is_retracted"];
    let mut out: Vec<(String, String)> = Vec::new();
    for name in OF_THE_WORK {
        out.extend(data.get(name).map_or_default(crate::audit::json_leaves).into_iter().map(|(n, v)| (if n.is_empty() { (*name).to_string() } else { format!("{name}/{n}") }, v)));
    }
    for a in data.get("authorships").and_then(Value::as_array).into_iter().flatten() {
        out.extend(s(a.get("author").and_then(|a| a.get("display_name"))).map(|n| ("authorships/author".to_string(), n)));
    }
    // The abstract, as the places each of its words is at.
    let mut words: Vec<(u64, &str)> = Vec::new();
    for (w, places) in data.get("abstract_inverted_index").and_then(Value::as_object).into_iter().flatten() {
        words.extend(places.as_array().into_iter().flatten().filter_map(Value::as_u64).map(|p| (p, w.as_str())));
    }
    words.sort_unstable();
    if !words.is_empty() {
        out.push(("abstract_inverted_index".into(), words.iter().map(|(_, w)| *w).collect::<Vec<_>>().join(" ")));
    }
    out
}

/// `parseIndividual`.
fn work(data: &Value) -> Item {
    let ty = data.get("type").and_then(Value::as_str).and_then(|t| TYPES.iter().find(|(k, _)| *k == t)).map_or("document", |(_, v)| v);
    let mut item = Item::new(ty);
    item.source = source(data);
    let title = s(data.get("title")).map(|t| if t == t.to_uppercase() { capitalize_title(&t, true) } else { t });
    item.set("title", title);
    item.set("date", s(data.get("publication_date")));
    item.set("language", s(data.get("language")));
    if let Some(doi) = s(data.get("doi")).filter(|d| !d.is_empty()) {
        item.set("DOI", clean_doi(&doi));
    }
    let primary = data.get("primary_location");
    if let Some(source) = primary.and_then(|p| p.get("source")).filter(|v| v.is_object()) {
        let name = s(source.get("display_name"));
        let host = s(source.get("host_organization_name"));
        match item.item_type.as_str() {
            "thesis" | "dataset" => item.set("publisher", name),
            "book" => item.set("publisher", host),
            _ => {
                item.set("publicationTitle", name);
                item.set("publisher", host);
            }
        }
        match source.get("issn") {
            Some(Value::String(i)) => item.set("ISSN", Some(i.clone())),
            Some(Value::Array(a)) => item.set("ISSN", s(a.first())),
            _ => {}
        }
        match source.get("type").and_then(Value::as_str) {
            Some("journal") => item.item_type = "journalArticle".into(),
            Some("conference") => item.item_type = "conferencePaper".into(),
            _ => {}
        }
        if primary.and_then(|p| p.get("version")).and_then(Value::as_str) == Some("submittedVersion") {
            item.item_type = "preprint".into();
        }
    }
    let biblio = data.get("biblio");
    item.set("issue", s(biblio.and_then(|b| b.get("issue"))));
    item.set("volume", s(biblio.and_then(|b| b.get("volume"))));
    let first = s(biblio.and_then(|b| b.get("first_page"))).filter(|p| !p.is_empty());
    let last = s(biblio.and_then(|b| b.get("last_page"))).filter(|p| !p.is_empty());
    match (first, last) {
        (Some(f), Some(l)) if f != l => item.set("pages", Some(format!("{f}-{l}"))),
        (Some(f), _) => item.set("pages", Some(f)),
        _ => {}
    }
    let authors = data.get("authorships").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    for a in authors {
        let name = s(a.get("author").and_then(|x| x.get("display_name"))).unwrap_or_default();
        item.creators.push(clean_author(&name, "author", false));
    }
    if item.item_type == "thesis" && !item.has("publisher") && !authors.is_empty() {
        // The first author's affiliation as the university.
        item.set("university", s(authors.first().and_then(|a| a.get("raw_affiliation_string"))));
    }
    if let Some(best) = data.get("best_oa_location").filter(|b| b.is_object())
        && let Some(url) = s(best.get("pdf_url")).filter(|u| !u.is_empty())
    {
        let title = match best.get("version").and_then(Value::as_str) {
            None | Some("") => "Submitted Version PDF",
            Some("submittedVersion") => "Submitted Version PDF",
            Some("acceptedVersion") => "Accepted Version PDF",
            Some("publishedVersion") => "Full Text PDF",
            Some(_) => "",
        };
        item.attachments.push(Attachment { title: title.into(), path: url, mime_type: Some("application/pdf".into()) });
    }
    for k in data.get("keywords").and_then(Value::as_array).into_iter().flatten() {
        if let Some(t) = s(k.get("display_name")).filter(|t| !t.is_empty()).or_else(|| s(k.get("keyword"))) {
            item.tags.push(t);
        }
    }
    item.set("extra", Some(format!("OpenAlex: {}", s(data.get("ids").and_then(|i| i.get("openalex"))).unwrap_or_default())));
    item
}
