//! Dates: what a record's words for one say, as Zotero reads and writes them
//! (`Zotero.Date.strToDate`, `strToISO`, `formatDate`, `parseEDTF`), and the day a number of days is.
//!
//! Derived from Zotero's utilities (`date.js`), Copyright © 2009 Center for History and New
//! Media, George Mason University, Fairfax, Virginia, USA. Licensed under the GNU Affero General
//! Public License, version 3 or later.

use crate::text::trim_internal;
use regex::Regex;
use std::fmt::Write as _;
use std::sync::OnceLock;

/// What `Zotero.Date.strToDate` reads from a date: the year and the month (0-based), in the
/// en-US locale the framework runs in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Date {
    pub year: Option<String>,
    pub month: Option<u32>,
    pub day: Option<u32>,
    /// What is left of the words (`Spring`).
    pub part: Option<String>,
}

impl Date {
    /// Whether the year, the month and the day say all of `date`, the text they were read from:
    /// `2019/2020`, `Spring 2020` and `c. 1999` have more. An empty part (`2020-00-00`) and a
    /// clock's time are nothing more.
    pub fn says_all(&self, date: &str) -> bool {
        static CLOCK: OnceLock<Regex> = OnceLock::new();
        // About then, or a span (`2021-22`).
        if edtf(date).is_some_and(|d| d.circa || d.end.is_some()) {
            return false;
        }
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
    let day_re = crate::pattern::re(&DAY, r"(?i)(?-u:\b)([0-9]{1,2})(?:st|nd|rd|th)?(?-u:\b)(.*)");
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
        for p in &mut parts {
            if let Some(m) = day_re.captures(p)
                && let Some(d) = g(&m, 1).and_then(|d| d.parse::<u32>().ok())
                && d <= 31
            {
                date.day = Some(d);
                let before = m.get(0).and_then(|w| p.get(..w.start())).unwrap_or_default();
                let left = format!("{before} {}", g(&m, 2).unwrap_or_default());
                *p = left;
                break;
            }
        }
    }
    let part = parts.join(" ");
    let part = part.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    date.part = Some(part.to_string()).filter(|p| !p.is_empty());
    date
}

/// A year, and the month (from 1) and the day it goes on with.
pub type Ymd = (i64, Option<u32>, Option<u32>);

/// A date in EDTF: the day or the two ends of a span, and whether it is only about then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edtf {
    pub begin: Ymd,
    pub end: Option<Ymd>,
    pub circa: bool,
}

const BCE: &str = r"B\.?\s?C\.?(?:\s?E\.?)?";
const CE: &str = r"C\.?\s?E\.?|A\.?\s?D\.?";

/// Every dash a hyphen, since spans are written with all of them (`1995–1996`, `1995--1996`).
fn hyphens(s: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    let s = s.trim().replace(['\u{2013}', '\u{2014}', '\u{2212}'], "-");
    if s.contains("--") { crate::pattern::re(&R, "--+").replace_all(&s, "-").into_owned() } else { s }
}

/// `circa 1995` without its `circa`.
fn without_circa(s: &str) -> Option<&str> {
    static R: OnceLock<Regex> = OnceLock::new();
    crate::pattern::re(&R, r"(?i)^(?:~|circa |ca\.? ?|c\. ?|about |around )\s*").find(s).and_then(|m| s.get(m.end()..))
}

/// `_eraToEDTF`: years with their era (`429 BCE`, `AD 429`, `1000-900 BCE`) as signed ones. An era
/// on one end of a span is both ends'.
fn era(s: &str) -> Option<String> {
    static SPAN: OnceLock<Regex> = OnceLock::new();
    static YEAR: OnceLock<Regex> = OnceLock::new();
    static BEFORE: OnceLock<Regex> = OnceLock::new();
    let one = format!(r"(?:({CE})\s*)?([0-9]{{1,4}})(?:\s*({BCE}|{CE}))?");
    let m = SPAN
        .get_or_init(|| crate::pattern::compile(&format!(r"(?i)^{one}\s*-\s*([0-9]{{1,4}})(?:\s*({BCE}|{CE}))?$")))
        .captures(s)
        .or_else(|| YEAR.get_or_init(|| crate::pattern::compile(&format!("(?i)^{one}$"))).captures(s))?;
    let g = |i: usize| m.get(i).map(|x| x.as_str());
    let (first, last) = (g(1).or_else(|| g(3)), g(5));
    // An era on both sides of one year says nothing, and neither era has a year zero.
    if g(1).is_some() && g(3).is_some() || first.is_none() && last.is_none() || [g(2), g(4)].into_iter().flatten().any(|y| y.bytes().all(|b| b == b'0')) {
        return None;
    }
    let before = BEFORE.get_or_init(|| crate::pattern::compile(&format!("(?i)^{BCE}$")));
    let year = |y: &str, era: Option<&str>| format!("{}{y:0>4}", if era.is_some_and(|e| before.is_match(e)) { "-" } else { "" });
    let begin = year(g(2)?, first.or(last));
    Some(match g(4) {
        Some(end) => format!("{begin}/{}", year(end, last.or(first))),
        None => begin,
    })
}

