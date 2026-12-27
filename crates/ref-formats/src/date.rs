//! Dates: what a record's words for one say, as Zotero reads and writes them
//! (`Zotero.Date.strToDate`, `strToISO`, `formatDate`), and the day a number of days is.
//!
//! Derived from Zotero's utilities (`date.js`), Copyright © 2009 Center for History and New
//! Media, George Mason University, Fairfax, Virginia, USA. Licensed under the GNU Affero General
//! Public License, version 3 or later.

use crate::text::trim_internal;
use regex::Regex;
use std::fmt::Write as _;
use std::sync::OnceLock;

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
pub(crate) fn str_to_iso(s: &str) -> Option<String> {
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

/// `Zotero.Date.formatDate` (long form, en-US): `part Month day, year`, each part only when it
/// is there.
pub(crate) fn format_date(year: Option<&str>, month: Option<usize>, day: Option<&str>, part: Option<&str>) -> String {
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
