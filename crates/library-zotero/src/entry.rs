//! A Zotero item as the entry `ref.bib` gets: what Zotero's own BibTeX export writes
//! (`lanti_ref_formats::to_bibtex`), and then everything that export leaves out, each under its
//! Zotero name in lower case (`archivelocation`, `runningtime`), so that nothing typed into
//! Zotero is lost. BibTeX styles pass over fields they don't know.

use crate::source::{Creator, Item};
use lanti_library::bibtex::{self, Entry};
use lanti_library::ids;
use lanti_ref_formats::export::escape;
use lanti_ref_formats::item::{self as zotero, base_field, str_to_date};

/// Zotero's base field → the field Zotero's export writes it to.
const WRITTEN: &[(&str, &[&str])] = &[
    ("title", &["title"]),
    ("abstractNote", &["abstract"]),
    ("place", &["address"]),
    ("section", &["chapter"]),
    ("edition", &["edition"]),
    ("type", &["type"]),
    ("series", &["series"]),
    ("volume", &["volume"]),
    ("rights", &["copyright"]),
    ("ISBN", &["isbn"]),
    ("ISSN", &["issn"]),
    ("shortTitle", &["shorttitle"]),
    ("url", &["url"]),
    ("DOI", &["doi"]),
    ("country", &["nationality"]),
    ("language", &["language"]),
    ("assignee", &["assignee"]),
    ("publicationTitle", &["journal", "booktitle"]),
    ("publisher", &["publisher", "school", "institution"]),
    ("pages", &["pages"]),
    ("PMID", &["pmid"]),
    ("PMCID", &["pmcid"]),
];

/// The fields that share BibTeX's `number`: the export writes the first the item has.
const NUMBERS: [&str; 4] = ["reportNumber", "issue", "seriesNumber", "patentNumber"];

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
        (false, false) => format!("{last}, {first}"),
        (true, _) => format!("{{{first}}}"),
        // One word is one name; more would be read as a first name and a last one.
        (_, true) if last.contains(' ') => format!("{{{last}}}"),
        _ => last,
    }
}

/// Whether the year, the month and the day say all of `date`: `2019/2020`, `Spring 2020` and
/// `c. 1999` have more.
fn says_all(date: &str, d: &zotero::Date) -> bool {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let mut left = [d.year.clone(), d.month.map(|m| (m + 1).to_string()), d.day.map(|n| n.to_string())];
    let mut month_named = false;
    date.split(|c: char| !c.is_alphanumeric()).flat_map(|w| w.split(['年', '月', '日'])).filter(|w| !w.is_empty()).all(|w| {
        let bare = w.trim_start_matches('0');
        if let Some(slot) = left.iter_mut().find(|p| p.as_deref().is_some_and(|p| p == w || p == bare)) {
            *slot = None;
            return true;
        }
        let word = w.to_lowercase();
        let is_month = !month_named && d.month.and_then(|m| MONTHS.get(usize::try_from(m).ok()?)).is_some_and(|m| word.starts_with(m));
        month_named |= is_month;
        is_month || matches!(word.as_str(), "st" | "nd" | "rd" | "th")
    })
}

