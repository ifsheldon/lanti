//! Listing filters and metadata search, in memory (spec 15: no index engine for metadata).
//!
//! Chinese text is also found by its pinyin, without tones (spec 10, 11.2): 《深度学习综述》 by
//! `shendu`, `shendu xuexi`, `shenduxuexi` or the initials `sdxx`, 张三 by `zhang` or `zs`. A
//! Latin word of two or more letters matches pinyin only from the start of a syllable, as
//!
//! - whole syllables, the last of them perhaps cut short (`zha`, `zhang`, `shendu`, `shendux`,
//!   as it is typed), within one run of Chinese characters; a word of two letters must be
//!   whole syllables (`an`, `li`); or
//! - the initials of three or more syllables in a row (`sdx`), or of a whole two-character run
//!   (`zs`: a name, a tag).
//!
//! So `an` finds 安 but not 昂 (`ang`), 建 (`jian`) or 但 (`dan`), `sh` finds nothing, and two
//! initials inside a long title (`xl` in 模型理论) don't match: a short
//! Latin query matching most of the Chinese library would be worse than none. `v` stands for
//! ü (`lv` finds 绿). A word that is in the text itself matches as it always has.
//!
//! A character with several readings is found by any of them: 银行 by `yinhang` and by
//! `yinxing`; a surname takes its surname reading alone (曾 `zeng`). Initials are first letters (张 is
//! `z`, not `zh`), and a word does not run from Chinese into the Latin beside it (`jiyubert`
//! for 基于BERT).

use crate::Collection;
use crate::columns::{Column, DateRange};
use crate::facet::{self, Counted, Facet, Picked};
use crate::item::Item;
use crate::key::{fold_search, push_han_readings, surname_syllables};
use crate::listing::Listing;
use crate::names::{Person, is_han};
use crate::reading::ReadingStatus;

/// The words looked for, folded as a [`Hay`] is: all of them have to be found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query(Vec<String>);

impl Query {
    /// The words of what is typed.
    pub fn new(typed: &str) -> Query {
        Query::of_words(typed.split_whitespace())
    }

    /// Of `words`, each as it is: one with a space in it is found only as a whole.
    pub fn of_words(words: impl IntoIterator<Item = impl AsRef<str>>) -> Query {
        Query(words.into_iter().map(|w| fold_search(w.as_ref())).collect())
    }

    /// There is nothing to look for: everything is found.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// What a list is narrowed to, in the app and by `lib list`; every condition given must hold.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    /// A collection and everything under it: `a/b` matches `a/b` and `a/b/c`, not `a/bc`.
    pub collection: Option<Collection>,
    /// Each of these tags, exactly.
    pub tags: Vec<String>,
    /// What an author's or editor's name has in it, as search finds it: any of these will do.
    pub author: Vec<Query>,
    /// The same of the venue.
    pub venue: Vec<Query>,
    /// The same of the publisher.
    pub publisher: Vec<Query>,
    /// Lacking any of these.
    pub without: Vec<Without>,
    /// Date columns ([`Column::is_date`]) and the range each must be in: an item without that
    /// date isn't in any.
    pub dates: Vec<(Column, DateRange)>,
    /// The values picked, a facet at most once.
    pub picked: Vec<Picked>,
}

impl Filter {
    /// What isn't the item's own is asked for only by a condition on it: its `row`, and from the
    /// app's state store `last_read`, when its paper was last opened (Unix seconds), and its
    /// reading `status`.
    pub fn matches<'a>(&self, item: &'a Item, row: impl Fn() -> &'a Listing, last_read: impl Fn(&Item) -> Option<i64>, status: impl Fn(&Item) -> Option<ReadingStatus>) -> bool {
        self.matches_but(None, item, row, last_read, status)
    }

    /// The values `facet` can be filtered by, and how many items each would leave: those that
    /// match every condition, and `also` (the search's words, what is on its way out). The values
    /// picked of `facet` itself count only where all of them have to hold: where any will do, one
    /// more adds to what they leave. In the order they are shown in; `rows` are the items', in
    /// their order.
    pub fn values(&self, facet: Facet, items: &[Item], rows: &[Listing], last_read: impl Fn(&Item) -> Option<i64>, status: impl Fn(&Item) -> Option<ReadingStatus>, also: impl Fn(usize) -> bool) -> Vec<Counted> {
        let picked = self.picked.iter().find(|p| p.facet == facet);
        let but = (!picked.is_some_and(|p| p.every)).then_some(facet);
        facet::values(facet, items, rows, picked.map_or(&[], |p| &p.values), |i| self.matches_but(but, &items[i], || &rows[i], &last_read, &status) && also(i), &status)
    }

    fn matches_but<'a>(&self, but: Option<Facet>, item: &'a Item, row: impl Fn() -> &'a Listing, last_read: impl Fn(&Item) -> Option<i64>, status: impl Fn(&Item) -> Option<ReadingStatus>) -> bool {
        self.collection.as_ref().is_none_or(|c| item.place_in(c).is_some())
            && self.tags.iter().all(|t| item.tags.contains(t))
            && self.dates.iter().all(|(column, range)| {
                let read = if *column == Column::LastRead { last_read(item) } else { None };
                column.date(item, read).is_some_and(|d| range.contains(d))
            })
            && self.picked.iter().all(|p| Some(p.facet) == but || p.passes(item, &row, &status))
            && (self.author.is_empty() || item.bib.as_ref().map(crate::Entry::authors_and_others).is_some_and(|(a, o)| a.iter().chain(&o).any(|p| Hay::of_person(p).matches_any(&self.author))))
            && (self.venue.is_empty() || Hay::of_text(&row().venue).matches_any(&self.venue))
            && (self.publisher.is_empty() || Hay::of_text(&row().publisher).matches_any(&self.publisher))
            && (self.without.is_empty() || self.without.iter().any(|w| w.is_of(item, &row)))
    }
}

