//! What is wrong with a `.csl` file, with its lines: for the person who writes one.

use crate::render::usable;
use crate::shelf::{Style, Styles};
use ref_styles::{Error as Bad, Info};
use roxmltree::{Document, Node};
use std::collections::HashMap;

/// How many problems are looked for: whoever has so many has written something else than a style.
pub const MOST: usize = 1000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// Counted from 1.
    pub line: usize,
    pub message: String,
    /// The style can't be used so. The rest of them are passed over in silence when it is.
    pub fatal: bool,
}

const ELEMENTS: &[&str] = &[
    "bibliography", "choose", "citation", "date", "date-part", "else", "else-if", "et-al", "group", "if", "info", "institution", "institution-part", "intext", "key", "label", "layout", "locale", "macro", "multiple", "name", "name-part", "names", "number", "single", "sort", "style",
    "style-options", "substitute", "term", "terms", "text",
];

const ATTRIBUTES: &[&str] = &[
    "after-collapse-delimiter", "and", "cite-group-delimiter", "class", "collapse", "context", "date-parts", "default-locale", "default-locale-sort", "delimiter", "delimiter-precedes-et-al", "delimiter-precedes-last", "demote-non-dropping-particle", "disambiguate",
    "disambiguate-add-givenname", "disambiguate-add-names", "disambiguate-add-year-suffix", "display", "entry-spacing", "et-al-min", "et-al-subsequent-min", "et-al-subsequent-use-first", "et-al-use-first", "et-al-use-last", "font-style", "font-variant", "font-weight", "form",
    "gender", "gender-form", "givenname-disambiguation-rule", "hanging-indent", "has-day", "has-year-only", "has-month-or-season-only", "has-to-month-or-season", "has-subsequent", "initialize", "initialize-with", "initialize-with-hyphen", "institution-delimiter", "institution-form",
    "institution-parts", "is-multiple", "is-numeric", "is-parallel", "is-plural", "is-uncertain-date", "jurisdiction", "leading-noise-words", "limit-day-ordinals-to-day-1", "line-spacing", "locale", "locale-internal", "locator", "macro", "match", "name", "name-as-reverse-order",
    "name-as-sort-order", "name-delimiter", "name-form", "names-delimiter", "names-min", "names-use-first", "names-use-last", "near-note-distance", "no-repeat", "oops", "page-range-format", "parallel-first", "parallel-last", "plural", "position", "prefix", "publisher-delimiter-precedes-last",
    "punctuation-in-quote", "quotes", "range-delimiter", "require", "require-comma-on-symbol", "reject", "reverse-order", "second-field-align", "sort", "sort-separator", "stop-last", "strip-periods", "subgroup-delimiter", "subgroup-delimiter-precedes-last", "subject",
    "subsequent-author-substitute", "subsequent-author-substitute-rule", "substitute-use-first", "suffix", "suppress-max", "suppress-min", "term", "text-case", "text-decoration", "track-containers", "type", "use-first", "use-last", "value", "variable", "version", "vertical-align",
    "consolidate-containers", "consolidate-containers", "year-range-format", "year-suffix-delimiter",
];

const VARIABLES: &[&str] = &[
    "abstract", "accessed", "annote", "archive", "archive-place", "archive_collection", "archive_location", "author", "authority", "available-date", "call-number", "chair", "chapter-number", "citation-key", "citation-label", "citation-number", "collection-editor", "collection-number",
    "collection-title", "commenter", "compiler", "composer", "container-author", "container-title", "container-title-short", "contributor", "country", "CSTR", "curator", "dimensions", "director", "division", "DOI", "dynasty", "edition", "editor", "editor-translator", "editorial-director",
    "event", "event-date", "event-place", "event-title", "executive-producer", "first-reference-note-number", "genre", "guest", "host", "hereinafter", "illustrator", "interviewer", "ISBN", "ISSN", "issue", "issued", "journalAbbreviation", "jurisdiction", "keyword", "language", "license",
    "locator", "locator-date", "locator-extra", "medium", "narrator", "nationality", "note", "number", "number-of-pages", "number-of-volumes", "organizer", "original-author", "original-container-title", "original-container-title-short", "original-date", "original-event-place",
    "original-event-title", "original-genre", "original-issue", "original-jurisdiction", "original-publisher", "original-publisher-place", "original-status", "original-title", "page", "page-first", "part-number", "part-title", "performer", "PMCID", "PMID", "printing-number", "producer",
    "publication-date", "publication-number", "publisher", "publisher-place", "recipient", "references", "reviewed-author", "reviewed-genre", "reviewed-title", "scale", "script-writer", "section", "series-creator", "shortTitle", "source", "status", "submitted", "supplement",
    "supplement-number", "title", "title-short", "translator", "URL", "version", "volume", "volume-title", "volume-title-short", "year-suffix", "alt-event", "alt-issued", "available", "committee", "documentName", "gazette-flag", "number-of-pages", "institution-part", "witness",
];

const TYPES: &[&str] = &[
    "article", "article-journal", "article-magazine", "article-newspaper", "bill", "book", "broadcast", "chapter", "classic", "collection", "dataset", "document", "entry", "entry-dictionary", "entry-encyclopedia", "event", "figure", "gazette", "graphic", "hearing", "interview", "legal_case",
    "legislation", "manuscript", "map", "motion_picture", "musical_score", "pamphlet", "paper-conference", "patent", "performance", "periodical", "personal_communication", "post", "post-weblog", "regulation", "report", "review", "review-book", "software", "song", "speech", "standard", "thesis",
    "treaty", "video", "webpage",
];

