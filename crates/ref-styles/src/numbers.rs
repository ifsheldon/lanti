//! Volumes, pages and the like: what in them is a number, a range or a label, and how a range is
//! written (`processNumber`, `outputNumericField`, `PageRangeMangler`).

use std::sync::LazyLock;

use regex::Regex;

use crate::blob::{Blob, Body, Decor, Look, Num, Numeral};
use crate::chars::parse_int;
use crate::engine::Engine;

/// One number of a field.
#[derive(Clone, Default, Debug)]
struct Value {
    value: String,
    /// Letters before it: `S` of `S12`.
    particle: String,
    /// Its short name, as `p.`, or `var:` and the variable.
    label: String,
    label_before: String,
    label_space: String,
    visible: bool,
    /// The field says it is something else than pages.
    foreign: bool,
    plural: bool,
    /// What joins it to the next.
    joining: String,
    numeric: bool,
    joins: bool,
}

/// A field taken apart.
#[derive(Clone, Default, Debug)]
pub struct Parsed {
    values: Vec<Value>,
    pub numeric: bool,
    pub plural: bool,
    /// What it is by its own words, as `chapter`.
    pub label: Option<&'static str>,
    pub label_form: Option<String>,
    pub labelled: bool,
    pub label_decor: Vec<crate::blob::Decor>,
}

const LABELS: [(&str, &str); 46] = [
    ("vrs.", "verse"),
    ("sv.", "sub-verbo"),
    ("subpara.", "subparagraph"),
    ("op.", "opus"),
    ("subch.", "subchapter"),
    ("add.", "addendum"),
    ("amend.", "amendment"),
    ("annot.", "annotation"),
    ("app.", "appendix"),
    ("art.", "article-locator"),
    ("bibliog.", "bibliography"),
    ("bk.", "book"),
    ("ch.", "chapter"),
    ("cl.", "clause"),
    ("col.", "column"),
    ("cmt.", "comment"),
    ("dec.", "decision"),
    ("dept.", "department"),
    ("ex.", "example"),
    ("fig.", "figure"),
    ("fld.", "field"),
    ("fol.", "folio"),
    ("n.", "note"),
    ("hypo.", "hypothetical"),
    ("illus.", "illustration"),
    ("intro.", "introduction"),
    ("l.", "line"),
    ("no.", "issue"),
    ("p.", "page"),
    ("pp.", "page"),
    ("para.", "paragraph"),
    ("pt.", "part"),
    ("pmbl.", "preamble"),
    ("princ.", "principle"),
    ("pub.", "publication"),
    ("r.", "rule"),
    ("rn.", "randnummer"),
    ("sched.", "schedule"),
    ("sec.", "section"),
    ("ser.", "series,"),
    ("subdiv.", "subdivision"),
    ("subsec.", "subsection"),
    ("supp.", "supplement"),
    ("tbl.", "table"),
    ("tit.", "title-locator"),
    ("vol.", "volume"),
];

pub fn long_label(short: &str) -> Option<&'static str> {
    LABELS.iter().find(|(s, _)| *s == short).map(|(_, l)| *l)
}

/// What CSL has names for as a place in a work. Another (`series 2`) is written as it was typed, or its
/// number would stand there alone.
const LOCATORS: [&str; 29] = [
    "act", "appendix", "article-locator", "book", "canon", "chapter", "column", "elocation", "equation", "figure", "folio", "issue", "line", "note", "opus", "page", "paragraph", "part", "rule", "scene", "section", "sub-verbo", "supplement", "surah", "table", "timestamp", "title-locator", "verse", "volume",
];

