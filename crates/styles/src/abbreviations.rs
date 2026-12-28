//! A journal's name in short, for an entry that doesn't have it: from MEDLINE's list, else word by
//! word as ISO 4 has them. A port of Zotero's `Zotero.Cite.getAbbreviation` (`cite.js`), Copyright ©
//! 2009 Center for History and New Media, George Mason University, licensed under the GNU Affero
//! General Public License, version 3 or later. The table is Zotero's: MEDLINE's titles, and the words of
//! the ISSN International Centre's List of Title Word Abbreviations (`NOTICE.txt`).

use crate::pack::unpack;
use regex::Regex;
use std::sync::LazyLock;

/// Titles, and words after a `~`, with their short forms. A word ending in `-` stands for all that
/// begin so; one with nothing after it is left out. 41,000 of them, in
/// order, to be looked up by halving.
static TABLE: LazyLock<Vec<(&'static str, &'static str)>> = LazyLock::new(|| {
    let mut all: Vec<_> = LINES.lines().filter_map(|l| l.split_once('\t')).collect();
    // They come sorted: this only looks.
    all.sort_unstable();
    all
});

static LINES: LazyLock<String> = LazyLock::new(|| {
    let bytes = unpack(include_bytes!("../journals.br")).unwrap_or_default();
    String::from_utf8(bytes).unwrap_or_default()
});

/// What says nothing in a title: small words and marks.
static NOTHING: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)(?:(?:and|et|y|und|l[ae]|the)(?-u:\b)|[ld]'(?:(?-u:\b)|$))|[\x21-\x2C./\x3A-\x40\x5B-\x60\x7B-\x7E]").ok());

fn find(long: &str) -> Option<&'static str> {
    let at = TABLE.binary_search_by_key(&long, |(l, _)| l).ok()?;
    TABLE.get(at).map(|(_, short)| *short)
}

fn word(w: &str) -> Option<&'static str> {
    find(&format!("~{w}"))
}

fn capital(w: &str) -> String {
    let mut c = w.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

pub fn shorten(title: &str) -> Option<String> {
    let title = NOTHING.as_ref()?.replace_all(title, "");
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some(whole) = find(&title.to_lowercase()) {
        return Some(whole.to_owned());
    }
    // Words, and what is between them.
    let mut words: Vec<(&str, &str)> = title.split_inclusive([' ', '-']).map(|w| w.strip_suffix([' ', '-']).map_or((w, ""), |b| (b, w.get(b.len()..).unwrap_or_default()))).collect();
    if words.len() < 2 {
        return None;
    }
    let mut out = String::new();
    let mut j = 0;
    while let Some(&(own, mut gap)) = words.get(j) {
        let low = own.to_lowercase();
        let mut exact = true;
        let plural = low.strip_suffix('s').and_then(|one| word(one).filter(|short| !short.is_empty() || low.chars().count() <= 3));
        let mut short = word(&low).or(plural);
        if short.is_none() && let Some(&(next, after)) = words.get(j + 1) {
            short = word(&format!("{low}{gap}{}", next.to_lowercase()));
            if short.is_some() {
                words.remove(j + 1);
                gap = after;
            }
        }
        if short.is_none() {
            exact = false;
            short = low.char_indices().rev().map(|(i, c)| i + c.len_utf8()).find_map(|end| word(&format!("{}-", low.get(..end)?)));
        }
        let len = own.chars().count();
        // Nothing longer in its place, a capital letter stays (`Part A`), and so does the last word
        // (`Clim. Past`).
        let kept = match short {
            None => true,
            Some("") => j > 0 && len == 1 && own != low || j + 1 == words.len(),
            Some(s) => !exact && len <= s.chars().count(),
        };
        out.push_str(&capital(if kept { own } else { short.unwrap_or_default() }));
        out.push_str(gap);
        j += 1;
    }
    Some(out.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty())
}
