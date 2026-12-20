//! MARCXML records (what the Library of Congress and K10plus catalogues answer) to items, by
//! MARC 21's fields.
//!
//! A port of Zotero's "MARCXML" translator (`MARCXML.js`), Copyright © 2012 Sebastian
//! Karcher, and of the MARC 21 part of its "MARC" translator (`MARC.js`), Copyright © 2020
//! Simon Kornblith, Sylvain Machefert. Licensed under the GNU Affero General Public License,
//! version 3 or later. Left out: UNIMARC records (title in 200, no 245; neither catalogue sends
//! them), and the 5xx notes, call numbers, OCLC number's URL and medium, which BibTeX doesn't
//! carry.

use crate::item::{Creator, Item, clean_author, first_ws_to_space, trim_internal};
use regex::Regex;
use roxmltree::Node;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// A field's subfields by code; a repeated code's values joined with a space.
type Subfields = BTreeMap<char, String>;

/// One record: its leader and its data fields in order (control fields aren't read, as in the
/// MARCXML translator).
pub struct Record {
    pub leader: String,
    fields: Vec<(u32, Subfields)>,
}

impl Record {
    fn get(&self, tag: u32) -> impl Iterator<Item = &Subfields> {
        self.fields.iter().filter(move |(t, _)| *t == tag).map(|(_, s)| s)
    }

    fn first(&self, tag: u32) -> Option<&Subfields> {
        self.get(tag).next()
    }

    /// `_associateDBField`: the named subfields of each such field joined with spaces and
    /// cleaned; the first non-empty one sets `field` (every one, for ISBNs).
    fn associate(&self, item: &mut Item, tag: u32, part: &str, field: &str, f: Option<fn(&str) -> String>) {
        for sub in self.get(tag) {
            let value: Vec<&str> = part.chars().filter_map(|c| sub.get(&c).map(String::as_str)).filter(|v| !v.is_empty()).collect();
            if value.is_empty() {
                continue;
            }
            let mut v = clean(&value.join(" "));
            if let Some(f) = f {
                v = f(&v);
            }
            if field == "ISBN" {
                let joined = match item.get("ISBN") {
                    Some(prev) => format!("{prev} {v}"),
                    None => v,
                };
                item.set("ISBN", Some(joined));
            } else {
                item.set(field, Some(v));
                return;
            }
        }
    }

    fn tags(&self, item: &mut Item, tag: u32, part: &str) {
        for sub in self.get(tag) {
            for c in part.chars() {
                if let Some(v) = sub.get(&c).filter(|v| !v.is_empty()) {
                    item.tags.push(clean(v));
                }
            }
        }
    }
}

/// `clean`: punctuation and spaces trimmed off both ends, runs of spaces made one, one pair of
/// enclosing brackets or parentheses dropped.
fn clean(v: &str) -> String {
    let junk = |c: char| c.is_whitespace() || matches!(c, '.' | ',' | '/' | ':' | ';');
    let v = v.trim_start_matches(junk).trim_end_matches(junk);
    let mut out = String::with_capacity(v.len());
    for c in v.chars() {
        if !(c == ' ' && out.ends_with(' ')) {
            out.push(c);
        }
    }
    match out.strip_circumfix('[', ']').or_else(|| out.strip_circumfix('(', ')')) {
        Some(inner) => inner.to_string(),
        None => out,
    }
}

fn pull_number(t: &str) -> String {
    t.split(|c: char| !c.is_ascii_digit()).find(|s| !s.is_empty()).unwrap_or_default().to_string()
}

fn pull_isbn(t: &str) -> String {
    t.split(|c: char| !(c.is_ascii_digit() || c == 'X' || c == '-')).find(|s| !s.is_empty()).unwrap_or_default().to_string()
}

/// `glueTogether`: the two parts joined by `delim`, or by a space when the first already ends
/// in punctuation.
fn glue(a: Option<String>, b: Option<String>, delim: &str) -> Option<String> {
    let a = a.filter(|s| !s.is_empty());
    let b = b.filter(|s| !s.is_empty());
    match (a, b) {
        (None, None) => None,
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (Some(a), Some(b)) => {
            let ends_punct = a.trim_end().ends_with(['?', ':', ',', '.', '!', ';']);
            Some(if ends_punct { format!("{a} {b}") } else { format!("{a}{delim}{b}") })
        }
    }
}

