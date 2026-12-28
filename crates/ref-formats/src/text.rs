//! Text as the translators tidy it: white space, dashes, a title's capitals, short page ranges.
//!
//! Derived from Zotero's utilities (`utilities.js`), Copyright © 2009 Center for History and New
//! Media, George Mason University, Fairfax, Virginia, USA; and from the NCBI PubMed translator's
//! page ranges as the MEDLINE/nbib translator copies them (Copyright © 2014-15 Sebastian Karcher).
//! Licensed under the GNU Affero General Public License, version 3 or later.

use crate::pattern::re;
use regex::Regex;
use std::sync::OnceLock;

/// JavaScript's `String.prototype.trim`: Unicode white space and line terminators, and U+FEFF.
pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

pub(crate) fn is_dash(c: char) -> bool {
    matches!(c, '-' | '\u{AD}' | '\u{2010}'..='\u{2015}' | '\u{2043}' | '\u{2212}')
}

pub(crate) fn is_ascii_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `ZU.trimInternal`: white space runs as one space, the ends trimmed.
pub(crate) fn trim_internal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for w in s.split(|c: char| c.is_whitespace() || c == '\u{feff}').filter(|w| !w.is_empty()) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

/// White space runs, line breaks too, as one space; the ends trimmed.
pub fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for w in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