/// A place in a work as a person types it, `p. 5`, `chapter 3` or `5`: what it counts, and where, for a [`Cite`](crate::Cite)'s
/// `label` and `locator`. What isn't known is a page, whole as it was typed.
pub fn parse_locator(typed: &str) -> (&'static str, &str) {
    let typed = typed.trim();
    // `sub verbo` has a space in it.
    if let Some(at) = typed.strip_prefix("sub verbo ").or_else(|| typed.strip_prefix("s.v. ")) {
        return ("sub-verbo", at.trim());
    }
    let end = typed.find(|c: char| c == '.' || c.is_whitespace() || c.is_ascii_digit()).unwrap_or(typed.len());
    let end = if typed.starts_with(['§', '¶']) { typed.find(|c| !matches!(c, '§' | '¶')).unwrap_or(end) } else { end };
    let (word, rest) = typed.split_at_checked(end).unwrap_or((typed, ""));
    let at = rest.strip_prefix('.').unwrap_or(rest).trim();
    if word.is_empty() || at.is_empty() {
        return ("page", typed);
    }
    let word = word.to_lowercase();
    let one = word.strip_suffix('s').unwrap_or(&word);
    // Short forms are doubled for several (`nn. 3-4`, `§§ 12-13`).
    let one = match one {
        "ll" | "nn" | "vv" | "§§" | "¶¶" => one.get(..one.len() / 2).unwrap_or(one),
        w => w,
    };
    let named = |w: &str| LABELS.iter().find(|(s, l)| s.strip_suffix('.') == Some(w) || *l == w || l.strip_suffix("-locator") == Some(w)).map(|(_, l)| l.trim_end_matches(','));
    // Ways of writing it that styles don't have.
    let other = |w: &str| {
        Some(match w {
            "chap" | "chapt" => "chapter",
            "pg" | "pag" => "page",
            "eq" | "eqn" => "equation",
            "sect" | "§" => "section",
            "tab" => "table",
            "ln" => "line",
            "v" => "verse",
            "¶" => "paragraph",
            "footnote" | "fn" => "note",
            "time" | "timestamp" => "timestamp",
            "act" => "act",
            "scene" => "scene",
            "canon" => "canon",
            "elocation" => "elocation",
            "surah" => "surah",
            _ => return None,
        })
    };
    named(&word).or_else(|| named(one)).or_else(|| other(&word)).or_else(|| other(one)).filter(|l| LOCATORS.contains(l)).map_or(("page", typed), |l| (l, at))
}

fn short_label(long: &str) -> Option<&'static str> {
    let long = match long {
        "sub verbo" => "sub-verbo",
        "article" => "article-locator",
        "title" => "title-locator",
        l => l,
    };
    LABELS.iter().find(|(_, l)| *l == long).map(|(s, _)| *s)
}

macro_rules! pattern {
    ($name:ident, $p:expr) => {
        static $name: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new($p).ok());
    };
}

const WORDS: &str = r"(?:^| )(?:[a-z]{1,4}|subpara|subch|amend|bibliog|annot|illus|princ|intro|sched|subdiv|subsec)(?:\.| ) *";
pattern!(LABEL, WORDS);
pattern!(NUMBER, r"^([0-9]*[a-zA-Z]+0*)?([0-9]+(?:[a-zA-Z]*|[-,a-zA-Z]+))$");
pattern!(SUBSECTION, r"^(?:[a-z]{1,4}\.  *)*[0-9]+[,a-zA-Z]+$");
pattern!(COUNTED, r"^(?:[0-9]+|[ixv]+)([-,:a-zA-Z]*|-[-0-9]+)$");
pattern!(RANGE, r"^([0-9]*[a-zA-Z]+0*)?([0-9]+[a-z]*)(\s*[^0-9]+\s*)([-,a-zA-Z]?0*)([0-9]+[a-z]*)$");
pattern!(SPAN, r"([0-9]*[a-zA-Z]+0*)?([0-9]+[a-z]*)-([0-9]*[a-zA-Z]+0*)?([0-9]+[a-z]*)");
pattern!(FRACTION, r"^[0-9]+(?:/[0-9]+)+$");

fn is(p: &LazyLock<Option<Regex>>, s: &str) -> bool {
    p.as_ref().is_some_and(|p| p.is_match(s))
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn roman(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b"ivxlcmIVXLCM".contains(&b))
}

