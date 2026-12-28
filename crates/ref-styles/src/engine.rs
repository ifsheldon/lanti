//! What a style is run with: its languages, the entries, and where it is in writing one
//! (`CSL.Engine`).

use std::collections::HashMap;
use std::rc::Rc;

use icu_collator::options::{AlternateHandling, CollatorOptions, Strength};
use icu_collator::preferences::CollationNumericOrdering;
use icu_collator::{Collator, CollatorBorrowed, CollatorPreferences};
use icu_locale_core::Locale as Tag;
use roxmltree::Document;

use crate::blob::Blob;
use crate::case::Letters;
use crate::format::Format;
use crate::item::{Cite, Item};
use crate::locale::{Gender, Locale, Spec, resolve};
use crate::names::{NameReg, NameState};
use crate::numbers::Parsed;
use crate::punct::Brackets;
use crate::registry::Registry;
use crate::style::{DateLook, Error, Position, Style};

/// What is being written.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Area {
    #[default]
    Citation,
    Bibliography,
    CitationSort,
    BibliographySort,
}

/// Which names and given names a cite writes, and what else tells it from another.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Config {
    /// How many names of each list; 0: not decided.
    pub names: Vec<usize>,
    /// For each name of each list: 0 none, 1 initials, 2 in full.
    pub givens: Vec<Vec<u8>>,
    pub year_suffix: Option<usize>,
    pub disambiguate: usize,
}

impl Config {
    /// Every name has a given name's level (`padBase`).
    pub fn pad(&mut self) {
        if self.givens.len() < self.names.len() {
            self.givens.resize(self.names.len(), Vec::new());
        }
        for (g, n) in self.givens.iter_mut().zip(&self.names) {
            if g.len() < *n {
                g.resize(*n, 0);
            }
        }
    }

    pub fn set_names(&mut self, pos: usize, n: usize) {
        if self.names.len() <= pos {
            self.names.resize(pos + 1, 0);
        }
        if let Some(x) = self.names.get_mut(pos) {
            *x = n;
        }
        self.pad();
    }
}

/// An element inside which a cite leaves something out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trace {
    Author,
    Mute,
    Keep,
}

/// What a group knows of what it holds: it is left out when its variables are all empty.
#[derive(Clone, Copy, Default, Debug)]
pub struct Context {
    pub term_intended: bool,
    pub attempt: bool,
    pub success: bool,
}

/// Where a run through the style is. citeproc-js' `state.tmp`, by the same names where they are clear.
#[derive(Default)]
pub struct Tmp {
    pub item: Rc<Item>,
    pub cite: Option<Rc<Cite>>,
    pub area: Area,
    pub just_looking: bool,
    /// Without decorations.
    pub plain: bool,

    pub stack: Vec<Blob>,
    pub root: Vec<Blob>,
    pub brackets: Brackets,
    pub counting: bool,
    pub offset: usize,
    pub marks: u32,

    /// In a macro that holds a date, run for a sort key: only its dates are written.
    pub date_macro: bool,
    /// The key being made holds a date's digits: others after it must not be read as one number with them.
    pub dated_key: bool,
    /// Something has been written before.
    pub term_predecessor: bool,
    pub term_predecessor_name: bool,
    pub in_cite_predecessor: bool,
    pub strip_periods: u32,
    pub trace: Vec<Trace>,
    pub groups: Vec<Context>,
    pub can_substitute: Vec<bool>,
    pub can_block_substitute: bool,
    pub done_vars: Vec<String>,
    /// The cite wrote something.
    pub renders: bool,
    pub probably_rendered: bool,
    pub render_seen: bool,
    pub numbers: HashMap<String, Parsed>,

    pub settings: Config,
    /// `settings` are asked for, not only what comes out.
    pub requested: bool,
    /// The registry's settings are left alone.
    pub overridden: bool,
    pub names_max: Vec<usize>,
    pub disambiguate_count: usize,
    pub disambiguate_most: usize,

    pub have_collapsed: bool,
    pub use_group_delimiter: bool,
    pub splice: String,
    pub last_names: Option<String>,
    /// How the entry's language writes capitals.
    pub letters: Option<Letters>,
    pub authors_wanted: bool,
    pub authors: Option<String>,
    pub years_used: Vec<String>,
    pub last_years_used: Vec<String>,
    pub done_year_suffix: bool,
    /// The language's own layout the cite before used, if it did.
    pub cite_layouts: Vec<Option<usize>>,
    pub last_cite_layout: Option<usize>,

    pub names: NameState,
    pub et_al_min: Option<usize>,
    pub et_al_first: Option<usize>,
    pub et_al_last: Option<bool>,
    /// Names were found for the `<names>` that is open.
    pub found_names: bool,
    pub again_ok: bool,
    pub name_top: u32,
    pub name_kids: Vec<u32>,
    pub rendered_name: Vec<String>,
    /// Names have been looked for in this cite.
    pub named: bool,
    pub last_rendered_name: Option<Vec<String>>,
    pub label_blob: Option<Blob>,
    /// `<names>` without a form only said whose names those around it write.
    pub stood_in: bool,

