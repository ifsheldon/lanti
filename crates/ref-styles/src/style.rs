//! A style read from its XML into what is run: citeproc-js' tokens, as a tree.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use roxmltree::{Document, Node as Xml};

use crate::blob::{Decor, Look, Numeral};
use crate::case::Case;
use crate::locale::{Attrs, Layer, Locale, Spec, attrs, resolve};

/// Why a style can't be used.
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Error {
    /// The XML can't be read.
    #[non_exhaustive]
    Xml {
        /// Where it breaks off, counted from 1.
        line: usize,
        /// What is wrong there, with the line and column.
        message: String,
    },
    /// More attributes on an element, or namespaces, than any style has.
    TooMuch,
    /// It is no citation style.
    NotAStyle,
    /// A style of CSL 0.8, from before 2010.
    Old,
    /// It says its format is another style's, by this id.
    Dependent(String),
    /// It has no layout for citations.
    NoCitation,
    /// The macro calls itself.
    Loop(String),
    /// Macros or groups inside one another past any use.
    TooDeep,
    /// No locale for the style's language, nor the American English one.
    NoLocale,
    /// The XML of a locale can't be read.
    Locale(String),
    /// Writing one entry takes more than any style needs: macros that call each other over and over.
    Endless,
    /// More languages of its own than any style has.
    Languages,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Xml { message, .. } => write!(f, "the style's XML can't be read: {message}"),
            Self::TooMuch => f.write_str("an element in it has more attributes, or it more namespaces, than any style"),
            Self::NotAStyle => f.write_str("this isn't a citation style"),
            Self::Old => f.write_str("this style is written in CSL 0.8, which was replaced in 2010; look for a newer version of it"),
            Self::Dependent(id) => write!(f, "this style takes its format from another one: {id}"),
            Self::NoCitation => f.write_str("the style says nothing about citations"),
            Self::Loop(m) => write!(f, "the style's macro {m} uses itself"),
            Self::TooDeep => f.write_str("the style is nested too deep"),
            Self::NoLocale => f.write_str("there is no locale file for the style"),
            Self::Locale(e) => write!(f, "the words of the style's language can't be read: {e}"),
            Self::Endless => f.write_str("the style takes far too long to write an entry; its macros call each other over and over"),
            Self::Languages => f.write_str("the style has layouts for too many languages"),
        }
    }
}

impl std::error::Error for Error {}

type Result<T> = std::result::Result<T, Error>;

/// How names are written, where a place doesn't say it is taken from the citation or bibliography,
/// then from the style.
#[derive(Clone, Default, Debug)]
pub struct NameOpts {
    pub and: Option<String>,
    pub delimiter: Option<String>,
    pub form: Option<String>,
    pub names_delimiter: Option<String>,
    pub precedes_last: Option<String>,
    pub precedes_et_al: Option<String>,
    pub initialize_with: Option<String>,
    pub no_initialize: bool,
    pub sort_order: Option<String>,
    pub sort_separator: Option<String>,
    pub min: Option<usize>,
    pub first: Option<usize>,
    pub last: Option<bool>,
    pub later_min: Option<usize>,
    pub later_first: Option<usize>,
}

impl NameOpts {
    /// `own`: on a `<name>` itself, whose form and delimiter have shorter names.
    fn read(a: &Attrs, own: bool) -> Self {
        let mut o = Self::default();
        for (k, v) in a {
            let some = || Some(v.clone());
            let num = || crate::chars::parse_int(v).and_then(|n| usize::try_from(n).ok());
            match k.as_str() {
                "and" => o.and = some(),
                "delimiter" if own => o.delimiter = some(),
                "name-delimiter" if !own => o.delimiter = some(),
                "form" if own => o.form = some(),
                "name-form" if !own => o.form = some(),
                "names-delimiter" if !own => o.names_delimiter = some(),
                "delimiter-precedes-last" => o.precedes_last = some(),
                "delimiter-precedes-et-al" => o.precedes_et_al = some(),
                "initialize-with" => o.initialize_with = some(),
                "initialize" => o.no_initialize = v == "false",
                "name-as-sort-order" => o.sort_order = some(),
                "sort-separator" => o.sort_separator = some(),
                "et-al-min" => o.min = num(),
                "et-al-use-first" => o.first = num(),
                "et-al-use-last" => o.last = Some(v == "true"),
                "et-al-subsequent-min" => o.later_min = num(),
                "et-al-subsequent-use-first" => o.later_first = num(),
                _ => {}
            }
        }
        o
    }

    /// What this one doesn't say, from the other.
    pub fn or(&self, o: &Self) -> Self {
        let s = |a: &Option<String>, b: &Option<String>| a.as_ref().or(b.as_ref()).cloned();
        Self {
            and: s(&self.and, &o.and),
            delimiter: s(&self.delimiter, &o.delimiter),
            form: s(&self.form, &o.form),
            names_delimiter: s(&self.names_delimiter, &o.names_delimiter),
            precedes_last: s(&self.precedes_last, &o.precedes_last),
            precedes_et_al: s(&self.precedes_et_al, &o.precedes_et_al),
            initialize_with: s(&self.initialize_with, &o.initialize_with),
            no_initialize: self.no_initialize || o.no_initialize,
            sort_order: s(&self.sort_order, &o.sort_order),
            sort_separator: s(&self.sort_separator, &o.sort_separator),
            min: self.min.or(o.min),
            first: self.first.or(o.first),
            last: self.last.or(o.last),
            later_min: self.later_min.or(o.later_min),
            later_first: self.later_first.or(o.later_first),
        }
    }

    fn most(&self) -> usize {
        self.min.max(self.later_min).unwrap_or(0)
    }
}

/// Where an element stands.
#[derive(Clone, Copy, Default, Debug)]
pub struct Place {
    /// Directly in the layout, where a bibliography is laid out in columns.
    pub top: bool,
    pub display: Option<Decor>,
    /// One of `<substitute>`'s.
    pub substitute: bool,
}

#[derive(Debug)]
pub enum What {
    Variable(String),
    Term { name: String, form: String, plural: usize },
    Value(String),
    /// Nothing that can be written.
    Nothing,
}

#[derive(Debug)]
pub struct Text {
    pub place: Place,
    pub look: Look,
    pub what: What,
    pub short: bool,
    /// What becomes of the title's first words that don't count: `drop` or `demote`.
    pub noise: Option<String>,
}

