//! An item to one BibTeX entry, as Zotero's BibTeX export writes it with UTF-8 output, notes
//! (one `annote` field), no files and full journal names.
//!
//! A port of the export half of Zotero's "BibTeX" translator (`BibTeX.js`), "Copyright (C)
//! 2019 CHNM, Simon Kornblith, Richard Karnesky and Emiliano heyns". Licensed under the GNU Affero
//! General Public License, version 3 or later. The citation key it makes is kept only as a
//! placeholder: ingest gives every item its own (spec 4.1).

use super::bibtex::{Entry, Field, Part, Value, is_key};
use super::item::{Item, MONTHS_SHORT, clean_doi, primary_creator, str_to_date};
use regex::Regex;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

const TYPES: &[(&str, &str)] = &[
    ("book", "book"),
    ("bookSection", "incollection"),
    ("journalArticle", "article"),
    ("magazineArticle", "article"),
    ("newspaperArticle", "article"),
    ("thesis", "phdthesis"),
    ("letter", "misc"),
    ("manuscript", "unpublished"),
    ("patent", "patent"),
    ("interview", "misc"),
    ("film", "misc"),
    ("artwork", "misc"),
    ("webpage", "misc"),
    ("conferencePaper", "inproceedings"),
    ("report", "techreport"),
];

/// BibTeX field → Zotero field, written in this order first.
pub const FIELDS: &[(&str, &str)] = &[
    ("address", "place"),
    ("chapter", "section"),
    ("edition", "edition"),
    ("type", "type"),
    ("series", "series"),
    ("title", "title"),
    ("volume", "volume"),
    ("copyright", "rights"),
    ("isbn", "ISBN"),
    ("issn", "ISSN"),
    ("shorttitle", "shortTitle"),
    ("url", "url"),
    ("doi", "DOI"),
    ("abstract", "abstractNote"),
    ("nationality", "country"),
    ("language", "language"),
    ("assignee", "assignee"),
];

/// The Zotero fields that share BibTeX's `number`: the first the item has is written.
pub const NUMBERS: [&str; 4] = ["reportNumber", "issue", "seriesNumber", "patentNumber"];

/// Fields whose capitals are protected with braces.
const CASE_PROTECTED: &[&str] = &["title", "type", "shorttitle", "booktitle", "series"];

/// `Extra` lines that are identifiers BibTeX has fields for.
const EXTRA_IDS: &[(&str, &str)] = &[("DOI", "doi"), ("LCCN", "lccn"), ("MR", "mrnumber"), ("Zbl", "zmnumber"), ("PMID", "pmid"), ("PMCID", "pmcid")];

use crate::pattern::re;

