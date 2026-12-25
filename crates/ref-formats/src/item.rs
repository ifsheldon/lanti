//! A Zotero item as the translators build it, the clean-up Zotero's translate framework applies
//! when one is completed, and the utilities the translators call (`ZU.cleanAuthor`,
//! `ZU.capitalizeName`, `ZU.cleanISBN`, `Zotero.Date.strToDate`...).
//!
//! Derived from Zotero's translate framework (`translate.js`: `Sandbox.Base._itemDone`,
//! `Sandbox.Web._itemDone`, `Sandbox.Search._itemDone`, `_cleanTitle`), its utilities
//! (`utilities.js`, `date.js`, `utilities_item.js`: `itemToAPIJSON`, `itemToLegacyExportFormat`)
//! and `cachedTypes.js`. Copyright © 2009 Center for History and New Media, George Mason
//! University, Fairfax, Virginia, USA; Copyright © 2021 Corporation for Digital Scholarship.
//! Licensed under the GNU Affero General Public License, version 3 or later.

use super::schema::ITEM_TYPES;
use regex::Regex;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::OnceLock;

/// One creator. `last` alone (or `single`) is a one-field name: an institution.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Creator {
    pub first: Option<String>,
    pub last: Option<String>,
    pub kind: String,
    /// Zotero's `fieldMode: 1`.
    pub single: bool,
}

impl Creator {
    pub fn person(first: Option<String>, last: Option<String>, kind: &str) -> Self {
        Creator { first, last, kind: kind.into(), single: false }
    }

    pub fn institution(name: Option<String>, kind: &str) -> Self {
        Creator { first: None, last: name, kind: kind.into(), single: true }
    }

    /// `Last, First`, or the one of them there is.
    pub(crate) fn name(&self) -> String {
        [&self.last, &self.first].into_iter().flatten().filter(|s| !s.is_empty()).map(String::as_str).collect::<Vec<_>>().join(", ")
    }
}

/// A file an item links to, as an import translator records it (RIS `L1`, a `file` field): a
/// path on the computer the record was exported from, or a URL. Nothing is fetched or opened.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attachment {
    pub title: String,
    /// A path or a URL, as the record gives it.
    pub path: String,
    /// `text/html` for a web page's link; `None` when the record doesn't say.
    pub mime_type: Option<String>,
}

/// A bibliographic record the way Zotero holds one: an item type from Zotero's schema
/// (`journalArticle`, `book`; [`crate::schema::ITEM_TYPES`]), fields by Zotero's names
/// (`title`, `publicationTitle`, `DOI`), creators with their roles, tags (the publisher's
/// keywords), notes, and links to files. Every reader in this crate produces one;
/// [`crate::to_bibtex`] writes one as BibTeX.
///
/// Fields keep the order they were first set in, as a JavaScript object's keys do, because when
/// two fields land on one (`institution` and `publisher` on a report) the first one set wins.
#[derive(Clone, Debug, Default)]
pub struct Item {
    pub item_type: String,
    fields: Vec<(String, String)>,
    pub creators: Vec<Creator>,
    pub tags: Vec<String>,
    /// Notes, as the translator made them: HTML (`<p>…</p>`) or plain text.
    pub notes: Vec<String>,
    pub attachments: Vec<Attachment>,
    /// The record's fields as the source has them, name and value, whether or not the reader
    /// took them: what [`crate::audit`] tells what was passed over from.
    pub source: Vec<(String, String)>,
}

fn some(v: &str) -> Option<&str> {
    (!v.is_empty()).then_some(v)
}

impl Item {
    pub fn new(item_type: &str) -> Self {
        Item { item_type: item_type.into(), ..Default::default() }
    }

    /// Set a field; `None` or empty clears it (the key keeps its place, as in JavaScript).
    pub fn set(&mut self, field: &str, value: Option<impl Into<String>>) {
        let v = value.map_or_default(Into::into);
        match self.fields.iter_mut().find(|(k, _)| k == field) {
            Some(slot) => slot.1 = v,
            None => self.fields.push((field.into(), v)),
        }
    }

    pub fn get(&self, field: &str) -> Option<&str> {
        self.fields.iter().find(|(k, _)| k == field).and_then(|(_, v)| some(v))
    }

    pub fn has(&self, field: &str) -> bool {
        self.get(field).is_some()
    }