/// Element children of `n` named `name`.
fn children<'a, 'i>(n: Node<'a, 'i>, name: &'a str) -> impl Iterator<Item = Node<'a, 'i>> + 'a {
    n.children().filter(move |c| c.is_element() && c.tag_name().name() == name)
}

/// `node.textContent`: all the text below it.
fn text_content(n: Node) -> String {
    n.descendants().filter(Node::is_text).filter_map(|d| d.text()).collect()
}

/// Parse a catalogue's XML: a DOCTYPE is allowed and ignored, as the translators' `DOMParser`
/// allows it, but a document that declares an entity is refused. roxmltree expands internal
/// entities in full, so one big entity referenced a few thousand times grows to gigabytes; no
/// catalogue declares any.
fn parse_xml(s: &str) -> Result<roxmltree::Document<'_>, String> {
    if s.contains("<!ENTITY") {
        return Err("the answer declares XML entities, which are refused".into());
    }
    roxmltree::Document::parse_with_options(s, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|e| format!("the answer isn't XML: {e}"))
}

/// The records of a MARCXML document that have data fields; `Err` when it doesn't parse.
pub fn parse(text: &str) -> Result<Vec<Record>, String> {
    let doc = parse_xml(text)?;
    let mut out = Vec::new();
    for r in doc.descendants().filter(|n| n.is_element() && n.tag_name().name() == "record" && n.tag_name().namespace() == Some("http://www.loc.gov/MARC21/slim")) {
        let datafields: Vec<_> = children(r, "datafield").collect();
        if datafields.is_empty() {
            continue;
        }
        let leader = children(r, "leader").map(text_content).collect::<Vec<_>>().join(", ");
        let mut fields = Vec::new();
        for f in datafields {
            let mut subs = Subfields::new();
            for s in children(f, "subfield") {
                let code = s.attribute("code").unwrap_or_default().chars().next();
                // Direct text only; the catalogues' non-sorting marks (C1 controls) removed.
                let text: String = s.children().filter(Node::is_text).filter_map(|c| c.text()).collect::<Vec<_>>().join(", ");
                let text: String = text.chars().filter(|c| !('\u{80}'..='\u{9f}').contains(c)).collect();
                if text.is_empty() {
                    continue;
                }
                let Some(code) = code else { continue };
                match subs.get_mut(&code) {
                    Some(prev) => {
                        prev.push(' ');
                        prev.push_str(&text);
                    }
                    None => {
                        subs.insert(code, text);
                    }
                }
            }
            let tag = f.attribute("tag").unwrap_or_default();
            let tag: u32 = tag.trim().chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
            fields.push((tag, subs));
        }
        out.push(Record { leader, fields });
    }
    Ok(out)
}

/// What a relator code in `$4` makes a creator (`pbl` and `pub` are skipped: not people).
const RELATOR_CODES: &[(&str, &str)] = &[("act", "castMember"), ("asn", "contributor"), ("aut", "author"), ("cmp", "composer"), ("ctb", "contributor"), ("drt", "director"), ("edt", "editor"), ("pbl", "SKIP"), ("prf", "performer"), ("pro", "producer"), ("pub", "SKIP"), ("trl", "translator")];

/// Relator terms in `$e`, in English and some other languages.
const RELATOR_TERMS: &[(&str, &str)] = &[
    ("author", "author"),
    ("joint author", "author"),
    ("yazar", "author"),
    ("auteur", "author"),
    ("autor", "author"),
    ("verfasser", "author"),
    ("editor", "editor"),
    ("ed", "editor"),
    ("eds", "editor"),
    ("edited by", "editor"),
    ("compiler", "editor"),
    ("comp", "editor"),
    ("hrsg", "editor"),
    ("herausgeber", "editor"),
    ("éditeur scientifique", "editor"),
    ("éd", "editor"),
    ("editör", "editor"),
    ("derleyen", "editor"),
    ("hazırlayan", "editor"),
    ("haz", "editor"),
    ("a cura di", "editor"),
    ("curatore", "editor"),
    ("translator", "translator"),
    ("tr", "translator"),
    ("trans", "translator"),
    ("transl", "translator"),
    ("translated by", "translator"),
    ("çeviren", "translator"),
    ("çev", "translator"),
    ("çevirmen", "translator"),
    ("tercüme", "translator"),
    ("mütercim", "translator"),
    ("traducteur", "translator"),
    ("traductrice", "translator"),
    ("traductor", "translator"),
    ("traductora", "translator"),
    ("trad", "translator"),
    ("übersetzer", "translator"),
    ("übers", "translator"),
    ("traduttore", "translator"),
    ("illustrator", "contributor"),
    ("ill", "contributor"),
    ("illus", "contributor"),
];