/// `escapeSpecialCharacters`: LaTeX's special characters escaped; a brace gets an invisible
/// partner (`\vphantom`) so it balances, and the partners are dropped again where the text's
/// own braces already pair up.
///
/// The translator drops the partners with a regex in a loop, `\\vphantom{\\}}((?:.(?!\\vphantom
/// {\\}}))*)\\vphantom{\\{}` → `$1` until it stops matching: the first `{` whose partner can
/// reach a `}`'s without passing another `{` or a line break pairs with the last such `}`. That
/// is a stack per line: a run of `}` (no `{` between) pairs its last ones with the `{` still
/// open, innermost first. One pass, the same output as the loop (which was quadratic: 4 s for
/// a 20 KB title of `{`s then `}`s).
pub fn escape(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut paired = vec![false; chars.len()];
    let mut open: Vec<usize> = Vec::new();
    let mut run: Vec<usize> = Vec::new();
    let flush = |open: &mut Vec<usize>, run: &mut Vec<usize>, paired: &mut [bool]| {
        let k = run.len().min(open.len());
        for &i in &run[run.len() - k..] {
            paired[i] = true;
        }
        for i in open.drain(open.len() - k..) {
            paired[i] = true;
        }
        run.clear();
    };
    for (i, c) in chars.iter().enumerate() {
        match c {
            '{' => {
                flush(&mut open, &mut run, &mut paired);
                open.push(i);
            }
            '}' => run.push(i),
            '\n' | '\r' | '\u{2028}' | '\u{2029}' => {
                flush(&mut open, &mut run, &mut paired);
                open.clear();
            }
            _ => {}
        }
    }
    flush(&mut open, &mut run, &mut paired);
    let mut out = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        match c {
            '|' => out.push_str("{\\textbar}"),
            '<' => out.push_str("{\\textless}"),
            '>' => out.push_str("{\\textgreater}"),
            '~' => out.push_str("{\\textasciitilde}"),
            '^' => out.push_str("{\\textasciicircum}"),
            '\\' => out.push_str("{\\textbackslash}"),
            '{' if paired[i] => out.push_str("\\{"),
            '{' => out.push_str("\\{\\vphantom{\\}}"),
            '}' if paired[i] => out.push_str("\\}"),
            '}' => out.push_str("\\vphantom{\\{}\\}"),
            '#' | '$' | '%' | '&' | '_' => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out
}

/// Braces around words with capitals, except a first word whose only capital is its first
/// letter: `(.)\b([\p{L}\d]*\p{Lu}[\p{L}\d]*)|^([\p{L}\d]+\p{Lu}[\p{L}\d]*)` → `$1{$2$3}`, with
/// JavaScript's ASCII-only `\b`.
fn protect_caps(s: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(.)(?-u:\b)([\p{L}\d]*\p{Lu}[\p{L}\d]*)|^([\p{L}\d]+\p{Lu}[\p{L}\d]*)").replace_all(s, "$1{$2$3}").into_owned()
}

/// `mapHTMLmarkup`: Zotero's rich-text tags (already escaped to `{\textless}i{\textgreater}`)
/// as LaTeX.
fn map_html(s: &str) -> String {
    static I: OnceLock<Regex> = OnceLock::new();
    static B: OnceLock<Regex> = OnceLock::new();
    static SUP: OnceLock<Regex> = OnceLock::new();
    static SUB: OnceLock<Regex> = OnceLock::new();
    static SC1: OnceLock<Regex> = OnceLock::new();
    static SC2: OnceLock<Regex> = OnceLock::new();
    let s = re(&I, r"\{\\textless\}i\{\\textgreater\}(.+?)\{\\textless\}/i\{\\textgreater\}").replace_all(s, "\\textit{$1}");
    let s = re(&B, r"\{\\textless\}b\{\\textgreater\}(.+?)\{\\textless\}/b\{\\textgreater\}").replace_all(&s, "\\textbf{$1}");
    let s = re(&SUP, r"\{\\textless\}sup\{\\textgreater\}(.+?)\{\\textless\}/sup\{\\textgreater\}").replace_all(&s, "$$^{\\textrm{$1}}$$");
    let s = re(&SUB, r"\{\\textless\}sub\{\\textgreater\}(.+?)\{\\textless\}/sub\{\\textgreater\}").replace_all(&s, "$$_{\\textrm{$1}}$$");
    let s = re(&SC1, r#"\{\\textless\}span\sstyle="small-caps"\{\\textgreater\}(.+?)\{\\textless\}/span\{\\textgreater\}"#).replace_all(&s, "\\textsc{$1}");
    re(&SC2, r"\{\\textless\}sc\{\\textgreater\}(.+?)\{\\textless\}/sc\{\\textgreater\}").replace_all(&s, "\\textsc{$1}").into_owned()
}

/// How a field's value is written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    /// LaTeX's special characters escaped, capitals protected where that applies.
    Text,
    /// LaTeX already, or an identifier: as it is.
    Raw,
}

/// `writeField`: the value escaped (not a URL or DOI), capitals protected where that applies,
/// rich text mapped. False when it can't be the field's value as it is: an identifier whose
/// braces don't pair would end the field early and start others (`x}, eprint = {…`). A URL's are
/// percent-encoded instead (they aren't valid in one raw).
fn field(e: &mut Entry, name: &str, value: &str, how: How) -> bool {
    if value.is_empty() {
        return true;
    }
    let verbatim = matches!(name, "url" | "doi" | "file" | "lccn");
    let mut v = value.to_string();
    if name == "url" {
        v = v.replace('{', "%7B").replace('}', "%7D");
    } else if how == How::Text && !verbatim {
        v = escape(&v);
        if CASE_PROTECTED.contains(&name) {
            v = protect_caps(&v);
        }
    }
    if !matches!(name, "url" | "doi" | "file") {
        v = map_html(&v);
    }
    if !balanced(&v) {
        return false;
    }
    e.set(name, v);
    true
}

/// Every `}` closes a `{` before it, and every `{` is closed: the value stays one BibTeX field.
fn balanced(s: &str) -> bool {
    let mut depth = 0usize;
    for c in s.chars() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => return false,
            '}' => depth -= 1,
            _ => {}
        }
    }
    depth == 0
}

