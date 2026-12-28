//! Dates: read from words, written in a style's form, and as keys to sort by (`CSL.DateParser`,
//! `CSL.Node.date`).

use std::rc::Rc;
use std::sync::LazyLock;

use regex::Regex;

use crate::blob::{Blob, Body, Decor, Look, Num, Numeral};
use crate::chars::parse_int;
use crate::engine::Engine;
use crate::item::Date;
use crate::locale::{Gender, Locale};
use crate::queue::How;
use crate::style::{Collapse, Date as DateNode, DateLook, DatePart, Unit};

const MONTHS: [&str; 18] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec", "spr", "sum", "fal", "win", "spr", "sum"];
/// Japanese eras, by the year before their first.
const ERAS: [(&str, i64); 4] = [("明治", 1867), ("大正", 1911), ("昭和", 1925), ("平成", 1988)];

static CLOCK: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\s*[0-9]{2}:[0-9]{2}(?::[0-9]+)").ok());

fn wild(c: char) -> bool {
    c == '?' || c.is_ascii_digit()
}

/// A date in digits at the start: the year and up to two numbers after it, or before it.
fn numeric(s: &[char], sep: char) -> Option<usize> {
    let run = |at: usize| s.iter().skip(at).take_while(|c| wild(**c)).count();
    let ends = |at: usize| s.get(at).is_none_or(|c| !c.is_ascii_digit());
    if run(0) >= 4 {
        let mut stops = vec![4];
        for _ in 0..2 {
            let at = stops.last().copied().unwrap_or(4);
            let n = if s.get(at) == Some(&sep) { run(at + 1) } else { 0 };
            if n == 0 {
                break;
            }
            stops.push(at + 1 + n.min(2));
        }
        if let Some(end) = stops.into_iter().rev().find(|e| ends(*e)) {
            return Some(end);
        }
    }
    let mut starts = vec![0];
    for _ in 0..2 {
        let at = starts.last().copied().unwrap_or(0);
        let n = run(at);
        if !(1..=2).contains(&n) || s.get(at + n) != Some(&sep) {
            break;
        }
        starts.push(at + n + 1);
    }
    starts.into_iter().rev().find(|at| run(*at) >= 4 && ends(at + 4)).map(|at| at + 4)
}

fn tokens(s: &str, sep: char, range: char) -> Vec<String> {
    let s: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(rest) = s.get(at..).filter(|r| !r.is_empty()) {
        let first = rest.first().copied().unwrap_or_default();
        let digits = rest.iter().take_while(|c| wild(**c)).count();
        let words = rest.iter().take_while(|c| !wild(**c) && !matches!(c, '-' | '/' | '~')).count();
        let n = numeric(rest, sep).unwrap_or_else(|| if digits > 0 { digits.min(3) } else if first == range { 1 } else { words.max(1) });
        let t: String = rest.iter().take(n).collect();
        let t = if t.trim().is_empty() { " " } else { t.trim_start() };
        out.push(t.to_owned());
        at += n;
    }
    out
}