/// Which of `new` each of `old` is: as many as can be, in order (their longest common subsequence).
/// Where there are too many to compare, only those the two begin and end with.
pub(crate) fn in_common<T: PartialEq>(old: &[T], new: &[T]) -> Vec<Option<usize>> {
    const MOST: usize = 4_000_000;
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let (a, b) = (&old[head..], &new[head..]);
    let tail = a.iter().rev().zip(b.iter().rev()).take_while(|(a, b)| a == b).count();
    let (a, b) = (&a[..a.len() - tail], &b[..b.len() - tail]);
    let mut out: Vec<Option<usize>> = (0..head).map(Some).chain(a.iter().map(|_| None)).chain((new.len() - tail..new.len()).map(Some)).collect();
    if a.len().saturating_mul(b.len()) > MOST {
        return out;
    }
    let w = b.len() + 1;
    // How many the rest of each have in common.
    let mut common = vec![0u32; (a.len() + 1) * w];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            common[i * w + j] = if a[i] == b[j] { common[(i + 1) * w + j + 1] + 1 } else { common[(i + 1) * w + j].max(common[i * w + j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            out[head + i] = Some(head + j);
            (i, j) = (i + 1, j + 1);
        } else if common[(i + 1) * w + j] >= common[i * w + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// Only the first run of white space made one space (`replace(/[\s\u00A0]+/, ' ')`; U+00A0 is
/// white space to `char::is_whitespace` too).
pub(crate) fn first_ws_to_space(s: &str) -> String {
    match s.split_once(char::is_whitespace) {
        Some((head, rest)) => format!("{head} {}", rest.trim_start()),
        None => s.to_string(),
    }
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

/// `ZU.capitalizeTitle` as a translator sees it: Zotero's `capitalizeTitles` preference is off by
/// default, so without `force` only white space is tidied and ` : ` made `: `; with it, words are
/// put in title case (a word already in mixed case is kept, unless the whole string is in
/// capitals; short function words are lowercase except first, last or after `:`, `?` or `!`).
pub(crate) fn capitalize_title(s: &str, force: bool) -> String {
    let s = trim_internal(s).replace(" : ", ": ");
    if !force || s.is_empty() {
        return s;
    }
    const SKIP: &[&str] = &["but", "or", "yet", "so", "for", "and", "nor", "a", "an", "the", "at", "by", "from", "in", "into", "of", "on", "to", "with", "up", "down", "as"];
    let delim = |c: char| matches!(c, ' ' | '/' | '-' | '\u{AD}' | '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{2E3A}' | '\u{2E3B}');
    // HTML tags come out first and go back at the same places (in characters) afterwards.
    let mut tags: Vec<(usize, String)> = Vec::new();
    let mut cleaned = String::with_capacity(s.len());
    let mut rest = s.as_str();
    while let Some((before, after)) = rest.split_once('<') {
        let Some((inside, next)) = after.split_once('>').filter(|(inside, _)| !inside.is_empty()) else {
            cleaned.push_str(before);
            cleaned.push('<');
            rest = after;
            continue;
        };
        cleaned.push_str(before);
        tags.push((cleaned.chars().count() + tags.iter().map(|(_, t)| t.chars().count()).sum::<usize>(), format!("<{inside}>")));
        rest = next;
    }
    cleaned.push_str(rest);
    // `split(/([ \/-…])/)`: words and the single delimiters between them, in turn.
    let mut words: Vec<String> = vec![String::new()];
    for c in cleaned.chars() {
        if delim(c) {
            words.push(c.to_string());
            words.push(String::new());
        } else if let Some(w) = words.last_mut() {
            w.push(c);
        }
    }
    let all_caps = cleaned.to_uppercase() == cleaned;
    let last = words.len() - 1;
    let mut previous: Option<usize> = None;
    for i in 0..words.len() {
        let w = words[i].clone();
        let mut chars = w.chars();
        let is_delim = chars.next().is_some_and(delim) && chars.next().is_none();
        if w.is_empty() || is_delim {
            continue;
        }
        let lower = w.to_lowercase();
        if all_caps || w == lower {
            // `replace(/[^a-zA-Z]+/, "")`: the first run of other characters only.
            let key = match lower.split_once(|c: char| !c.is_ascii_alphabetic()) {
                Some((head, after)) => format!("{head}{}", after.trim_start_matches(|c: char| !c.is_ascii_alphabetic())),
                None => lower.clone(),
            };
            let after_colon = previous.and_then(|p| words[p].chars().last()).is_some_and(|c| matches!(c, ':' | '?' | '!'));
            words[i] = if SKIP.contains(&key.as_str()) && i != 0 && i != last && !after_colon {
                lower
            } else {
                let punct = w.chars().take_while(|&c| matches!(c, '\'' | '"' | '¡' | '¿' | '“' | '‘' | '„' | '«') || c.is_whitespace()).count();
                let n = if punct > 0 { punct + 1 } else { 1 };
                let head: String = w.chars().take(n).collect();
                let tail: String = w.chars().skip(n).collect();
                format!("{}{}", head.to_uppercase(), tail.to_lowercase())
            };
        }
        previous = Some(i);
    }
    let mut out: String = words.concat();
    for (at, tag) in tags {
        let byte = out.char_indices().nth(at).map_or(out.len(), |(b, _)| b);
        out.insert_str(byte, &tag);
    }
    out
}

/// Page ranges written short (`1234-56`) made whole (`1234-1256`), as NCBI's PubMed translator
/// does: every range with `all` (MEDLINE), only the first without (OVID). The MEDLINE loop keeps
/// only the last expansion, each built on the original text, and moves its search on as if the
/// text had grown: both kept, as Zotero gives it. `None` when nothing changed.
pub(crate) fn expand_page_ranges(pages: &str, all: bool) -> Option<String> {
    static R: OnceLock<Regex> = OnceLock::new();
    let range = re(&R, r"([0-9]+)-([0-9]+)");
    let mut out = None;
    let mut from = 0;
    while let Some(m) = pages.get(from..).and_then(|rest| range.captures(rest)) {
        let (Some(whole), Some(start), Some(end)) = (m.get(0), m.get(1), m.get(2)) else { break };
        let (at, len) = (from + whole.start(), whole.len());
        from = at + len;
        let (start, end) = (start.as_str(), end.as_str());
        if let Some(head) = start.len().checked_sub(end.len()).filter(|&d| d > 0).and_then(|d| start.get(..d)) {
            let new_range = format!("{start}-{head}{end}");
            from += new_range.len() - len;
            out = Some(format!("{}{new_range}{}", pages.get(..at).unwrap_or_default(), pages.get(at + len..).unwrap_or_default()));
        }
        if !all {
            break;
        }
        while from < pages.len() && !pages.is_char_boundary(from) {
            from += 1;
        }
    }
    out
}
