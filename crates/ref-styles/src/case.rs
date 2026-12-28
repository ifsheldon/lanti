//! Upper and lower case (`CSL.Output.Formatters`): of a title in English, of a sentence, of a first
//! word, with what is marked `nocase` and what is quoted left as it is.

use std::collections::HashSet;

use crate::chars::{len, space, trim};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Case {
    Lower,
    Upper,
    Sentence,
    Title,
    First,
    All,
    /// As it is, even where the title's own rule would change it.
    Keep,
}

impl Case {
    pub fn read(s: &str) -> Option<Self> {
        Some(match s {
            "lowercase" => Self::Lower,
            "uppercase" => Self::Upper,
            "sentence" => Self::Sentence,
            "title" => Self::Title,
            "capitalize-first" => Self::First,
            "capitalize-all" => Self::All,
            _ => return None,
        })
    }
}

/// The languages whose letters change case in a way of their own.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Letters {
    #[default]
    Usual,
    /// `i` and `İ`, `ı` and `I`.
    Turkish,
    /// Capitals have no accents.
    Greek,
}

impl Letters {
    pub fn of(lang: &str) -> Self {
        match lang.split(['-', '_']).next().unwrap_or_default() {
            l if l.eq_ignore_ascii_case("tr") || l.eq_ignore_ascii_case("az") => Self::Turkish,
            l if l.eq_ignore_ascii_case("el") => Self::Greek,
            _ => Self::Usual,
        }
    }

    pub fn lower(self, s: &str) -> String {
        match self {
            Self::Turkish => s.replace('İ', "i").replace('I', "ı").to_lowercase(),
            _ => s.to_lowercase(),
        }
    }

    pub fn upper(self, s: &str) -> String {
        match self {
            Self::Turkish => s.replace('i', "İ").to_uppercase(),
            Self::Greek => s.to_uppercase().chars().map(unaccented).collect(),
            Self::Usual => s.to_uppercase(),
        }
    }
}

const fn unaccented(c: char) -> char {
    match c {
        'Ά' => 'Α',
        'Έ' => 'Ε',
        'Ή' => 'Η',
        'Ί' => 'Ι',
        'Ό' => 'Ο',
        'Ύ' => 'Υ',
        'Ώ' => 'Ω',
        c => c,
    }
}

/// The words a title keeps small. `.` in one stands for any character, for citeproc-js makes a
/// pattern of them as they are: `v.` is also `vi`.
#[derive(Clone, Default, Debug)]
pub struct Small {
    words: HashSet<String>,
    patterns: Vec<String>,
}

const SMALL: &str = "about above across afore after against al along alongside amid amidst among amongst anenst apropos apud around as aside astride at athwart atop barring before behind below beneath beside besides between beyond but by circa despite down during et except for forenenst from given in inside into lest like modulo near next notwithstanding of off on onto out over per plus pro qua sans since than through throughout thruout till to toward towards under underneath until unto up upon versus vs. v. vs v via vis-à-vis with within without or yet so nor a an the de d' von van c ca and";

impl Small {
    pub fn english() -> Self {
        Self::of(SMALL.split(' '))
    }

    pub fn of<'a>(words: impl Iterator<Item = &'a str>) -> Self {
        let (patterns, words): (Vec<String>, Vec<String>) = words.map(str::to_owned).partition(|w| w.contains('.'));
        Self { words: words.into_iter().collect(), patterns }
    }

    pub fn has(&self, word: &str) -> bool {
        let one = |w: &str| {
            self.words.contains(w)
                || self.patterns.iter().any(|p| {
                    let mut c = w.chars();
                    p.chars().all(|x| c.next().is_some_and(|y| x == '.' || x == y)) && c.next().is_none()
                })
        };
        one(word) || word.contains(space) && word.split(space).any(one)
    }
}

/// What a tag is written like once its attributes are set in order.
pub const CAPS_SPACED: &str = "<span style=\"font-variant: small-caps;\">";
pub const CAPS: &str = "<span style=\"font-variant:small-caps;\">";
pub const NOCASE: &str = "<span class=\"nocase\">";
pub const NODECOR: &str = "<span class=\"nodecor\">";