fn relator_term(term: &str) -> Option<&'static str> {
    let junk = |c: char| c.is_whitespace() || matches!(c, '.' | ',' | ';' | ':' | '(' | ')' | '[' | ']');
    let norm = |s: &str| s.to_lowercase().trim_matches(junk).to_string();
    let lookup = |s: &str| RELATOR_TERMS.iter().find(|(k, _)| *k == s).map(|(_, v)| *v);
    let t = norm(term);
    if let Some(v) = lookup(&t) {
        return Some(v);
    }
    static SPLIT: OnceLock<Regex> = OnceLock::new();
    let split = crate::pattern::re(&SPLIT, r"\s*[,;]\s*|\s+(?:and|ve|et|und)\s+");
    split.split(&t).find_map(|p| lookup(&norm(p)))
}

impl Record {
    /// `record.prototype.translate` for MARC 21.
    pub fn translate(&self) -> Item {
        let ty = match self.leader.chars().nth(6) {
            Some('g') => "film",
            Some('j' | 'i') => "audioRecording",
            Some('e' | 'f') => "map",
            Some('k') => "artwork",
            Some('t' | 'b') => "manuscript",
            _ => "book",
        };
        let mut item = Item::new(ty);
        // A dissertation note without an ISBN: a thesis (with one, a book from a publisher).
        if self.first(502).is_some() && self.first(20).is_none() {
            item.item_type = "thesis".into();
        }
        self.associate(&mut item, 20, "a", "ISBN", Some(pull_isbn));
        self.associate(&mut item, 22, "a", "ISSN", Some(pull_isbn));
        self.associate(&mut item, 41, "a", "language", None);
        let has_100 = self.first(100).is_some();
        for tag in [100, 110, 700, 710, 720] {
            for sub in self.get(tag) {
                let Some(name) = sub.get(&'a') else { continue };
                let code = sub.get(&'4').and_then(|c| RELATOR_CODES.iter().find(|(k, _)| k == c)).map(|(_, v)| *v);
                if code == Some("SKIP") {
                    continue;
                }
                let mut c = match tag {
                    100 | 700 => clean_author(name, "author", true),
                    720 => clean_author(name, "contributor", true),
                    _ => {
                        let junk = |c: char| c.is_whitespace() || matches!(c, '\u{a0}' | '.' | ',' | '/' | '[' | ']' | ':');
                        let n = name.trim_start_matches(junk).trim_end_matches(junk);
                        Creator::institution(Some(first_ws_to_space(n)), "contributor")
                    }
                };
                // A book without a person as main entry: its 700s are likely editors.
                if tag == 700 && !has_100 && item.item_type == "book" {
                    c.kind = "editor".into();
                }
                if let Some(k) = code {
                    c.kind = k.into();
                } else if let Some(k) = sub.get(&'e').and_then(|e| relator_term(e)) {
                    c.kind = k.into();
                }
                item.creators.push(c);
            }
        }
        self.associate(&mut item, 111, "a", "meetingName", None);
        self.associate(&mut item, 711, "a", "meetingName", None);
        if item.item_type == "book" && item.creators.is_empty() {
            // Some LoC records have the author only as the first personal subject.
            if let Some(a) = self.first(600).and_then(|s| s.get(&'a')) {
                item.creators.push(clean_author(a, "author", true));
            }
        }
        for (tag, part) in [(600, "aqtxyzv"), (610, "abxyzv"), (611, "abtxyzv"), (630, "acetxyzv"), (648, "atxyzv"), (650, "axyzv"), (651, "abcxyzv"), (653, "axyzv"), (654, "abcyzv"), (655, "abcxyzv"), (656, "axyzv"), (657, "axyzv"), (658, "ab"), (662, "abcdfgh")] {
            self.tags(&mut item, tag, part);
        }
        // A single summary is the abstract (several become notes, which aren't exported).
        if !item.has("abstractNote") && self.get(520).count() == 1 {
            self.associate(&mut item, 520, "ab", "abstractNote", None);
        }
        let opt = |s: Option<&Subfields>, c: char| s.and_then(|s| s.get(&c)).map(|v| clean(v));
        let t = self.first(245);
        let title = glue(glue(opt(t, 'a'), opt(t, 'b'), ": "), glue(opt(t, 'n'), opt(t, 'p'), ": "), ". ");
        item.set("title", title);
        self.associate(&mut item, 250, "a", "edition", None);
        self.associate(&mut item, 260, "a", "place", None);
        let publisher = if item.item_type == "film" { "distributor" } else { "publisher" };
        self.associate(&mut item, 260, "b", publisher, None);
        self.associate(&mut item, 260, "c", "date", Some(pull_number));
        self.associate(&mut item, 300, "a", "numPages", Some(pull_number));
        self.associate(&mut item, 490, "a", "series", None);
        self.associate(&mut item, 490, "v", "seriesNumber", None);
        self.associate(&mut item, 440, "a", "series", None);
        self.associate(&mut item, 440, "v", "seriesNumber", None);
        if let Some(n) = self.first(35).and_then(|s| s.get(&'a')).and_then(|a| a.strip_prefix("(OCoLC)")) {
            item.set("extra", Some(format!("OCLC: {n}")));
        }
        self.associate(&mut item, 245, "h", "medium", None);
        if matches!(item.get("medium"), Some("electronic resource" | "Elektronische Ressource")) {
            self.associate(&mut item, 856, "u", "url", None);
        }
        // 264 instead of 260.
        if !item.has("place") {
            self.associate(&mut item, 264, "a", "place", None);
        }
        if !item.has("publisher") {
            self.associate(&mut item, 264, "b", "publisher", None);
        }
        if !item.has("date") {
            self.associate(&mut item, 264, "c", "date", Some(pull_number));
        }
        // German (MAB-like) fields.
        if !item.has("place") {
            self.associate(&mut item, 410, "a", "place", None);
        }
        if !item.has("publisher") {
            self.associate(&mut item, 412, "a", "publisher", None);
        }
        if !item.has("title") {
            self.associate(&mut item, 331, "a", "title", None);
        }
        if !item.has("title") {
            self.associate(&mut item, 1300, "a", "title", None);
        }
        if !item.has("date") {
            self.associate(&mut item, 425, "a", "date", Some(pull_number));
        }
        if !item.has("date") {
            self.associate(&mut item, 595, "a", "date", Some(pull_number));
        }
        for tag in [104, 800] {
            for sub in self.get(tag) {
                if let Some(a) = sub.get(&'a').filter(|a| !a.is_empty()) {
                    item.creators.push(clean_author(&clean(a), "author", true));
                }
            }
        }
        // Spanish.
        if !item.has("title") {
            self.associate(&mut item, 200, "a", "title", None);
        }
        if !item.has("place") {
            self.associate(&mut item, 210, "a", "place", None);
        }
        if !item.has("publisher") {
            self.associate(&mut item, 210, "c", "publisher", None);
        }
        if !item.has("date") {
            self.associate(&mut item, 210, "d", "date", None);
        }
        // `capitalizeTitle` with Zotero's default (no title case): white space and " : ".
        if let Some(t) = item.get("title") {
            let t = trim_internal(t).replace(" : ", ": ");
            item.set("title", Some(t));
        }
        if let Some(sub) = self.first(335) {
            let t = format!("{}: {}", item.get("title").unwrap_or("undefined"), sub.get(&'a').map_or("undefined", String::as_str));
            item.set("title", Some(t));
        }
        for id in self.get(24) {
            if id.get(&'2').map(String::as_str) == Some("doi") {
                item.set("DOI", id.get(&'a').cloned());
            }
        }
        if let Some(c) = self.first(773) {
            self.container(&mut item, c);
        }
        // Books without an author: their contributors are editors.
        if item.item_type == "book" && !item.creators.iter().any(|c| c.kind == "author") {
            for c in &mut item.creators {
                if c.kind == "contributor" {
                    c.kind = "editor".into();
                }
            }
        }
        item
    }

