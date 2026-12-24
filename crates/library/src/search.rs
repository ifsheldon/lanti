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

use crate::columns::{Column, DateRange};
use crate::item::Item;
use crate::key::{fold_search, push_han_readings, surname_syllables};
use crate::names::{Person, is_han};

/// `lib list`'s filters; every one given must hold.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    /// A collection and everything under it: `a/b` matches `a/b` and `a/b/c`, not `a/bc`.
    pub collection: Option<String>,
    /// Each of these tags, exactly.
    pub tags: Vec<String>,
    /// Part of an author's or editor's name, without case or diacritics.
    pub author: Option<String>,
    /// Date columns ([`Column::is_date`]) and the range each must be in: an item without that
    /// date isn't in any.
    pub dates: Vec<(Column, DateRange)>,
}

impl Filter {
    /// `last_read`: when the item's paper was last opened (Unix seconds), asked for only by a
    /// range over it.
    pub fn matches(&self, item: &Item, last_read: impl Fn(&Item) -> Option<i64>) -> bool {
        if let Some(c) = &self.collection {
            // Each part wanted is the item's, or one of its links', at that depth.
            let holds = |have: &[String]| {
                let mut have = have.iter();
                c.split('/').filter(|p| !p.is_empty()).all(|want| have.next().is_some_and(|h| h == want))
            };
            if !item.collections().any(holds) {
                return false;
            }
        }
        if !self.tags.iter().all(|t| item.tags.contains(t)) {
            return false;
        }
        if let Some(a) = &self.author {
            let want = fold_search(a);
            let Some(e) = &item.bib else { return false };
            if !e.authors().iter().chain(e.editors().iter()).any(|p| fold_search(&p.search_text()).contains(&want) || {
                let mut r = Runs::default();
                r.person(p);
                pinyin_matches(&r.s, &want)
            }) {
                return false;
            }
        }
        self.dates.iter().all(|(column, range)| {
            let read = if *column == Column::LastRead { last_read(item) } else { None };
            column.date(item, read).is_some_and(|d| range.contains(d))
        })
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
    /// Whether every one of `words` (folded: [`query_words`]) is in the text, or names its
    /// Chinese by pinyin (the module's rules).
    pub fn matches(&self, words: &[String]) -> bool {
        words.iter().all(|w| self.text.contains(w.as_str()) || (!self.pinyin.is_empty() && pinyin_matches(&self.pinyin, w)))
    }
}

/// What metadata search looks in: title, authors and editors, year, venue, tags and key, folded,
/// and its Chinese as pinyin.
pub(crate) fn haystack(item: &Item) -> Hay {
    let e = item.bib.as_ref();
    let title = e.and_then(super::bibtex::Entry::title);
    let (authors, editors) = e.map_or_default(|e| (e.authors(), e.editors()));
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
pub fn matches(item: &Item, words: &[String]) -> bool {
    let words: Vec<String> = words.iter().map(|w| fold_search(w)).collect();
    haystack(item).matches(&words)
}

/// A query's words, folded as the haystack is: what `hay_matches` takes.
pub fn query_words(query: &str) -> Vec<String> {
    query.split_whitespace().map(fold_search).collect()
}

/// Whether every one of `words` (folded: `query_words`) matches `hay` (a `haystack`, kept from
/// before): `matches` for a list that searches the same items on every keystroke.
pub fn hay_matches(hay: &Hay, words: &[String]) -> bool {
    hay.matches(words)
}