    pub other_column: bool,
}

impl Tmp {
    pub const fn sorting(&self) -> bool {
        matches!(self.area, Area::CitationSort | Area::BibliographySort)
    }

    pub fn muted(&self) -> bool {
        self.trace.last() == Some(&Trace::Mute)
    }

    pub fn mark(&mut self) -> u32 {
        self.marks += 1;
        self.marks
    }

    pub fn group(&mut self) -> &mut Context {
        if self.groups.is_empty() {
            self.groups.push(Context::default());
        }
        let last = self.groups.len() - 1;
        &mut self.groups[last]
    }

    pub fn substituting(&self) -> bool {
        self.can_substitute.last().copied().unwrap_or(false)
    }

    pub fn set_substitute(&mut self, to: bool) {
        if let Some(l) = self.can_substitute.last_mut() {
            *l = to;
        }
    }

    pub fn suppress_author(&self) -> bool {
        self.cite.as_ref().is_some_and(|c| c.suppress_author)
    }

    pub fn author_only(&self) -> bool {
        self.cite.as_ref().is_some_and(|c| c.author_only)
    }

    /// The cite's position, if it is a later one.
    pub fn later(&self) -> bool {
        self.cite.as_ref().is_some_and(|c| c.position != Position::First)
    }
}

/// What Zotero sets for a style beside the style itself.
#[derive(Clone, Copy, Default, Debug)]
pub struct Options {
    /// A subtitle's first word is capitalised, where the style leaves titles as they are.
    pub capital_subtitles: bool,
    /// Addresses and DOIs are links.
    pub links: bool,
}

/// The short form of a journal's name.
pub type Shorten = Box<dyn Fn(&str) -> Option<String>>;

/// A style with the entries it is run over.
pub struct Engine {
    pub(crate) style: Rc<Style>,
    pub(crate) locales: Vec<Locale>,
    /// The language terms are in now.
    pub(crate) lang: usize,
    pub(crate) main: usize,
    pub(crate) format: Format,
    pub(crate) options: Options,
    pub shorten: Option<Shorten>,
    /// How words are put in order in the style's language.
    pub(crate) collator: Collator,
    pub(crate) registry: Registry,
    pub(crate) names: NameReg,
    /// The forms of dates, by the date and the language.
    pub(crate) dates: HashMap<(usize, usize), Rc<DateLook>>,
    pub(crate) t: Tmp,
    pub(crate) budget: Budget,
}

/// What a run of an entry through its layout may still take. A style is anyone's, and 40 macros that each call the
/// next one twice would never end.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Budget {
    steps: usize,
    bytes: usize,
    /// It was used up once: nothing the style writes is of use then.
    spent: bool,
}

/// The most one run takes. Of all the styles there are none takes more than 300 steps, or writes a kilobyte.
const STEPS: usize = 20_000;
const BYTES: usize = 4 << 20;

/// What each run gives back of it: 1000 entries that each take the most would be a minute's work, and
/// gigabytes.
const STEPS_BACK: usize = 2_000;
const BYTES_BACK: usize = 256 << 10;

impl Budget {
    const NEW: Self = Self { steps: STEPS, bytes: BYTES, spent: false };
}

/// The most languages a style has layouts for: each has all of its words.
const LANGUAGES: usize = 32;

/// The words of a language as the CSL project writes them, by its name: the whole XML.
pub type Words<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Puts words in order as a reader of the language would, small letters like capitals and accents
/// like none, numbers by their size.
fn collator(lang: &str) -> Option<Collator> {
    let mut options = CollatorOptions::default();
    options.strength = Some(Strength::Primary);
    options.alternate_handling = Some(AlternateHandling::Shifted);
    let make = |lang: &str| {
        let tag: Tag = lang.parse().ok()?;
        let mut p = CollatorPreferences::from(&tag);
        p.numeric_ordering = Some(CollationNumericOrdering::True);
        Collator::try_new(p, options).ok().map(CollatorBorrowed::static_to_owned)
    };
    make(lang).or_else(|| make("en-US"))
}

impl Engine {
    /// `lang`: the language where the style doesn't have its own; `force`: even where it does.
    pub fn new(xml: &str, words: Words<'_>, lang: &str, force: bool, format: Format, options: Options) -> Result<Self, Error> {
        let doc = Style::parse(xml)?;
        let root = doc.root_element();
        let mut style = Style::read(root, lang)?;
        if force {
            style.default_locale = Some(lang.to_owned());
        }
        let default = crate::locale::normal(style.default_locale.as_deref().unwrap_or(lang));
        let main = resolve(&default, "en-US");
        let mut locales = vec![locale(root, words, &main, true)?];
        let areas = [Some(&style.citation), style.bibliography.as_ref()];
        for l in areas.into_iter().flatten().flat_map(|a| &a.layouts).filter_map(|l| l.locales.first()) {
            if locales.iter().all(|x| x.lang != l.best) {
                if locales.len() >= LANGUAGES {
                    return Err(Error::Languages);
                }
                locales.push(locale(root, words, l, false)?);
            }
        }
        let collator = collator(style.sort_locale.as_deref().unwrap_or(&default)).ok_or(Error::NoLocale)?;
        Ok(Self {
            style: Rc::new(style),
            locales,
            lang: 0,
            main: 0,
            format,
            options,
            shorten: None,
            collator,
            registry: Registry::default(),
            names: NameReg::default(),
            dates: HashMap::new(),
            t: Tmp::default(),
            budget: Budget::NEW,
        })
    }

