//! OPAC SBN, the Italian union catalogue, for Italian ISBNs: its search API, then each
//! candidate's MARC 21 record, which the catalogue sends as an HTML list of fields.
//!
//! A port of the search half of Zotero's "OPAC SBN" translator (`OPAC SBN.js`), Copyright ©
//! 2026 Abe Jellinek, part of Zotero, licensed under the GNU Affero General Public License,
//! version 3 or later.

use super::super::{Lookup, encode_uri_component};
use lanti_ref_formats::item::{Item, clean_isbn};
use lanti_ref_formats::marc::{Record, SUBFIELD_DELIMITER};
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

const BASE: &str = "https://opac.sbn.it";

/// `detectSearch`: Italy's groups, 88 (in an ISBN-10 or after 978/979) and 979-12.
pub(super) fn accepts(isbn: &str) -> bool {
    ["88", "97888", "97988", "97912"].iter().any(|p| isbn.starts_with(p))
}

pub(super) fn search(l: &mut Lookup, isbn: &str) -> Option<Item> {
    let body = l.get(&format!("{BASE}/opacmobilegw/search.json?isbn={isbn}"), "application/json")?;
    let json: Value = serde_json::from_str(&body).ok()?;
    let all: Vec<&Value> = json.get("briefRecords").and_then(Value::as_array).map(|a| a.iter().collect()).unwrap_or_default();
    // The search also matches other editions' ISBNs noted on a record: records whose own ISBN
    // is the one asked for come first, when there are any.
    let exact: Vec<&Value> = all.iter().copied().filter(|r| r.get("isbn").and_then(Value::as_str).and_then(|i| clean_isbn(i, false)).as_deref() == Some(isbn)).collect();
    let candidates = if exact.is_empty() { all } else { exact };
    // One book often has several records, some much sparser: the fullest of the first three.
    // Ours skips a candidate whose record can't be had; the translator fails the whole search.
    let mut best: Option<Vec<String>> = None;
    for c in candidates.iter().take(3) {
        let Some(id) = c.get("codiceIdentificativo").and_then(Value::as_str) else { continue };
        let bid = id.trim_prefix("IT\\ICCU\\").replace('\\', "");
        let Some(lines) = fetch_record(l, &bid) else { continue };
        if best.as_ref().is_none_or(|b| lines.len() > b.len()) {
            best = Some(lines);
        }
    }
    let mut item = translate(&best?)?;
    item.base_done();
    item.search_done();
    Some(item)
}

/// The record's fields as lines, `245 10$aEducazione siberiana /$cNicolai Lilin.`: the text of
/// each `<li>` of the HTML the API answers with.
fn fetch_record(l: &mut Lookup, bid: &str) -> Option<Vec<String>> {
    let body = l.get(&format!("{BASE}/o/opac-api/title-marc21?id={}&core=sbn&page=1", encode_uri_component(bid)), "application/json")?;
    let json: Value = serde_json::from_str(&body).ok()?;
    let html = json.get("data")?.get("html")?.as_str().filter(|h| !h.is_empty())?;
    Some(list_items(html))
}

/// `querySelectorAll('li')`'s `textContent`s: the text between each `<li…>` and its `</li>`,
/// tags dropped and character references decoded.
fn list_items(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find("<li") {
        let after = rest.get(i + 3..).unwrap_or_default();
        if !after.starts_with(['>', ' ', '\t', '\n', '/']) {
            rest = after;
            continue;
        }
        let Some((_, body)) = after.split_once('>') else { break };
        let (inner, next) = body.split_once("</li>").unwrap_or((body, ""));
        out.push(text(inner));
        rest = next;
    }
    out
}

/// HTML's text: tags dropped, character references decoded (numbers, the common names and
/// Latin-1's, which is what the catalogue writes: `criminalit&agrave;`).
fn text(html: &str) -> String {
    let mut plain = String::with_capacity(html.len());
    let mut rest = html;
    while let Some((before, after)) = rest.split_once('<') {
        plain.push_str(before);
        rest = after.split_once('>').map_or("", |(_, n)| n);
    }
    plain.push_str(rest);
    let mut out = String::with_capacity(plain.len());
    let mut rest = plain.as_str();
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        match after.split_once(';').filter(|(e, _)| e.len() <= 8).and_then(|(e, n)| entity(e).map(|c| (c, n))) {
            Some((c, next)) => {
                out.push(c);
                rest = next;
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Latin-1's named characters, U+00A0 to U+00FF in order.
const LATIN1: [&str; 96] = [
    "nbsp", "iexcl", "cent", "pound", "curren", "yen", "brvbar", "sect", "uml", "copy", "ordf", "laquo", "not", "shy", "reg", "macr", "deg", "plusmn", "sup2", "sup3", "acute", "micro", "para", "middot", "cedil", "sup1", "ordm", "raquo", "frac14", "frac12", "frac34", "iquest", "Agrave", "Aacute", "Acirc", "Atilde", "Auml", "Aring", "AElig", "Ccedil", "Egrave", "Eacute", "Ecirc", "Euml", "Igrave", "Iacute", "Icirc", "Iuml", "ETH", "Ntilde", "Ograve", "Oacute", "Ocirc", "Otilde", "Ouml", "times", "Oslash", "Ugrave", "Uacute", "Ucirc", "Uuml", "Yacute", "THORN", "szlig", "agrave", "aacute", "acirc", "atilde", "auml", "aring", "aelig", "ccedil", "egrave", "eacute", "ecirc", "euml", "igrave", "iacute", "icirc", "iuml", "eth", "ntilde", "ograve", "oacute", "ocirc", "otilde", "ouml", "divide", "oslash", "ugrave", "uacute", "ucirc", "uuml", "yacute", "thorn", "yuml",
];

fn entity(e: &str) -> Option<char> {
    if let Some(n) = e.strip_prefix('#') {
        let code = match n.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => n.parse().ok()?,
        };
        return char::from_u32(code);
    }
    let named = match e {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "ndash" => '\u{2013}',
        "mdash" => '\u{2014}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "ldquo" => '\u{201c}',
        "rdquo" => '\u{201d}',
        "hellip" => '\u{2026}',
        "euro" => '\u{20ac}',
        _ => {
            let i = LATIN1.iter().position(|n| *n == e)?;
            return char::from_u32(0xa0 + u32::try_from(i).ok()?);
        }
    };
    Some(named)
}

/// The text of each line for `tag`, from after its indicators: `$aTorino :$bEinaudi,$c2010`.
fn fields<'a>(lines: &'a [String], tag: &str) -> Vec<&'a str> {
    lines.iter().filter(|l| l.strip_prefix(tag).is_some_and(|r| r.starts_with(' '))).map(|l| l.get(6..).unwrap_or_default()).collect()
}