/// What an item can lack ([`Filter::without`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Without {
    /// Neither an author nor an editor.
    Author,
    Venue,
    Tags,
    /// A BibTeX field, by its name in lower case.
    Field(String),
}

impl Without {
    /// By name, in any case: `author`, `venue`, `tags`, or a BibTeX field's.
    pub fn named(name: &str) -> Without {
        match name.to_ascii_lowercase() {
            n if n == "author" => Without::Author,
            n if n == "venue" => Without::Venue,
            n if n == "tags" => Without::Tags,
            field => Without::Field(field),
        }
    }

    fn is_of<'a>(&self, item: &'a Item, row: impl Fn() -> &'a Listing) -> bool {
        match self {
            Without::Author => Facet::Authors.is_empty(item, row),
            Without::Venue => Facet::Venue.is_empty(item, row),
            Without::Tags => Facet::Tags.is_empty(item, row),
            Without::Field(field) => item.bib.as_ref().is_none_or(|e| e.clean(field).is_none()),
        }
    }
}

/// What metadata search looks in, worked out once per item ([`haystack`]): a list that searches
/// the same items on every keystroke keeps it.
#[derive(Clone, Debug, Default)]
pub struct Hay {
    /// Key, tags, title, venue fields and names, folded (`fold_search`), a line each.
    text: String,
    /// The Chinese characters among them as pinyin: a line per run of them (a person's name is
    /// one run), syllables separated by a space, a character's several readings by a slash
    /// (`yin xing/hang/heng`). Empty, and nothing on the heap, for an item without Chinese.
    pinyin: Box<str>,
}

impl Hay {
    /// Of one text.
    pub(crate) fn of_text(text: &str) -> Hay {
        let mut pinyin = Runs::default();
        pinyin.text(text);
        Hay { text: fold_search(text), pinyin: pinyin.s.into_boxed_str() }
    }

    /// Of one name.
    pub(crate) fn of_person(p: &Person) -> Hay {
        let mut pinyin = Runs::default();
        pinyin.person(p);
        Hay { text: fold_search(&p.search_text()), pinyin: pinyin.s.into_boxed_str() }
    }

    /// Whether it matches any one of these.
    fn matches_any(&self, asked: &[Query]) -> bool {
        asked.iter().any(|q| self.matches(q))
    }

    /// Whether every word asked for is in the text, or names its Chinese by pinyin (the module's
    /// rules).
    pub fn matches(&self, query: &Query) -> bool {
        query.0.iter().all(|w| self.text.contains(w.as_str()) || (!self.pinyin.is_empty() && pinyin_matches(&self.pinyin, w)))
    }
}

/// What metadata search looks in: title, authors and editors, year, venue, tags and key, folded,
/// and its Chinese as pinyin.
pub(crate) fn haystack(item: &Item) -> Hay {
    let e = item.bib.as_ref();
    let title = e.and_then(super::bibtex::Entry::title);
    let (authors, editors) = e.map_or_default(super::bibtex::Entry::authors_and_others);
    let fields = e.map_or_default(hay_fields);
    haystack_of(item, title.as_deref(), &fields, &authors, &editors)
}

/// The fields besides the title that search looks in, in this order (`hay_fields`).
pub(crate) const HAY_FIELDS: [&str; 9] = ["year", "journal", "journaltitle", "booktitle", "series", "publisher", "howpublished", "school", "institution"];

/// [`HAY_FIELDS`], each cleaned.
pub(crate) fn hay_fields(e: &crate::Entry) -> [Option<String>; 9] {
    HAY_FIELDS.map(|f| e.clean(f))
}

