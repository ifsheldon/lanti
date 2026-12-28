//! A language's words, dates and rules, from its locale file and what the style says over it
//! (`localeSet`).

use std::collections::HashMap;

use regex::Regex;
use roxmltree::Node;

use crate::case::{Letters, Small};
use crate::markup::Quotes;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gender {
    Masculine,
    Feminine,
    Neuter,
}

impl Gender {
    pub fn read(s: &str) -> Option<Self> {
        Some(match s {
            "masculine" => Self::Masculine,
            "feminine" => Self::Feminine,
            "neuter" => Self::Neuter,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
struct Form {
    gender: Option<Gender>,
    form: String,
    one: String,
    many: Option<String>,
}

#[derive(Clone, Default, Debug)]
struct Term {
    forms: Vec<Form>,
}

impl Term {
    fn set(&mut self, f: Form) {
        self.forms.retain(|x| x.gender != f.gender || x.form != f.form);
        // There are 15: five forms in three genders. Each is compared with all.
        if self.forms.len() < 100 {
            self.forms.push(f);
        }
    }

    fn form(&self, gender: Option<Gender>, form: &str) -> Option<&Form> {
        self.forms.iter().find(|f| f.gender == gender && f.form == form)
    }
}

/// An attribute's name and value, as the date in the style lays them over the locale's.
pub type Attrs = Vec<(String, String)>;

#[derive(Clone, Default, Debug)]
pub struct DateForm {
    pub attrs: Attrs,
    pub parts: Vec<Attrs>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Match {
    LastDigit,
    LastTwo,
    Whole,
}

/// Endings of ordinals since CSL 1.0.1: which number, its gender, and the term's name.
type Ordinals = Vec<(Match, String, Gender, String)>;

#[derive(Clone, Default, Debug)]
pub struct Locale {
    /// Its name, as `zh-CN`.
    pub lang: String,
    terms: HashMap<String, Term>,
    ordinals: Option<Ordinals>,
    ordinal_keys: Vec<String>,
    pub genders: HashMap<String, Gender>,
    pub dates: HashMap<String, DateForm>,
    /// The style itself says how a date in numbers is written.
    pub own_numeric: bool,
    pub quotes: Quotes,
    pub letters: Letters,
    pub punct_in_quote: bool,
    pub only_day_1_ordinal: bool,
    skip_words: Option<Vec<String>>,
    /// The words a title keeps small; only the style's main language has them.
    pub small: Option<Small>,
    pub noise: Vec<String>,
    /// Languages whose names stand in their own order, the other way round, or are never shortened.
    pub static_order: Vec<String>,
    pub reverse_order: Vec<String>,
    pub never_short: Vec<String>,
    /// Some term says where its number goes, as `第%s卷`.
    pub holds: bool,
    /// What joins two numbers in this language, with the hyphen and without.
    joints: Option<(Regex, Regex)>,
}

pub fn attrs(n: Node<'_, '_>) -> Attrs {
    n.attributes().map(|a| (a.name().to_owned(), twice(a.value().to_owned()))).collect()
}

/// Styles made on the web hold characters written out twice over, as `&amp;#8211;` and `&amp;lt;sup&amp;gt;`.
fn twice(s: String) -> String {
    let s = if s.contains("&lt;") || s.contains("&gt;") { s.replace("&lt;", "<").replace("&gt;", ">") } else { s };
    let Some(at) = s.find("&#") else { return s };
    let (mut out, mut rest) = (s.get(..at).unwrap_or_default().to_owned(), s.get(at..).unwrap_or_default());
    while let Some(after) = rest.strip_prefix("&#") {
        let c = after.split_once(';').and_then(|(n, left)| {
            let n = n.strip_prefix('x').map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok());
            Some((char::from_u32(n?)?, left))
        });
        rest = if let Some((c, left)) = c {
            out.push(c);
            left
        } else {
            out.push_str("&#");
            after
        };
        let next = rest.find("&#").unwrap_or(rest.len());
        out.push_str(rest.get(..next).unwrap_or_default());
        rest = rest.get(next..).unwrap_or_default();
    }
    out
}

fn words(s: &str, at: impl Fn(char) -> bool) -> Vec<String> {
    s.split(at).map(str::trim).map(str::to_owned).collect()
}

/// A language's name in its parts (`CSL.localeResolve`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Spec {
    /// The locale that stands for its whole language. A style's are read before the language it is run in is
    /// known: empty for one that has none, till the engine puts that language here.
    pub base: String,
    pub best: String,
    pub bare: String,
    pub generic: bool,
}

const BASES: &str = "af-ZA ar bg-BG ca-AD cs-CZ da-DK de-DE el-GR en-US es-ES et-EE eu fa-IR fi-FI fr-FR he-IL hr-HR hu-HU is-IS it-IT ja-JP km-KH ko-KR lt-LT lv-LV mn-MN nb-NO nl-NL nn-NO pl-PL pt-PT ro-RO ru-RU sk-SK sl-SI sr-RS sv-SE th-TH tr-TR uk-UA vi-VN zh-CN";

/// The locale that stands for the whole of `lang`'s language: `de-DE` for `de` and `de-LI`. `None` for a language the
/// CSL project has no locale for.
pub fn primary_locale(lang: &str) -> Option<&'static str> {
    let bare = lang.split(['-', '_']).next().unwrap_or_default();
    BASES.split(' ').find(|b| b.split('-').next().is_some_and(|b| b.eq_ignore_ascii_case(bare)))
}

pub fn resolve(lang: &str, default: &str) -> Spec {
    let lang = if lang.is_empty() { default } else { lang };
    let mut parts = lang.split(['-', '_']);
    let bare = parts.next().unwrap_or_default().to_owned();
    let second = parts.next();
    let Some(base) = BASES.split(' ').find(|b| b.split('-').next() == Some(&bare)) else {
        return Spec { base: default.to_owned(), best: lang.to_owned(), bare, generic: false };
    };
    let best = match second {
        None | Some("x") => base.to_owned(),
        Some(region) => format!("{bare}-{region}"),
    };
    Spec { base: base.to_owned(), best, bare, generic: second.is_none() }
}

/// `en_us` as `en-US`.
pub fn normal(lang: &str) -> String {
    let lang = lang.replacen('_', "-", 1);
    let mut out = String::with_capacity(lang.len());
    for (i, p) in lang.split('-').enumerate() {
        if i > 0 {
            out.push('-');
        }
        match i {
            0 => out.push_str(&p.to_lowercase()),
            1 => out.push_str(&p.to_uppercase()),
            _ => out.push_str(p),
        }
    }
    out
}

/// A `<term>`, in one of its forms.
#[derive(Clone, Debug)]
struct Word {
    name: String,
    /// The gender it is of itself.
    gender: Option<Gender>,
    /// Which numbers it ends, if it is an ordinal's ending.
    which: Match,
    form: Form,
}

/// A `<locale>` as it is written, to be laid over others: a style keeps its own between runs.
#[derive(Clone, Default, Debug)]
pub struct Layer {
    /// The language it is for; none: every one.
    pub lang: Option<String>,
    words: Vec<Word>,
    options: Attrs,
    dates: Vec<(String, DateForm)>,
}

impl Layer {
    pub fn read(locale: Node<'_, '_>) -> Self {
        let nodes = |name: &'static str| locale.descendants().filter(move |n| n.tag_name().name() == name);
        let word = |t: Node<'_, '_>| {
            let name = match t.attribute("name").unwrap_or_default() {
                "sub verbo" => "sub-verbo",
                n => n,
            };
            let which = match t.attribute("match") {
                Some("last-digit") => Match::LastDigit,
                Some("whole-number") => Match::Whole,
                None if name.starts_with("ordinal-0") => Match::LastDigit,
                _ => Match::LastTwo,
            };
            let part = |p: &str| t.children().find(|c| c.tag_name().name() == p).map(said).unwrap_or_default();
            let form = t.attribute("form").filter(|f| !f.is_empty()).unwrap_or("long").to_owned();
            let plural = t.children().any(|c| c.tag_name().name() == "multiple");
            let (one, many) = if plural { (part("single"), Some(part("multiple"))) } else { (said(t), None) };
            let gender = t.attribute("gender-form").and_then(Gender::read);
            Word { name: name.to_owned(), gender: t.attribute("gender").and_then(Gender::read), which, form: Form { gender, form, one, many } }
        };
        let date = |d: Node<'_, '_>| {
            let parts = d.children().filter(|c| c.tag_name().name() == "date-part").map(attrs).collect();
            (d.attribute("form").unwrap_or_default().to_owned(), DateForm { attrs: attrs(d), parts })
        };
        Self {
            lang: locale.attributes().find(|a| a.name() == "lang").map(|a| a.value().to_owned()),
            words: nodes("term").map(word).collect(),
            options: nodes("style-options").flat_map(|o| o.attributes()).map(|a| (a.name().to_owned(), a.value().to_owned())).collect(),
            dates: nodes("date").map(date).collect(),
        }
    }

    /// It says how a date in numbers is written.
    pub fn numeric(&self) -> bool {
        self.dates.iter().any(|(form, _)| form == "numeric")
    }
}

impl Locale {
    /// The term in the form, or in the one it falls back to; `None` when there is no such term.
    pub fn term(&self, name: &str, form: &str, plural: Option<usize>, gender: Option<Gender>) -> Option<&str> {
        let lower;
        let name = if name.contains(|c: char| c.is_ascii_uppercase()) && !name.contains(|c: char| c.is_ascii_lowercase()) {
            lower = name.to_ascii_lowercase();
            &lower
        } else {
            name
        };
        let Some(t) = self.terms.get(name) else {
            return (name == "range-delimiter").then_some("\u{2013}");
        };
        let gender = gender.filter(|g| t.forms.iter().any(|f| f.gender == Some(*g)));
        let forms = match form {
            "symbol" => ["symbol", "short", "long"],
            "verb-short" => ["verb-short", "verb", "long"],
            f => [f, "long", "long"],
        };
        let found = forms.into_iter().find_map(|f| t.form(gender, f).or_else(|| t.form(None, f).filter(|_| gender.is_some())));
        Some(found.map_or("", |f| match (&f.many, plural) {
            (Some(m), Some(1)) => m,
            _ => &f.one,
        }))
    }

    pub fn has(&self, name: &str) -> bool {
        self.terms.contains_key(name)
    }

    fn put(&mut self, name: &str, one: &str) {
        self.terms.entry(name.to_owned()).or_default().set(Form { gender: None, form: "long".to_owned(), one: one.to_owned(), many: None });
    }

    /// Lays a `<locale>` over it, from a locale file or a style.
    pub fn lay(&mut self, layer: Layer) {
        if layer.words.iter().any(|w| w.name == "ordinal") {
            for k in std::mem::take(&mut self.ordinal_keys) {
                self.terms.remove(&k);
            }
            self.ordinals = None;
        }
        let mut ordinals = Ordinals::new();
        let mut new = false;
        let mut gendered: Vec<String> = Vec::new();
        for w in layer.words {
            if let Some(rest) = w.name.strip_prefix("ordinal") {
                if let Some(stub) = rest.strip_prefix('-') {
                    ordinals.push((w.which, stub.trim_prefix('0').to_owned(), w.form.gender.unwrap_or(Gender::Neuter), w.name.clone()));
                } else {
                    new = true;
                }
                self.ordinal_keys.push(w.name.clone());
            }
            if let Some(g) = w.gender {
                self.genders.insert(w.name.clone(), g);
            }
            if w.form.gender.is_some() {
                gendered.push(w.name.clone());
            }
            self.holds |= w.form.one.contains("%s") || w.form.many.as_ref().is_some_and(|m| m.contains("%s"));
            self.terms.entry(w.name).or_default().set(w.form);
        }
        let supplement = self.terms.entry("supplement".to_owned()).or_default();
        if supplement.form(None, "long").is_none() {
            supplement.set(Form { gender: None, form: "long".to_owned(), one: "supplement".to_owned(), many: Some("supplements".to_owned()) });
        }
        if new {
            // A term with forms for the genders alone has one for when none is known.
            for name in gendered {
                let Some(t) = self.terms.get_mut(&name) else { continue };
                if t.forms.iter().any(|f| !matches!(f.gender, Some(Gender::Masculine | Gender::Feminine))) {
                    continue;
                }
                let by = if t.forms.iter().any(|f| f.gender == Some(Gender::Feminine)) { Gender::Feminine } else { Gender::Masculine };
                let plain: Vec<Form> = t.forms.iter().filter(|f| f.gender == Some(by)).map(|f| Form { gender: None, ..f.clone() }).collect();
                t.forms.extend(plain);
            }
            self.ordinals = Some(ordinals);
        }
        for (k, v) in &layer.options {
            match k.as_str() {
                "punctuation-in-quote" => self.punct_in_quote = v == "true",
                "limit-day-ordinals-to-day-1" => self.only_day_1_ordinal = v == "true",
                "skip-words" => self.skip_words = Some(words(v, |c| c == ',')),
                "leading-noise-words" => self.noise = words(v, |c| c == ','),
                "name-as-sort-order" => self.static_order = words(v, char::is_whitespace),
                "name-as-reverse-order" => self.reverse_order = words(v, char::is_whitespace),
                "name-never-short" => self.never_short = words(v, char::is_whitespace),
                _ => {}
            }
        }
        self.dates.extend(layer.dates);
    }

    /// After all has been laid.
    pub fn settle(&mut self, main: bool) {
        for (name, french) in [("page-range-delimiter", true), ("year-range-delimiter", false), ("citation-range-delimiter", false)] {
            if !self.has(name) {
                let plain = french && self.lang.get(..2).is_some_and(|l| l.eq_ignore_ascii_case("fr") || l.eq_ignore_ascii_case("pt"));
                self.put(name, if plain { "-" } else { "\u{2013}" });
            }
        }
        let q = |t| self.term(t, "long", Some(0), None).unwrap_or_default().to_owned();
        self.quotes = Quotes { open: q("open-quote"), close: q("close-quote"), inner_open: q("open-inner-quote"), inner_close: q("close-inner-quote") };
        self.letters = Letters::of(&self.lang);
        let and = if self.lang.starts_with("en") { String::new() } else { self.term("and", "long", None, None).filter(|a| !a.is_empty()).map(|a| format!("|{}", regex::escape(a))).unwrap_or_default() };
        let joints = |hyphen: &str| Regex::new(&format!(r"\s*&\s*|,?\s+(?:and{and})\s+|;\s+|,\s+|\s*\\*[{hyphen}\u{{2013}}]+\s*")).ok();
        self.joints = joints("-").zip(joints(""));
        if main {
            self.small = Some(self.skip_words.as_ref().map_or_else(Small::english, |w| Small::of(w.iter().map(String::as_str))));
        }
    }

    /// A word a title is known without.
    pub fn skipped(&self, word: &str) -> bool {
        self.skip_words.as_ref().is_some_and(|w| w.iter().any(|w| w == word))
    }

    /// The pattern of what joins two numbers; `kept`: a hyphen the entry marks isn't one.
    pub fn joints(&self, kept: bool) -> Option<&Regex> {
        self.joints.as_ref().map(|(all, but)| if kept { but } else { all })
    }

    /// `1st`: the number with its ending.
    pub fn ordinal(&self, num: i64, gender: Option<Gender>) -> String {
        let mut s = num.to_string();
        let mut suffix;
        if let Some(o) = &self.ordinals {
            suffix = self.term("ordinal", "long", Some(0), gender);
            let tail = |n: usize| s.get(s.len().saturating_sub(n)..).unwrap_or_default();
            for g in gender.into_iter().chain([Gender::Neuter]) {
                let find = |m: Match, d: &str| o.iter().rev().find(|(x, n, y, _)| *x == m && n == d && *y == g);
                if let Some((.., name)) = find(Match::Whole, &s).or_else(|| find(Match::LastTwo, tail(2))).or_else(|| find(Match::LastDigit, tail(1))) {
                    suffix = self.term(name, "long", Some(0), gender);
                }
                if suffix.is_some_and(|s| !s.is_empty()) {
                    break;
                }
            }
        } else {
            let which = if (num > 10 && num < 20) || num % 100 / 10 == 1 {
                4
            } else {
                match num % 10 {
                    n @ 1..=3 => n,
                    _ => 4,
                }
            };
            suffix = self.term(&format!("ordinal-0{which}"), "long", None, gender);
        }
        s.push_str(suffix.unwrap_or_default());
        s
    }
}

/// An element's words on one line; a gap alone is none.
fn said(n: roxmltree::Node<'_, '_>) -> String {
    let s = n.text().unwrap_or_default();
    if s.bytes().all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n')) { String::new() } else { twice(s.replace("\r\n", " ").replace(['\r', '\n'], " ")) }
}
