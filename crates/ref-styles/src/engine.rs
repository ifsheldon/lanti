//! What a style is run with: its languages, the entries, and where it is in writing one
//! (`CSL.Engine`).

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use icu_collator::options::{AlternateHandling, CollatorOptions, Strength};
use icu_collator::preferences::CollationNumericOrdering;
use icu_collator::{Collator, CollatorBorrowed, CollatorPreferences};
use icu_locale_core::Locale as Tag;
use roxmltree::Document;

use crate::blob::Blob;
use crate::case::Letters;
use crate::format::Format;
use crate::item::{Cite, Item};
use crate::locale::{Gender, Layer, Locale, Spec, resolve};
use crate::names::{NameReg, NameState};
use crate::numbers::Parsed;
use crate::punct::Brackets;
use crate::registry::Registry;
use crate::style::{DateLook, Error, Position, Rules, Style};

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

/// How a style is run: what [`Engine::new`] takes beside the style. American English in HTML, unless told otherwise.
pub struct Options {
    lang: String,
    /// `lang` wins over the style's own.
    forced: bool,
    pub(crate) format: Format,
    pub(crate) links: bool,
    pub(crate) capital_subtitles: bool,
    pub(crate) citeproc_messages: bool,
    pub(crate) shorten: Option<Shorten>,
}

type Shorten = Box<dyn Fn(&str) -> Option<String>>;

impl Default for Options {
    fn default() -> Self {
        Self { lang: "en-US".to_owned(), forced: false, format: Format::default(), links: false, capital_subtitles: false, citeproc_messages: false, shorten: None }
    }
}

impl std::fmt::Debug for Options {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { lang, forced, format, links, capital_subtitles, citeproc_messages, shorten } = self;
        f.debug_struct("Options")
            .field("lang", lang)
            .field("forced", forced)
            .field("format", format)
            .field("links", links)
            .field("capital_subtitles", capital_subtitles)
            .field("citeproc_messages", citeproc_messages)
            .field("shorten", &shorten.is_some())
            .finish()
    }
}

impl Options {
    /// American English in HTML, without links.
    pub fn new() -> Self {
        Self::default()
    }

    /// The language (`de-DE`) for a style that doesn't name its own.
    pub fn language(self, lang: impl Into<String>) -> Self {
        Self { lang: lang.into(), forced: false, ..self }
    }

    /// The language whatever the style names: a dependent style may name another than the one it takes its format from.
    pub fn force_language(self, lang: impl Into<String>) -> Self {
        Self { lang: lang.into(), forced: true, ..self }
    }

    /// What the texts are written as.
    pub fn format(self, format: Format) -> Self {
        Self { format, ..self }
    }

    /// Whether web addresses and DOIs are links, in a format that has them.
    pub fn links(self, links: bool) -> Self {
        Self { links, ..self }
    }

    /// Whether a subtitle's first word gets a capital where the style leaves titles as they are. Zotero does so for APA and a
    /// few more.
    pub fn capital_subtitles(self, capital: bool) -> Self {
        Self { capital_subtitles: capital, ..self }
    }

    /// How a journal's name is shortened, for a style that has it short: from the whole name (`container-title`) its short
    /// form, or `None` to keep what the item has. This crate has no list of them.
    pub fn shorten(self, shorten: impl Fn(&str) -> Option<String> + 'static) -> Self {
        Self { shorten: Some(Box::new(shorten)), ..self }
    }

    /// Whether a citation the style writes nothing for says so in English (`[NO_PRINTED_FORM]`), as citeproc-js' does,
    /// instead of being `None`: to compare the two.
    pub fn citeproc_messages(self, said: bool) -> Self {
        Self { citeproc_messages: said, ..self }
    }
}