    /// An entry begins.
    pub(crate) fn refill(&mut self) {
        let b = &mut self.budget;
        b.steps = STEPS.min(b.steps + STEPS_BACK);
        b.bytes = BYTES.min(b.bytes + BYTES_BACK);
    }

    /// Whether the style took more than it may; it writes nothing more.
    pub(crate) const fn spent(&self) -> bool {
        self.budget.spent
    }

    pub(crate) fn spend(&mut self, steps: usize, bytes: usize) {
        let b = &mut self.budget;
        b.spent |= steps > b.steps || bytes > b.bytes;
        (b.steps, b.bytes) = (b.steps.saturating_sub(steps), b.bytes.saturating_sub(bytes));
    }

    /// What a text costs with what is put around it.
    pub(crate) fn spend_on(&mut self, look: &crate::blob::Look, text: &str) {
        self.spend(0, text.len() + look.prefix.len() + look.suffix.len() + look.delimiter.as_ref().map_or(0, String::len));
    }

    /// `made`, unless the style took more than it may.
    pub(crate) fn within<T>(&self, made: T) -> Result<T, Error> {
        if self.budget.spent { Err(Error::Endless) } else { Ok(made) }
    }

    /// Whether the style has a layout of its own for some languages (CSL-M), and so needs each
    /// entry's.
    pub fn by_language(&self) -> bool {
        self.locales.len() > 1
    }

    pub(crate) fn locale(&self) -> &Locale {
        &self.locales[self.lang]
    }

    /// A term; that there is one counts as something written.
    pub(crate) fn term(&mut self, name: &str, form: &str, plural: Option<usize>, gender: Option<Gender>) -> Option<String> {
        let t = self.locales[self.lang].term(name, form, plural, gender).map(str::to_owned);
        if t.as_ref().is_some_and(|t| !t.is_empty()) {
            self.t.renders = true;
        }
        t
    }

    /// Whether a title may be put in title case: only English is.
    pub(crate) fn title_language(&self) -> bool {
        self.t.item.language.as_ref().map_or_else(|| self.locales[self.main].lang.as_str(), |l| l.as_str()).get(..2).is_some_and(|l| l.eq_ignore_ascii_case("en"))
    }

    pub(crate) fn long_ordinal(&mut self, num: i64, gender: Option<Gender>) -> String {
        let name = format!("long-ordinal-{num:02}");
        match self.term(&name, "long", Some(0), gender) {
            Some(t) if !t.is_empty() => t,
            _ => self.locales[self.lang].ordinal(num, gender),
        }
    }

    pub(crate) fn set_offset(&mut self, id: usize) {
        let offset = self.t.offset;
        if let Some(e) = self.registry.entries.get_mut(id) {
            e.offset = offset;
        }
    }

    /// What stands between two cites.
    pub(crate) fn layout_delimiter(&self) -> &str {
        self.own_area().main().and_then(|l| l.look.delimiter.as_deref()).unwrap_or_default()
    }

    /// The area the settings are read from: a sort key's is the one it sorts.
    pub(crate) fn own_area(&self) -> &crate::style::Area {
        match (self.t.area, &self.style.bibliography) {
            (Area::Bibliography | Area::BibliographySort, Some(b)) => b,
            _ => &self.style.citation,
        }
    }
}

/// A language's words, the style's own over them.
fn locale(style: roxmltree::Node<'_, '_>, words: Words<'_>, spec: &Spec, main: bool) -> Result<Locale, Error> {
    let mut out = Locale::default();
    out.lang.clone_from(&spec.best);
    let base = words(&spec.base).or_else(|| words("en-US")).ok_or(Error::NoLocale)?;
    let best = if spec.best == spec.base { None } else { words(&spec.best) };
    for xml in [Some(base), best].into_iter().flatten() {
        let doc = Document::parse(&xml).map_err(|e| Error::Words(e.to_string()))?;
        out.lay(doc.root_element());
    }
    let own: Vec<_> = style.children().filter(|n| n.tag_name().name() == "locale").collect();
    let lang = |n: &roxmltree::Node<'_, '_>| n.attributes().find(|a| a.name() == "lang").map(|a| a.value().to_owned());
    let best = (spec.best != spec.base).then_some(&spec.best);
    for want in [None, Some(&spec.bare), Some(&spec.base)].into_iter().chain(best.map(Some)) {
        for n in own.iter().filter(|n| lang(n).as_ref() == want) {
            out.lay(*n);
            out.own_numeric |= n.children().any(|c| c.tag_name().name() == "date" && c.attribute("form") == Some("numeric"));
        }
    }
    out.settle(main);
    Ok(out)
}
