//! The numbers that name a work, found in a text and checked: ISBN, ISSN, DOI.
//!
//! Derived from Zotero's utilities (`utilities.js`: `cleanISBN`, `toISBN13`, `cleanISSN`,
//! `cleanDOI`) and translate framework (`translate.js`), Copyright © 2009 Center for History and New
//! Media, George Mason University, Fairfax, Virginia, USA. Licensed under the GNU Affero General
//! Public License, version 3 or later.

use crate::text::{is_ascii_word, is_dash, percent_decode};

/// The ISBNs in a string, each valid one as ISBN-13, without repeats: the clean-up in
/// `Sandbox.Web._itemDone`. Its pattern, `\b(?:97[89][\s-]*)?(?:\d[\s-]*){9}[\dx](?![-])\b`
/// with any dash for `-`, is matched by hand: an invalid match moves the search on by one
/// character, a valid one past itself.
pub(crate) fn isbn_list(s: &str) -> Vec<String> {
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
            if let Some(isbn13) = clean_isbn(&m).and_then(|valid| to_isbn13(&valid)) {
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
/// is right.
pub fn clean_isbn(s: &str) -> Option<String> {
    first_isbn(s, isbn_valid)
}

/// The first text in `s` with the digits of an ISBN that `good` takes.
fn first_isbn(s: &str, good: fn(&str) -> bool) -> Option<String> {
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
            && good(&isbn)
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

/// `ZU.toISBN13`: the first ISBN in the string as an ISBN-13, its check digit made anew (a wrong one
/// is no error). `None` when nothing in it has an ISBN's digits.
pub fn to_isbn13(isbn: &str) -> Option<String> {
    let isbn = first_isbn(isbn, |_| true)?;
    let body: String = if isbn.len() == 13 { isbn.chars().take(12).collect() } else { format!("978{}", isbn.chars().take(9).collect::<String>()) };
    let sum: u32 = body.chars().enumerate().map(|(i, c)| c.to_digit(10).unwrap_or(0) * if i % 2 == 1 { 3 } else { 1 }).sum();
    Some(format!("{body}{}", (10 - sum % 10) % 10))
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

/// `ZU.cleanISSN`: the first ISSN in the string (dashes ignored, spaces allowed between the
/// digits) whose check digit is right, as `1234-567X`.
pub fn clean_issn(s: &str) -> Option<String> {
    let s: Vec<char> = s.to_uppercase().chars().filter(|&c| !is_dash(c)).collect();
    // `\b(?:\d\s*){7}[\dX]\b`, retried one character on from a match that fails the check.
    let at = |mut j: usize| -> Option<String> {
        let mut d = String::new();
        for _ in 0..7 {
            let c = *s.get(j)?;
            if !c.is_ascii_digit() {
                return None;
            }
            d.push(c);
            j += 1;
            while s.get(j).is_some_and(|c| c.is_whitespace()) {
                j += 1;
            }
        }
        let c = *s.get(j)?;
        if !(c.is_ascii_digit() || c == 'X') {
            return None;
        }
        d.push(c);
        s.get(j + 1).is_none_or(|&c| !is_ascii_word(c)).then_some(d)
    };
    for i in 0..s.len() {
        if i > 0 && s.get(i - 1).is_some_and(|&c| is_ascii_word(c)) {
            continue;
        }
        let Some(issn) = at(i) else { continue };
        let sum: u32 = issn.chars().enumerate().map(|(k, c)| if c == 'X' { 10 } else { c.to_digit(10).unwrap_or(0) * if k < 7 { 8 - u32::try_from(k).unwrap_or(0) } else { 1 } }).sum();
        if sum.is_multiple_of(11) {
            let (a, b) = issn.split_at_checked(4)?;
            return Some(format!("{a}-{b}"));
        }
    }
    None
}