/// Zotero's rich text as its BibTeX export reads it: the export writes small capitals only for a
/// tag the editor doesn't make, and puts every `<span>` it doesn't know into the title as text.
/// `nocase` can go: the export braces what must keep its capitals.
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
            let caps = tag.contains("small-caps");
            out.push_str(if caps { "<sc>" } else { "" });
            open.push(caps);
        } else if tag == "/span" && !open.is_empty() {
            out.push_str(if open.pop() == Some(true) { "</sc>" } else { "" });
        } else {
            // Someone else's tag, or no tag at all.
            out.push('<');
            out.push_str(tag);
            out.push('>');
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The entry of `item`, its key empty, and the citation key Zotero has for it (its own field,
/// else the line Better BibTeX keeps in `Extra`). `keywords`: the tags Zotero added by itself.
pub fn of(item: &Item, keywords: Vec<String>) -> (Entry, Option<String>) {
    let mut key = item.field("citationKey").map(str::trim).filter(|k| !k.is_empty()).map(str::to_string);
    let mut z = lanti_ref_formats::Item::new(&item.kind);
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
    z.creators = item.creators.iter().map(|c| zotero::Creator { first: (!c.single).then(|| c.first.clone()), last: Some(c.last.clone()), kind: c.kind.clone(), single: c.single }).collect();
    z.tags = keywords;
    let bib = lanti_ref_formats::to_bibtex(&z);
    let mut e = bibtex::parse_file(&bib).ok().and_then(|f| f.entries.into_iter().next()).unwrap_or_else(|| {
        // What the export wrote doesn't read: the title at least, the rest is added below.
        let mut e = Entry::new("misc", "");
        if let Some(t) = z.legacy("title") {
            e.set("title", escape(t));
        }
        e
    });
    e.key = String::new();
    complete(&mut e, item);
    (e, key)
}

/// Add what Zotero's export left out of `e`.
fn complete(e: &mut Entry, item: &Item) {
    if e.kind == "misc" && !matches!(item.kind.as_str(), "document" | "webpage") {
        // BibTeX's `misc` says nothing; BibLaTeX has a field for what it is.
        e.set("entrysubtype", item.kind.to_lowercase());
    }
    let number = NUMBERS.iter().find(|n| item.field(n).is_some());
    for (name, value) in &item.fields {
        let value = value.trim();
        if value.is_empty() || matches!(name.as_str(), "citationKey" | "extra") {
            continue;
        }
        if name == "date" {
            let d = str_to_date(value);
            if let Some(day) = d.day.filter(|_| d.month.is_some()) {
                e.set("day", day.to_string());
            }
            if let Some(year) = d.year.as_deref().filter(|_| value.starts_with('-')) {
                // Before the common era: the export drops the sign.
                e.set("year", format!("-{}", year.trim_start_matches('-')));
            } else if d.year.is_none() {
                // `n.d.`, `forthcoming`: what BibTeX's year is for when there is none.
                e.set("year", escape(value));
            } else if !says_all(value, &d) {
                e.set("datetext", escape(value));
            }
            continue;
        }
        if name == "accessDate" {
            e.set("urldate", escape(value.split(['T', ' ']).next().unwrap_or(value)));
            continue;
        }
        let base = base_field(&item.kind, name);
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
        if WRITTEN.iter().any(|(z, bib)| *z == base && bib.iter().any(|b| e.get(b).is_some())) {
            continue;
        }
        let to = WRITTEN.iter().find(|(z, _)| *z == base).and_then(|(_, b)| b.first()).map_or_else(|| base.to_lowercase(), |b| (*b).to_string());
        // A name already used means something else there: the field's own name then.
        let to = if e.get(&to).is_some() { name.to_lowercase() } else { to };
        if e.get(&to).is_none() {
            e.set(&to, escape(&plain_spans(value)));
        }
    }
    // Zotero's export puts every other role in one `collaborator` field: a director and a
    // producer can't be told apart there. Each role has a field here.
    e.remove("collaborator");
    let main = zotero::primary_creator(&item.kind);
    let mut roles: Vec<(String, Vec<String>)> = Vec::new();
    for c in item.creators.iter().filter(|c| c.kind != main && !matches!(c.kind.as_str(), "editor" | "seriesEditor" | "translator") && !(c.first.trim().is_empty() && c.last.trim().is_empty())) {
        let role = c.kind.to_lowercase();
        match roles.iter_mut().find(|(r, _)| *r == role) {
            Some((_, l)) => l.push(person(c)),
            None => roles.push((role, vec![person(c)])),
        }
    }
    for (role, people) in roles {
        if e.get(&role).is_none() {
            e.set(&role, people.join(" and "));
        }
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
