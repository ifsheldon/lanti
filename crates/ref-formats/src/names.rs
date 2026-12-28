//! Author and editor lists: `and`-separated names, each "Family, Given", "von Family, Jr,
//! Given" or "Given von Family"; a name wholly in braces is an organisation, kept whole; a
//! Chinese name written without a space ("张三") is split after its surname (two characters
//! for the compound surnames).
//!
//! And one name of another format's record, as its translator splits it: `ZU.cleanAuthor` and
//! `ZU.capitalizeName`, derived from Zotero's utilities (`utilities.js`), Copyright © 2009 Center
//! for History and New Media, George Mason University, Fairfax, Virginia, USA. Licensed under the
//! GNU Affero General Public License, version 3 or later.

mod typed;
pub use typed::{retyped, shown};

use crate::item::Creator;
use crate::latex;
use crate::text::{first_ws_to_space, is_dash};

/// A name of a list, taken apart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Person {
    /// Given names or their initials.
    pub given: String,
    /// Particles before the family name: "van", "de la".
    pub von: String,
    /// The family name, or an organisation's whole name.
    pub family: String,
    /// "Jr", "III".
    pub suffix: String,
}

/// Surnames of two characters; any other Chinese name's surname is its first character.
const COMPOUND_SURNAMES: &[&str] = &[
    "欧阳", "司马", "上官", "诸葛", "东方", "皇甫", "尉迟", "公孙", "慕容", "长孙", "宇文", "司徒", "夏侯", "令狐", "端木", "万俟", "单于", "澹台", "公冶", "轩辕", "呼延", "南宫", "闻人", "东郭", "西门", "百里", "钟离", "宗政", "濮阳", "太史", "申屠", "歐陽", "司馬", "諸葛", "東方", "長孫", "夏侯",
];

/// Whether `c` is a Chinese character.
#[doc(hidden)]
pub fn is_han(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2EBEF | 0x30000..=0x323AF | 0x3007)
}

impl Person {
    /// How it reads: "Ashish Vaswani", "Ludwig van Beethoven", "张三".
    pub fn display(&self) -> String {
        if self.family.chars().next().is_some_and(is_han) && self.given.chars().all(|c| is_han(c) || c.is_whitespace()) {
            return format!("{}{}", self.family, self.given);
        }
        let mut s = String::new();
        for part in [&self.given, &self.von, &self.family] {
            if !part.is_empty() {
                if !s.is_empty() {
                    s.push(' ');
                }
                s.push_str(part);
            }
        }
        if !self.suffix.is_empty() {
            s.push_str(", ");
            s.push_str(&self.suffix);
        }
        s
    }

    /// How a list by family name has it: "van Beethoven, Ludwig", "Doe, Jr., Jane".
    pub fn family_first(&self) -> String {
        let family = if self.von.is_empty() { self.family.clone() } else { format!("{} {}", self.von, self.family) };
        [family.as_str(), &self.suffix, &self.given].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
    }

    /// Everything search should match: the display name and "Family, Given".
    pub fn search_text(&self) -> String {
        format!("{} {}, {}", self.display(), self.family, self.given)
    }
}