/// A page numbered within its chapter: `1.20`.
fn in_section(s: &str) -> bool {
    s.contains('.') && s.split('.').all(digits)
}

/// It says that it is an edition: `rev. ed.`, `überarbeitete Auflage`.
fn says_edition(s: &str) -> bool {
    s.split(|c: char| !c.is_alphabetic()).any(|w| matches!(w.to_lowercase().as_str(), "ed" | "eds" | "edn" | "edition" | "editions" | "aufl" | "auflage" | "éd" | "édition" | "edición" | "edizione" | "edição"))
}

/// A number with nothing but letters after it.
fn numbered(s: &str) -> bool {
    let rest = s.trim_start_matches(|c: char| c.is_ascii_digit());
    rest.len() < s.len() && rest.chars().all(|c| matches!(c, '-' | ';' | ',' | ':') || c.is_ascii_alphabetic())
}

fn pinpoint(v: &str) -> bool {
    matches!(v, "locator" | "locator-extra" | "page")
}

fn value(before: &str, label: &str, text: &str, joining: &str, at: Option<usize>, variable: &str, real: &str) -> Value {
    let mut out = Value { joining: joining.replacen('\\', "", 1), ..Value::default() };
    let own;
    let label = if label.is_empty() && short_label(variable).is_none() {
        own = format!("var:{variable}");
        &own
    } else {
        label
    };
    let named = label.trim();
    if !named.is_empty() {
        out.foreign = real == "page" && at == Some(0) && !matches!(named, "p." | "pp.");
        out.visible = out.foreign;
        named.clone_into(&mut out.label);
        before.clone_into(&mut out.label_before);
        label.get(label.trim_end().len()..).unwrap_or_default().clone_into(&mut out.label_space);
    }
    // A hyphen loses its spaces.
    if out.joining.contains('-') {
        out.joining.retain(|c| !c.is_whitespace());
    }
    match NUMBER.as_ref().and_then(|p| p.captures(text)) {
        Some(m) => {
            m.get(1).map_or("", |x| x.as_str()).clone_into(&mut out.particle);
            m.get(2).map_or("", |x| x.as_str()).clone_into(&mut out.value);
        }
        None => text.clone_into(&mut out.value),
    }
    out
}

impl Engine {
    /// What a numeric field holds, taken apart the first time the cite asks.
    pub(crate) fn parsed(&mut self, variable: &str) -> &mut Parsed {
        // Asking for the words that join numbers counts as something written, as in citeproc-js.
        self.t.renders = true;
        if !self.t.numbers.get(variable).is_some_and(|p| !p.values.is_empty()) {
            let text = if variable == "locator" { self.t.cite.as_ref().map(|c| c.locator.clone()) } else { self.t.item.text(variable).map(str::to_owned) };
            let p = text.filter(|t| !t.is_empty()).map(|t| self.take_apart(&t, variable)).unwrap_or_default();
            self.t.numbers.insert(variable.to_owned(), p);
        }
        self.t.numbers.entry(variable.to_owned()).or_default()
    }

    fn take_apart(&self, text: &str, real: &str) -> Parsed {
        let variable = if real == "page-first" { "page" } else { real };
        let mut p = Parsed::default();
        let label = short_label(variable);
        if digits(text) && !pinpoint(variable) && label.and_then(long_label).is_none_or(|l| l == variable && self.locale().has(l)) {
            p.values.push(Value { value: text.to_owned(), label: label.map_or_else(|| format!("var:{variable}"), str::to_owned), label_space: " ".to_owned(), numeric: true, joins: true, ..Value::default() });
        } else {
            let hidden;
            let text = if real == "number" && self.t.item.kind == "legal_case" && text.contains('-') {
                hidden = text.replace("\\-", "-").replace('-', "\\-");
                &hidden
            } else {
                text
            };
            p.values = self.values(text, variable, real);
            self.mark_labels(&mut p.values, variable);
        }
        if let [one] = p.values.as_mut_slice() {
            if variable == "number" && one.value.contains('|') {
                one.value = one.value.replace('|', ", ");
                one.numeric = true;
                one.plural = true;
                one.joins = false;
            }
            if is(&FRACTION, &one.value) {
                one.numeric = true;
                one.plural = false;
                one.joins = false;
            }
        }
        if let Some(first) = p.values.first_mut() {
            if first.numeric && variable.starts_with("number-of-") && parse_int(text).is_some_and(|n| n > 1) {
                first.plural = true;
            }
            p.numeric = first.numeric;
            p.plural = first.plural;
            p.label = long_label(&first.label);
            if variable == "number" && p.label == Some("issue") && self.locale().has("number") {
                p.label = Some("number");
            }
            if variable == "page" && first.foreign {
                p.label_form = Some("short".to_owned());
            }
        }
        p
    }

