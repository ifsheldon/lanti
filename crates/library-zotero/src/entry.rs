//! A Zotero item as the entry `ref.bib` gets: what Zotero's own BibTeX export writes
//! (`ref_formats::to_bibtex`), and then everything that export leaves out, each under its
//! Zotero name in lower case (`archivelocation`, `runningtime`), so that nothing typed into
//! Zotero is lost. BibTeX styles pass over fields they don't know.

use crate::source::{Creator, Item};
use lanti_library::bibtex::{Entry, Part};
use lanti_library::ids;
use ref_formats::bibtex_item::{FIELDS, NUMBERS};
use ref_formats::date::str_to_date;
use ref_formats::latex::escape;
use ref_formats::schema::{base_field, primary_creator};

/// Where Zotero's export writes a base field, beyond `bibtex_item::FIELDS`: a name for each type of item.
const ELSEWHERE: &[(&str, &str)] = &[("journal", "publicationTitle"), ("booktitle", "publicationTitle"), ("publisher", "publisher"), ("school", "publisher"), ("institution", "publisher"), ("pages", "pages"), ("pmid", "PMID"), ("pmcid", "PMCID")];

/// The key a line of `Extra` gives (`Citation Key: smith2020`, how Better BibTeX pins one),
/// and `Extra` without it.
fn key_in_extra(extra: &str) -> (Option<String>, String) {
    let mut key = None;
    let mut rest = Vec::new();
    for line in extra.lines() {
        let found = line.split_once(':').filter(|(k, v)| matches!(k.trim().to_ascii_lowercase().as_str(), "citation key" | "citationkey" | "citation-key") && !v.trim().is_empty());
        match found {
            Some((_, v)) if key.is_none() => key = Some(v.trim().to_string()),
            _ => rest.push(line),
        }
    }
    (key, rest.join("\n"))
}

fn person(c: &Creator) -> String {
    let (last, first) = (escape(c.last.trim()), escape(c.first.trim()));
    match (last.is_empty(), first.is_empty()) {
        _ if c.single => format!("{{{last}}}"),
        (false, false) => ref_formats::bibtex_item::person(&ref_formats::Creator { first: Some(c.first.trim().to_string()), last: Some(c.last.trim().to_string()), kind: c.kind.clone() }),
        (true, _) => format!("{{{first}}}"),
        // One word is one name; more would be read as a first name and a last one.
        (_, true) if last.contains(' ') => format!("{{{last}}}"),
        _ => last,
    }
}

/// Where braces go that the export mustn't escape: no text has these characters.
const KEPT: [char; 2] = ['\u{FDD5}', '\u{FDD6}'];

/// Zotero's rich text as its BibTeX export reads it: the export writes small capitals only for a
/// tag the editor doesn't make, and puts every `<span>` it doesn't know into the title as text.
/// `nocase` can go from what has capitals only: the export braces that. Around small letters it is
/// braces ([`KEPT`]). A `<span>` that is never closed says nothing.
fn plain_spans(v: &str) -> String {
    let (mut out, mut rest, mut open) = (String::with_capacity(v.len()), v, Vec::new());
    while let Some((before, tag)) = rest.split_once('<') {
        out.push_str(before);
        // `a < b <i>`: a bracket that opens no tag doesn't hide the tag after it.
        let Some((tag, after)) = tag.split_once('>').filter(|(t, _)| !t.contains('<')) else {
            out.push('<');
            rest = tag;
            continue;
        };
        if tag.starts_with("span ") && (tag.contains("nocase") || tag.contains("small-caps")) {
            let small = |w: &str| w.chars().any(char::is_lowercase) && !w.chars().any(char::is_uppercase);
            let inside = after.split_once("</span>").map(|(t, _)| t.split('<').enumerate().map(|(i, p)| if i == 0 { p } else { p.split_once('>').map_or("", |p| p.1) }).collect::<String>());
            let (start, end) = if inside.is_none() {
                ("", "")
            } else if tag.contains("small-caps") {
                ("<sc>", "</sc>")
            } else if inside.is_some_and(|t| t.split_whitespace().any(small)) {
                ("\u{FDD5}", "\u{FDD6}")
            } else {
                ("", "")
            };
            out.push_str(start);
            open.push(end);
        } else if tag == "/span" && let Some(end) = open.pop() {
            out.push_str(end);
        } else {
            // Someone else's tag, or no tag at all.
            out.push('<');
            out.push_str(tag);
            out.push('>');
        }
        rest = after;
    }
    out.push_str(rest);
    // One closing tag for two of them.
    out.extend(open.into_iter().rev());
    out
}