    pub fn fields(&self) -> impl Iterator<Item = (&str, &str)> {
        self.fields.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.as_str(), v.as_str()))
    }

    fn map_fields(&mut self, f: impl Fn(&str, &str) -> String) {
        for (k, v) in &mut self.fields {
            *v = f(k, v);
        }
    }

    /// `Sandbox.Base._itemDone`, run by every translator that completes an item, a child's
    /// included: strings trimmed and empty fields dropped, the title cleaned, creators with no
    /// name dropped.
    pub fn base_done(&mut self) {
        self.map_fields(|_, v| js_trim(v).to_string());
        self.fields.retain(|(_, v)| !v.is_empty());
        if let Some(t) = self.get("title").map(str::to_string) {
            let clean = clean_title(&t, &self.item_type);
            self.set("title", Some(clean.clone()));
            if self.get("shortTitle") == Some(clean.as_str()) {
                self.set("shortTitle", None::<String>);
            }
        }
        self.creators.retain(|c| c.first.as_deref().is_some_and(|s| !s.is_empty()) || c.last.as_deref().is_some_and(|s| !s.is_empty()));
    }

    /// `Sandbox.Web._itemDone` for the translator at the top (the search one): a short title
    /// cut at the first colon or question mark, ISBNs validated, made ISBN-13 and deduplicated,
    /// overlong tags dropped. Then the base clean-up. Zotero also adds an access date for a URL;
    /// we never keep one (spec 7: the same identifier gives the same bytes).
    pub fn search_done(&mut self) {
        if !self.has("shortTitle")
            && field_valid("shortTitle", &self.item_type)
            && let Some(title) = self.get("title")
            && let Some(short) = short_title(title)
        {
            self.set("shortTitle", Some(short));
        }
        if let Some(isbn) = self.get("ISBN") {
            let joined = isbn_list(isbn).join(" ");
            self.set("ISBN", Some(joined));
        }
        self.tags.retain(|t| t.encode_utf16().count() <= 255);
        self.base_done();
    }

    /// `itemToAPIJSON`: only the fields the item type has, a base field (`publisher`) stored
    /// under the type's own name for it (`university`) unless that is set already, one-field
    /// creators for those without a first name, unknown creator types as authors.
    pub fn to_api(&self) -> Item {
        self.api(false)
    }

    /// The item as an import saves it (`Item.fromJSON`, field by field in the order they were
    /// set): as [`Item::to_api`], except that a base field set after the type's own field for
    /// it replaces it (a book section's `publicationTitle` after its `bookTitle`), and a creator
    /// given an empty first name keeps its two fields.
    pub fn to_saved(&self) -> Item {
        self.api(true)
    }

    fn api(&self, base_replaces: bool) -> Item {
        let ty = item_type(&self.item_type).map_or("webpage", |t| t.0);
        let mut out = Item::new(ty);
        for (field, val) in self.fields() {
            if !is_field(field) {
                continue;
            }
            if let Some(specific) = specific_for_base(ty, field) {
                if specific != field && (base_replaces || !out.has(specific)) {
                    out.set(specific, Some(val));
                }
                continue;
            }
            if field_valid(field, ty) {
                out.set(field, Some(val));
            }
        }
        for c in &self.creators {
            let first = c.first.clone().filter(|s| !s.is_empty());
            let last = c.last.clone().filter(|s| !s.is_empty());
            if first.is_none() && last.is_none() {
                continue;
            }
            let kind = if is_creator_type(&c.kind) { c.kind.clone() } else { "author".into() };
            // `itemToAPIJSON` makes a creator without a first name a one-field name; saving
            // keeps the two fields as the translator set them (an empty first name).
            let one_field = c.single || (first.is_none() && (!base_replaces || c.first.is_none()));
            out.creators.push(if one_field { Creator { first: None, last: c.last.clone(), kind, single: true } } else { Creator { first: if base_replaces { c.first.clone() } else { first }, last: c.last.clone(), kind, single: false } });
        }
        out.tags = self.tags.iter().filter(|t| !t.is_empty()).cloned().collect();
        out.notes = self.notes.iter().filter(|n| !n.is_empty()).cloned().collect();
        out.attachments.clone_from(&self.attachments);
        out
    }

    /// Add a line to `extra`.
    pub(crate) fn add_extra(&mut self, line: &str) {
        match self.fields.iter_mut().find(|(k, v)| k == "extra" && !v.is_empty()) {
            Some((_, v)) => {
                v.push('\n');
                v.push_str(line);
            }
            None => self.set("extra", Some(line)),
        }
    }

    /// Add `Name: value` to `extra`, where Zotero keeps what an item has no field for; not when it
    /// is there already.
    pub(crate) fn add_extra_named(&mut self, name: &str, value: &str) {
        let line = format!("{name}: {value}");
        if !self.get("extra").is_some_and(|e| e.lines().any(|l| l == line)) {
            self.add_extra(&line);
        }
    }

    /// The value of `extra`'s first line for `name` (`PMID: 123`).
    pub(crate) fn in_extra(&self, name: &str) -> Option<&str> {
        self.get("extra")?.lines().filter_map(|l| l.split_once(':')).find(|(n, _)| n.trim() == name).map(|(_, v)| v.trim())
    }

    /// `extra` for a format with no place for a PubMed number: Zotero's line for each after it.
    pub(crate) fn extra_with_ids(&self) -> String {
        let mut out = self.get("extra").unwrap_or_default().trim().to_string();
        for id in ["PMID", "PMCID"] {
            if let Some(v) = self.get(id)
                && self.in_extra(id) != Some(v)
            {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(id);
                out.push_str(": ");
                out.push_str(v);
            }
        }
        out
    }

    /// The item for a writer: fields under the names its type has for them, as [`Item::to_saved`],
    /// but those its type hasn't are kept, since the other format may have a place for them (a
    /// BibTeX `misc` with pages).
    pub fn to_write(&self) -> Item {
        let mut item = self.clone();
        item.base_done();
        // A reader that knows only authors calls a program's or a patent's so.
        let primary = primary_creator(&item.item_type);
        for c in &mut item.creators {
            if matches!(c.kind.as_str(), "author" | "creator") && !creator_valid_for(&c.kind, &item.item_type) {
                c.kind = primary.to_string();
            }
        }
        let mut out = item.to_saved();
        for (field, v) in item.fields() {
            if !field_or_base_valid(field, &out.item_type) {
                out.set(field, Some(v));
            }
        }
        out
    }

    /// A field as an export translator reads an item in Zotero's legacy export form: by its own
    /// name, or by the base name it stands for (`publisher` for a thesis's `university`).
    pub fn legacy(&self, name: &str) -> Option<&str> {
        self.get(name).or_else(|| specific_for_base(&self.item_type, name).and_then(|s| self.get(s)))
    }
}