/// Reads a date as people write it; what can't be read is kept in its words.
pub fn parse(words: &str) -> Date {
    let words_only = || Date { literal: words.to_owned(), ..Date::default() };
    let mut s = words.to_owned();
    if let Some(t) = s.char_indices().rev().find(|(i, c)| *c == 'T' && s.get(..*i).is_some_and(|b| b.ends_with(|c: char| c.is_ascii_digit())) && s.get(i + 1..).is_some_and(|a| a.starts_with(|c: char| c.is_ascii_digit()))).map(|(i, _)| i) {
        s.truncate(t);
    }
    let negative = s.starts_with('-');
    if negative {
        s.remove(0);
    }
    if (1..4).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()) {
        s = format!("{s:0>4}");
    }
    if let Some(p) = CLOCK.as_ref() {
        s = p.replace(&s, "").into_owned();
    }
    let mut slashes = false;
    if s.contains(['月', '年']) {
        s.retain(|c| !c.is_whitespace() && c != '日');
        s = s.replace(['月', '年'], "-").replace('\u{301c}', "/").replace("-/", "/");
        s.truncate(s.strip_suffix('-').map_or(s.len(), str::len));
        for (era, before) in ERAS {
            while let Some((a, b)) = s.split_once(era) {
                let n = b.len() - b.trim_start_matches(|c: char| c.is_ascii_digit()).len();
                let Some(year) = b.get(..n).and_then(parse_int) else { break };
                s = format!("{a}{}{}", before.saturating_add(year), b.get(n..).unwrap_or_default());
            }
        }
        slashes = s.contains('/') && s.contains('-');
    }
    let mut last = ' ';
    s.retain(|c| {
        let keep = c != '.' || !last.is_ascii_alphabetic();
        last = c;
        keep
    });
    if s.len() > 1 && s.starts_with('"') && s.ends_with('"') {
        return Date { literal: s.trim_matches('"').to_owned(), ..Date::default() };
    }
    let (sep, range) = if slashes && s.matches('/').count() > 2 {
        s = s.replace('_', "-");
        ('/', '-')
    } else if slashes {
        s = s.replace('_', "/");
        ('-', '/')
    } else {
        s = s.replace(['/', '_'], "-");
        ('-', '-')
    };
    let list = tokens(&s, sep, range);
    let split = list.iter().position(|t| t.starts_with(range) && t.len() == 1);
    let halves = match split {
        Some(i) => vec![list.get(..i).unwrap_or_default(), list.get(i + 1..).unwrap_or_default()],
        None => vec![list.as_slice()],
    };
    let mut d = Date::default();
    let mut number: Option<i64> = None;
    let mut note = String::new();
    let mut season_end = String::new();
    for (i, half) in halves.into_iter().enumerate() {
        let to = if i == 0 { &mut d.from } else { &mut d.to };
        let [year, month, day] = to;
        for t in half {
            let low = t.to_lowercase();
            if t.contains(sep) {
                digits(t, sep, year, month, day);
                continue;
            }
            if t.len() == 4 && t.bytes().all(|b| b.is_ascii_digit()) {
                *year = parse_int(t);
                continue;
            }
            if matches!(t.as_str(), "~" | "?" | "c") || t.starts_with("cir") {
                d.circa = true;
            }
            if let Some(m) = MONTHS.iter().position(|m| low.contains(m)) {
                *month = i64::try_from(m + 1).ok();
                continue;
            }
            if t.bytes().all(|b| b.is_ascii_digit()) {
                number = parse_int(t);
            }
            if low.starts_with("bc") && number.is_some() {
                *year = number.take().map(|n| -n);
            } else if low.starts_with("ad") && number.is_some() {
                *year = number.take();
            } else if ["mic", "tri", "hil", "eas"].iter().any(|s| low.contains(s)) {
                note.clone_from(t);
            }
        }
        if number.is_some() {
            *day = number.take();
        }
        let season = if i == 0 { &mut d.season } else { &mut season_end };
        if !note.is_empty() && season.is_empty() {
            note.trim().clone_into(season);
            note.clear();
        }
    }
    if split.is_some() {
        for (a, b) in d.from.iter_mut().zip(d.to.iter_mut()) {
            if a.is_none() {
                *a = *b;
            } else if b.is_none() {
                *b = *a;
            }
        }
        if d.season.is_empty() {
            d.season = season_end;
        }
    }
    match &mut d.from {
        [None | Some(0), ..] | [_, None, Some(_)] => words_only(),
        [Some(year), ..] => {
            if negative {
                *year = -*year;
            }
            d
        }
    }
}