#[derive(Debug)]
pub struct Number {
    pub place: Place,
    pub look: Look,
    pub variable: String,
    pub numeral: Numeral,
}

#[derive(Debug)]
pub struct Date {
    pub place: Place,
    pub look: Look,
    pub variable: String,
    /// Found again by it among the dates already laid out for a language.
    pub id: usize,
    /// Taken from the locale, `text` or `numeric`.
    pub form: Option<String>,
    pub attrs: Attrs,
    pub parts: Vec<Attrs>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    Year,
    Month,
    Day,
}

#[derive(Clone, Debug)]
pub struct DatePart {
    pub unit: Unit,
    pub form: String,
    pub look: Look,
    pub range: Option<String>,
}

/// A date's form in one language.
#[derive(Clone, Debug)]
pub struct DateLook {
    pub look: Look,
    pub parts: Vec<DatePart>,
}

#[derive(Clone, Debug)]
pub struct Label {
    pub look: Look,
    pub term: Option<String>,
    pub form: Option<String>,
    pub plural: Option<usize>,
}

/// How an organisation's name is written.
#[derive(Clone, Default, Debug)]
pub struct Institution {
    pub opts: NameOpts,
    pub parts: Option<String>,
    pub long: Look,
    pub long_with_short: Option<Look>,
    pub short: Look,
    pub separator: Option<String>,
    pub use_first: usize,
    pub use_last: usize,
    pub stop_first: usize,
    pub stop_last: usize,
    pub reverse: bool,
}

#[derive(Clone, Debug)]
pub struct Name {
    pub look: Look,
    pub opts: NameOpts,
    pub suppress_min: usize,
    pub suppress_max: usize,
}

#[derive(Debug)]
pub struct Names {
    pub place: Place,
    pub look: Look,
    pub variables: Vec<String>,
    /// `None`: only another variable for the names around it.
    pub name: Option<Name>,
    pub family: Option<Look>,
    pub given: Option<Look>,
    pub et_al: Option<(Look, Option<String>)>,
    pub before: Option<Label>,
    pub after: Option<Label>,
    pub institution: Institution,
    pub substitute: Vec<Node>,
}

#[derive(Debug)]
pub struct Group {
    pub place: Place,
    pub look: Look,
    pub kids: Vec<Node>,
}