/// The `<span>`s that mean something, each written one way.
pub fn plain_spans(s: &str, caps: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut left = s;
    while let Some((before, after)) = left.split_once("<span") {
        out.push_str(before);
        let inside = after.trim_start_matches(space);
        let known = [("class=\"nocase\"", NOCASE), ("class=\"nodecor\"", NODECOR)]
            .into_iter()
            .find_map(|(a, tag)| Some((inside.strip_prefix(a)?, tag)))
            .or_else(|| {
                let v = inside.strip_prefix("style=\"font-variant:")?.trim_start_matches(space).strip_prefix("small-caps")?;
                Some((v.trim_prefix(";").strip_prefix('"')?, caps))
            })
            .filter(|_| inside.len() < after.len())
            .and_then(|(rest, tag)| Some((rest.split_once('>')?.1, tag)));
        if let Some((rest, tag)) = known {
            out.push_str(tag);
            left = rest;
        } else {
            out.push_str("<span");
            left = after;
        }
    }
    out.push_str(left);
    out
}

const TAGS: [&str; 14] = [CAPS_SPACED, NOCASE, NODECOR, "</span>", "<i>", "</i>", "<sc>", "</sc>", "<b>", "</b>", "<sub>", "</sub>", "<sup>", "</sup>"];

/// The length of the mark that `s` begins with.
fn mark(s: &str) -> Option<usize> {
    let mut chars = s.chars();
    match chars.next()? {
        c @ ('‘' | '’' | '“' | '”' | '"' | '\'' | '-' | '–' | '—' | '/' | '.' | ',' | ';' | '?' | '!' | ':' | '[' | ']' | '(' | ')') => Some(c.len_utf8()),
        ' ' if matches!(chars.next(), Some('"' | '\'')) => Some(2),
        '<' => TAGS.iter().find(|t| s.starts_with(**t)).map(|t| t.len()),
        _ => None,
    }
}

struct Pieces {
    tags: Vec<String>,
    texts: Vec<String>,
    /// The texts as they were.
    was: Vec<String>,
}

fn split(s: &str) -> Pieces {
    let s = if s.contains("<span") { plain_spans(s, CAPS_SPACED) } else { s.to_owned() };
    let (mut tags, mut texts) = (Vec::new(), Vec::new());
    let (mut from, mut at) = (0, 0);
    while let Some(left) = s.get(at..).filter(|l| !l.is_empty()) {
        if let Some(n) = mark(left) {
            texts.push(s.get(from..at).unwrap_or_default().to_owned());
            tags.push(left.get(..n).unwrap_or_default().to_owned());
            at += n;
            from = at;
        } else {
            at += left.chars().next().map_or(1, char::len_utf8);
        }
    }
    texts.push(s.get(from..).unwrap_or_default().to_owned());
    for (tag, text) in tags.iter_mut().zip(texts.iter_mut().skip(1)) {
        // An apostrophe belongs to what follows it.
        if tag == "'" && !text.is_empty() && !text.starts_with(' ') {
            text.insert(0, '\'');
            tag.clear();
        }
    }
    Pieces { was: texts.clone(), tags, texts }
}

/// Between two words.
const fn gap(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | '\u{2000}'..='\u{200b}' | '\u{205f}' | '\u{3000}')
}

/// The words of a text, each with where it is.
fn words(s: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut from = 0;
    let mut in_gap = false;
    for (i, c) in s.char_indices() {
        if gap(c) != in_gap {
            if in_gap {
                from = i;
            } else {
                out.push((from, s.get(from..i).unwrap_or_default()));
            }
            in_gap = !in_gap;
        }
    }
    out.push(if in_gap { (s.len(), "") } else { (from, s.get(from..).unwrap_or_default()) });
    out
}

struct Quote {
    opener: &'static str,
    closer: &'static str,
    at: Option<usize>,
}

/// Whether a text ends in a word of one letter, as `Growth of E` does.
pub fn ends_in_letter(s: &str) -> bool {
    let word = s.rsplit(gap).next().unwrap_or_default();
    len(word) == 1 && word.chars().all(char::is_alphabetic)
}

/// The rest of a family name that begins so: `van der Waals`, `de la Cruz`.
fn goes_on(before: &str, lower: &str) -> bool {
    match before {
        "van" | "von" => matches!(lower, "der" | "den" | "dem" | "het"),
        "de" => matches!(lower, "la" | "las" | "los"),
        "et" => lower == "al",
        _ => false,
    }
}