/// Whether two values name the same record of `name`'s: a DOI with or without its address, in
/// any case; any other as written.
fn same_id(name: &str, a: &str, b: &str) -> bool {
    let plain = |s: &str| if name == "doi" { clean_doi(s) } else { None }.unwrap_or_else(|| s.trim().to_string());
    plain(a).eq_ignore_ascii_case(&plain(b))
}

/// `parseExtraFields`: each line, and its `Field: value` split when it has one.
fn extra_lines(extra: &str) -> Vec<(String, Option<(String, String)>)> {
    extra
        .split(['\r', '\n'])
        .filter(|l| !l.is_empty())
        .map(|raw| {
            let line = raw.trim();
            let kv = line.split_once(':').filter(|(k, _)| k.chars().count() > 1).map(|(k, v)| (k.trim().to_string(), v.trim().to_string()));
            (raw.to_string(), kv)
        })
        .collect()
}

/// The translator's citation key: the item's own (`citationKey`), else `%a_%t_%y`: first
/// creator's last name, first title word that isn't an article or a small preposition, year;
/// folded to ASCII.
fn cite_key(item: &Item) -> String {
    // `buildCiteKey`: the item's own key first. One BibTeX couldn't parse back as a key (a
    // space, a comma, a brace) is made as if there were none.
    if let Some(k) = item.get("citationKey").filter(|k| is_key(k)) {
        return k.to_string();
    }
    static BANNED: OnceLock<Regex> = OnceLock::new();
    let banned = re(&BANNED, r#"(?-u:\b)(a|an|the|some|from|on|in|to|of|do|with|der|die|das|ein|eine|einer|eines|einem|einen|un|une|la|le|l'|les|el|las|los|al|uno|una|unos|unas|de|des|del|d')(\s+|(?-u:\b))|(</?(i|b|sup|sub|sc|span style="small-caps"|span)>)"#);
    let a = item.creators.first().and_then(|c| c.last.clone()).filter(|l| !l.is_empty()).map_or_else(|| "noauthor".to_string(), |l| l.to_lowercase().replace(' ', "_").replace(',', ""));
    let t = item.get("title").map_or_else(|| "notitle".to_string(), |t| banned.replace_all(&t.to_lowercase(), "").split_whitespace().next().unwrap_or_default().to_string());
    let y = item.get("date").and_then(|d| str_to_date(d).year).filter(|y| y.starts_with(|c: char| c.is_ascii_digit())).unwrap_or_else(|| "nodate".into());
    let key = format!("{a}_{t}_{y}").to_lowercase();
    let folded: String = key.nfd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect();
    folded.chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "!$&*+-./:;<>?[]^_`|".contains(*c)).collect()
}