    /// The host item (773): a book section, conference paper or journal article in it.
    fn container(&self, item: &mut Item, c: &Subfields) {
        let g = |k: char| c.get(&k).cloned();
        match g('7').as_deref() {
            Some("nnam") => item.item_type = "bookSection".into(),
            Some("nnas") => item.item_type = "journalArticle".into(),
            Some("m2am") => item.item_type = "conferencePaper".into(),
            _ if g('t').is_some() && g('z').is_some() => item.item_type = "bookSection".into(),
            _ if g('t').is_some() => item.item_type = "journalArticle".into(),
            _ => {}
        }
        let re = cached;
        let publication = g('t');
        if item.item_type == "bookSection" || item.item_type == "conferencePaper" {
            if let Some(info) = g('d') {
                item.set("place", Some(re(r":.+").replace(&info, "").into_owned()));
                if let Some(m) = re(r":\s*(.+),\s*\d{4}").captures(&info) {
                    item.set("publisher", Some(m[1].to_string()));
                }
                if let Some(m) = re(r",\s*(\d{4})").captures(&info) {
                    item.set("date", Some(m[1].to_string()));
                }
            }
            if let Some(p) = &publication {
                let title = re(r"\..*").replace(p, "").into_owned();
                item.set(if item.item_type == "bookSection" { "bookTitle" } else { "proceedingsTitle" }, Some(title));
                if let Some(m) = re(r"Edited by\s+(.+)\.?").captures(p) {
                    for e in re(r"\s+and\s+|\s*,\s*|\s*;\s*").split(&m[1]) {
                        item.creators.push(clean_author(e, "editor", false));
                    }
                }
            }
            if let Some(pages) = g('g') {
                let range = re(r"[ps]\.\s*(\d+(-\d+)?)").captures(&pages).or_else(|| re(r"(\d+-\d+)").captures(&pages));
                if let Some(m) = range {
                    item.set("pages", Some(m[1].to_string()));
                }
            }
            if let Some(event) = g('a') {
                item.set("conferenceName", Some(event.replace(['{', '}'], "")));
            }
            item.set("ISBN", g('z'));
        } else {
            if let Some(p) = &publication {
                item.set("publicationTitle", Some(p.trim_end_matches(|c: char| c == '.' || c == ',' || c.is_whitespace()).to_string()));
            }
            item.set("journalAbbreviation", g('p'));
            if let Some(loc) = g('g') {
                // Journals: issue ranges abound, so a bare range needs two digits first.
                let range = re(r"[ps]\.\s*(\d+(-\d+)?)").captures(&loc).or_else(|| re(r"(\d\d+-\d+)").captures(&loc));
                if let Some(m) = range {
                    item.set("pages", Some(m[1].to_string()));
                }
                if let Some(m) = re(r"((Jan(uary)?|Feb(ruary)?|Mar(ch)?|Apr(il)?|May|Jun(e)?|Jul(y)?|Aug(ust)?|Sep(tember)?|Oct(ober)?|Nov(ember)?|Dec(ember)?)\.?\s*)?\d{4}").find(&loc) {
                    item.set("date", Some(m.as_str().to_string()));
                }
                if let Some(m) = re(r"(?i)(?:vol\.|bd\.)\s*(\d+)").captures(&loc) {
                    item.set("volume", Some(m[1].to_string()));
                }
                if let Some(m) = re(r"(?i)(?:vol\.|bd\.)\s*\d+\s*,\s*(?:no\.|nr\.)\s*(\d[\d/]*)").captures(&loc) {
                    item.set("issue", Some(m[1].to_string()));
                }
                if !item.has("volume")
                    && let Some(m) = re(r"(\d+):(\d+)").captures(&loc)
                {
                    item.set("volume", Some(m[1].to_string()));
                    item.set("issue", Some(m[2].to_string()));
                }
                item.set("ISSN", g('x'));
            }
        }
    }
}

/// A pattern compiled once per process and shared (a `Regex` clone is a reference count): the
/// translation above names a dozen, which were compiled again for every record.
fn cached(pattern: &'static str) -> Regex {
    static CACHE: OnceLock<std::sync::Mutex<std::collections::HashMap<&'static str, Regex>>> = OnceLock::new();
    let mut c = CACHE.get_or_init(Default::default).lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    c.entry(pattern).or_insert_with(|| crate::pattern::compile(pattern)).clone()
}
