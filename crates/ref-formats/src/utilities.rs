//! More of Zotero's utilities, for the tagged readers that call them: `ZU.cleanISSN`,
//! `ZU.capitalizeTitle`, `Zotero.Date.formatDate`, and the page-range expansion the MEDLINE and
//! OVID translators share.
//!
//! Derived from Zotero's utilities (`utilities.js`, `date.js`), Copyright © 2009 Center for
//! History and New Media, George Mason University, Fairfax, Virginia, USA; and from the NCBI
//! PubMed translator's page ranges as the MEDLINE/nbib translator copies them (Copyright ©
//! 2014-15 Sebastian Karcher). Licensed under the GNU Affero General Public License, version 3
//! or later.

use crate::pattern::re;
use regex::Regex;
use std::sync::OnceLock;

fn is_dash(c: char) -> bool {
    matches!(c, '-' | '\u{AD}' | '\u{2010}'..='\u{2015}' | '\u{2043}' | '\u{2212}')
}

fn is_ascii_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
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

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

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

/// Page ranges written short (`1234-56`) made whole (`1234-1256`), as NCBI's PubMed translator
/// does: every range with `all` (MEDLINE), only the first without (OVID). The MEDLINE loop keeps
/// only the last expansion, each built on the original text, and moves its search on as if the
/// text had grown: both kept, as Zotero gives it. `None` when nothing changed.
pub fn expand_page_ranges(pages: &str, all: bool) -> Option<String> {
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