/// A span whose months are named, which Zotero reads one end of: `May-June 2020`, `Dec. 2019–Jan. 2020`,
/// `3-5 May 2020`, `May 30 – June 2, 2020`.
pub fn named_span(s: &str) -> Option<Edtf> {
    let s = hyphens(s).to_lowercase();
    let (from, to) = s.split_once(['-', '/', '–', '—']).or_else(|| s.split_once(" to "))?;
    let read = |s: &str| -> Option<(Option<i64>, Option<u32>, Option<u32>)> {
        let mut out = (None, None, None);
        for w in s.split(|c: char| c.is_whitespace() || matches!(c, ',' | '.')).filter(|w| !w.is_empty()) {
            let named = |(short, long): (&&str, &&str)| w == *short || w == long.to_lowercase() || w == "sept" && *short == "sep";
            if let Some(m) = MONTHS_SHORT.iter().zip(&MONTHS).position(named) {
                if out.1.replace(u32::try_from(m + 1).ok()?).is_some() {
                    return None;
                }
            } else if w.len() == 4 && w.bytes().all(|b| b.is_ascii_digit()) {
                if out.0.replace(w.parse().ok()?).is_some() {
                    return None;
                }
            } else {
                let day = w.strip_suffix("st").or_else(|| w.strip_suffix("nd")).or_else(|| w.strip_suffix("rd")).or_else(|| w.strip_suffix("th")).unwrap_or(w);
                if day.len() > 2 || out.2.replace(day.parse().ok().filter(|d| (1..=31).contains(d))?).is_some() {
                    return None;
                }
            }
        }
        Some(out)
    };
    let (from, to) = (read(from)?, read(to)?);
    let year = to.0?;
    let begin = (from.0.unwrap_or(year), from.1.or(to.1), from.2);
    let end = (year, to.1.or(from.1), to.2);
    // Both ends as exact as each other, the second later.
    (begin.1.is_some() && begin.2.is_some() == end.2.is_some() && begin < end).then_some(Edtf { begin, end: Some(end), circa: false })
}

/// `parseEraYear`: a year with its era as a signed one.
pub fn era_year(s: &str) -> Option<i64> {
    era(&hyphens(s)).filter(|e| !e.contains('/'))?.parse().ok()
}

fn edtf_shaped(s: &str) -> bool {
    static R: OnceLock<Regex> = OnceLock::new();
    crate::pattern::re(&R, r"^-?[0-9]{4}[-0-9~?%]*(?:/-?[0-9]{4}[-0-9~?%]*)?$").is_match(s)
}

/// `looksLikeEDTF`: written as EDTF, or a year before the common era. [`str_to_date`] misreads
/// those: one [`edtf`] can't read is better left as it is.
pub fn looks_like_edtf(s: &str) -> bool {
    static NEGATIVE: OnceLock<Regex> = OnceLock::new();
    static ERA: OnceLock<Regex> = OnceLock::new();
    static ERAS: OnceLock<Regex> = OnceLock::new();
    let s = hyphens(s);
    let s = without_circa(&s).unwrap_or(&s);
    if edtf_shaped(s) || crate::pattern::re(&NEGATIVE, "(?:^|/)-[0-9]").is_match(s) {
        return true;
    }
    // Words around the era (`January 10 200 BCE`) are for `str_to_date`.
    ERA.get_or_init(|| crate::pattern::compile(&format!(r"(?i)[0-9]\s*(?:{BCE}|{CE})|(?:{CE})\s*[0-9]"))).is_match(s)
        && ERAS.get_or_init(|| crate::pattern::compile(&format!("(?i){BCE}|{CE}"))).replace_all(s, "").chars().all(|c| c.is_ascii_digit() || c.is_whitespace() || "-tT:+zZ~?%/.".contains(c))
}