/// Words a title in capitals keeps so.
const CAPITALS: &str = "ACM ADHD AI AIDS ANOVA API ASEAN BBC BMI BRCA BRICS CIA COPD COVID CT DARPA DNA DOI EEG EKG ECG ECMO EPA ESA ESL EU EUV FAO FBI FDA GDP GIS GPU HIV HPV IBM ICU IEEE IMF IOT IQ IPA IPCC ISO IUCN IVF LGBTQ LIGO LLM MIT MOOC NASA NATO NIH NOAA NSA NSAID OCD OECD OPEC PISA PLOS PTSD RCT RNA SARS SIAM TESOL UAE UAV UK UN UNESCO UNICEF USA US USSR UV WHO WTO";

/// Whether a word in capitals is one that always is: a number's, a short form's.
fn stays(w: &str) -> bool {
    let vowels = |c| matches!(c, 'A' | 'E' | 'I' | 'O' | 'U' | 'Y');
    w.chars().any(|c| c.is_ascii_digit()) || w == "I" || w.is_ascii() && !w.contains(vowels) || !w.contains(|c| !matches!(c, 'I' | 'V' | 'X')) || CAPITALS.split(' ').any(|k| k == w)
}

/// A title all in capitals in small ones, but for the words that stay; none when it isn't one. Two words
/// of it at least have to be no short form: `HIV/AIDS IN THE UK` may be meant so.
pub fn calm(s: &str, letters: Letters) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    let mut plain = 0;
    let mut kept = 0u32;
    let mut left = s;
    while let Some(c) = left.chars().next() {
        if c == '<' && let Some((tag, after)) = left.split_once('>') {
            // What is marked to keep its case has it.
            if tag.starts_with("<span") {
                kept += 1;
            } else if tag == "</span" {
                kept = kept.saturating_sub(1);
            }
            out.push_str(tag);
            out.push('>');
            left = after;
            continue;
        }
        let end = left.find(|c: char| !c.is_alphanumeric() && !matches!(c, '\'' | '’')).unwrap_or(left.len());
        if end == 0 {
            out.push(c);
            left = crate::chars::rest(left);
            continue;
        }
        let (w, after) = left.split_at_checked(end)?;
        left = after;
        if kept > 0 {
            out.push_str(w);
            continue;
        }
        if w.chars().any(char::is_lowercase) {
            return None;
        }
        let decade = w.strip_suffix("0S").is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
        // `VITAMIN A`, but `A REVIEW`.
        let letter = len(w) == 1 && !after.starts_with(' ');
        if !decade && (letter || stays(w)) {
            out.push_str(w);
        } else {
            plain += usize::from(len(w) > 2);
            out.push_str(&letters.lower(w));
        }
    }
    (plain > 1).then_some(out)
}

struct Run<'a> {
    case: Case,
    letters: Letters,
    small: Option<&'a Small>,
    first: bool,
    after_punct: bool,
    /// The next word stays: a species after its genus in short, `E. coli`, or the rest of a word.
    kept: bool,
    /// The last word: the text it is in, and where.
    last: Option<(usize, usize)>,
}