#[derive(Debug)]
pub struct Call {
    pub place: Place,
    pub look: Look,
    pub index: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Match {
    All,
    Any,
    None,
    Nand,
}

#[derive(Debug)]
pub enum Test {
    Disambiguate,
    CheckAmbiguity,
    Numeric(String),
    Uncertain(String),
    Locator(String),
    Position(Position),
    Near(bool),
    Type(Vec<String>),
    Variable(String),
    /// Whether it is written into the bibliography.
    Bibliography(bool),
    YearOnly(String),
    ToMonth(String),
    Day(String),
    Plural(String),
    Multiple(String),
    Language { which: Vec<Spec>, bare: Vec<String> },
    Of(Match, Vec<Test>),
    Never,
}

/// How a cite follows those before it, the nearer the greater.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
pub enum Position {
    /// The item hasn't been cited before.
    #[default]
    First,
    /// Only something else in its container has been cited before (CSL-M).
    ContainerSubsequent,
    /// It has been cited before.
    Subsequent,
    /// The cite right before is of the same item and the same place in it.
    Ibid,
    /// The cite right before is of the same item, at another place.
    IbidWithLocator,
}

#[derive(Debug)]
pub struct Branch {
    /// `None`: `else`.
    pub test: Option<(Match, Vec<Test>)>,
    pub kids: Vec<Node>,
}

#[derive(Debug)]
pub enum Node {
    Text(Text),
    Number(Number),
    Date(Date),
    Names(Box<Names>),
    Group(Group),
    Call(Call),
    Choose(Vec<Branch>),
    Label(Label),
}

#[derive(Debug, Default)]
pub struct Macro {
    pub nodes: Vec<Node>,
    pub has_date: bool,
}

#[derive(Debug)]
pub enum KeyOf {
    Names(Box<Names>),
    CitationNumber,
    CitationLabel,
    Number(String),
    Date(Date),
    Title,
    Variable(String),
    Macro(usize),
}

/// What entries are sorted by.
#[derive(Debug)]
pub struct Key {
    pub of: KeyOf,
    pub descending: bool,
    pub opts: NameOpts,
}

#[derive(Debug, Default)]
pub struct Layout {
    /// The languages it is for; none: all the others.
    pub locales: Vec<Spec>,
    pub bare: Vec<String>,
    pub look: Look,
    pub nodes: Vec<Node>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Collapse {
    #[default]
    None,
    CitationNumber,
    Year,
    YearSuffix,
    YearSuffixRanged,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Again {
    #[default]
    CompleteAll,
    CompleteEach,
    PartialEach,
    PartialFirst,
}

/// Where a bibliography has the first field of its entries, mostly their number (`second-field-align`): in a column of its
/// own, and the rest beside it.
#[non_exhaustive]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SecondField {
    /// The first field begins at the margin, and the rest is set in.
    Flush,
    /// The first field stands in the margin, and the rest begins where the text does.
    Margin,
}

/// The citations or the bibliography.
#[derive(Debug, Default)]
pub struct Area {
    /// Those for a language first, then the one for all.
    pub layouts: Vec<Layout>,
    pub sort: Vec<Key>,
    pub names: NameOpts,
    /// The longest list of names it ever writes in full.
    pub most_names: usize,
    pub collapse: Collapse,
    pub group_delimiter: Option<String>,
    pub year_suffix_delimiter: Option<String>,
    pub after_collapse_delimiter: Option<String>,
    pub near_note: usize,
    /// What stands for the authors of the entry before.
    pub again: Option<String>,
    pub again_rule: Again,
    pub second_field: Option<SecondField>,
    pub hanging: bool,
    pub line_spacing: f64,
    pub entry_spacing: f64,
}

impl Area {
    /// The layout for every language without one of its own.
    pub fn main(&self) -> Option<&Layout> {
        self.layouts.last()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Mode {
    #[default]
    Plain,
    Numeric,
    Position,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum GivenRule {
    AllNames,
    AllNamesInitials,
    PrimaryName,
    PrimaryNameInitials,
    #[default]
    ByCite,
}

impl GivenRule {
    pub const fn initials(self) -> bool {
        matches!(self, Self::AllNamesInitials | Self::PrimaryNameInitials)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Demote {
    Never,
    SortOnly,
    #[default]
    DisplayAndSort,
}

/// What a style is run by.
#[derive(Debug, Default)]
pub struct Rules {
    pub info: Info,
    /// Its own `<locale>`s, in their order.
    pub locales: Vec<Layer>,
    pub sort_locale: Option<String>,
    pub citation: Area,
    pub bibliography: Option<Area>,
    pub macros: Vec<Macro>,
    pub add_names: bool,
    pub add_given: bool,
    pub add_year_suffix: bool,
    pub given_rule: GivenRule,
    pub demote: Demote,
    pub keep_hyphen: bool,
    pub page_range: Option<String>,
    pub year_range: Option<String>,
    pub mode: Mode,
    /// Cites of one author in a citation stand together, whatever they are sorted by.
    pub groups_cites: bool,
    /// Asks `disambiguate="true"` somewhere.
    pub asks_ambiguity: bool,
    /// Writes the letter after the year itself.
    pub writes_year_suffix: bool,
    uses_short_container_title: bool,
    pub displays: bool,
    /// Macros the style uses and doesn't have: they write nothing.
    pub missing: Vec<String>,
    pub dates: usize,
}

const DEEP: usize = 200;

pub fn is_date(v: &str) -> bool {
    matches!(v, "locator-date" | "issued" | "event-date" | "accessed" | "original-date" | "publication-date" | "available-date" | "submitted" | "alt-issued" | "alt-event")
}

/// Who may have made a work, the first of them first (`NAME_VARIABLES`).
pub const NAMES: [&str; 28] = [
    "author",
    "chair",
    "collection-editor",
    "compiler",
    "composer",
    "container-author",
    "contributor",
    "curator",
    "director",
    "editor",
    "editor-translator",
    "editorial-director",
    "executive-producer",
    "guest",
    "host",
    "illustrator",
    "interviewer",
    "narrator",
    "organizer",
    "original-author",
    "performer",
    "producer",
    "recipient",
    "reviewed-author",
    "script-writer",
    "series-creator",
    "translator",
    "commenter",
];

pub fn is_name(v: &str) -> bool {
    NAMES.contains(&v)
}

pub fn is_numeric(v: &str) -> bool {
    matches!(
        v,
        "call-number" | "chapter-number" | "collection-number" | "division" | "edition" | "page" | "issue" | "locator" | "locator-extra" | "number" | "number-of-pages" | "number-of-volumes"
            | "part-number" | "printing-number" | "section" | "supplement-number" | "version" | "volume" | "supplement" | "citation-number"
    )
}

fn get<'a>(a: &'a Attrs, k: &str) -> Option<&'a str> {
    a.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str())
}

fn list(s: &str) -> impl Iterator<Item = &str> {
    s.split_whitespace()
}

/// The decorations, in the order citeproc-js puts them on.
fn decor(a: &Attrs) -> Vec<Decor> {
    let mut out = Vec::new();
    for k in ["strip-periods", "font-style", "font-variant", "font-weight", "text-decoration", "vertical-align", "quotes"] {
        out.extend(get(a, k).and_then(|v| {
            Some(match (k, v) {
                ("strip-periods", "true") => Decor::StripPeriods,
                ("font-style", "italic") => Decor::Italic,
                ("font-style", "oblique") => Decor::Oblique,
                ("font-style", "normal") => Decor::Upright,
                ("font-variant", "small-caps") => Decor::SmallCaps,
                ("font-variant", "normal") => Decor::FullCaps,
                ("font-weight", "bold") => Decor::Bold,
                ("font-weight", "light") => Decor::Light,
                ("font-weight", "normal") => Decor::Regular,
                ("text-decoration", "underline") => Decor::Underline,
                ("text-decoration", "none") => Decor::NoUnderline,
                ("vertical-align", "sup") => Decor::Sup,
                ("vertical-align", "sub") => Decor::Sub,
                ("vertical-align", "baseline") => Decor::Baseline,
                ("quotes", "true") => Decor::Quotes,
                ("quotes", "false") => Decor::NoQuotes,
                _ => return None,
            })
        }));
    }
    out
}

pub fn look(a: &Attrs) -> Look {
    let s = |k| get(a, k).unwrap_or_default().to_owned();
    Look { prefix: s("prefix"), suffix: s("suffix"), delimiter: get(a, "delimiter").map(str::to_owned), case: get(a, "text-case").and_then(Case::read), decor: decor(a) }
}

fn display(a: &Attrs) -> Option<Decor> {
    Some(match get(a, "display")? {
        "block" => Decor::Block,
        "left-margin" => Decor::LeftMargin,
        "right-inline" => Decor::RightInline,
        "indent" => Decor::Indent,
        _ => return None,
    })
}

fn plural(a: &Attrs) -> Option<usize> {
    match get(a, "plural")? {
        "always" | "true" => Some(1),
        "never" | "false" => Some(0),
        _ => None,
    }
}

impl DateLook {
    /// A date's form in the locale, with what the style says over it (`fixDateNode`).
    pub fn new(date: &Date, locale: &Locale) -> Option<Self> {
        let read = |a: &Attrs, forced: Option<&str>| {
            let unit = match get(a, "name")? {
                "year" => Unit::Year,
                "month" => Unit::Month,
                "day" => Unit::Day,
                _ => return None,
            };
            let mut look = look(a);
            if let Some(s) = forced {
                s.clone_into(&mut look.suffix);
            }
            Some(DatePart { unit, form: get(a, "form").unwrap_or("long").to_owned(), look, range: get(a, "range-delimiter").map(str::to_owned) })
        };
        let Some(form) = &date.form else {
            return Some(Self { look: date.look.clone(), parts: date.parts.iter().filter_map(|p| read(p, None)).collect() });
        };
        let base = locale.dates.get(form)?;
        let mut whole = base.attrs.clone();
        for k in ["prefix", "suffix"] {
            if let Some(v) = get(&date.attrs, k).filter(|v| !v.is_empty()) {
                whole.retain(|(x, _)| x != k);
                whole.push((k.to_owned(), v.to_owned()));
            }
        }
        let wanted = get(&date.attrs, "date-parts").unwrap_or_default();
        let mut parts: Vec<Attrs> = base.parts.clone();
        for p in &mut parts {
            let name = get(p, "name").map(str::to_owned);
            for over in date.parts.iter().filter(|o| get(o, "name") == name.as_deref()) {
                for (k, v) in over.iter().filter(|(k, _)| k != "name") {
                    p.retain(|(x, _)| x != k);
                    p.push((k.clone(), v.clone()));
                }
            }
        }
        let gone: &[&str] = match wanted {
            "year" => &["month", "day"],
            "year-month" => &["day"],
            "month-day" => &["year"],
            _ => &[],
        };
        // Without its year, what stood before it has nothing to be set apart from.
        let before = (wanted == "month-day").then(|| parts.iter().position(|p| get(p, "name") == Some("year"))).flatten().and_then(|i| i.checked_sub(1));
        let parts = parts
            .iter()
            .enumerate()
            .filter(|(_, p)| get(p, "name").is_none_or(|n| !gone.contains(&n)))
            .filter_map(|(i, p)| read(p, (before == Some(i)).then_some("")))
            .collect();
        Some(Self { look: look(&whole), parts })
    }
}

struct Compiler<'a, 'i> {
    /// The first macro of each name.
    macros: HashMap<&'a str, Xml<'a, 'i>>,
    /// The names of those called that there aren't.
    absent: HashSet<String>,
    style: Rules,
    by_name: HashMap<(bool, &'a str), usize>,
    /// In a `<sort>`, whose macros are compiled apart: what names take over from those before them
    /// depends on what was compiled in between.
    sorting: bool,
    open: Vec<&'a str>,
    in_citation: bool,
    most_names: usize,
    names: NameOpts,
    /// How deep in elements that write something.
    level: usize,
    /// How deep below `<substitute>`, in the same terms.
    substitute: usize,
    family: Option<Look>,
    given: Option<Look>,
    names_level: usize,
    depth: usize,
    /// The deepest `depth` has been since the macro that is open began.
    deepest: usize,
    /// How many levels each macro has, by its place.
    heights: HashMap<usize, usize>,
}

fn elements<'a, 'i>(n: Xml<'a, 'i>) -> impl Iterator<Item = Xml<'a, 'i>> {
    n.children().filter(Xml::is_element)
}

fn child<'a, 'i>(n: Xml<'a, 'i>, name: &str) -> Option<Xml<'a, 'i>> {
    elements(n).find(|c| c.tag_name().name() == name)
}

/// What a style says of itself.
#[non_exhaustive]
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Info {
    /// Its id, mostly an address; empty when it has none.
    pub id: String,
    /// Its name; empty when it has none.
    pub title: String,
    /// The id of the style it takes its format from: it is then only another name of that one.
    pub parent: Option<String>,
    /// The language it is always in, as `en-US`.
    pub default_locale: Option<String>,
    /// Its citations are notes, not in the text.
    pub notes: bool,
}

impl Info {
    /// Reads what a style says of itself and nothing else of it, for a list of styles: a dependent one, which has no more
    /// and which [`Style::parse`] refuses, is read too.
    ///
    /// # Errors
    ///
    /// It isn't XML, or no style of CSL 1.0.
    pub fn parse(xml: &str) -> Result<Self> {
        let doc = document(xml)?;
        check(&doc).map(info)
    }
}

/// A citation style, read from its XML once and good for any number of [`Engine`](crate::Engine)s, in any language and
/// format, on any thread. A clone is the same style, not a copy.
#[derive(Clone, Debug)]
pub struct Style(Arc<Rules>);

impl Style {
    /// Reads a style, the whole text of a `.csl` file.
    ///
    /// # Errors
    ///
    /// It isn't XML, or no style of CSL 1.0; it is dependent ([`Error::Dependent`]): the style it names is the one to
    /// read; or it goes past a limit no style in use comes near, such as macros 200 deep in one another.
    pub fn parse(xml: &str) -> Result<Self> {
        let doc = document(xml)?;
        Rules::read(check(&doc)?).map(|r| Self(Arc::new(r)))
    }

    /// What the style says of itself.
    pub fn info(&self) -> &Info {
        &self.0.info
    }

    /// The macros the style calls and doesn't have. Nothing is written for them.
    pub fn missing_macros(&self) -> &[String] {
        &self.0.missing
    }

    /// Whether a layout, condition or sort key can use `container-title-short`, directly or
    /// through `<text variable="container-title" form="short"/>`.
    pub fn uses_short_container_title(&self) -> bool {
        self.0.uses_short_container_title
    }

    pub(crate) const fn rules(&self) -> &Arc<Rules> {
        &self.0
    }
}

/// The most attributes an element has, and the most namespaces a file: the parser compares each with every
/// other, and 200,000 take it minutes. The largest style there is has 20.
const MOST_ATTRIBUTES: usize = 1_000;
const MOST_NAMESPACES: usize = 100;

/// The XML read, or refused before the parser would take minutes over it. By one look at the tags;
/// whether it is XML otherwise is the parser's to say. (The library's own files of marks have the
/// same guard, `xfdf.rs`: this crate stands alone.)
fn document(xml: &str) -> Result<Document<'_>> {
    let mut prefixes: HashSet<&str> = HashSet::new();
    let mut rest = xml;
    while let Some((_, tag)) = rest.split_once('<') {
        let past = |end: &str| tag.split_once(end).map_or("", |t| t.1);
        rest = match tag {
            t if t.starts_with("!--") => past("-->"),
            t if t.starts_with("![CDATA[") => past("]]>"),
            t if t.starts_with('?') => past("?>"),
            t if t.starts_with(['!', '/']) => past(">"),
            _ => {
                let mut left = tag;
                let mut attributes = 0;
                loop {
                    let Some(at) = left.find(['=', '>', '"', '\'']) else { break "" };
                    let (before, from) = left.split_at(at);
                    let mut next = from.chars();
                    match next.next() {
                        Some('=') => {
                            attributes += 1;
                            let name = before.trim_end();
                            let name = name.rsplit(char::is_whitespace).next().unwrap_or(name);
                            if let Some(prefix) = name.strip_prefix("xmlns") {
                                prefixes.insert(prefix);
                            }
                            left = next.as_str();
                        }
                        Some(q @ ('"' | '\'')) => left = next.as_str().split_once(q).map_or("", |t| t.1),
                        _ => break next.as_str(),
                    }
                    if attributes > MOST_ATTRIBUTES || prefixes.len() > MOST_NAMESPACES {
                        return Err(Error::TooMuch);
                    }
                }
            }
        };
    }
    Document::parse(xml).map_err(|e| Error::Xml { line: usize::try_from(e.pos().row).unwrap_or(1), message: e.to_string() })
}

fn check<'a, 'i>(doc: &'a Document<'i>) -> Result<Xml<'a, 'i>> {
    let root = doc.root_element();
    if root.tag_name().name() != "style" {
        return Err(Error::NotAStyle);
    }
    if root.attribute("version").is_none_or(|v| v.starts_with('0')) {
        return Err(if root.tag_name().namespace() == Some("http://purl.org/net/xbiblio/csl") || root.has_attribute("class") { Error::Old } else { Error::NotAStyle });
    }
    Ok(root)
}

fn info(root: Xml<'_, '_>) -> Info {
    let info = child(root, "info");
    let text = |name| info.and_then(|i| child(i, name)).and_then(|n| n.text()).unwrap_or_default().trim().to_owned();
    let parent = info.and_then(|i| elements(i).find(|l| l.tag_name().name() == "link" && l.attribute("rel") == Some("independent-parent"))).and_then(|l| l.attribute("href")).map(str::to_owned);
    Info { id: text("id"), title: text("title"), parent, default_locale: root.attribute("default-locale").filter(|l| !l.is_empty()).map(crate::locale::normal), notes: root.attribute("class") == Some("note") }
}

impl Rules {
    fn read(root: Xml<'_, '_>) -> Result<Self> {
        let info = info(root);
        if let Some(p) = &info.parent
            && child(root, "citation").is_none()
        {
            return Err(Error::Dependent(p.clone()));
        }
        let a = attrs(root);
        let locales = root.children().filter(|n| n.tag_name().name() == "locale").map(Layer::read).collect();
        let mut style = Self { info, locales, keep_hyphen: true, ..Self::default() };
        style.sort_locale = get(&a, "default-locale-sort").map(str::to_owned);
        style.keep_hyphen = get(&a, "initialize-with-hyphen") != Some("false");
        style.page_range = get(&a, "page-range-format").map(str::to_owned);
        style.year_range = get(&a, "year-range-format").map(str::to_owned);
        style.demote = match get(&a, "demote-non-dropping-particle") {
            Some("never") => Demote::Never,
            Some("sort-only") => Demote::SortOnly,
            _ => Demote::DisplayAndSort,
        };
        let mut names = NameOpts::read(&a, false);
        names.sort_separator.get_or_insert_with(|| ", ".to_owned());
        let mut c = Compiler {
            // The first of a name stands: it is put in last.
            macros: root.children().rev().filter(|m| m.tag_name().name() == "macro").filter_map(|m| Some((m.attribute("name")?, m))).collect(),
            absent: HashSet::new(),
            style,
            by_name: HashMap::new(),
            sorting: false,
            open: Vec::new(),
            in_citation: true,
            most_names: names.most(),
            names,
            level: 0,
            substitute: 0,
            family: None,
            given: None,
            names_level: 0,
            depth: 0,
            deepest: 0,
            heights: HashMap::new(),
        };
        let citation = child(root, "citation").ok_or(Error::NoCitation)?;
        c.style.citation = c.area(citation)?;
        if c.style.citation.layouts.is_empty() {
            return Err(Error::NoCitation);
        }
        // What the bibliography does comes too late to matter here.
        let s = &mut c.style;
        s.groups_cites = !s.info.notes && s.citation.collapse != Collapse::None || s.mode == Mode::Plain && s.citation.group_delimiter.is_some();
        if let Some(b) = child(root, "bibliography") {
            c.in_citation = false;
            let area = c.area(b)?;
            c.style.bibliography = Some(area).filter(|a| !a.layouts.is_empty());
        }
        Ok(c.style)
    }
}

impl<'a, 'i> Compiler<'a, 'i> {
    fn area(&mut self, n: Xml<'a, 'i>) -> Result<Area> {
        let a = attrs(n);
        let own = NameOpts::read(&a, false);
        let style_names = self.names.clone();
        let most = self.most_names;
        self.names = own.or(&style_names);
        self.most_names = most.max(own.most());
        let text = |k| get(&a, k).map(str::to_owned);
        // Lines, which `inf` and `1e300` aren't.
        let float = |k| get(&a, k).and_then(|v| v.parse().ok()).filter(|n| (0.0..=100.0).contains(n)).unwrap_or(1.0);
        let on = |k| get(&a, k) == Some("true");
        let mut area = Area {
            names: self.names.clone(),
            collapse: match get(&a, "collapse") {
                Some("citation-number") => Collapse::CitationNumber,
                Some("year") => Collapse::Year,
                Some("year-suffix") => Collapse::YearSuffix,
                Some("year-suffix-ranged") => Collapse::YearSuffixRanged,
                _ => Collapse::None,
            },
            group_delimiter: text("cite-group-delimiter").filter(|d| !d.is_empty()),
            year_suffix_delimiter: text("year-suffix-delimiter").filter(|d| !d.is_empty()),
            after_collapse_delimiter: text("after-collapse-delimiter").filter(|d| !d.is_empty()),
            near_note: get(&a, "near-note-distance").and_then(|v| v.parse().ok()).unwrap_or(5),
            again: text("subsequent-author-substitute"),
            again_rule: match get(&a, "subsequent-author-substitute-rule") {
                Some("complete-each") => Again::CompleteEach,
                Some("partial-each") => Again::PartialEach,
                Some("partial-first") => Again::PartialFirst,
                _ => Again::CompleteAll,
            },
            second_field: match get(&a, "second-field-align") {
                Some("flush") => Some(SecondField::Flush),
                Some("margin") => Some(SecondField::Margin),
                _ => None,
            },
            hanging: on("hanging-indent"),
            line_spacing: float("line-spacing"),
            entry_spacing: float("entry-spacing"),
            ..Area::default()
        };
        if self.in_citation {
            self.style.add_names = on("disambiguate-add-names");
            self.style.add_given = on("disambiguate-add-givenname");
            self.style.add_year_suffix = on("disambiguate-add-year-suffix");
            self.style.given_rule = match get(&a, "givenname-disambiguation-rule") {
                Some("all-names") => GivenRule::AllNames,
                Some("all-names-with-initials") => GivenRule::AllNamesInitials,
                Some("primary-name") => GivenRule::PrimaryName,
                Some("primary-name-with-initials") => GivenRule::PrimaryNameInitials,
                _ => GivenRule::ByCite,
            };
        }
        for part in elements(n) {
            match part.tag_name().name() {
                "sort" => {
                    for key in elements(part).filter(|k| k.tag_name().name() == "key") {
                        let key = self.key(key)?;
                        area.sort.push(key);
                    }
                }
                "layout" => {
                    // Only the very first element counts here, as it does in Zotero's.
                    if !self.in_citation && area.layouts.is_empty() {
                        self.style.displays = elements(part).next().is_some_and(|e| e.attribute("display").is_some());
                    }
                    let l = self.layout(part)?;
                    let at = if l.locales.is_empty() { area.layouts.len() } else { area.layouts.iter().take_while(|l| !l.locales.is_empty()).count() };
                    area.layouts.insert(at, l);
                }
                _ => {}
            }
        }
        area.most_names = self.most_names;
        self.names = style_names;
        self.most_names = most;
        Ok(area)
    }

    fn specs(s: &str) -> (Vec<Spec>, Vec<String>) {
        let specs: Vec<Spec> = list(s).filter(|l| !l.is_empty()).map(|l| resolve(l, "")).collect();
        let bare = list(s).filter(|l| l.len() == 2).map(str::to_owned).collect();
        (specs, bare)
    }

    fn layout(&mut self, n: Xml<'a, 'i>) -> Result<Layout> {
        let a = attrs(n);
        let (locales, bare) = get(&a, "locale").map(Self::specs).unwrap_or_default();
        self.level = 0;
        self.substitute = 0;
        Ok(Layout { locales, bare, look: look(&a), nodes: self.kids(n)? })
    }

    // Record the need for abbreviations as we compile the variables, including those in
    // macros the style calls. A short form on a name or a label says nothing about journals.
    fn text_variable(&mut self, name: &str, short: bool) -> String {
        self.style.uses_short_container_title |= name == "container-title-short" || short && name == "container-title";
        name.to_owned()
    }

    fn key(&mut self, n: Xml<'a, 'i>) -> Result<Key> {
        let a = attrs(n);
        let num = |k| get(&a, k).and_then(crate::chars::parse_int).and_then(|n| usize::try_from(n).ok());
        let own = NameOpts { min: num("names-min").or_else(|| num("et-al-min")), first: num("names-use-first").or_else(|| num("et-al-use-first")), last: get(&a, "names-use-last").or_else(|| get(&a, "et-al-use-last")).map(|v| v == "true"), ..NameOpts::default() };
        self.most_names = self.most_names.max(own.most());
        self.level = 1;
        self.substitute = 0;
        let of = if let Some(v) = get(&a, "variable") {
            match v {
                v if is_name(v) => KeyOf::Names(Box::new(Names {
                    place: Place::default(),
                    look: Look::default(),
                    variables: vec![v.to_owned()],
                    name: Some(Name {
                        look: Look::default(),
                        opts: NameOpts { sort_order: Some("all".to_owned()), sort_separator: Some(" ".to_owned()), ..own.clone() },
                        suppress_min: 0,
                        suppress_max: 0,
                    }),
                    family: None,
                    given: None,
                    et_al: None,
                    before: None,
                    after: None,
                    institution: Institution::default(),
                    substitute: Vec::new(),
                })),
                "citation-number" => KeyOf::CitationNumber,
                "citation-label" => KeyOf::CitationLabel,
                "title" => KeyOf::Title,
                v if is_numeric(v) => KeyOf::Number(v.to_owned()),
                v if is_date(v) => KeyOf::Date(self.new_date(Place::default(), Look::default(), v, None, Vec::new(), Vec::new())),
                v => KeyOf::Variable(self.text_variable(v, false)),
            }
        } else {
            self.sorting = true;
            let i = self.call(get(&a, "macro").unwrap_or_default());
            self.sorting = false;
            KeyOf::Macro(i?)
        };
        self.level = 0;
        Ok(Key { of, descending: get(&a, "sort") == Some("descending"), opts: own })
    }

    fn new_date(&mut self, place: Place, look: Look, variable: &str, form: Option<String>, attrs: Attrs, parts: Vec<Attrs>) -> Date {
        let id = self.style.dates;
        self.style.dates += 1;
        Date { place, look, variable: variable.to_owned(), id, form, attrs, parts }
    }

    /// The macro, compiled the first time it is asked for.
    fn call(&mut self, name: &str) -> Result<usize> {
        if let Some(&i) = self.by_name.get(&(self.sorting, name)) {
            if self.open.contains(&name) {
                return Err(Error::Loop(name.to_owned()));
            }
            // As deep as when it was read: a chain of macros, each named before the one that calls it, would
            // get past the limit.
            self.reach(self.depth + self.heights.get(&i).copied().unwrap_or(0))?;
            return Ok(i);
        }
        let Some(&n) = self.macros.get(name) else {
            if self.absent.insert(name.to_owned()) {
                self.style.missing.push(name.to_owned());
            }
            self.style.macros.push(Macro::default());
            return Ok(self.style.macros.len() - 1);
        };
        let name = n.attribute("name").unwrap_or_default();
        let i = self.style.macros.len();
        self.style.macros.push(Macro::default());
        self.by_name.insert((self.sorting, name), i);
        self.open.push(name);
        let level = std::mem::replace(&mut self.level, 2);
        let substitute = std::mem::replace(&mut self.substitute, 0);
        let before = std::mem::replace(&mut self.deepest, self.depth);
        let nodes = self.kids(n);
        self.heights.insert(i, self.deepest - self.depth.min(self.deepest));
        self.deepest = self.deepest.max(before);
        self.level = level;
        self.substitute = substitute;
        self.open.pop();
        let has_date = n.descendants().any(|d| d.tag_name().name() == "date");
        if let Some(m) = self.style.macros.get_mut(i) {
            *m = Macro { nodes: nodes?, has_date };
        }
        Ok(i)
    }

    fn reach(&mut self, depth: usize) -> Result<()> {
        self.deepest = self.deepest.max(depth);
        if depth > DEEP { Err(Error::TooDeep) } else { Ok(()) }
    }

    fn kids(&mut self, n: Xml<'a, 'i>) -> Result<Vec<Node>> {
        self.depth += 1;
        self.reach(self.depth)?;
        let mut out = Vec::new();
        for k in elements(n) {
            out.extend(self.node(k)?);
        }
        self.depth -= 1;
        Ok(out)
    }

    fn place(&self, a: &Attrs) -> Place {
        let top = self.level == 0;
        Place { top, display: display(a).filter(|_| top), substitute: self.substitute == 1 }
    }

    /// The elements in one that writes something itself.
    fn inside(&mut self, n: Xml<'a, 'i>) -> Result<Vec<Node>> {
        self.level += 1;
        if self.substitute > 0 {
            self.substitute += 1;
        }
        let kids = self.kids(n);
        self.level -= 1;
        self.substitute = self.substitute.saturating_sub(1);
        kids
    }

    fn node(&mut self, n: Xml<'a, 'i>) -> Result<Option<Node>> {
        let a = attrs(n);
        let place = self.place(&a);
        Ok(Some(match n.tag_name().name() {
            "text" => {
                if let Some(m) = get(&a, "macro") {
                    let index = self.call(m)?;
                    return Ok(Some(Node::Call(Call { place, look: look(&a), index })));
                }
                let short = get(&a, "form") == Some("short");
                let what = if let Some(v) = get(&a, "variable") {
                    match v {
                        "citation-number" if self.in_citation => self.style.mode = Mode::Numeric,
                        "year-suffix" | "citation-label" => self.style.writes_year_suffix = true,
                        _ => {}
                    }
                    What::Variable(self.text_variable(v.split(' ').next().unwrap_or_default(), short))
                } else if let Some(t) = get(&a, "term") {
                    let t = if t == "sub verbo" { "sub-verbo" } else { t };
                    What::Term { name: t.to_owned(), form: get(&a, "form").unwrap_or("long").to_owned(), plural: plural(&a).unwrap_or(0) }
                } else if let Some(v) = get(&a, "value").filter(|v| !v.is_empty()) {
                    What::Value(v.to_owned())
                } else {
                    What::Nothing
                };
                Node::Text(Text { place, look: look(&a), what, short, noise: get(&a, "leading-noise-words").map(str::to_owned) })
            }
            "number" => Node::Number(Number {
                place,
                look: look(&a),
                variable: get(&a, "variable").unwrap_or_default().to_owned(),
                numeral: match get(&a, "form") {
                    Some("roman") => Numeral::Roman,
                    Some("ordinal") => Numeral::Ordinal,
                    Some("long-ordinal") => Numeral::LongOrdinal,
                    _ => Numeral::Plain,
                },
            }),
            "date" => {
                let parts = elements(n).filter(|p| p.tag_name().name() == "date-part").map(attrs).collect();
                let form = get(&a, "form").map(str::to_owned);
                let variable = get(&a, "variable").unwrap_or_default().to_owned();
                Node::Date(self.new_date(place, look(&a), &variable, form, a, parts))
            }
            "names" => Node::Names(Box::new(self.names(n, &a, place)?)),
            "group" => Node::Group(Group { place, look: look(&a), kids: self.inside(n)? }),
            "label" => Node::Label(label(&a)),
            "choose" => {
                let mut branches = Vec::new();
                for b in elements(n) {
                    let test = match b.tag_name().name() {
                        "if" | "else-if" => Some(self.tests(b)),
                        "else" => None,
                        _ => continue,
                    };
                    self.depth += 1;
                    self.reach(self.depth)?;
                    branches.push(Branch { test, kids: self.kids(b)? });
                    self.depth -= 1;
                }
                Node::Choose(branches)
            }
            _ => return Ok(None),
        }))
    }

    fn tests(&mut self, n: Xml<'a, 'i>) -> (Match, Vec<Test>) {
        let matching = |n: Xml<'_, '_>| match n.attribute("match") {
            Some("any") => Match::Any,
            Some("none") => Match::None,
            Some("nand") => Match::Nand,
            _ => Match::All,
        };
        if let Some(c) = child(n, "conditions") {
            let tests = elements(c).filter(|c| c.tag_name().name() == "condition").map(|c| Test::Of(matching(c), self.tests_of(c))).collect();
            return (matching(c), tests);
        }
        (matching(n), self.tests_of(n))
    }

    fn tests_of(&mut self, n: Xml<'a, 'i>) -> Vec<Test> {
        let mut out = Vec::new();
        for a in n.attributes() {
            let v = a.value();
            let each = |t: fn(String) -> Test| list(v).map(|x| t(x.to_owned())).collect::<Vec<Test>>();
            match a.name() {
                "disambiguate" if v == "true" => {
                    self.style.asks_ambiguity = true;
                    out.push(Test::Disambiguate);
                }
                "disambiguate" if v == "check-ambiguity-and-backreference" => out.push(Test::CheckAmbiguity),
                "is-numeric" => out.extend(each(Test::Numeric)),
                "is-uncertain-date" => out.extend(each(Test::Uncertain)),
                "locator" => out.extend(list(&v.replace("sub verbo", "sub-verbo")).map(|l| {
                    Test::Locator(match l {
                        "article" => "article-locator".to_owned(),
                        "title" => "title-locator".to_owned(),
                        l => l.to_owned(),
                    })
                })),
                "position" => {
                    self.style.mode = Mode::Position;
                    out.extend(list(v).map(|p| {
                        Test::Position(match p {
                            "first" => Position::First,
                            "container-subsequent" => Position::ContainerSubsequent,
                            "subsequent" => Position::Subsequent,
                            "ibid" => Position::Ibid,
                            "ibid-with-locator" => Position::IbidWithLocator,
                            "near-note" => return Test::Near(true),
                            "far-note" => return Test::Near(false),
                            _ => return Test::Never,
                        })
                    }));
                }
                "type" => out.push(Test::Type(list(v).map(str::to_owned).collect())),
                "variable" => out.extend(list(v).map(|x| Test::Variable(self.text_variable(x, false)))),
                "context" => out.push(match v {
                    "bibliography" => Test::Bibliography(true),
                    "citation" => Test::Bibliography(false),
                    _ => Test::Never,
                }),
                "has-year-only" => out.extend(each(Test::YearOnly)),
                "has-to-month-or-season" => out.extend(each(Test::ToMonth)),
                "has-day" => out.extend(each(Test::Day)),
                "is-plural" => out.push(Test::Plural(v.to_owned())),
                "is-multiple" => out.push(Test::Multiple(self.text_variable(v, false))),
                "locale" => {
                    let (which, bare) = Self::specs(v);
                    out.push(Test::Language { which, bare });
                }
                "jurisdiction" | "country" | "court-class" | "cite-form" | "page" | "number" | "has-subunit" => out.push(Test::Never),
                _ => {}
            }
        }
        out
    }

    fn names(&mut self, n: Xml<'a, 'i>, a: &Attrs, place: Place) -> Result<Names> {
        let variables: Vec<String> = get(a, "variable").map(|v| list(v).map(str::to_owned).collect()).unwrap_or_default();
        let mut out = Names {
            place,
            look: look(a),
            variables,
            name: None,
            family: None,
            given: None,
            et_al: None,
            before: None,
            after: None,
            institution: Institution::default(),
            substitute: Vec::new(),
        };
        // Alone in a `<substitute>` it only names other people for the names around it.
        if elements(n).next().is_none() && self.substitute > 0 {
            return Ok(out);
        }
        self.names_level += 1;
        let mut name_attrs = Attrs::new();
        let mut named = child(n, "name").is_none();
        let mut institution = None;
        let mut substitute = None;
        for c in elements(n) {
            let ca = attrs(c);
            match c.tag_name().name() {
                "name" => {
                    named = true;
                    name_attrs = ca;
                    for p in elements(c).filter(|p| p.tag_name().name() == "name-part") {
                        let pa = attrs(p);
                        match get(&pa, "name") {
                            Some("family") => {
                                self.family = Some(look(&pa));
                                name_attrs.retain(|(k, _)| k == "delimiter" || get(&pa, k).is_none());
                                name_attrs.extend(pa.iter().filter(|(k, _)| k.starts_with("font-") || k == "text-case" || k == "text-decoration").map(|(k, v)| (format!("part:{k}"), v.clone())));
                            }
                            Some("given") => self.given = Some(look(&pa)),
                            _ => {}
                        }
                    }
                    // The parts' own were set aside: the name keeps what it says itself.
                    let own = attrs(c);
                    let num = |k| get(&own, k).and_then(|v| v.parse().ok()).unwrap_or(0);
                    out.name = Some(Name { look: look(&own), opts: NameOpts::read(&own, true), suppress_min: num("suppress-min"), suppress_max: num("suppress-max") });
                }
                "et-al" => out.et_al = Some((look(&ca), get(&ca, "term").map(str::to_owned))),
                "label" => {
                    let l = label(&ca);
                    if named { out.after = Some(l) } else { out.before = Some(l) }
                }
                "institution" => institution = Some(c),
                "substitute" => substitute = Some(c),
                _ => {}
            }
        }
        if out.name.is_none() {
            out.name = Some(Name { look: Look::default(), opts: NameOpts::default(), suppress_min: 0, suppress_max: 0 });
        }
        if let Some(name) = &out.name {
            self.most_names = self.most_names.max(name.opts.most());
            let o = name.opts.or(&self.names);
            let differs = |later: Option<usize>, first: Option<usize>| later.is_some_and(|l| l > 0) && later != first;
            if differs(o.later_min, o.min) || differs(o.later_first, o.first) {
                self.style.mode = Mode::Position;
            }
            out.institution = institution.map_or_else(|| default_institution(&name_attrs, &name.opts), read_institution);
        }
        if let Some(s) = substitute {
            let level = std::mem::replace(&mut self.level, 1);
            let inside = std::mem::replace(&mut self.substitute, 1);
            let kids = self.kids(s);
            self.level = level;
            self.substitute = inside;
            out.substitute = kids?;
        }
        out.family.clone_from(&self.family);
        out.given.clone_from(&self.given);
        self.names_level -= 1;
        if self.names_level == 0 {
            self.family = None;
            self.given = None;
        }
        Ok(out)
    }
}

fn label(a: &Attrs) -> Label {
    let term = get(a, "variable").or_else(|| get(a, "term")).map(|t| if t == "sub verbo" { "sub-verbo" } else { t }.to_owned());
    Label { look: look(a), term, form: get(a, "form").map(str::to_owned), plural: plural(a) }
}

/// An organisation is written as the family names are.
fn default_institution(a: &Attrs, opts: &NameOpts) -> Institution {
    let mut own: Attrs = a.iter().filter(|(k, _)| k.starts_with("font-") || k == "text-case" || k == "text-decoration").cloned().collect();
    for (k, v) in a {
        if let Some(k) = k.strip_prefix("part:") {
            own.retain(|(x, _)| x != k);
            own.push((k.to_owned(), v.clone()));
        }
    }
    Institution { opts: opts.clone(), parts: Some("long".to_owned()), long: look(&own), ..Institution::default() }
}

fn read_institution(n: Xml<'_, '_>) -> Institution {
    let a = attrs(n);
    let num = |k| get(&a, k).and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut out = Institution {
        opts: NameOpts::read(&a, true),
        parts: get(&a, "institution-parts").map(str::to_owned),
        separator: get(&a, "part-separator").map(str::to_owned),
        use_first: num("use-first"),
        use_last: num("use-last"),
        stop_first: num("stop-first"),
        stop_last: num("stop-last"),
        reverse: get(&a, "reverse-order") == Some("true"),
        ..Institution::default()
    };
    for p in elements(n).filter(|p| p.tag_name().name() == "institution-part") {
        let pa = attrs(p);
        match get(&pa, "name") {
            Some("long") if get(&pa, "if-short") == Some("true") => out.long_with_short = Some(look(&pa)),
            Some("long") => out.long = look(&pa),
            Some("short") => out.short = look(&pa),
            _ => {}
        }
    }
    out
}