/// `$code`'s text in a field line, trimmed.
fn subfield(content: &str, code: char) -> Option<&str> {
    let at = content.find(&format!("${code}"))?;
    let v = content.get(at + 1 + code.len_utf8()..)?;
    Some(v.split('$').next().unwrap_or_default().trim())
}

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    crate::pattern::re(cell, pat)
}

/// `translateRecord`: the lines as a MARC record, translated, then SBN's own corrections.
fn translate(lines: &[String]) -> Option<Item> {
    static FIELD: OnceLock<Regex> = OnceLock::new();
    static BRACKETS: OnceLock<Regex> = OnceLock::new();
    static CODE: OnceLock<Regex> = OnceLock::new();
    let mut record = Record::new("");
    for line in lines {
        if let Some(leader) = line.strip_prefix("LEADER ").filter(|l| !l.is_empty()) {
            record.leader = leader.to_string();
            continue;
        }
        let Some(m) = re(&FIELD, r"^(\d{3}) ..(\$.*)$").captures(line) else { continue };
        // SBN writes square brackets as `\…!`: "Roma \etc.!".
        let content = re(&BRACKETS, r"\\([^\\!$]*)!").replace_all(&m[2], "[$1]");
        let content = re(&CODE, r"\$([a-z0-9])").replace_all(&content, format!("{SUBFIELD_DELIMITER}$1").as_str());
        record.add_field(&m[1], &content);
    }
    let mut item = record.translate().ok()?;
    // A volume of a multipart work links to its parent in 773, which makes it an article to
    // the MARC translator: the leader says it is a book.
    if record.leader.get(6..8) == Some("am") {
        item.item_type = "book".into();
    }
    // Such volumes are titled "8: La Banca d'Italia in Africa", the subtitle joined with a period.
    static NUMBERED: OnceLock<Regex> = OnceLock::new();
    static SUBTITLE: OnceLock<Regex> = OnceLock::new();
    if !fields(lines, "773").is_empty()
        && let Some(t) = item.get("title")
        && re(&NUMBERED, r"^\d+: ").is_match(t)
    {
        let t = re(&NUMBERED, r"^\d+: ").replace(t, "");
        let t = re(&SUBTITLE, r"\. (\p{Ll})").replace(&t, ": $1").into_owned();
        item.set("title", Some(t));
    }
    static ETC: OnceLock<Regex> = OnceLock::new();
    if let Some(p) = item.get("place") {
        let p = re(&ETC, r"\s*\[etc\.?\]").replace(p, "").into_owned();
        item.set("place", Some(p));
    }
    // SBN puts series in 830, whose $a may repeat with the series' body: the first only.
    if !item.has("series")
        && let Some(series) = fields(lines, "830").first()
    {
        item.set("series", subfield(series, 'a'));
        if let Some(n) = subfield(series, 'v').filter(|n| !n.is_empty()) {
            item.set("seriesNumber", Some(n));
        }
    }
    static SERIES_END: OnceLock<Regex> = OnceLock::new();
    if let Some(s) = item.get("series") {
        let s = re(&SERIES_END, r"\s*[;,.:]$").replace(s, "").into_owned();
        item.set("series", Some(s));
    }
    // 700s without a relator code come out as authors, though they are often translators or
    // editors: the statement of responsibility (245$c) tells.
    let responsibility = fields(lines, "245").first().and_then(|f| subfield(f, 'c')).unwrap_or_default().to_string();
    static EDITOR: OnceLock<Regex> = OnceLock::new();
    static TRANSLATOR: OnceLock<Regex> = OnceLock::new();
    for field in fields(lines, "700") {
        if subfield(field, '4').is_some() {
            continue;
        }
        let last = subfield(field, 'a').unwrap_or_default().split(',').next().unwrap_or_default().trim();
        if last.is_empty() {
            continue;
        }
        let Some(creator) = item.creators.iter_mut().find(|c| c.last.as_deref() == Some(last)) else { continue };
        let statement = responsibility.split(';').find(|s| s.contains(last)).unwrap_or_default();
        creator.kind = if re(&EDITOR, r"(?i)\bcura\b|\bedit").is_match(statement) {
            "editor"
        } else if re(&TRANSLATOR, r"(?i)\btrad").is_match(statement) {
            "translator"
        } else {
            "contributor"
        }
        .into();
    }
    Some(item)
}