/// `2004-05-03`, `5/3/2004`: the month before the day, unless it can't be one.
fn digits(t: &str, sep: char, year: &mut Option<i64>, month: &mut Option<i64>, day: &mut Option<i64>) {
    let mut list: Vec<&str> = t.split(sep).collect();
    if let Some(i) = list.iter().position(|p| p.len() == 4) {
        *year = list.get(i).and_then(|y| parse_int(y));
        if i == 0 {
            list.remove(0);
        } else {
            list.truncate(i);
        }
    }
    let n: Vec<i64> = list.iter().map(|p| parse_int(p).unwrap_or(0)).collect();
    let some = |n: i64| (n != 0).then_some(n);
    match n.as_slice() {
        [m] | [m, 0] => *month = some(*m).or(*month),
        [a, b] => {
            let (m, d) = if *a > 12 { (*b, *a) } else { (*a, *b) };
            if m != 0 {
                *month = some(m);
                *day = some(d).or(*day);
            }
        }
        _ => {}
    }
}

fn part(d: &Date, end: bool, unit: Unit) -> Option<i64> {
    let [y, m, day] = if end { d.to } else { d.from };
    match unit {
        Unit::Year => y,
        Unit::Month => m,
        Unit::Day => day,
    }
}

impl Engine {
    /// A date's form in the language in use, made once. A style for Chinese and other entries has one
    /// form for a date in numbers, `2024-03-09`: the American `03/09/2024` of its English rules is nobody's
    /// wish.
    pub(crate) fn date_look(&mut self, d: &DateNode) -> Rc<DateLook> {
        let zh = |l: &Locale| l.lang.starts_with("zh");
        let used = &self.locales[self.lang];
        let year_alone = d.attrs.iter().any(|(k, v)| k == "date-parts" && v == "year");
        let numbers = d.form.as_deref() == Some("numeric") && !year_alone && !zh(used) && !used.own_numeric;
        let (style, locale) = (d, self.locales.iter().find(|l| numbers && zh(l)).unwrap_or(used));
        Rc::clone(self.dates.entry((d.id, self.lang)).or_insert_with(|| Rc::new(DateLook::new(style, locale).unwrap_or_else(|| DateLook { look: d.look.clone(), parts: Vec::new() }))))
    }

    /// The date as a key: digits that sort as the date does, a range by both its ends (`dateAsSortKey`).
    pub(crate) fn date_key(&mut self, variable: &str, units: &[Unit]) {
        let item = Rc::clone(&self.t.item);
        let Some(d) = item.date(variable).filter(|d| d.from[0].is_some_and(|y| y != 0)) else { return };
        let mut s = String::with_capacity(18);
        for end in [false, true] {
            for unit in [Unit::Year, Unit::Month, Unit::Day] {
                let n = part(d, end, unit).filter(|_| units.contains(&unit)).unwrap_or(0);
                let digits = match unit {
                    Unit::Year if n < 0 => format!("0{}", 9999 + n),
                    Unit::Year => format!("1{n:04}"),
                    _ => format!("{n:02}"),
                };
                s.push_str(&digits);
            }
        }
        self.t.dated_key = true;
        self.put(Blob::text(s));
    }

    /// One part of a date in words or digits; empty when it isn't there.
    fn date_part(&mut self, p: &DatePart, n: i64, gender: Option<Gender>) -> String {
        if n == 0 {
            return String::new();
        }
        let only_first = self.locale().only_day_1_ordinal;
        let s = match (p.unit, p.form.as_str()) {
            (Unit::Year, "short") if n.to_string().len() == 4 => format!("{:02}", n % 100),
            (Unit::Year, "numeric") => format!("{n:04}"),
            (Unit::Month, "numeric") if (1..=12).contains(&n) => n.to_string(),
            (Unit::Month, "numeric-leading-zeros") if (1..=12).contains(&n) => format!("{n:02}"),
            (Unit::Month, "numeric" | "numeric-leading-zeros") => String::new(),
            (Unit::Month, form) => {
                let (kind, n) = match n {
                    1..=12 => ("month", n),
                    // Seasons, however the program that wrote them counts them.
                    13..=24 => ("season", (n - 13) % 4 + 1),
                    _ => return String::new(),
                };
                self.term(&format!("{kind}-{n:02}"), if form == "short" { "short" } else { "long" }, Some(0), None).unwrap_or_default()
            }
            (Unit::Day, "numeric-leading-zeros") => format!("{n:02}"),
            (Unit::Day, "ordinal") if n == 1 || !only_first => self.locale().ordinal(n, gender),
            _ => n.to_string(),
        };
        if p.unit == Unit::Month && (self.t.strip_periods > 0 || p.look.decor.contains(&Decor::StripPeriods)) { s.replace('.', "") } else { s }
    }