impl Run<'_> {
    /// Its first letter a capital, but for a Greek letter by itself, which is a sign.
    fn capital(&self, w: &str) -> String {
        let start = w.len() - w.trim_start_matches(space).len();
        let (before, word) = w.split_at_checked(start).unwrap_or(("", w));
        let Some(c) = word.chars().next() else { return w.to_owned() };
        let rest = word.trim_prefix(c);
        if rest.is_empty() && ('\u{370}'..='\u{3ff}').contains(&c) {
            return w.to_owned();
        }
        format!("{before}{}{rest}", self.letters.upper(c.encode_utf8(&mut [0; 4])))
    }

    fn is_small(&self, lower: &str) -> bool {
        self.small.is_none_or(|s| s.has(lower))
    }

    /// `leads`: its last word is the first of a compound.
    fn text(&mut self, s: &str, at: usize, leads: bool) -> String {
        match self.case {
            Case::Lower => self.letters.lower(s),
            Case::Upper => self.letters.upper(s),
            Case::Sentence => {
                let mut out = String::with_capacity(s.len());
                for (i, w) in s.split(' ').enumerate() {
                    if i > 0 {
                        out.push(' ');
                    }
                    if w.is_empty() {
                    } else if self.first {
                        out.push_str(&self.capital(w));
                        self.first = false;
                    } else {
                        out.push_str(&self.letters.lower(w));
                    }
                }
                out
            }
            Case::Title if trim(s).is_empty() => s.to_owned(),
            Case::Title | Case::First | Case::All => self.by_word(s, at, leads),
            Case::Keep => s.to_owned(),
        }
    }

    fn by_word(&mut self, s: &str, at: usize, leads: bool) -> String {
        let mut out = String::with_capacity(s.len() + 2);
        let words = words(s);
        let n = words.len();
        let mut from = 0;
        let mut before = String::new();
        let mut next = std::mem::take(&mut self.kept);
        for (j, (start, w)) in words.into_iter().enumerate() {
            if w.is_empty() {
                continue;
            }
            let lower = self.letters.lower(w);
            let kept = std::mem::take(&mut next) || goes_on(&before, &lower);
            before.clone_from(&lower);
            let change = match self.case {
                Case::Title => {
                    let big = len(w) > 1 && !kept && (!self.is_small(&lower) || leads && j + 1 == n) || self.first || self.after_punct;
                    self.after_punct = false;
                    self.last = (!kept).then_some((at, out.len() + start - from));
                    big
                }
                Case::First => self.first,
                _ => true,
            };
            if self.case != Case::All {
                self.first = false;
            }
            if change && w == lower {
                out.push_str(s.get(from..start).unwrap_or_default());
                out.push_str(&self.capital(w));
                from = start + w.len();
            }
            if self.case == Case::First {
                break;
            }
        }
        out.push_str(s.get(from..).unwrap_or_default());
        out
    }
}

/// The text's first character as it was.
fn restore(p: &mut Pieces, at: usize) {
    if let (Some(text), Some(c)) = (p.texts.get_mut(at + 1), p.was.get(at + 1).and_then(|w| w.chars().next()))
        && !text.is_empty()
    {
        let rest = crate::chars::rest(text);
        *text = format!("{c}{rest}");
    }
}

/// The mark before the one at `i`.
fn before(i: usize, p: &Pieces) -> Option<&String> {
    p.tags.get(i.checked_sub(1)?)
}

/// Whether the text at `i` ends in the first word of a compound, which has a capital even if it is a small
/// word: `on` in `The on-demand economy`, not `of` in `state-of-the-art`.
fn leads(p: &Pieces, i: usize) -> bool {
    p.tags.get(i).is_some_and(|t| t == "-") && (before(i, p).is_none_or(|t| t != "-") || p.texts.get(i).is_some_and(|t| t.contains(gap)))
}

/// Words that begin with a letter by itself; so does any with an `e` (`e-learning`). Another letter before
/// a hyphen is a sign and stays: `t-test`, `p-value`, `k-means`.
const LETTERED: [(&str, &str); 6] = [("a", "priori"), ("a", "posteriori"), ("t", "shirt"), ("u", "turn"), ("x", "ray"), ("à", "la")];

/// The text at `i`, the letter that a word such as `x-ray` begins with a capital.
fn lettered(p: &Pieces, i: usize) -> String {
    let Some(text) = p.texts.get(i) else { return String::new() };
    let at = text.char_indices().next_back().map_or(0, |(at, _)| at);
    let (start, letter) = text.split_at_checked(at).unwrap_or((text, ""));
    let begins = |after: &String| match letter {
        "e" => after.starts_with(char::is_alphabetic),
        _ => LETTERED.iter().any(|(l, rest)| *l == letter && after.get(..rest.len()).is_some_and(|a| a.eq_ignore_ascii_case(rest))),
    };
    if p.tags.get(i).is_some_and(|t| t == "-") && (start.is_empty() || start.ends_with(gap)) && p.was.get(i + 1).is_some_and(begins) {
        return format!("{start}{}", letter.to_uppercase());
    }
    text.clone()
}

