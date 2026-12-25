//! More of Zotero's utilities, for the tagged readers that call them: `ZU.cleanISSN` and
//! `Zotero.Date.formatDate`.
//!
//! Derived from Zotero's utilities (`utilities.js`, `date.js`), Copyright © 2009 Center for
//! History and New Media, George Mason University, Fairfax, Virginia, USA. Licensed under the GNU
//! Affero General Public License, version 3 or later.

use crate::item::MONTHS;
use crate::text::{is_ascii_word, is_dash};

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

/// `Zotero.Date.formatDate` (long form, en-US): `part Month day, year`, each part only when it
/// is there.
pub fn format_date(year: Option<&str>, month: Option<usize>, day: Option<&str>, part: Option<&str>) -> String {
    let mut out = String::new();
    if let Some(p) = part.filter(|p| !p.is_empty()) {
        out.push_str(p);
        out.push(' ');
    }
    if let Some(m) = month.and_then(|m| MONTHS.get(m)) {
        out.push_str(m);
        match day.filter(|d| !d.is_empty()) {
            Some(d) => {
                out.push(' ');
                out.push_str(d);
                out.push_str(", ");
            }
            None => out.push(' '),
        }
    }
    if let Some(y) = year.filter(|y| !y.is_empty()) {
        out.push_str(y);
    }
    out
}