/// JavaScript's `String.prototype.trim`: Unicode white space and line terminators, and U+FEFF.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// `Zotero.Translate._cleanTitle`.
fn clean_title(title: &str, item_type: &str) -> String {
    if item_type == "book" || item_type == "bookSection" {
        static R: OnceLock<Regex> = OnceLock::new();
        let r = crate::pattern::re(&R, r"(?i)\s*:\s*a novel\s*$");
        return r.replace(title, "").into_owned();
    }
    title.to_string()
}

/// The short title `Sandbox.Web._itemDone` makes: up to the first colon, then up to and with the
/// first question mark that isn't last; unclosed rich-text tags closed. `None` when neither cut.
fn short_title(title: &str) -> Option<String> {
    let mut t = title.to_string();
    let mut cut = false;
    if let Some(i) = t.find(':') {
        t.truncate(i);
        cut = true;
    }
    if let Some(i) = t.find('?')
        && i + 1 != t.len()
    {
        t.truncate(i + 1);
        cut = true;
    }
    if !cut {
        return None;
    }
    const PAIRS: &[(&str, &str)] = &[("<i>", "</i>"), ("<b>", "</b>"), ("<sub>", "</sub>"), ("<sup>", "</sup>"), ("<span style=\"font-variant:small-caps;\">", "</span>"), ("<span class=\"nocase\">", "</span>")];
    let mut stack: Vec<&str> = Vec::new();
    let mut rest = t.as_str();
    while let Some((_, after)) = rest.split_once('<') {
        let Some((inside, next)) = after.split_once('>') else { break };
        // A tag as written, `<` and `>` around what's inside them.
        let is = |tag: &str| tag.strip_circumfix('<', '>') == Some(inside);
        if let Some((_, close)) = PAIRS.iter().find(|(open, _)| is(open)) {
            stack.push(close);
        } else if stack.last().is_some_and(|c| is(c)) {
            stack.pop();
        }
        rest = next;
    }
    while let Some(close) = stack.pop() {
        t.push_str(close);
    }
    Some(t)
}

pub(crate) fn is_dash(c: char) -> bool {
    matches!(c, '-' | '\u{AD}' | '\u{2010}'..='\u{2015}' | '\u{2043}' | '\u{2212}')
}