/// `s` in the case.
pub fn apply(case: Case, s: &str, letters: Letters, small: Option<&Small>) -> String {
    if s.is_empty() || matches!(case, Case::Keep) {
        return s.to_owned();
    }
    let quoting = !matches!(case, Case::Lower | Case::Upper);
    let mut run = Run { case, letters, small, first: matches!(case, Case::Sentence | Case::Title | Case::First), after_punct: false, kept: false, last: None };
    let mut p = split(s);
    let word = |p: &Pieces, i: usize| if case == Case::Title { lettered(p, i) } else { p.texts.get(i).cloned().unwrap_or_default() };
    let (first, leading) = (word(&p, 0), leads(&p, 0));
    if let Some(t) = p.texts.first_mut().filter(|t| !trim(t).is_empty()) {
        *t = run.text(&first, 0, leading);
    }
    let mut open: Vec<&str> = Vec::new();
    let mut quotes: Vec<Quote> = Vec::new();
    for i in 0..p.tags.len() {
        let (Some(tag), Some(text)) = (p.tags.get(i), p.texts.get(i + 1)) else { break };
        let blank = trim(text).is_empty();
        match tag.as_str() {
            CAPS_SPACED | NOCASE | NODECOR => open.push("</span>"),
            "<sc>" => open.push("</sc>"),
            "<sub>" => open.push("</sub>"),
            "<sup>" => open.push("</sup>"),
            t if open.last() == Some(&t) => {
                open.pop();
            }
            _ => {}
        }
        if case == Case::Title && tag.ends_with(['!', '?', ':']) {
            run.after_punct = true;
        }
        // What was asked is over: `“Who?” and Other Questions`.
        if matches!(tag.as_str(), "\"" | "'" | "”" | "’" | "</i>") && p.was.get(i).is_some_and(String::is_empty) && before(i, &p).is_some_and(|t| t.ends_with(['!', '?'])) {
            run.after_punct = false;
        }
        // Not after `U.S.`, whose last letter follows a mark.
        run.kept = tag == "."
            && text.starts_with(gap)
            && p.was.get(i).is_some_and(|w| ends_in_letter(w) && (w.contains(gap) || before(i, &p).is_none_or(|t| t != ".")));
        // `(Re)thinking`, `wom(e)n`: the rest of a word. `t-test` begins with a sign, `x-ray` with a word.
        let inside = match tag.as_str() {
            "(" | "[" => p.was.get(i).is_some_and(|w| w.ends_with(char::is_alphanumeric)),
            ")" | "]" => p.was.get(i).is_some_and(|w| w.ends_with(char::is_alphabetic)),
            _ => false,
        };
        run.kept |= inside && text.starts_with(char::is_alphabetic);
        if open.is_empty() {
            let text = run.text(&word(&p, i + 1), i + 1, leads(&p, i + 1));
            if let Some(t) = p.texts.get_mut(i + 1) {
                *t = text;
            }
        } else if !blank {
            run.last = None;
        }
        let opens = match p.tags.get(i).map(String::as_str) {
            Some(" \"") => Some((" '", "\"")),
            Some(" '") => Some((" \"", "'")),
            Some("‘") => Some(("‘", "’")),
            Some("“") => Some(("“", "”")),
            Some("’" | "”" | "\"" | "'") if quoting => None,
            _ => Some(("", "")),
        };
        if quoting {
            let wrong = match opens {
                Some(("", _)) => None,
                Some((opener, closer)) => {
                    let matches = quotes.last().is_none_or(|q| p.tags.get(i).is_some_and(|t| t == q.opener));
                    let before = if matches { None } else { quotes.pop() };
                    quotes.push(Quote { opener, closer, at: matches.then_some(i) });
                    before.and_then(|q| q.at)
                }
                None if quotes.last().is_some_and(|q| p.tags.get(i).is_some_and(|t| t == q.closer)) => {
                    quotes.pop();
                    None
                }
                None => Some(i),
            };
            if let Some(at) = wrong {
                restore(&mut p, at);
                run.last = None;
            }
        }
        if !blank {
            run.first = false;
            run.after_punct = false;
        }
    }
    for q in quotes {
        if let Some(at) = q.at {
            restore(&mut p, at);
        }
    }
    if let Some((at, from)) = run.last
        && let Some(text) = p.texts.get_mut(at)
        && let Some((before, word)) = text.split_at_checked(from)
    {
        let end = word.find(gap).unwrap_or(word.len());
        let (word, after) = word.split_at_checked(end).unwrap_or((word, ""));
        if len(word) > 1 && run.is_small(&letters.lower(word)) {
            *text = format!("{before}{}{after}", run.capital(word));
        }
    }
    let mut out = String::with_capacity(s.len() + 4);
    for (i, t) in p.texts.iter().enumerate() {
        out.push_str(t);
        if let Some(tag) = p.tags.get(i) {
            out.push_str(tag);
        }
    }
    out
}