    /// The field in numbers and what joins them (`parseString`).
    fn values(&self, text: &str, variable: &str, real: &str) -> Vec<Value> {
        let l = self.locale();
        let default = short_label(variable).unwrap_or_default();
        let mut s = text.trim().to_owned();
        let first = s.split(' ').next().unwrap_or_default();
        if !first.is_empty() && long_label(first).is_none() {
            let own = if pinpoint(variable) {
                match self.t.cite.as_ref().filter(|c| variable == "locator" && !c.label.is_empty()) {
                    Some(c) => short_label(&c.label),
                    None => Some("p."),
                }
            } else {
                short_label(variable)
            };
            if let Some(own) = own {
                s = format!("{own} {s}");
            }
        }
        if variable == "page" {
            s = s.replace('\u{2013}', "-");
        }
        let kept = s.contains("\\-");
        if kept {
            s = s.split("\\-").map(|p| p.replace('-', "\u{2013}")).collect::<Vec<_>>().join("-").replace('\\', "");
        }
        let and = l.term("and", "long", None, None).unwrap_or("and");
        let symbol = l.term("and", "symbol", None, None).filter(|s| *s != and).unwrap_or("&");
        let (mut parts, mut joints) = l.joints(kept).map_or_else(|| (vec![s.clone()], Vec::new()), |p| joints(&s, p));
        if kept && let Some(first) = joints.first().cloned() {
            // Its pattern finds only the first, and gives it twice.
            for (i, j) in joints.iter_mut().enumerate() {
                *j = if i < 2 { first.clone() } else { String::new() };
            }
        }
        for (j, before) in joints.iter_mut().zip(&parts) {
            if j.trim() == "&" {
                *j = if before.ends_with(|c: char| c.is_ascii_alphabetic()) && before.starts_with(|c: char| c.is_ascii_alphabetic()) { symbol.to_owned() } else { format!(" {symbol} ") };
            }
        }
        for i in (0..joints.len()).rev() {
            if joints.get(i).is_some_and(|j| j == "-")
                && parts.get(i).is_some_and(|p| is(&SUBSECTION, p))
                && parts.get(i + 1).is_some_and(|p| !p.is_empty() && p.chars().all(|c| c == ',' || c.is_ascii_alphabetic()))
            {
                joints.remove(i);
                let after = parts.remove(i + 1);
                if let Some(p) = parts.get_mut(i) {
                    p.push('-');
                    p.push_str(&after);
                }
            }
        }
        let mut out: Vec<Value> = Vec::new();
        let mut label = default.to_owned();
        let mut before = String::new();
        let other = |before: &str, label: &str| if before == label.trim() { String::new() } else { before.to_owned() };
        for (n, part) in parts.iter().enumerate() {
            let joining = joints.get(n).map_or("", String::as_str);
            let (mut words, mut labels) = LABEL.as_ref().map_or_else(|| (vec![part.clone()], Vec::new()), |p| self::joints(part, p));
            if labels.is_empty() {
                out.push(value(&other(&before, &label), &label, part, joining, None, variable, real));
                continue;
            }
            for j in (1..words.len()).rev() {
                let (Some(a), Some(b)) = (words.get(j - 1), words.get(j)) else { continue };
                if !a.is_empty() && !(numbered(a) && numbered(b)) {
                    let b = words.remove(j);
                    let m = labels.remove(j - 1);
                    if let Some(a) = words.get_mut(j - 1) {
                        a.push_str(&m);
                        a.push_str(&b);
                    }
                }
            }
            if let Some(slug) = labels.first().map(|m| m.trim().to_owned()) {
                let is_label = long_label(&slug).is_some_and(|t| l.has(t) && (matches!(variable, "locator" | "number" | "locator-extra" | "page") || t == variable));
                if is_label {
                    before = slug;
                } else if n == 0 {
                    labels.remove(0);
                    let next = if words.len() > 1 { words.remove(1) } else { String::new() };
                    if let Some(w) = words.first_mut() {
                        *w = format!("{w} {slug} {next}");
                    }
                }
            }
            let last = words.len().saturating_sub(1);
            for (j, w) in words.iter().enumerate() {
                if w.is_empty() && j != last {
                    continue;
                }
                if let Some(m) = j.checked_sub(1).and_then(|j| labels.get(j)) {
                    label.clone_from(m);
                }
                out.push(value(&other(&before, &label), &label, w.trim(), if j == last { joining } else { "" }, Some(n * 2), variable, real));
            }
        }
        for i in 1..out.len() {
            let named = out.get(i).is_some_and(|v| !v.label.is_empty());
            if let Some(v) = out.get_mut(i - 1).filter(|v| v.joining.is_empty() && named) {
                " ".clone_into(&mut v.joining);
            }
        }
        out
    }