pub(crate) fn is_ascii_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The ISBNs in a string, each valid one as ISBN-13, without repeats: the clean-up in
/// `Sandbox.Web._itemDone`. Its pattern, `\b(?:97[89][\s-]*)?(?:\d[\s-]*){9}[\dx](?![-])\b`
/// with any dash for `-`, is matched by hand: an invalid match moves the search on by one
/// character, a valid one past itself.
fn isbn_list(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let sep = |c: char| c.is_whitespace() || is_dash(c);
    // The end of a match starting at `i`, the 978/979 prefix taken first as the pattern does.
    let match_at = |i: usize| -> Option<usize> {
        let body = |mut j: usize| -> Option<usize> {
            for _ in 0..9 {
                if !chars.get(j)?.is_ascii_digit() {
                    return None;
                }
                j += 1;
                while chars.get(j).is_some_and(|&c| sep(c)) {
                    j += 1;
                }
            }
            let c = *chars.get(j)?;
            if !(c.is_ascii_digit() || c == 'x' || c == 'X') {
                return None;
            }
            j += 1;
            if chars.get(j).is_some_and(|&c| is_dash(c)) || chars.get(j).is_some_and(|&c| is_ascii_word(c)) {
                return None;
            }
            Some(j)
        };
        if chars.get(i) == Some(&'9') && chars.get(i + 1) == Some(&'7') && matches!(chars.get(i + 2), Some('8' | '9')) {
            let mut j = i + 3;
            while chars.get(j).is_some_and(|&c| sep(c)) {
                j += 1;
            }
            if let Some(e) = body(j) {
                return Some(e);
            }
        }
        body(i)
    };
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let boundary = i == 0 || !is_ascii_word(chars[i - 1]);
        if boundary && let Some(e) = match_at(i) {
            let m: String = chars[i..e].iter().collect();
            if let Some(valid) = clean_isbn(&m, false) {
                let isbn13 = to_isbn13(&valid);
                if !out.contains(&isbn13) {
                    out.push(isbn13);
                }
                i = e;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// `ZU.cleanISBN`: the first ISBN-10 or ISBN-13 in the string (dashes ignored) whose check digit
/// is right, or with `dont_validate` the first that looks like one.
pub fn clean_isbn(s: &str, dont_validate: bool) -> Option<String> {
    let s: Vec<char> = s.to_uppercase().chars().filter(|&c| !is_dash(c)).collect();
    let at = |i: usize| -> Option<(String, usize)> {
        // `97[89]\s*(?:\d\s*){9}\d` or `(?:\d\s*){9}[\dX]`, each between word boundaries.
        let digits = |mut j: usize, n: usize, last_x: bool| -> Option<(String, usize)> {
            let mut d = String::new();
            for k in 0..n {
                let c = *s.get(j)?;
                let ok = c.is_ascii_digit() || (last_x && k == n - 1 && c == 'X');
                if !ok {
                    return None;
                }
                d.push(c);
                j += 1;
                if k + 1 < n {
                    while s.get(j).is_some_and(|c| c.is_whitespace()) {
                        j += 1;
                    }
                }
            }
            (s.get(j).is_none_or(|&c| !is_ascii_word(c))).then_some((d, j))
        };
        if s.get(i) == Some(&'9') && s.get(i + 1) == Some(&'7') && matches!(s.get(i + 2), Some('8' | '9')) {
            let mut j = i + 3;
            while s.get(j).is_some_and(|c| c.is_whitespace()) {
                j += 1;
            }
            if let Some((d, e)) = digits(j, 10, false) {
                return Some((format!("{}{d}", s[i..i + 3].iter().collect::<String>()), e));
            }
        }
        digits(i, 10, true)
    };
    let mut i = 0;
    while i < s.len() {
        if (i == 0 || !is_ascii_word(s[i - 1]))
            && let Some((isbn, _)) = at(i)
            && (dont_validate || isbn_valid(&isbn))
        {
            return Some(isbn);
        }
        i += 1;
    }
    None
}

fn isbn_valid(isbn: &str) -> bool {
    let d: Vec<u32> = isbn.chars().map(|c| if c == 'X' { 10 } else { c.to_digit(10).unwrap_or(0) }).collect();
    match d.len() {
        10 => d.iter().zip((1..=10u32).rev()).map(|(&x, w)| x * w).sum::<u32>() % 11 == 0,
        13 => d.iter().enumerate().map(|(i, &x)| x * if i % 2 == 1 { 3 } else { 1 }).sum::<u32>() % 10 == 0,
        _ => false,
    }
}

/// `ZU.toISBN13`.
pub fn to_isbn13(isbn: &str) -> String {
    let isbn = clean_isbn(isbn, true).unwrap_or_else(|| isbn.to_string());
    // Counted in characters: when it doesn't clean, the text is the reply's as it came, and a
    // byte slice could fall inside a character.
    let body = if isbn.chars().count() == 13 { isbn.chars().take(12).collect() } else { format!("978{}", isbn.chars().take(9).collect::<String>()) };
    let sum: u32 = body.chars().enumerate().map(|(i, c)| c.to_digit(10).unwrap_or(0) * if i % 2 == 1 { 3 } else { 1 }).sum();
    format!("{body}{}", (10 - sum % 10) % 10)
}

/// A tag in a text: where its `<` is and where it ends (bytes), and its name in lowercase.
struct Tag {
    at: (usize, usize),
    name: String,
    end: bool,
    /// It is one whatever else is there: an end, one that closes itself (`<br/>`), one with an
    /// attribute (`<a href="…">`), or one that HTML has without an end.
    alone: bool,
}

/// The markup in `s`. Zotero's (`<[^>]+>`) takes `p<0.05 and q>3`, `17:15<1661::AID-SIM968>3.0` and
/// `Vec<T>` for tags too, and a DOI that goes through it is another's. No list says which names are
/// tags, as every publisher has its own (`<inf>`, `<ce:italic>`, `<mml:mi>`): one that starts is a
/// tag when its end comes after it.
fn tags(s: &str) -> Vec<Tag> {
    /// HTML's that are written without an end.
    const ALONE: [&str; 12] = ["br", "hr", "img", "wbr", "p", "li", "dt", "dd", "tr", "td", "th", "jats:p"];
    let mut found: Vec<Tag> = s.match_indices('<').filter_map(|(at, _)| {
        let after = s.get(at + 1..)?;
        // One tag doesn't start inside another, so each character is looked at once.
        let len = after.find(['<', '>']).filter(|n| after.get(*n..).is_some_and(|r| r.starts_with('>')))?;
        let inside = after.get(..len)?;
        let (end, body) = inside.strip_prefix('/').map_or((false, inside), |b| (true, b));
        let (name, rest) = body.split_at(body.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(body.len()));
        if !name.starts_with(|c: char| c.is_ascii_alphabetic()) || !name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'-' | b'_' | b'.')) {
            return None;
        }
        // After the name come attributes, or nothing (`<b and c>`).
        let attributes = rest.trim().trim_end_matches('/');
        if !attributes.is_empty() && !attributes.contains('=') {
            return None;
        }
        let name = name.to_ascii_lowercase();
        let alone = end || rest.ends_with('/') || attributes.contains(['"', '\'']) || ALONE.contains(&name.as_str());
        Some(Tag { at: (at, at + 1 + len + 1), name, end, alone })
    }).collect();
    // From the last back, how many ends of each name still have no start.
    let mut ends: HashMap<String, usize> = HashMap::new();
    let mut is = Vec::with_capacity(found.len());
    for t in found.iter().rev() {
        let open = ends.entry(t.name.clone()).or_default();
        let paired = !t.end && *open > 0;
        *open = if t.end { *open + 1 } else { open.saturating_sub(1) };
        is.push(paired || t.alone);
    }
    found.retain(|_| is.pop().unwrap_or_default());
    found
}

/// `Zotero.Utilities.unescapeHTML`: HTML as plain text. Tags go (a `<br>` or the end of a `<p>`
/// as a line break) and so do comments, entities are decoded, and runs of spaces become one. Text
/// without `<` or `&` is returned as it is.
pub fn unescape_html(s: &str) -> String {
    if !s.contains(['<', '&']) {
        return s.to_string();
    }
    let mut text = String::with_capacity(s.len());
    let (mut rest, mut comments) = (s, true);
    let mut tags = tags(s).into_iter().peekable();
    while let Some((before, after)) = rest.split_once('<') {
        text.push_str(before);
        let at = s.len() - after.len() - 1;
        // Those in a comment went with it.
        while tags.next_if(|t| t.at.0 < at).is_some() {}
        rest = if let Some(tag) = tags.next_if(|t| t.at.0 == at) {
            if tag.name == "br" || (tag.name == "p" && tag.end) {
                text.push('\n');
            }
            s.get(tag.at.1..).unwrap_or_default()
        } else if let Some((_, next)) = after.strip_prefix("!--").filter(|_| comments).and_then(|c| c.split_once("-->")) {
            next
        } else {
            // An end that isn't there is looked for once, not from every `<!--`.
            comments &= !after.starts_with("!--");
            text.push('<');
            after
        };
    }
    text.push_str(rest);
    let out = decode_entities(&text);
    let mut collapsed = String::with_capacity(out.len());
    for c in out.chars() {
        if c == ' ' && collapsed.ends_with(' ') {
            continue;
        }
        collapsed.push(c);
    }
    collapsed.trim_end_matches('\n').to_string()
}

/// A note's text as Zotero's HTML; one that has tags is HTML already.
pub(crate) fn note_html(s: String) -> String {
    if !tags(&s).is_empty() {
        return s;
    }
    format!("<p>{}</p>", s.replace("\n\n", "</p><p>").replace('\n', "<br/>").replace('\t', "&nbsp;&nbsp;&nbsp;&nbsp;").replace("  ", "&nbsp;&nbsp;"))
}

/// HTML's character references as their characters: any number, and the names of [`entity`]. One it
/// doesn't know stays as it is.
pub fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        // Only as far as an entity goes: to the end of the text for each `&` is quadratic.
        let end = after.bytes().take(11).position(|b| b == b';');
        let decoded = end.and_then(|n| Some((entity(after.get(..n)?)?, after.get(n + 1..)?)));
        match decoded {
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

/// An HTML entity's character: any number, the common names and Latin-1's.
fn entity(e: &str) -> Option<char> {
    if let Some(n) = e.strip_prefix('#') {
        let code = match n.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => n.parse().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match e {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "ndash" => '\u{2013}',
        "mdash" => '\u{2014}',
        "hellip" => '\u{2026}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "ldquo" => '\u{201c}',
        "rdquo" => '\u{201d}',
        "euro" => '\u{20ac}',
        _ => {
            let i = LATIN1.iter().position(|n| *n == e)?;
            return char::from_u32(0xa0 + u32::try_from(i).ok()?);
        }
    })
}

/// `ZU.trimInternal`: white space runs as one space, the ends trimmed.
pub fn trim_internal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for w in s.split(|c: char| c.is_whitespace() || c == '\u{feff}').filter(|w| !w.is_empty()) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

/// `ZU.capitalizeName`: a part of a name written all in capitals or all in lowercase gets a
/// capital at its start and after any non-letter (`O'NEAL` → `O'Neal`, `van` → `Van`); mixed
/// case is left alone.
pub fn capitalize_name(s: &str) -> String {
    s.split(' ')
        .map(|part| {
            if part.to_uppercase() != part && part.to_lowercase() != part {
                return part.to_string();
            }
            let mut out = String::new();
            let mut prev_letter = false;
            for c in part.to_lowercase().chars() {
                if c.is_alphabetic() && !prev_letter {
                    out.extend(c.to_uppercase());
                } else {
                    out.push(c);
                }
                prev_letter = c.is_alphabetic();
            }
            out
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `ZU.cleanAuthor`: punctuation trimmed, split into first and last name (at the comma with
/// `use_comma`, else before the last word that starts with a letter), initials given periods.
pub fn clean_author(author: &str, kind: &str, use_comma: bool) -> Creator {
    let junk = |c: char| c.is_whitespace() || matches!(c, '\u{a0}' | '.' | ',' | '/' | '[' | ']' | ':');
    let a = author.trim_start_matches(junk).trim_end_matches(junk);
    // Only the first run of white space becomes one space, as in Zotero.
    let a = first_ws_to_space(a);
    let caps = |c: char| c.is_ascii_uppercase() || ('\u{400}'..='\u{42f}').contains(&c);
    let (mut first, last): (Option<String>, String) = if use_comma {
        let a = add_space_after_first_period(&a);
        let mut parts = split_comma(&a);
        if parts.len() > 1 {
            let last = parts.remove(0);
            (Some(parts.remove(0)), last)
        } else {
            (None, a)
        }
    } else {
        let chars: Vec<char> = a.chars().collect();
        let mut end = chars.len();
        // `lastIndexOf(" ", space - 1)` until the last name starts with a letter (an empty one
        // counts: JavaScript tests the string "undefined"); `None` is its -1.
        loop {
            let space = chars[..end].iter().rposition(|&c| c == ' ');
            let last: String = chars[space.map_or(0, |s| s + 1)..].iter().collect();
            let first: String = chars[..space.unwrap_or(0)].iter().collect();
            match space {
                Some(s) if s > 0 && !last.chars().next().is_none_or(char::is_alphabetic) => end = s,
                _ => break (Some(first), last),
            }
        }
    };
    if let Some(f) = &first
        && !f.is_empty()
        && f.chars().all(caps)
        && f.chars().count() < 4
        && (f.chars().count() == 1 || last.to_uppercase() != last)
    {
        first = Some(f.chars().map(|c| format!("{c}.")).collect::<Vec<_>>().join(" "));
    }
    if let Some(f) = first.as_deref().filter(|f| !f.is_empty()) {
        let names = f.trim_start_matches(|c: char| c.is_whitespace() || c == '.').trim_end_matches(|c: char| c.is_whitespace() || c == ',');
        let names = match names.split_once(|c: char| is_dash(c) || c == '\u{2e3a}' || c == '\u{2e3b}') {
            Some((head, after)) => format!("{}-{}", head.trim_end(), after.trim_start()),
            None => names.to_string(),
        };
        let initial = |p: &str| {
            let p = p.trim_prefix('-');
            let mut it = p.chars();
            it.next().is_some_and(caps) && it.next().is_none()
        };
        let mut out = String::new();
        for p in split_names(&names) {
            out.push_str(&p);
            if initial(&p) {
                out.push('.');
            }
            out.push(' ');
        }
        first = Some(out.replace(" -", "-").trim().to_string());
    }
    Creator { first, last: Some(last), kind: kind.into(), single: false }
}

/// Only the first run of white space made one space (`replace(/[\s\u00A0]+/, ' ')`; U+00A0 is
/// white space to `char::is_whitespace` too).
pub fn first_ws_to_space(s: &str) -> String {
    match s.split_once(char::is_whitespace) {
        Some((head, rest)) => format!("{head} {}", rest.trim_start()),
        None => s.to_string(),
    }
}

/// `author.replace(/\.([^ ])/, ". $1")`: the first period followed by something else than a space.
fn add_space_after_first_period(s: &str) -> String {
    let b: Vec<char> = s.chars().collect();
    for i in 0..b.len().saturating_sub(1) {
        if b[i] == '.' && b[i + 1] != ' ' {
            let mut out: String = b[..=i].iter().collect();
            out.push(' ');
            out.extend(&b[i + 1..]);
            return out;
        }
    }
    s.to_string()
}

/// `split(/[,،] ?/)`.
fn split_comma(s: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == ',' || c == '،' {
            if it.peek() == Some(&' ') {
                it.next();
            }
            out.push(String::new());
        } else if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out
}

/// `split(/(?:[\s\.]+|(?=-))/)` with JavaScript's rules for an empty match.
fn split_names(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let sep = |c: char| c.is_whitespace() || c == '.';
    let mut out = Vec::new();
    let (mut p, mut q) = (0, 0);
    while q < chars.len() {
        let e = if sep(chars[q]) {
            let mut e = q;
            while e < chars.len() && sep(chars[e]) {
                e += 1;
            }
            Some(e)
        } else if chars[q] == '-' {
            Some(q)
        } else {
            None
        };
        match e {
            Some(e) if e != p => {
                out.push(chars[p..q].iter().collect());
                p = e;
                q = p;
            }
            _ => q += 1,
        }
    }
    out.push(chars[p..].iter().collect());
    out
}

/// What `Zotero.Date.strToDate` reads from a date: the year and the month (0-based), in the
/// en-US locale the framework runs in. Only these two are used (BibTeX's `year` and `month`, an
/// ISO date for a preprint).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Date {
    pub year: Option<String>,
    pub month: Option<u32>,
    pub day: Option<u32>,
}

impl Date {
    /// Whether the year, the month and the day say all of `date`, the text they were read from:
    /// `2019/2020`, `Spring 2020` and `c. 1999` have more. An empty part (`2020-00-00`) and a
    /// clock's time are nothing more.
    pub fn says_all(&self, date: &str) -> bool {
        static CLOCK: OnceLock<Regex> = OnceLock::new();
        let date = run_together(date).unwrap_or_else(|| date.to_string());
        let date = crate::pattern::re(&CLOCK, r"[T ]\d{1,2}:\d{2}[^ ]*").replace(&date, "");
        let mut left = [self.year.clone(), self.month.map(|m| (m + 1).to_string()), self.day.map(|n| n.to_string())];
        let mut month_named = false;
        date.split(|c: char| !c.is_alphanumeric()).flat_map(|w| w.split(['年', '月', '日'])).filter(|w| !w.is_empty()).all(|w| {
            let bare = w.trim_start_matches('0');
            if let Some(slot) = left.iter_mut().find(|p| p.as_deref().is_some_and(|p| p == w || p == bare)) {
                *slot = None;
                return true;
            }
            let word = w.to_lowercase();
            let is_month = !month_named && self.month.and_then(|m| MONTHS_SHORT.get(usize::try_from(m).ok()?)).is_some_and(|m| word.starts_with(m));
            month_named |= is_month;
            is_month || bare.is_empty() || matches!(word.as_str(), "st" | "nd" | "rd" | "th")
        })
    }
}

pub(crate) const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// BibTeX's names for them, and how a date's words are known for a month's.
pub(crate) const MONTHS_SHORT: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

/// A date without anything between its parts (`20050315`), which Zotero finds no year in, as
/// `2005-03-15`.
pub(crate) fn run_together(s: &str) -> Option<String> {
    static R: OnceLock<Regex> = OnceLock::new();
    let c = crate::pattern::re(&R, r"^([0-9]{4})(0[1-9]|1[0-2])(0[1-9]|[12][0-9]|3[01])$").captures(s)?;
    Some(format!("{}-{}-{}", &c[1], &c[2], &c[3]))
}

/// `Zotero.Date.strToDate`: first a numeric `y-m-d`, `m/y` or `m/d/y` reading of the whole string;
/// failing that a year, an English month name and a day found anywhere in it.
pub fn str_to_date(s: &str) -> Date {
    static SLASH: OnceLock<Regex> = OnceLock::new();
    static YEAR: OnceLock<Regex> = OnceLock::new();
    static MONTH: OnceLock<Regex> = OnceLock::new();
    static DAY: OnceLock<Regex> = OnceLock::new();
    let slash = crate::pattern::re(&SLASH, r"^(.*?)(?-u:\b)([0-9]{1,4})(?:([\-/.年])([0-9]{1,2}))?(?:([\-/.月])([0-9]{1,4}))?((?:(?-u:\b)|[^0-9]).*?)$");
    let year_re = crate::pattern::re(&YEAR, r"(?i)^(.*?)(?-u:\b)((?:circa |around |about |c\.? ?)?[0-9]{1,4}(?: ?B\.? ?C\.?(?: ?E\.?)?| ?C\.? ?E\.?| ?A\.? ?D\.?)|[0-9]{3,4})(?-u:\b)(.*?)$");
    // Put together only when it is compiled: once, not for every date read.
    let month_re = MONTH.get_or_init(|| crate::pattern::compile(&format!(r"(?i)(.*)(?:^|[^\p{{L}}])({})[^ ]*(?: (.*)$|$)", MONTHS_SHORT.join("|"))));
    let day_re = crate::pattern::re(&DAY, r"(?i)(?-u:\b)([0-9]{1,2})(?-u:\b)(.*)");
    let s = trim_internal(s);
    let mut date = Date::default();
    if s.is_empty() {
        return date;
    }
    let s = run_together(&s).unwrap_or(s);
    let mut parts: Vec<String> = Vec::new();
    let m = slash.captures(&s);
    let g = |m: &regex::Captures, i: usize| m.get(i).map(|x| x.as_str().to_string());
    let sane = m.as_ref().is_some_and(|m| {
        let (s3, s5) = (g(m, 3), g(m, 5));
        let seps = s5.is_none() || s3.is_none() || s3 == s5 || (s3.as_deref() == Some("年") && s5.as_deref() == Some("月"));
        let all = m.get(2).is_some() && m.get(4).is_some() && m.get(6).is_some();
        let whole = g(m, 1).unwrap_or_default().is_empty() && g(m, 7).unwrap_or_default().is_empty();
        seps && (all || whole)
    });
    if sane && let Some(m) = m.as_ref() {
        let (m2, m3, m4, m6) = (g(m, 2).unwrap_or_default(), g(m, 3), g(m, 4), g(m, 6));
        let (year, month, day);
        if m2.len() == 3 || m2.len() == 4 || m3.as_deref() == Some("年") {
            (year, month, day) = (Some(m2), m4, m6);
        } else if m4.is_none() && m6.is_some() {
            (year, month, day) = (m6, Some(m2), None);
        } else {
            // en-US: month first.
            (year, month, day) = (m6, Some(m2), m4);
        }
        let long_year = year.as_ref().is_some_and(|y| y.len() > 2);
        let mut y: Option<i64> = year.as_ref().and_then(|y| y.parse().ok()).filter(|&y| y != 0);
        let mut d: Option<u32> = day.as_ref().and_then(|d| d.parse().ok()).filter(|&d| d != 0);
        let mut mo: Option<u32> = month.as_ref().and_then(|x| x.parse().ok()).filter(|&x| x != 0);
        if let Some(x) = mo
            && x > 12
        {
            (mo, d) = (d, Some(x));
        }
        if mo.is_none_or(|x| x <= 12) && d.is_none_or(|x| x <= 31) {
            if let Some(yy) = y
                && yy < 100
                && !long_year
            {
                // Two-digit years: this century up to this year, the last one after.
                let this = this_year();
                let two = this % 100;
                let century = this - two;
                y = Some(if yy <= two { century + yy } else { century - 100 + yy });
            }
            date.year = y.map(|y| y.to_string());
            date.month = mo.map(|x| x - 1);
            date.day = d;
            parts.push(g(m, 1).unwrap_or_default());
            parts.push(g(m, 7).unwrap_or_default());
        } else {
            parts.push(s.clone());
        }
    } else {
        parts.push(s.clone());
    }
    if date.year.is_none() {
        for i in 0..parts.len() {
            if let Some(m) = year_re.captures(&parts[i]) {
                date.year = g(&m, 2);
                let (a, b) = (g(&m, 1).unwrap_or_default(), g(&m, 3).unwrap_or_default());
                parts.splice(i..=i, [a, b]);
                break;
            }
        }
    }
    if date.month.is_none() {
        for i in 0..parts.len() {
            if let Some(m) = month_re.captures(&parts[i]) {
                let name = g(&m, 2).unwrap_or_default().to_lowercase();
                date.month = MONTHS_SHORT.iter().position(|x| *x == name).and_then(|p| u32::try_from(p).ok());
                let (a, b) = (g(&m, 1).unwrap_or_default(), g(&m, 3).unwrap_or_default());
                parts.splice(i..=i, [a, b]);
                break;
            }
        }
    }
    if date.day.is_none() {
        for p in &parts {
            if let Some(m) = day_re.captures(p)
                && let Some(d) = g(&m, 1).and_then(|d| d.parse::<u32>().ok())
                && d <= 31
            {
                date.day = Some(d);
                break;
            }
        }
    }
    date
}

/// Days since 1970 as a year, a month and a day: Howard Hinnant's `civil_from_days`.
pub fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, doy - (153 * mp + 2) / 5 + 1)
}

/// The current year (UTC), from the system clock.
fn this_year() -> i64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    civil(secs.div_euclid(86_400)).0
}

/// `Zotero.Date.strToISO`: `YYYY`, `YYYY-MM` or `YYYY-MM-DD`; `None` without a year.
pub fn str_to_iso(s: &str) -> Option<String> {
    let d = str_to_date(s);
    let y = d.year?;
    let mut out = format!("{y:0>4}");
    if let Some(m) = d.month {
        write!(out, "-{:02}", m + 1).ok()?;
        if let Some(day) = d.day {
            write!(out, "-{day:02}").ok()?;
        }
    }
    Some(out)
}

/// `ZU.cleanDOI`: the DOI in the string, without a trailing bracket that closes one before it.
pub fn clean_doi(s: &str) -> Option<String> {
    let s = if s.starts_with("http:") || s.starts_with("https:") { percent_decode(s).unwrap_or_else(|| s.to_string()) } else { s.to_string() };
    let s = match (s.find("%3C"), s.find("%3E")) {
        (Some(a), Some(b)) if a < b => s.replace("%3C", "<").replace("%3E", ">"),
        _ => s,
    };
    // `10(?:\.[0-9]{4,})?\/[^\s]*[^\s\.,]`
    let b = s.as_bytes();
    let mut start = 0;
    while let Some(i) = s.get(start..).and_then(|t| t.find("10")).map(|i| i + start) {
        let mut j = i + 2;
        if b.get(j) == Some(&b'.') {
            let k = b[j + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
            if k >= 4 {
                j += 1 + k;
            }
        }
        if b.get(j) == Some(&b'/') {
            let rest = s.get(j + 1..).unwrap_or_default();
            let run: &str = rest.split(char::is_whitespace).next().unwrap_or_default();
            let run = run.trim_end_matches(['.', ',']);
            if !run.is_empty() {
                let mut doi = format!("{}/{run}", s.get(i..j).unwrap_or_default());
                if let Some(close) = doi.chars().last().filter(|c| matches!(c, ']' | ')' | '}')) {
                    let open = match close {
                        ']' => '[',
                        ')' => '(',
                        _ => '{',
                    };
                    let before = s.get(..i).unwrap_or_default();
                    // `None` (not there) orders before any place, as -1 does in the translator.
                    if before.rfind(open) > before.rfind(close) {
                        doi.pop();
                    }
                }
                return Some(doi);
            }
        }
        start = i + 1;
    }
    None
}

/// `%XX` escapes decoded, as JavaScript's `decodeURIComponent`; `None` when they aren't valid UTF-8
/// or are malformed.
pub fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            // Digits only: `from_str_radix` alone would take a sign (`%+1`).
            let hex = s.get(i + 1..i + 3).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

// The schema's tables, looked up.

/// Whether a field's value is a date, of any kind an item type has.
pub fn is_date_field(name: &str) -> bool {
    matches!(name, "date" | "accessDate" | "originalDate" | "filingDate" | "issueDate" | "priorityDate" | "dateEnacted" | "dateDecided")
}

pub fn item_type(name: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    ITEM_TYPES.iter().find(|t| t.0 == name)
}

fn type_fields(ty: &str) -> impl Iterator<Item = (&'static str, Option<&'static str>)> {
    item_type(ty).into_iter().flat_map(|t| t.1.split(' ')).filter(|f| !f.is_empty()).map(|f| match f.split_once('>') {
        Some((f, b)) => (f, Some(b)),
        None => (f, None),
    })
}

/// `Zotero.ItemFields.isValidForType`: the type has this field under this name.
pub fn field_valid(field: &str, ty: &str) -> bool {
    type_fields(ty).any(|(f, _)| f == field)
}

/// The type has this field, or one of its own that stands for it as a base field.
pub(crate) fn field_or_base_valid(field: &str, ty: &str) -> bool {
    field_valid(field, ty) || specific_for_base(ty, field).is_some()
}

/// `getFieldIDFromTypeAndBase`: the type's own field standing for base field `base`.
fn specific_for_base(ty: &str, base: &str) -> Option<&'static str> {
    type_fields(ty).find(|(_, b)| *b == Some(base)).map(|(f, _)| f)
}

/// The base field a type's own field stands for (`publisher` for a thesis's `university`), or the
/// field itself when it stands for none.
pub fn base_field<'a>(ty: &str, field: &'a str) -> &'a str {
    type_fields(ty).find(|(f, _)| *f == field).and_then(|(_, b)| b).unwrap_or(field)
}

/// A field Zotero knows (any type's, or a base field).
fn is_field(name: &str) -> bool {
    ITEM_TYPES.iter().any(|t| t.1.split(' ').any(|f| f == name || f.split_once('>').is_some_and(|(a, b)| a == name || b == name)))
}

fn is_creator_type(name: &str) -> bool {
    ITEM_TYPES.iter().any(|t| t.2.split(' ').any(|c| c == name))
}

/// The type's primary creator type (`author`, `programmer`...).
pub fn primary_creator(ty: &str) -> &'static str {
    item_type(ty).and_then(|t| t.2.split(' ').next()).unwrap_or("author")
}

pub fn creator_valid_for(kind: &str, ty: &str) -> bool {
    item_type(ty).is_some_and(|t| t.2.split(' ').any(|c| c == kind))
}