/// [`haystack`] from what the caller has worked out already (the entry's clean title, its
/// [`hay_fields`], its authors and editors): parsing names is most of a row's cost, and
/// `listing` needs them too.
pub(crate) fn haystack_of(item: &Item, title: Option<&str>, fields: &[Option<String>], authors: &[Person], editors: &[Person]) -> Hay {
    let mut s = String::new();
    let mut pinyin = Runs::default();
    let mut add = |t: &str, pinyin: &mut Runs| {
        s.push_str(t);
        s.push('\n');
        pinyin.text(t);
    };
    add(&item.key, &mut pinyin);
    for t in &item.tags {
        add(t, &mut pinyin);
    }
    if item.bib.is_some() {
        if let Some(t) = title {
            add(t, &mut pinyin);
        }
        for v in fields.iter().flatten() {
            add(v, &mut pinyin);
        }
        for p in authors.iter().chain(editors) {
            s.push_str(&p.search_text());
            s.push('\n');
            pinyin.person(p);
        }
    }
    Hay { text: fold_search(&s), pinyin: pinyin.s.into_boxed_str() }
}

/// Builds [`Hay::pinyin`]: syllables, a space between two of one run, a line break between runs.
#[derive(Default)]
struct Runs {
    s: String,
    /// The last thing added was a syllable, and nothing has ended its run since.
    open: bool,
}

impl Runs {
    /// One syllable, which `push` writes (`false`: there is none, and the run ends).
    fn syllable(&mut self, push: impl FnOnce(&mut String) -> bool) {
        let mark = self.s.len();
        if !self.s.is_empty() {
            self.s.push(if self.open { ' ' } else { '\n' });
        }
        self.open = push(&mut self.s);
        if !self.open {
            self.s.truncate(mark);
        }
    }

    /// Each run of Chinese characters in `t`. ASCII text, most of a library, costs one look.
    fn text(&mut self, t: &str) {
        if t.is_ascii() {
            return;
        }
        for c in t.chars() {
            if is_han(c) {
                self.syllable(|s| push_han_readings(c, s));
            } else {
                self.open = false;
            }
        }
        self.open = false;
    }

    /// A Chinese name as one run: the surname by its surname reading, then the given name.
    fn person(&mut self, p: &Person) {
        if !p.family.chars().chain(p.given.chars()).any(is_han) {
            return;
        }
        surname_syllables(&p.family, |syl| {
            self.syllable(|s| {
                s.push_str(syl);
                true
            });
        });
        for c in p.given.chars().filter(|&c| is_han(c)) {
            self.syllable(|s| push_han_readings(c, s));
        }
        self.open = false;
    }
}

/// A pinyin letter against a query's: `v` is how ü is typed, and pinyin here writes ü as u.
fn same_letter(pinyin: u8, query: u8) -> bool {
    pinyin == query || (query == b'v' && pinyin == b'u')
}

fn same_letters(pinyin: &[u8], query: &[u8]) -> bool {
    pinyin.len() == query.len() && pinyin.iter().zip(query).all(|(&p, &q)| same_letter(p, q))
}

/// Whether `word` (folded) names some of `pinyin` ([`Hay::pinyin`]) by the module's rules.
fn pinyin_matches(pinyin: &str, word: &str) -> bool {
    let q = word.as_bytes();
    if q.len() < 2 || !q.iter().all(u8::is_ascii_lowercase) {
        return false;
    }
    pinyin.split('\n').any(|run| {
        if q.len() == 2 && run.split(' ').count() == 2 && initials_from(run, q) {
            return true;
        }
        // From each syllable of the run.
        let mut from = run;
        loop {
            if spells_from(from, q, q.len() >= 3) || (q.len() >= 3 && initials_from(from, q)) {
                return true;
            }
            match from.split_once(' ') {
                Some((_, rest)) => from = rest,
                None => return false,
            }
        }
    })
}

/// `q` is whole syllables from the start of `run`, in any of each one's readings; the last perhaps
/// cut short when `cut_ok`, for a word of three letters or more: `an` cut from `ang`, `sh` from
/// every sh- syllable, would match most Chinese titles.
fn spells_from(run: &str, q: &[u8], cut_ok: bool) -> bool {
    let (syl, rest) = run.split_once(' ').unwrap_or((run, ""));
    syl.split('/').map(str::as_bytes).any(|r| match q.split_at_checked(r.len()) {
        // Most readings end here, at the first letter.
        Some((head, left)) if same_letters(r, head) => left.is_empty() || (!rest.is_empty() && spells_from(rest, left, cut_ok)),
        _ => cut_ok && r.get(..q.len()).is_some_and(|s| same_letters(s, q)),
    })
}

/// `q` is the first letters of as many syllables from the start of `run`.
fn initials_from(run: &str, q: &[u8]) -> bool {
    let mut n = 0;
    for (syl, &c) in run.split(' ').zip(q) {
        if !syl.split('/').any(|r| r.as_bytes().first().is_some_and(|&f| same_letter(f, c))) {
            return false;
        }
        n += 1;
    }
    n == q.len()
}

/// Whether every word is in the item's metadata (without case or diacritics, Chinese by pinyin).
/// A list that searches the same items on every keystroke keeps their [`Hay`]s and asks those.
pub fn matches(item: &Item, query: &Query) -> bool {
    haystack(item).matches(query)
}