    /// Which are numbers, which join their neighbours, and where a label is shown
    /// (`setPluralsAndNumerics`).
    fn mark_labels(&self, values: &mut [Value], variable: &str) {
        // `2nd, rev. ed.` is written as it is, without another `ed.`
        let said = variable == "edition" && values.iter().any(|v| says_edition(&v.value) || says_edition(&v.label) && !v.label.starts_with("var:"));
        let many = matches!(variable, "locator" | "number" | "locator-extra" | "page");
        let mut start = 0;
        while let Some(first) = values.get(start) {
            let label = first.label.clone();
            let n = values.iter().skip(start).take_while(|v| v.label == label).count();
            let joins = parse_int(&first.value).is_some() || roman(&first.value);
            let numeric = !said && !first.value.is_empty() && (is(&COUNTED, &first.value) || variable == "page" && n > 1 && in_section(&first.value));
            // `2nd, revised` is one edition.
            let counted = if variable == "edition" { values.iter().skip(start).take(n).filter(|v| is(&COUNTED, &v.value)).count() } else { n };
            for v in values.iter_mut().skip(start).take(n) {
                v.numeric = numeric;
                v.joins = joins;
                v.plural = numeric && joins && counted > 1;
            }
            if !label.starts_with("var:") {
                let shown = start > 0 || if many { !long_label(&label).is_some_and(|t| self.locale().has(t)) } else { long_label(&label) != Some(variable) };
                if shown && let Some(v) = values.get_mut(start) {
                    v.visible = true;
                }
            }
            start += n;
        }
    }

    fn delimiter_for(&self, variable: &str, v: &Value, joining: &str, numeric: bool) -> String {
        let term = |t| self.locale().term(t, "long", None, None).filter(|t| !t.is_empty()).unwrap_or("\u{2013}").to_owned();
        if joining == "-" && numeric {
            let named = if v.label_before.is_empty() { &v.label } else { &v.label_before };
            if !pinpoint(variable) || long_label(named).is_some_and(|l| self.locale().term(l, "long", None, None).is_some_and(|t| !t.is_empty())) {
                if matches!(variable, "page" | "locator" | "locator-extra" | "issue" | "volume" | "edition" | "number") {
                    return term("page-range-delimiter");
                }
                if variable == "collection-number" {
                    return term("year-range-delimiter");
                }
            }
        }
        joining.to_owned()
    }