/// The line and what isn't known on it, with what was likely meant.
fn unknown(what: &str, name: &str, known: &[&str]) -> String {
    match known.iter().map(|k| (distance(name, k), k)).min().filter(|(d, _)| *d <= 2) {
        Some((_, near)) => format!("there is no {what} {name}; is it {near}?"),
        None => format!("there is no {what} {name}"),
    }
}

/// Letters to change, add or leave out to make one word of the other.
fn distance(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.chars().count()).collect();
    for (i, x) in a.chars().take(64).enumerate() {
        let mut left = i + 1;
        let mut before = i;
        for (y, cell) in b.chars().zip(row.iter_mut().skip(1)) {
            let new = (before + usize::from(x != y)).min(left + 1).min(*cell + 1);
            before = std::mem::replace(cell, new);
            left = new;
        }
        if let Some(first) = row.first_mut() {
            *first = i + 1;
        }
    }
    row.last().copied().unwrap_or(0)
}

/// What is wrong with the style, by line, [`MOST`] of it at most; nothing for a sound one. `styles`: where the one is that
/// it may be another name of.
pub fn check(xml: &str, styles: &Styles) -> Vec<Problem> {
    let broken = |line: usize, message: &str| vec![Problem { line, message: format!("the XML breaks off here: {message}"), fatal: true }];
    let info = Info::parse(xml);
    match &info {
        // Before it is parsed here: that is what it would take minutes over.
        Err(e @ Bad::TooMuch) => return vec![Problem { line: 1, message: e.to_string(), fatal: true }],
        Err(Bad::Xml { line, message, .. }) => return broken(*line, message),
        _ => {}
    }
    let doc = match Document::parse(xml) {
        Ok(d) => d,
        Err(e) => return broken(1, &e.to_string()),
    };
    // Where each line ends, once: the document would count them from the top for every problem.
    let ends: Vec<usize> = xml.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i).collect();
    let line = |n: Node| ends.partition_point(|end| *end < n.range().start) + 1;
    let root = doc.root_element();
    let mut out = Vec::new();
    let says = |name: &str| root.children().find(|n| n.tag_name().name() == "info").and_then(|i| i.children().find(|n| n.tag_name().name() == name)).and_then(|n| n.text()).is_some_and(|t| !t.trim().is_empty());
    let macros: HashMap<&str, Node> = root.children().rev().filter(|m| m.tag_name().name() == "macro").filter_map(|m| Some((m.attribute("name")?, m))).collect();
    let style = Style { id: String::new(), title: String::new(), xml: xml.to_owned(), locale: None, parent: None };
    match info.and_then(|h| if h.parent.is_some() { Ok(Some(h)) } else { usable(&style).map(|()| None) }) {
        Ok(None) => {}
        Ok(Some(h)) => {
            if let Some(message) = h.parent.and_then(|p| styles.lacks_parent(&h.id, &p)) {
                let link = root.descendants().find(|n| n.tag_name().name() == "link" && n.attribute("rel") == Some("independent-parent"));
                out.push(Problem { line: line(link.unwrap_or(root)), message, fatal: true });
            }
        }
        Err(e) => {
            let at = match &e {
                Bad::Loop(m) => macros.get(m.as_str()).map(|m| line(*m)),
                _ => None,
            };
            out.push(Problem { line: at.unwrap_or_else(|| line(root)), message: e.to_string(), fatal: true });
            if matches!(e, Bad::NotAStyle | Bad::Old) {
                return out;
            }
        }
    }
    let say = |out: &mut Vec<Problem>, n: Node, message: String| {
        if out.len() < MOST {
            out.push(Problem { line: line(n), message, fatal: false });
        }
    };
    for need in ["id", "title"] {
        if !says(need) {
            say(&mut out, root, format!("the style's info has no {need}"));
        }
    }
    // Down the tree, past what `info` has in it, which isn't laid out.
    let mut next = vec![root];
    while let Some(n) = next.pop() {
        if out.len() >= MOST {
            break;
        }
        if !n.is_element() || n.tag_name().name() == "info" {
            continue;
        }
        next.extend(n.children().rev());
        let name = n.tag_name().name();
        if !ELEMENTS.contains(&name) {
            say(&mut out, n, unknown("element", name, ELEMENTS));
            continue;
        }
        for a in n.attributes().filter(|a| a.namespace().is_none()) {
            let words = || a.value().split_whitespace();
            match a.name() {
                "macro" if !macros.contains_key(a.value()) => say(&mut out, n, format!("there is no macro {}: nothing is written here", a.value())),
                "variable" | "is-numeric" | "is-uncertain-date" => words().filter(|v| !VARIABLES.contains(v)).take(MOST).for_each(|v| say(&mut out, n, unknown("variable", v, VARIABLES))),
                "type" if matches!(name, "if" | "else-if") => words().filter(|v| !TYPES.contains(v)).take(MOST).for_each(|v| say(&mut out, n, unknown("type", v, TYPES))),
                k if !ATTRIBUTES.contains(&k) => say(&mut out, n, unknown("attribute", k, ATTRIBUTES)),
                _ => {}
            }
        }
    }
    out.sort_by_key(|p| (p.line, !p.fatal));
    out
}