    fn date_piece(&mut self, s: &str, look: &Look) -> Option<Blob> {
        if !s.is_empty() && self.write(s, look, How::default()) { self.take_last() } else { None }
    }

    /// Writes a date (`CSL.Node.date`, `CSL.Node["date-part"]`).
    pub(crate) fn date(&mut self, form: &DateLook, variable: Option<&str>) {
        let Some(variable) = variable else { return };
        let item = Rc::clone(&self.t.item);
        let own = item.date(variable);
        let cite = self.t.cite.clone();
        let none = Date::default();
        let d = own.or_else(|| cite.as_ref().filter(|_| variable == "locator-date").and_then(|c| c.locator_date.as_ref())).unwrap_or(&none);
        if own.is_some() {
            self.open(&form.look);
        }
        if !(self.t.just_looking && variable == "accessed") {
            self.date_parts(form, d, own.is_some());
        }
        if own.is_some() {
            self.close();
        }
    }

    fn date_parts(&mut self, form: &DateLook, d: &Date, own: bool) {
        // The parts of a range from the first in which its ends differ.
        let ends: Vec<Unit> = [Unit::Year, Unit::Month, Unit::Day].into_iter().filter(|u| part(d, true, *u).is_some() && form.parts.iter().any(|p| p.unit == *u)).collect();
        let from = ends.iter().position(|u| part(d, false, *u) != part(d, true, *u)).unwrap_or(2);
        let mut ranged: Vec<Unit> = ends.get(from..).unwrap_or_default().to_vec();
        let mut later: Vec<Blob> = Vec::new();
        let mut done: Vec<Unit> = Vec::new();
        let collapse = matches!(self.own_area().collapse, Collapse::YearSuffix | Collapse::YearSuffixRanged) && self.style.add_year_suffix && !self.t.plain;
        for p in &form.parts {
            self.t.probably_rendered = true;
            done.push(p.unit);
            if p.unit == Unit::Year && !d.literal.is_empty() {
                self.write(&d.literal, &p.look, How::default());
            }
            let mut value = part(d, false, p.unit);
            let mut gone = p.unit == Unit::Year && value == Some(0) && !self.t.plain;
            if collapse {
                let known = if gone { None } else { value };
                self.t.years_used.push(known.map(|v| v.to_string()).unwrap_or_default());
                let n = self.t.years_used.len();
                if self.t.have_collapsed && self.t.last_years_used.len() >= n && self.t.last_years_used.get(n - 1) == self.t.years_used.last() {
                    gone = true;
                }
            }
            if gone {
                value = None;
            }
            let mut written = false;
            if value.is_some() || gone {
                let end = part(d, true, p.unit).unwrap_or(0);
                let value = value.unwrap_or(0);
                let era = |e: &mut Self| match value {
                    _ if p.unit != Unit::Year => String::new(),
                    1..500 => e.term("ad", "long", Some(0), None).unwrap_or_default(),
                    ..=-1 => e.term("bc", "long", Some(0), None).unwrap_or_default(),
                    _ => String::new(),
                };
                let era = era(self);
                let gender = d.from[1].and_then(|m| self.locale().genders.get(&format!("month-{m:02}")).copied());
                let abs = |n: i64| if p.unit == Unit::Year { n.saturating_abs() } else { n };
                let text = self.date_part(p, abs(value), gender);
                let mut until = self.date_part(p, abs(end), gender);
                written = !text.is_empty();
                self.open_empty();
                if ranged.is_empty() || !ranged.iter().all(|u| done.contains(u)) {
                    self.write_some(&text, &p.look);
                    if ranged.contains(&p.unit) {
                        let mut b = Blob::default();
                        if let Some(mut u) = self.date_piece(&until, &p.look) {
                            u.prefix.clear();
                            b.push(u);
                        }
                        if let Some(e) = self.date_piece(&era, &Look::default()) {
                            b.push(e);
                        }
                        later.push(b);
                    }
                } else {
                    let years = self.style.year_range.clone().filter(|f| f != "expanded" && !f.is_empty());
                    if let Some(f) = years
                        && p.unit == Unit::Year
                        && d.from[1].or(d.from[2]).is_none_or(|n| n == 0)
                        && d.season.is_empty()
                        && !text.is_empty()
                        && !until.is_empty()
                    {
                        let whole = self.span(&format!("{text}-{until}"), "year", Some(&f), true);
                        let delimiter = self.locale().term("year-range-delimiter", "long", None, None).unwrap_or_default();
                        if let Some((_, u)) = whole.split_once(delimiter) {
                            u.clone_into(&mut until);
                        }
                    }
                    if let Some(mut u) = self.date_piece(&until, &p.look) {
                        if later.is_empty() {
                            u.prefix.clear();
                        }
                        later.push(u);
                    }
                    self.write_some(&text, &p.look);
                    if let Some(b) = self.level().last_mut() {
                        b.suffix.clear();
                    }
                    let delimiter = p.range.clone().filter(|r| !r.is_empty()).or_else(|| self.term("year-range-delimiter", "long", Some(0), None)).unwrap_or_default();
                    self.write_some(&delimiter, &Look::default());
                    // The end's parts stand apart as the date's own do.
                    let mut b = Blob::new(Body::Many(Vec::new()), &Look { prefix: String::new(), suffix: String::new(), ..form.look.clone() });
                    for l in later.drain(..) {
                        b.push(l);
                    }
                    if !b.is_empty() {
                        self.put(b);
                    }
                    ranged.clear();
                }
                self.write_some(&era, &Look::default());
                self.close();
            } else if p.unit == Unit::Month && !d.season.is_empty() {
                let term = match d.season.as_str() {
                    s @ ("1" | "2" | "3" | "4") => {
                        self.t.group().success = true;
                        self.term(&format!("season-0{s}"), "long", Some(0), None).unwrap_or_default()
                    }
                    s => s.to_owned(),
                };
                self.write_some(&term, &p.look);
            }
            if p.unit == Unit::Year && own && (written || self.t.have_collapsed) && !self.style.writes_year_suffix && !self.t.just_looking && !self.t.done_year_suffix {
                self.year_suffix(&p.look, true);
            }
        }
    }

    fn write_some(&mut self, s: &str, look: &Look) {
        if !s.is_empty() {
            self.write(s, look, How::default());
        }
    }

    /// The letter after the year of an entry that is told from another by it.
    pub(crate) fn year_suffix(&mut self, look: &Look, in_date: bool) -> bool {
        let Some(n) = self.registry.entries.get(self.t.item.index).and_then(|e| e.config.year_suffix) else { return false };
        if in_date {
            self.t.done_year_suffix = true;
        }
        let area = self.own_area();
        let successor = area.group_delimiter.as_ref().or(area.year_suffix_delimiter.as_ref()).cloned().unwrap_or_else(|| self.layout_delimiter().to_owned());
        let ranged = area.collapse == Collapse::YearSuffixRanged;
        let range = if ranged { self.term("citation-range-delimiter", "long", Some(0), None) } else { None };
        let mut b = Blob::new(Body::default(), look);
        b.num = Some(Box::new(Num { num: i64::try_from(n).unwrap_or(0), numeral: Numeral::Suffix, successor, range, delimited: in_date, ..Num::default() }));
        self.write_blob(b)
    }
}
