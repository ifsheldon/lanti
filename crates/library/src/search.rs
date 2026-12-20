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
//! One reading per character (the table's first): 行 is `xing`, so 银行 is not found by
//! `yinhang`; a surname takes its surname reading (曾 `zeng`). Initials are first letters (张 is
//! `z`, not `zh`), and a word does not run from Chinese into the Latin beside it (`jiyubert`
//! for 基于BERT).

use crate::item::Item;
use crate::key::{fold_search, push_han, surname_syllables};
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
    /// Years from..=to (either open).
    pub years: Option<(Option<u32>, Option<u32>)>,
}

/// `2017`, `2015-2018`, `2015-` or `-2018`.
pub fn parse_years(s: &str) -> Option<(Option<u32>, Option<u32>)> {
    let num = |t: &str| -> Option<Option<u32>> {
        let t = t.trim();
        if t.is_empty() { Some(None) } else { t.parse().ok().map(Some) }
    };
    match s.split_once('-') {
        Some((a, b)) => {
            let r = (num(a)?, num(b)?);
            (r != (None, None)).then_some(r)
        }
        None => {
            let y = num(s)??;
            Some((Some(y), Some(y)))
        }
    }
}

impl Filter {
    pub fn matches(&self, item: &Item) -> bool {
        if let Some(c) = &self.collection {
            // Each part wanted is the item's at that depth.
            let mut have = item.collection.iter();
            if !c.split('/').filter(|p| !p.is_empty()).all(|want| have.next().is_some_and(|h| h == want)) {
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
        if let Some((from, to)) = self.years {
            let Some(y) = item.bib.as_ref().and_then(super::bibtex::Entry::year).and_then(|y| y.parse::<u32>().ok()) else { return false };
            if from.is_some_and(|f| y < f) || to.is_some_and(|t| y > t) {
                return false;
            }
        }
        true
    }
}

/// What metadata search looks in, worked out once per item ([`haystack`]): a list that searches
/// the same items on every keystroke keeps it.
#[derive(Clone, Debug, Default)]
pub struct Hay {
    /// Key, tags, title, venue fields and names, folded (`fold_search`), a line each.
    text: String,
    /// The Chinese characters among them as pinyin: a line per run of them (a person's name is
    /// one run), syllables separated by a space (`shen du xue xi zong shu`). Empty, and nothing
    /// on the heap, for an item without Chinese.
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
pub fn haystack(item: &Item) -> Hay {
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
                self.syllable(|s| push_han(c, s));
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
            self.syllable(|s| push_han(c, s));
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
        // From each syllable of the run that starts with the word's first letter (both ways
        // need it; checked first, most starts cost one comparison).
        let mut from = run;
        loop {
            if from.as_bytes().first().is_some_and(|&f| q.first().is_some_and(|&c| same_letter(f, c))) && (spells_from(from, q) || (q.len() >= 3 && initials_from(from, q))) {
                return true;
            }
            match from.split_once(' ') {
                Some((_, rest)) => from = rest,
                None => return false,
            }
        }
    })
}

/// `q` is whole syllables from the start of `run`, the last perhaps cut short when `q` has
/// three letters or more.
fn spells_from(run: &str, mut q: &[u8]) -> bool {
    // Two letters are whole syllables or nothing: `an` cut from `ang`, `sh` from every sh-
    // syllable, would match most Chinese titles.
    let cut_ok = q.len() >= 3;
    for syl in run.split(' ').map(str::as_bytes) {
        match q.split_at_checked(syl.len()) {
            Some((head, rest)) if same_letters(syl, head) => {
                if rest.is_empty() {
                    return true;
                }
                q = rest;
            }
            _ => return cut_ok && syl.get(..q.len()).is_some_and(|s| same_letters(s, q)),
        }
    }
    false
}

/// `q` is the first letters of as many syllables from the start of `run`.
fn initials_from(run: &str, q: &[u8]) -> bool {
    let mut n = 0;
    for (syl, &c) in run.split(' ').zip(q) {
        if !syl.as_bytes().first().is_some_and(|&f| same_letter(f, c)) {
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