/// Split `s` at depth-0 occurrences of what `is_sep` accepts (as whole words for `and`).
fn split_depth0(s: &str, mut at: impl FnMut(&str, usize) -> Option<usize>) -> Vec<&str> {
    let b = s.as_bytes();
    let (mut out, mut depth, mut start, mut i) = (Vec::new(), 0i32, 0, 0);
    while i < b.len() {
        match b[i] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ if depth == 0 => {
                if let Some(len) = at(s, i) {
                    // `at` matches at ASCII bytes (white space, a comma), boundaries both.
                    out.push(s.get(start..i).unwrap_or_default());
                    i += len;
                    start = i;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    out.push(s.get(start..).unwrap_or_default());
    out
}

/// The names of an `author` or `editor` value (LaTeX, as in the file). "and others" is dropped.
pub fn parse(latex_text: &str) -> Vec<Person> {
    split(latex_text).into_iter().map(person).collect()
}

/// Whether the names end with "and others".
pub fn and_others(latex_text: &str) -> bool {
    let t = latex_text.trim_end().as_bytes();
    t.len() > 7 && t[t.len() - 6..].eq_ignore_ascii_case(b"others") && t[t.len() - 7].is_ascii_whitespace() && t[..t.len() - 7].trim_ascii_end().to_ascii_lowercase().ends_with(b" and")
}

/// The same names, each as it is written.
pub fn split(latex_text: &str) -> Vec<&str> {
    // Where the white space looked at last ends: once for all of it, or 40 KB of blanks are looked
    // through from each of them.
    let mut looked = 0;
    let names = split_depth0(latex_text, |s, i| {
        let b = s.as_bytes();
        // " and " with any white space around, any case.
        if i < looked || !b[i].is_ascii_whitespace() {
            return None;
        }
        let rest = s.get(i..)?;
        let trimmed = rest.trim_start();
        let lead = rest.len() - trimmed.len();
        looked = i + lead;
        // Compared as bytes: `trimmed` is the author's text, and byte 3 may fall inside a
        // character (`Šť`), where a `str` slice would panic.
        let t = trimmed.as_bytes();
        if t.len() > 3 && t[..3].eq_ignore_ascii_case(b"and") && t[3].is_ascii_whitespace() {
            Some(lead + 3)
        } else {
            None
        }
    });
    // A name with no word in it (empty, or only ties: `~`) is no name.
    names.iter().map(|n| n.trim()).filter(|n| !n.bytes().all(is_word_break) && !n.eq_ignore_ascii_case("others")).collect()
}

/// What separates a name's words: white space and the tie.
fn is_word_break(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'~')
}

/// Whether a name word starts lowercase (a "von" particle), looking past braces' contents.
fn is_lower_word(w: &str) -> bool {
    if w.starts_with('{') {
        return false;
    }
    // `\v{S}tefan`: the command's name isn't the word's.
    if w.starts_with('\\') {
        return latex::clean(w).chars().find(|c| c.is_alphabetic()).is_some_and(char::is_lowercase);
    }
    w.chars().find(|c| c.is_alphabetic()).is_some_and(char::is_lowercase)
}

fn words(s: &str) -> Vec<&str> {
    split_depth0(s, |s, i| is_word_break(s.as_bytes()[i]).then_some(1)).into_iter().filter(|w| !w.is_empty()).collect()
}

fn join_clean(ws: &[&str]) -> String {
    match ws {
        [w] => latex::clean(w),
        _ => latex::clean(&ws.join(" ")),
    }
}

/// Whether a name's last word comes after the family name. `V` may be an initial.
pub(crate) fn is_suffix(w: &str) -> bool {
    matches!(w, "Jr" | "Jr." | "Sr" | "Sr." | "II" | "III" | "IV")
}

/// Takes a suffix off a name's words when at least `left` of them are left.
fn pop_suffix(ws: &mut Vec<&str>, left: usize) -> Option<String> {
    if ws.len() > left { ws.pop_if(|w| is_suffix(w)).map(str::to_string) } else { None }
}

/// Split "von Last" words: leading lowercase words are the particles (never all of them).
fn von_last(ws: &[&str]) -> (String, String) {
    let n = ws.iter().take(ws.len().saturating_sub(1)).take_while(|w| is_lower_word(w)).count();
    (join_clean(&ws[..n]), join_clean(&ws[n..]))
}

fn person(name: &str) -> Person {
    let sections: Vec<&str> = split_depth0(name, |s, i| (s.as_bytes()[i] == b',').then_some(1)).into_iter().map(str::trim).collect();
    match sections.len() {
        1 => {
            let mut ws = words(name);
            // `Martin Luther King Jr.`, whose family name BibTeX takes to be `Jr.`.
            if let Some(suffix) = pop_suffix(&mut ws, 2) {
                return Person { suffix, ..person(&ws.join(" ")) };
            }
            if ws.len() == 1 {
                let w = ws[0];
                if w.starts_with('{') && w.ends_with('}') {
                    // An organisation: "{World Health Organization}".
                    return Person { family: latex::clean(w), ..Person::default() };
                }
                let clean = latex::clean(w);
                if clean.chars().count() >= 2 && clean.chars().all(is_han) {
                    let sur = COMPOUND_SURNAMES.iter().find(|s| clean.starts_with(**s) && clean.chars().count() > 2).map_or_else(|| clean.chars().next().map_or_default(String::from), std::string::ToString::to_string);
                    return Person { given: clean.strip_prefix(sur.as_str()).unwrap_or_default().to_string(), family: sur, ..Person::default() };
                }
                return Person { family: clean, ..Person::default() };
            }
            // "Given von Last": von runs from the first lowercase word to the last one before the
            // final word.
            if let [family, given] = ws.as_slice()
                && [family, given].iter().all(|w| w.chars().all(is_han))
            {
                // `张 三`: in Chinese the family name is first.
                return Person { family: (*family).to_string(), given: (*given).to_string(), ..Person::default() };
            }
            let last = ws.len() - 1;
            match ws[..last].iter().position(|w| is_lower_word(w)) {
                Some(first_von) => {
                    let last_von = (first_von..last).rev().find(|&k| is_lower_word(ws[k])).unwrap_or(first_von);
                    Person { given: join_clean(&ws[..first_von]), von: join_clean(&ws[first_von..=last_von]), family: join_clean(&ws[last_von + 1..]), suffix: String::new() }
                }
                None => Person { given: join_clean(&ws[..last]), family: join_clean(&ws[last..]), ..Person::default() },
            }
        }
        2 => {
            // `Robert Downey, Jr.`, whose first name BibTeX takes to be `Jr.`. `II` and `IV` may be
            // initials here.
            if is_suffix(sections[1]) && !matches!(sections[1], "II" | "IV") {
                return Person { suffix: sections[1].to_string(), ..person(sections[0]) };
            }
            // `King Jr., Martin Luther`.
            let mut ws = words(sections[0]);
            let suffix = pop_suffix(&mut ws, 1).unwrap_or_default();
            let (von, family) = von_last(&ws);
            Person { given: latex::clean(sections[1]), von, family, suffix }
        }
        _ => {
            let (von, family) = von_last(&words(sections[0]));
            Person { given: latex::clean(&sections[2..].join(", ")), von, family, suffix: latex::clean(sections[1]) }
        }
    }
}

/// `ZU.capitalizeName`: a part of a name written all in capitals or all in lowercase gets a
/// capital at its start and after any non-letter (`O'NEAL` → `O'Neal`, `van` → `Van`); mixed
/// case is left alone.
pub(crate) fn capitalize_name(s: &str) -> String {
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

/// A name in plain text as a creator in the role `kind` (`ZU.cleanAuthor`): punctuation around it
/// trimmed, split at its comma (`Vaswani, Ashish`), else before its last word (`Ashish Vaswani`),
/// initials given periods.
pub fn clean_author(author: &str, kind: &str) -> Creator {
    if author.contains(',') { last_first(author, kind) } else { first_last(author, kind) }
}

/// [`clean_author`] for a source that writes the last name first: one without a comma is a last name
/// whole.
pub(crate) fn last_first(author: &str, kind: &str) -> Creator {
    split_author(author, kind, true)
}

/// [`clean_author`] for a source that writes the last name last, whatever commas are in it.
pub(crate) fn first_last(author: &str, kind: &str) -> Creator {
    split_author(author, kind, false)
}

fn split_author(author: &str, kind: &str, use_comma: bool) -> Creator {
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
    Creator { first, last: Some(last), kind: kind.into() }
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