/// `parseEDTF`: the dates with a year, a month and a day, about or not, and the spans between two of
/// them; with them the ways such are written elsewhere (`20050315`, `1995-96`, `ca. 1995`, `429 BCE`).
/// Not a season, whose `2021-22` would be a span of years.
pub fn edtf(s: &str) -> Option<Edtf> {
    static SHORT: OnceLock<Regex> = OnceLock::new();
    static YEARS: OnceLock<Regex> = OnceLock::new();
    static DAY: OnceLock<Regex> = OnceLock::new();
    let s = hyphens(s);
    let (mut s, circa) = without_circa(&s).map_or_else(|| (s.clone(), false), |r| (r.to_string(), true));
    if let Some(signed) = era(&s) {
        s = signed;
    }
    if !s.starts_with(|c: char| c == '-' || c.is_ascii_digit()) || s.len() < 2 || s.contains(char::is_whitespace) {
        return None;
    }
    // `-429`.
    s = crate::pattern::re(&SHORT, r"(^|/)-([0-9]{1,3})([-~?%/]|$)").replace_all(&s, |m: &regex::Captures| format!("{}-{:0>4}{}", &m[1], &m[2], &m[3])).into_owned();
    if let Some(m) = crate::pattern::re(&YEARS, "^([0-9]{4})-([0-9]{2}|[0-9]{4})$").captures(&s) {
        let (from, to) = (m[1].parse::<i64>().ok()?, m[2].parse::<i64>().ok()?);
        // Two digits up to 12 are a month.
        let to = if m[2].len() == 4 { to } else if to > 12 { from / 100 * 100 + to } else { 0 };
        if to > from {
            s = format!("{from:04}/{to:04}");
        }
    }
    if !edtf_shaped(&s) {
        return None;
    }
    let day = |s: &str| -> Option<(Ymd, bool)> {
        let spaced = run_together(s);
        let m = crate::pattern::re(&DAY, "^(-?[0-9]{4})(?:-([0-9]{2})(?:-([0-9]{2}))?)?([~?%])?$").captures(spaced.as_deref().unwrap_or(s))?;
        let part = |i: usize| m.get(i).and_then(|p| p.as_str().parse::<u32>().ok());
        let (y, month, day) = (m[1].parse::<i64>().ok()?, part(2), part(3));
        let days = match month {
            Some(2) if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
            Some(2) => 28,
            Some(4 | 6 | 9 | 11) => 30,
            _ => 31,
        };
        (month.is_none_or(|m| (1..=12).contains(&m)) && day.is_none_or(|d| (1..=days).contains(&d))).then_some(((y, month, day), m.get(4).is_some()))
    };
    let (from, to) = s.split_once('/').map_or((s.as_str(), None), |(a, b)| (a, Some(b)));
    let (begin, about) = day(from)?;
    let end = match to {
        Some(to) => Some(day(to)?),
        None => None,
    };
    // Nothing that ends before it began.
    if end.is_some_and(|(end, _)| end <= begin) {
        return None;
    }
    Some(Edtf { begin, end: end.map(|(d, _)| d), circa: circa || about || end.is_some_and(|(_, c)| c) })
}

/// A moment to the second, in UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Utc {
    pub year: i64,
    /// From 1, as the day.
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Utc {
    /// The moment `secs` seconds after 1970 began (before it: negative). The day is by Howard
    /// Hinnant's `civil_from_days`.
    pub fn at(secs: i64) -> Utc {
        let (days, left) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        // Each at most 59.
        let small = |n: i64| u8::try_from(n).unwrap_or_default();
        Utc {
            year: yoe + era * 400 + i64::from(month <= 2),
            month: small(month),
            day: small(doy - (153 * mp + 2) / 5 + 1),
            hour: small(left / 3600),
            minute: small(left / 60 % 60),
            second: small(left % 60),
        }
    }
}

/// The current year (UTC), from the system clock.
fn this_year() -> i64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    Utc::at(secs).year
}

/// `Zotero.Date.strToISO`: `YYYY`, `YYYY-MM` or `YYYY-MM-DD`; `None` without a year.
pub(crate) fn str_to_iso(s: &str) -> Option<String> {
    iso(str_to_date(s))
}

/// [`str_to_date`], and what it misreads: a year before the common era has its sign (`-0044`), a date
/// that is about then (`2020-06~`) has its month, and a span is the day it began.
pub(crate) fn first_day(s: &str) -> Date {
    match edtf(s) {
        Some(Edtf { begin: (y, month, day), end, circa }) if y < 0 || circa || end.is_some() => {
            Date { year: Some(if y < 0 { format!("-{:04}", -y) } else { y.to_string() }), month: month.map(|m| m - 1), day, part: None }
        }
        _ => str_to_date(s),
    }
}

pub(crate) fn iso(d: Date) -> Option<String> {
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