/// The item's entry. A field is there once, whatever the item says twice: a second value for an
/// identifier (a DOI of its own and another in `extra`) stays a line of `note`.
pub fn bibtex(item: &Item) -> Entry {
    let mut ty = TYPES.iter().find(|(z, _)| *z == item.item_type).map_or("misc", |(_, b)| b).to_string();
    let mut thesis_type_cleared = false;
    if ty == "phdthesis" {
        static T: OnceLock<Regex> = OnceLock::new();
        let t = item.legacy("type").map(|t| re(&T, r"[\s.]+|thesis|unpublished").replace_all(&t.to_lowercase(), "").into_owned());
        if t.is_some_and(|t| ["master", "masters", "master's", "ms", "msc", "ma"].contains(&t.as_str())) {
            ty = "mastersthesis".into();
            thesis_type_cleared = true;
        }
    }
    let mut out = Entry::new(&ty, &cite_key(item));
    for (bib, zotero) in FIELDS {
        if *zotero == "type" && thesis_type_cleared {
            continue;
        }
        if let Some(v) = item.legacy(zotero) {
            field(&mut out, bib, v, How::Text);
        }
    }
    for (bib, zotero) in [("pmid", "PMID"), ("pmcid", "PMCID")] {
        if let Some(v) = item.legacy(zotero) {
            field(&mut out, bib, v, How::Raw);
        }
    }
    if let Some(n) = NUMBERS.iter().find_map(|f| item.get(f)) {
        field(&mut out, "number", n, How::Text);
    }
    if let Some(p) = item.legacy("publicationTitle") {
        let name = if matches!(item.item_type.as_str(), "bookSection" | "conferencePaper") { "booktitle" } else { "journal" };
        field(&mut out, name, p, How::Text);
    }
    if let Some(p) = item.legacy("publisher") {
        let name = match item.item_type.as_str() {
            "thesis" => "school",
            "report" => "institution",
            _ => "publisher",
        };
        field(&mut out, name, p, How::Text);
    }
    if !item.creators.is_empty() {
        let primary = primary_creator(&item.item_type);
        let (mut author, mut editor, mut translator, mut collaborator) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for c in &item.creators {
            let last = c.last.clone().unwrap_or_default();
            let mut s = match c.first.as_deref().filter(|f| !f.is_empty()) {
                Some(first) => {
                    // A suffix after a comma (`Jr.`) goes before the first name.
                    static SPLIT: OnceLock<Regex> = OnceLock::new();
                    let mut parts: Vec<&str> = re(&SPLIT, r"\s*,!?\s*").split(first).collect();
                    parts.rotate_left(1);
                    format!("{last}, {}", parts.join(", "))
                }
                None => last,
            };
            s = escape(&s);
            if c.single {
                s = format!("{{{s}}}");
            } else {
                static AND: OnceLock<Regex> = OnceLock::new();
                s = re(&AND, r"(?i) (and) ").replace_all(&s, " {$1} ").into_owned();
            }
            match c.kind.as_str() {
                "editor" | "seriesEditor" => editor.push(s),
                "translator" => translator.push(s),
                k if k == primary => author.push(s),
                _ => collaborator.push(s),
            }
        }
        for (name, list) in [("author", author), ("editor", editor), ("translator", translator), ("collaborator", collaborator)] {
            if !list.is_empty() {
                field(&mut out, name, &list.join(" and "), How::Raw);
            }
        }
    }
    if let Some(d) = item.get("date") {
        let date = str_to_date(d);
        match date.year {
            Some(y) => {
                if let Some(m) = date.month {
                    out.fields.push(Field { name: "month".into(), value: Value { parts: vec![Part::Macro(MONTHS_SHORT[m as usize % 12].into())] } });
                }
                field(&mut out, "year", &y, How::Text);
            }
            // `in press`, `n.d.`: what is said in the year's place (the translator leaves it out).
            // Digits there would be read as a year, and `19` (of `[19--?]`) isn't one.
            None if d.contains(char::is_alphabetic) => {
                field(&mut out, "year", d, How::Text);
            }
            None => {}
        }
    }
    if let Some(extra) = item.get("extra") {
        let mut rest = Vec::new();
        for (raw, kv) in extra_lines(extra) {
            let id = kv.as_ref().and_then(|(k, v)| EXTRA_IDS.iter().find(|(z, _)| z == k).map(|(_, b)| (*b, v.as_str()))).filter(|(_, v)| !v.is_empty());
            let kept = id.is_some_and(|(bib, v)| match out.get(bib) {
                Some(have) => same_id(bib, &have.latex(), v),
                None => field(&mut out, bib, v, How::Raw),
            });
            if !kept {
                rest.push(raw);
            }
        }
        field(&mut out, "note", &rest.join("\n"), How::Text);
    }
    if !item.tags.is_empty() {
        field(&mut out, "keywords", &item.tags.join(", "), How::Text);
    }
    // The translator writes an `annote` field for each note (its "Export Notes" option); a
    // BibTeX entry can't hold a field twice (`ref.bib` refuses it), so they are one field, a
    // blank line between notes. The lookups never make notes: their entries are unchanged.
    if !item.notes.is_empty() {
        let notes: Vec<String> = item.notes.iter().map(|n| super::item::unescape_html(n)).filter(|n| !n.is_empty()).collect();
        field(&mut out, "annote", &notes.join("\n\n"), How::Text);
    }
    if let Some(p) = item.legacy("pages") {
        static DASH: OnceLock<Regex> = OnceLock::new();
        field(&mut out, "pages", &re(&DASH, r"[-\u{2012}-\u{2015}\u{2053}]+").replace_all(p, "--"), How::Text);
    }
    out
}