/// Where the words of languages come from: the locale files of the CSL project, or others like them. A function from a
/// language's name to its file is one, whether it gives a `String` or lends a `&'static str`.
pub trait Locales {
    /// The whole text of `locales-<lang>.xml`, lent if it is at hand; `None` when there is none for this very language. `lang` is
    /// as `en-US`, which is asked for when another isn't there.
    fn locale(&self, lang: &str) -> Option<Cow<'_, str>>;
}

impl<F, S> Locales for F
where
    F: Fn(&str) -> Option<S>,
    S: Into<Cow<'static, str>>,
{
    fn locale(&self, lang: &str) -> Option<Cow<'_, str>> {
        self(lang).map(Into::into)
    }
}

/// A style with the items it is run over.
///
/// It is for one thread: it counts references without locks, and is neither `Send` nor `Sync`. A [`Style`] and
/// [`Item`]s are both, so each thread can make its own.
pub struct Engine {
    #[expect(clippy::redundant_allocation, reason = "each macro written takes hold of it, and counting as `Arc` does costs 1% of the whole")]
    pub(crate) style: Rc<Arc<Rules>>,
    pub(crate) locales: Vec<Locale>,
    /// The language terms are in now.
    pub(crate) lang: usize,
    pub(crate) main: usize,
    pub(crate) options: Options,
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

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine").field("style", &self.style.info).field("options", &self.options).finish_non_exhaustive()
    }
}

impl Engine {
    /// Makes a style ready to write in a language, whose words `locales` has. The items come after ([`Self::set_items`]).
    ///
    /// # Errors
    ///
    /// There is no locale, not even the American English one, or one can't be read; or the style has layouts for more
    /// languages than any in use.
    pub fn new(style: &Style, locales: &dyn Locales, options: Options) -> Result<Self, Error> {
        let words = locales;
        let style = Arc::clone(style.rules());
        let own = style.info.default_locale.as_deref().unwrap_or(&options.lang);
        let default = crate::locale::normal(if options.forced { &options.lang } else { own });
        let main = resolve(&default, "en-US");
        let mut locales = vec![locale(&style.locales, words, &main, true)?];
        let areas = [Some(&style.citation), style.bibliography.as_ref()];
        for l in areas.into_iter().flatten().flat_map(|a| &a.layouts).filter_map(|l| l.locales.first()) {
            if locales.iter().all(|x| x.lang != l.best) {
                if locales.len() >= LANGUAGES {
                    return Err(Error::Languages);
                }
                let base = if l.base.is_empty() { own } else { &l.base }.to_owned();
                locales.push(locale(&style.locales, words, &Spec { base, ..l.clone() }, false)?);
            }
        }
        let collator = collator(style.sort_locale.as_deref().unwrap_or(&default)).ok_or(Error::NoLocale)?;
        Ok(Self {
            style: Rc::new(style),
            locales,
            lang: 0,
            main: 0,
            options,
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

    /// Whether the style has a layout of its own for some languages beside the one it is run in (CSL-M). It then goes by each
    /// item's ([`Item::language`]).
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
fn locale(own: &[Layer], words: &dyn Locales, spec: &Spec, main: bool) -> Result<Locale, Error> {
    let mut out = Locale::default();
    out.lang.clone_from(&spec.best);
    let base = words.locale(&spec.base).or_else(|| words.locale("en-US")).ok_or(Error::NoLocale)?;
    let best = if spec.best == spec.base { None } else { words.locale(&spec.best) };
    for xml in [Some(base), best].into_iter().flatten() {
        let doc = Document::parse(&xml).map_err(|e| Error::Locale(e.to_string()))?;
        out.lay(Layer::read(doc.root_element()));
    }
    let best = (spec.best != spec.base).then_some(&spec.best);
    for want in [None, Some(&spec.bare), Some(&spec.base)].into_iter().chain(best.map(Some)) {
        for l in own.iter().filter(|l| l.lang.as_ref() == want) {
            out.lay(l.clone());
            out.own_numeric |= l.numeric();
        }
    }
    out.settle(main);
    Ok(out)
}