    /// Ranges are written as the style wants them (`fixRanges`).
    fn ranges(&self, values: &mut [Value], variable: &str) {
        if !matches!(variable, "page" | "chapter-number" | "collection-number" | "edition" | "issue" | "number" | "number-of-pages" | "number-of-volumes" | "volume" | "locator" | "locator-extra") {
            return;
        }
        let mut label: Option<String> = None;
        let mut count = 0;
        for i in 0..values.len() {
            let Some(v) = values.get_mut(i) else { break };
            if !v.joins {
                count = 0;
                label = None;
                v.joining = self.delimiter_for(variable, v, &v.joining, v.numeric);
            } else if label.as_ref() == Some(&v.label) {
                if v.joining == "-" {
                    count = 1;
                } else {
                    count += 1;
                    if count == 2 {
                        self.range(values, i, variable, &mut count);
                    }
                }
            } else {
                label = Some(v.label.clone());
                count = 1;
            }
        }
        if count == 2 {
            self.range(values, values.len().saturating_sub(1), variable, &mut count);
        }
    }

    /// The range of the number at `i` and the one before it (`manglePageNumbers`).
    fn range(&self, values: &mut [Value], i: usize, variable: &str, count: &mut usize) {
        let Some([a, b]) = i.checked_sub(1).and_then(|s| values.get_mut(s..=i)) else { return };
        let pages = variable == "page" || matches!(variable, "locator" | "locator-extra") && (b.label == "p." || b.label_before == "p.");
        // `A1-3` and `1.1-1.20`, whose hyphen citeproc-js leaves.
        let sections = in_section(&a.value) && in_section(&b.value);
        let short = !a.particle.is_empty() && b.particle.is_empty() && parse_int(&a.value).zip(parse_int(&b.value)).is_some_and(|(a, b)| a < b);
        if pages && a.joining == "-" && (sections || short) {
            a.joining = self.delimiter_for(variable, b, "-", true);
            *count = 0;
            return;
        }
        if a.particle != b.particle {
            return;
        }
        if a.joining != "-" {
            *count = 1;
            return;
        }
        let (from, to) = (parse_int(&a.value), parse_int(&b.value));
        if self.style.page_range.as_ref().is_none_or(String::is_empty) && from.zip(to).is_some_and(|(a, b)| a > b) {
            a.joining = self.delimiter_for(variable, b, &a.joining, true);
            return;
        }
        let whole = if pages && from.is_some() && to.is_some() {
            self.span(&format!("{}{} - {}{}", a.particle, a.value, b.particle, b.value), "page", self.style.page_range.as_deref(), false)
        } else {
            let plain = |s: &str| digits(s) || roman(s);
            if plain(&a.value) && plain(&b.value) {
                self.locale().term("page-range-delimiter", "long", None, None).unwrap_or_default().clone_into(&mut a.joining);
            }
            format!("{}{}{}", a.value, a.joining.replacen("\\-", "-", 1), b.value)
        };
        if let Some(m) = RANGE.as_ref().and_then(|p| p.captures(&whole)) {
            let g = |i| m.get(i).map_or("", |x| x.as_str());
            a.joining = self.delimiter_for(variable, b, g(3), b.numeric);
            g(1).clone_into(&mut a.particle);
            g(2).clone_into(&mut a.value);
            g(4).clone_into(&mut b.particle);
            g(5).clone_into(&mut b.value);
        }
        *count = 0;
    }