/// The entry of `item`, its key empty, and the citation key Zotero has for it (its own field,
/// else the line Better BibTeX keeps in `Extra`). `keywords`: the tags Zotero added by itself.
pub fn of(item: &Item, keywords: Vec<String>) -> (Entry, Option<String>) {
    let mut key = item.field("citationKey").map(str::trim).filter(|k| !k.is_empty()).map(str::to_string);
    let mut z = ref_formats::Item::new(&item.kind);
    for (k, v) in &item.fields {
        let v = if k == "extra" && key.is_none() {
            let (found, rest) = key_in_extra(v);
            key = found;
            rest
        } else {
            plain_spans(v)
        };
        z.set(k, Some(v));
    }
    z.creators = item.creators.iter().map(|c| ref_formats::Creator { first: (!c.single).then(|| c.first.clone()), last: Some(c.last.clone()), kind: c.kind.clone() }).collect();
    z.tags = keywords;
    let mut e = ref_formats::to_bibtex(&z);
    e.key = String::new();
    complete(&mut e, item);
    for part in e.fields.iter_mut().flat_map(|f| &mut f.value.parts) {
        if let Part::Braced(t) = part
            && t.contains(KEPT)
        {
            *t = t.replace(KEPT[0], "{").replace(KEPT[1], "}");
        }
    }
    (e, key)
}

/// Add what Zotero's export left out of `e`.
fn complete(e: &mut Entry, item: &Item) {
    if e.kind == "misc" && item.kind != "document" {
        // BibTeX's `misc` says nothing; BibLaTeX has a field for what it is.
        e.set("entrysubtype", item.kind.to_lowercase());
    }
    let number = NUMBERS.iter().find(|n| item.field(n).is_some());
    for (name, value) in &item.fields {
        let value = value.trim();
        if value.is_empty() || matches!(name.as_str(), "citationKey" | "extra") {
            continue;
        }
        let base = base_field(&item.kind, name);
        if base == "date" {
            let d = str_to_date(value);
            // Not all of it is in `year`, `month` and `day`. One without a year (`19--`) isn't in them at
            // all, unless the export wrote its words as the year.
            let more = if d.year.is_some() { !d.says_all(value) } else { e.get("year").is_none() };
            if let Some(day) = d.day.filter(|_| d.month.is_some() && d.year.is_some()) {
                e.set("day", day.to_string());
            }
            if let Some(year) = d.year.as_deref().filter(|_| value.starts_with('-')) {
                // Before the common era: the export drops the sign.
                e.set("year", format!("-{}", year.trim_start_matches('-')));
            } else if more {
                e.set("datetext", escape(value));
            }
            continue;
        }
        if name == "accessDate" {
            e.set("urldate", escape(value.split(['T', ' ']).next().unwrap_or(value)));
            continue;
        }
        if name == "archiveID"
            && let Some(id) = ids::parse_arxiv(value)
        {
            e.set("eprint", id);
            e.set("archiveprefix", "arXiv");
            continue;
        }
        if number.is_some_and(|n| n == name) && e.get("number").is_some() {
            continue;
        }
        let mut written = FIELDS.iter().chain(ELSEWHERE).filter(|(_, z)| *z == base).map(|(bib, _)| *bib).peekable();
        let to = written.peek().map_or_else(|| base.to_lowercase(), |bib| (*bib).to_string());
        if written.any(|bib| e.get(bib).is_some()) {
            continue;
        }
        // A name already used means something else there: the field's own name then.
        let to = if e.get(&to).is_some() { name.to_lowercase() } else { to };
        if e.get(&to).is_none() {
            e.set(&to, escape(&plain_spans(value)));
        }
    }
    // The export has the series' editors among the book's, who are others to a citation style.
    let of_series: Vec<String> = item.creators.iter().filter(|c| c.kind == "seriesEditor").map(person).collect();
    if !of_series.is_empty() {
        let editors: Vec<String> = item.creators.iter().filter(|c| c.kind == "editor").map(person).collect();
        if editors.is_empty() {
            e.remove("editor");
        } else {
            e.set("editor", editors.join(" and "));
        }
        e.set("serieseditor", of_series.join(" and "));
    }
    // Zotero's export puts every other role in one `collaborator` field: a director and a
    // producer can't be told apart there. Each role has a field here.
    e.remove("collaborator");
    let main = primary_creator(&item.kind);
    let mut roles: Vec<(String, Vec<String>)> = Vec::new();
    for c in item.creators.iter().filter(|c| c.kind != main && !matches!(c.kind.as_str(), "editor" | "seriesEditor" | "translator") && !(c.first.trim().is_empty() && c.last.trim().is_empty())) {
        let role = c.kind.to_lowercase();
        match roles.iter_mut().find(|(r, _)| *r == role) {
            Some((_, l)) => l.push(person(c)),
            None => roles.push((role, vec![person(c)])),
        }
    }
    for (role, people) in roles {
        // An `author` who isn't what the type calls its main people (of a film, its directors)
        // stands with them: the field is theirs already.
        let before = e.get(&role).map_or_default(|v| format!("{} and ", v.latex()));
        e.set(&role, format!("{before}{}", people.join(" and ")));
    }
}

/// `e` as a key is made from it: a film with a director and no author is known by the director.
pub fn for_key(e: &Entry, item: &Item) -> Entry {
    let mut e = e.clone();
    if e.get("author").is_none() && e.get("editor").is_none() && let Some(c) = item.creators.iter().find(|c| !c.last.trim().is_empty()) {
        e.set("author", person(c));
    }
    e
}