    /// One range in a text, in the style's form of ranges (`PageRangeMangler`).
    pub(crate) fn span(&self, text: &str, kind: &str, format: Option<&str>, year: bool) -> String {
        // The style's own language says what joins a range, whatever language the entry is in.
        let term = |l: &crate::locale::Locale| l.term(&format!("{kind}-range-delimiter"), "long", None, None).unwrap_or_default().to_owned();
        let main = term(&self.locales[self.main]);
        let delimiter = if main == "-" { term(self.locale()) } else { main };
        let delimiter = delimiter.as_str();
        let mut s = String::with_capacity(text.len());
        for c in text.chars() {
            let dash = c == '-' || c == '\u{2013}' || delimiter.contains(c) && !c.is_ascii_alphanumeric() && c != ' ';
            if dash && !s.is_empty() && !s.ends_with('\\') {
                s.truncate(s.trim_end().len());
                s.push('-');
            } else if !(c == ' ' && s.ends_with('-')) {
                s.push(c);
            }
        }
        let Some(m) = SPAN.as_ref().and_then(|p| p.captures(&s)) else { return s.replace('-', delimiter) };
        let g = |i| m.get(i).map_or("", |x| x.as_str());
        let (before, from, after, to) = (g(1), g(2), g(3), g(4));
        let (start, end) = m.get(0).map_or((0, 0), |m| (m.start(), m.end()));
        let mut whole = String::new();
        whole.push_str(&s.get(..start).unwrap_or_default().replace('-', delimiter));
        let full = if after.is_empty() && m.get(3).is_none() || before == after {
            let full = if to.len() < from.len() { format!("{}{to}", from.get(..from.len() - to.len()).unwrap_or_default()) } else { to.to_owned() };
            parse_int(from).zip(parse_int(&full)).filter(|(a, b)| a < b).map(|(a, b)| (full, a, b))
        } else {
            None
        };
        if let Some((full, a, b)) = full {
            let last = |d: i64| (b % d).to_string();
            let tens = |from: u32| (from..b.to_string().len().try_into().unwrap_or(0)).map(|i| 10_i64.saturating_pow(i)).find(|d| a / d == b / d);
            let short = match format {
                Some("minimal") => minimal(from, &full, 0, false),
                Some("minimal-two") => minimal(from, &full, 2, year),
                Some("chicago" | "chicago-15") => {
                    if a > 100 && a % 100 != 0 && a / 100 == b / 100 {
                        last(100)
                    } else if a >= 10000 {
                        tens(3).map_or(full, last)
                    } else {
                        full
                    }
                }
                Some("chicago-16") if a > 100 && a % 100 != 0 => tens(2).map_or(full, last),
                _ => full,
            };
            let again = !matches!(format, Some("minimal" | "minimal-two" | "chicago" | "chicago-15" | "chicago-16"));
            whole.extend([before, from, delimiter, if again { before } else { "" }, &short]);
        } else {
            whole.extend([before, from, delimiter, after, to]);
        }
        whole.push_str(&s.get(end..).unwrap_or_default().replace('-', delimiter));
        whole
    }

    /// Writes a numeric field, each of its numbers as one that may join its neighbours.
    pub(crate) fn write_number(&mut self, variable: &str, look: &Look, numeral: Numeral) {
        self.parsed(variable);
        let Some(mut p) = self.t.numbers.remove(variable) else { return };
        let kind = if variable == "page-first" { "page" } else { variable };
        self.ranges(&mut p.values, kind);
        let looking = self.t.just_looking;
        let mut outer = if looking { Look::default() } else { Look { delimiter: None, case: None, ..look.clone() } };
        let inner = if looking { Look { delimiter: None, ..look.clone() } } else { Look { case: look.case, ..Look::default() } };
        if !looking
            && p.values.first().is_some_and(|v| v.value.starts_with('"'))
            && p.values.last().is_some_and(|v| v.value.ends_with('"') && (p.values.len() > 1 || v.value.len() > 1))
        {
            if let Some(v) = p.values.first_mut() {
                v.value.remove(0);
            }
            if let Some(v) = p.values.last_mut() {
                v.value.pop();
            }
            outer.decor.push(Decor::Quotes);
        }
        self.open(&outer);
        let master = p.values.first().map(|v| v.label.clone()).unwrap_or_default();
        let holds = self.locale().holds;
        let labels: Vec<String> = p
            .values
            .iter()
            .map(|v| {
                if !holds && !v.visible {
                    return String::new();
                }
                let form = p.label_form.as_deref().unwrap_or(if v.label == master { "long" } else { "short" });
                let name = v.label.strip_prefix("var:").or_else(|| long_label(&v.label));
                name.and_then(|n| self.term(n, form, Some(usize::from(v.plural)), None)).unwrap_or_default()
            })
            .collect();
        let decor = Look { decor: std::mem::take(&mut p.label_decor), ..Look::default() };
        let mut last: Option<&str> = None;
        for (i, (v, label)) in p.values.iter().zip(&labels).enumerate() {
            // `第%s卷`: what is before the number and after it.
            let around = label.split_once("%s");
            let mut look = inner.clone();
            if self.t.dated_key && self.t.sorting() && i == 0 {
                look.prefix.insert(0, ' ');
            }
            match around {
                Some((before, after)) if !before.is_empty() && !after.is_empty() => {
                    look.prefix.push_str(before);
                    look.suffix.insert_str(0, after);
                }
                _ if !v.visible => {}
                Some((before, "")) if !before.is_empty() => {
                    self.write(before, &decor, crate::queue::How::default());
                }
                Some((_, after)) if !after.is_empty() => {}
                _ => {
                    let label = if label.is_empty() { &v.label } else { label };
                    self.write_plain(&format!("{label}{}", v.label_space));
                }
            }
            look.suffix.push_str(&v.joining.replacen("\\-", "-", 1));
            if v.joins {
                let number = (digits(&v.value) && !v.value.starts_with('0') && v.value.len() < 16).then(|| parse_int(&v.value)).flatten();
                let mut b = Blob::new(Body::default(), &look);
                match number {
                    Some(num) => {
                        b.num = Some(Box::new(Num {
                            num,
                            particle: v.particle.clone(),
                            numeral: if v.label == master { numeral } else { Numeral::Plain },
                            gender: self.locale().genders.get(variable).copied(),
                            ..Num::default()
                        }));
                    }
                    None => {
                        let s = format!("{}{}", v.particle, v.value);
                        b.body = Body::Text(look.case.map_or_else(|| s.clone(), |c| self.cased(c, &s)));
                    }
                }
                self.write_blob(b);
            } else {
                self.write_plain_as(&format!("{}{}", v.particle, v.value), &look);
            }
            if let Some(("", after)) = around.filter(|a| !a.1.is_empty())
                && (*last.get_or_insert(&v.label) != v.label || i + 1 == p.values.len())
            {
                self.write(after, &decor, crate::queue::How::default());
            }
            last = Some(&v.label);
            self.t.term_predecessor = true;
        }
        self.close();
        p.label_decor = decor.decor;
        self.t.numbers.insert(variable.to_owned(), p);
    }

    fn write_plain_as(&mut self, s: &str, look: &Look) {
        self.write(s, look, crate::queue::How::default());
    }
}

/// A text and what its pattern found in it, which stands between.
fn joints(s: &str, p: &Regex) -> (Vec<String>, Vec<String>) {
    let mut parts = Vec::new();
    let mut found = Vec::new();
    let mut at = 0;
    for m in p.find_iter(s) {
        parts.push(s.get(at..m.start()).unwrap_or_default().to_owned());
        found.push(m.as_str().to_owned());
        at = m.end();
    }
    parts.push(s.get(at..).unwrap_or_default().to_owned());
    (parts, found)
}

/// The end of a range without the digits it shares with its start.
fn minimal(from: &str, to: &str, least: usize, year: bool) -> String {
    if from.len() != to.len() {
        return to.to_owned();
    }
    let same = from.bytes().zip(to.bytes()).take_while(|(a, b)| a == b).count();
    let cut = same.min(to.len().saturating_sub(least));
    if year && least > 0 && to.len() - cut == 3 {
        return to.to_owned();
    }
    to.get(cut..).unwrap_or_default().to_owned()
}

impl Parsed {
    /// A number that is one.
    pub fn plain(variable: &str, n: usize) -> Self {
        let value = Value { value: n.to_string(), label: format!("var:{variable}"), numeric: true, joins: true, ..Value::default() };
        Self { values: vec![value], numeric: true, ..Self::default() }
    }
}
