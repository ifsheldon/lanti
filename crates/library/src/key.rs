//! Citation keys (spec 4.1): the first author's family name, the year, and the title's first
//! content word, lowercase ASCII letters and digits: `vaswani2017attention`. Chinese names and
//! titles go through pinyin (a title's first two characters, without word segmentation;
//! surnames by their surname reading: 曾 zeng, 单 shan, 解 xie); diacritics fold (Müller →
//! muller). No year: left out. No author (nor editor): the title's first two content words, then
//! the year. Nothing usable: the file name. A key taken in the project gets `a`, `b`, … .

use crate::bibtex::Entry;
use crate::names::is_han;
use pinyin::{ToPinyin, ToPinyinMulti};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Words skipped when looking for a title's first content word (a fixed list: changing it
/// changes the keys new items get).
const STOP_WORDS: &[&str] = &["a", "an", "the", "and", "or", "nor", "but", "of", "on", "in", "into", "onto", "to", "for", "with", "without", "within", "at", "by", "from", "via", "towards", "toward", "upon", "over", "under", "about", "as", "is", "are"];

/// Surname readings where the common reading of the character differs, a space between the
/// syllables of a compound surname (search matches by syllable; a key leaves the space out).
const SURNAME_READINGS: &[(&str, &str)] = &[
    ("万俟", "mo qi"),
    ("尉迟", "yu chi"),
    ("单于", "chan yu"),
    ("长孙", "zhang sun"),
    ("曾", "zeng"),
    ("单", "shan"),
    ("解", "xie"),
    ("仇", "qiu"),
    ("朴", "piao"),
    ("区", "ou"),
    ("查", "zha"),
    ("盖", "ge"),
    ("缪", "miao"),
    ("翟", "zhai"),
    ("乐", "yue"),
    ("召", "shao"),
    ("覃", "qin"),
    ("秘", "bi"),
    ("种", "chong"),
    ("员", "yun"),
    ("华", "hua"),
    ("任", "ren"),
    ("沈", "shen"),
    ("柏", "bai"),
    ("薄", "bo"),
    ("卜", "bu"),
    ("长", "chang"),
    ("重", "chong"),
    ("都", "du"),
    ("句", "gou"),
    ("过", "guo"),
    ("黑", "he"),
    ("角", "jue"),
    ("隗", "wei"),
    ("繁", "po"),
    ("宓", "fu"),
    ("牟", "mou"),
    ("粘", "nian"),
    ("乜", "nie"),
    ("祭", "zhai"),
    ("折", "she"),
    ("叶", "ye"),
    ("藏", "zang"),
    ("阚", "kan"),
];

/// The longest key (spec 4.1).
pub const MAX_LEN: usize = 128;

/// A key people and BibTeX can both use as a folder name: ASCII letters, digits, `_`, `-` and
/// `.`, starting with a letter or digit, not ending with `.` (Windows drops it), at most 128.
pub fn is_valid(key: &str) -> bool {
    let b = key.as_bytes();
    !b.is_empty() && b.len() <= MAX_LEN && b[0].is_ascii_alphanumeric() && !key.ends_with('.') && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
}

/// Names Windows reserves for devices (`con`, `aux`, `nul`, `prn`, `com1`–`com9`,
/// `lpt1`–`lpt9`), without case and whatever follows a dot (`aux.2020` too): no folder can have
/// one there. Valid keys still (a folder made on Linux or macOS stays readable), but never made.
pub fn is_reserved(key: &str) -> bool {
    let stem = key.split('.').next().unwrap_or(key).to_ascii_lowercase();
    match stem.as_str() {
        "con" | "aux" | "nul" | "prn" => true,
        s => (s.starts_with("com") || s.starts_with("lpt")) && s.len() == 4 && matches!(s.as_bytes()[3], b'1'..=b'9'),
    }
}

/// `s` cut to at most `max` bytes, at a character boundary.
fn cut(s: &str, max: usize) -> &str {
    s.get(..s.floor_char_boundary(max)).unwrap_or_default()
}

/// Keys are compared without case: macOS and Windows folders are, so `Smith2020` and
/// `smith2020` can't both exist there.
pub fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Letters that don't decompose into a base letter and a mark, as ASCII: one table for keys and
/// search, so that what a key spells is what search finds (`Þórsson` → `thorsson…`).
fn fold_special(c: char) -> Option<&'static str> {
    Some(match c {
        'ß' => "ss",
        'æ' | 'Æ' => "ae",
        'œ' | 'Œ' => "oe",
        'ø' | 'Ø' => "o",
        'ł' | 'Ł' => "l",
        'đ' | 'Đ' | 'ð' | 'Ð' => "d",
        'þ' | 'Þ' => "th",
        'ı' => "i",
        'ŋ' | 'Ŋ' => "ng",
        _ => return None,
    })
}

fn fold_char(c: char, out: &mut String) {
    match fold_special(c) {
        Some(s) => out.push_str(s),
        None => {
            for d in c.to_lowercase() {
                if d.is_ascii_alphanumeric() {
                    out.push(d);
                }
            }
        }
    }
}

/// Lowercase ASCII letters and digits: diacritics folded, Chinese characters as pinyin, other
/// scripts dropped.
fn fold_ascii(s: &str) -> String {
    let mut out = String::new();
    for c in s.nfd() {
        if is_combining_mark(c) {
            continue;
        }
        if is_han(c) {
            out.push_str(&han_pinyin(c));
        } else {
            fold_char(c, &mut out);
        }
    }
    out
}

/// The sign on the keyboard for one that is set otherwise in print: publishers' titles and names have ’
/// and ‐ where a person types ' and -. The same ones that finding text in a PDF takes for each other
/// (`reader-core`'s search).
fn as_typed(c: char) -> char {
    match c {
        '\u{2018}'..='\u{201B}' | '\u{2032}' | '\u{02BC}' => '\'',
        '\u{201C}'..='\u{201F}' | '\u{2033}' => '"',
        '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
        _ => c,
    }
}

/// Lowercase, without diacritics, quotes and dashes as they are typed, other scripts kept: what search
/// compares.
pub(crate) fn fold_search(s: &str) -> String {
    // ASCII has no mark to drop and no letter of the table below: lowercasing is all of it.
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    let mut out = String::with_capacity(s.len());
    for c in s.nfd() {
        if is_combining_mark(c) {
            continue;
        }
        match fold_special(c) {
            Some(s) => out.push_str(s),
            None => out.extend(as_typed(c).to_lowercase()),
        }
    }
    out
}

fn han_pinyin(c: char) -> String {
    let mut out = String::new();
    push_han(c, &mut out);
    out
}

/// `c`'s pinyin, without tones and ü as u (the crate's plain readings write lü), onto `out`;
/// `false` when the table has no reading for it. One reading per character: the table's first
/// (行 is xing, never hang).
pub(crate) fn push_han(c: char, out: &mut String) -> bool {
    let Some(p) = c.to_pinyin() else { return false };
    out.extend(p.plain().chars().map(|c| if c == 'ü' { 'u' } else { c }));
    true
}

/// Every reading of `c` ([`push_han`]'s form), the table's first one first, with `/` between two:
/// `xing/hang/heng`. `false` when the table has none. The readings are read-only data in the
/// program (about 300 KB): the system reads a page of it only once a character on it is looked up,
/// so a library without Chinese never loads them.
pub(crate) fn push_han_readings(c: char, out: &mut String) -> bool {
    let Some(all) = c.to_pinyin_multi() else { return false };
    for (n, p) in all.into_iter().enumerate() {
        // Readings that differ only in tone are one here.
        if all.into_iter().take(n).any(|q| q.plain() == p.plain()) {
            continue;
        }
        if n > 0 {
            out.push('/');
        }
        out.extend(p.plain().chars().map(|c| if c == 'ü' { 'u' } else { c }));
    }
    true
}

/// A Chinese surname's syllables, by its surname reading, each given to `each`; characters with
/// no reading are passed over.
pub(crate) fn surname_syllables(family: &str, mut each: impl FnMut(&str)) {
    if let Some((_, r)) = SURNAME_READINGS.iter().find(|(s, _)| *s == family) {
        r.split(' ').for_each(each);
        return;
    }
    let mut syl = String::new();
    for c in family.chars() {
        let mut b = [0; 4];
        match SURNAME_READINGS.iter().find(|(s, _)| *s == c.encode_utf8(&mut b)) {
            Some((_, r)) => each(r),
            None => {
                syl.clear();
                if is_han(c) && push_han(c, &mut syl) {
                    each(&syl);
                }
            }
        }
    }
}

/// A Chinese surname in pinyin, by its surname reading.
fn surname_pinyin(family: &str) -> String {
    if let Some((_, r)) = SURNAME_READINGS.iter().find(|(s, _)| *s == family) {
        return r.replace(' ', "");
    }
    let mut out = String::new();
    for c in family.chars() {
        let mut b = [0; 4];
        match SURNAME_READINGS.iter().find(|(s, _)| *s == c.encode_utf8(&mut b)) {
            Some((_, r)) => out.push_str(r),
            None if is_han(c) => out.push_str(&han_pinyin(c)),
            None => fold_char(c, &mut out),
        }
    }
    out
}

/// A title's words for keys: Latin words folded (apostrophes inside a word dropped), a run of
/// Chinese characters as two-character words in pinyin. `true` marks the Chinese ones, which
/// the stop-word list doesn't apply to.
fn title_words(title: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut han: Vec<char> = Vec::new();
    let flush_han = |han: &mut Vec<char>, out: &mut Vec<(String, bool)>| {
        for pair in han.chunks(2) {
            let w: String = pair.iter().map(|&c| han_pinyin(c)).collect();
            if !w.is_empty() {
                out.push((w, true));
            }
        }
        han.clear();
    };
    let flush_word = |word: &mut String, out: &mut Vec<(String, bool)>| {
        let w = fold_ascii(word);
        if !w.is_empty() {
            out.push((w, false));
        }
        word.clear();
    };
    for c in title.chars() {
        if is_han(c) {
            flush_word(&mut word, &mut out);
            han.push(c);
        } else if c.is_alphanumeric() {
            flush_han(&mut han, &mut out);
            word.push(c);
        } else if matches!(c, '\'' | '’') && !word.is_empty() {
        } else {
            flush_han(&mut han, &mut out);
            flush_word(&mut word, &mut out);
        }
    }
    flush_han(&mut han, &mut out);
    flush_word(&mut word, &mut out);
    out
}

fn content_words(title: &str) -> Vec<String> {
    title_words(title).into_iter().filter(|(w, han)| *han || !STOP_WORDS.contains(&w.as_str())).map(|(w, _)| w).collect()
}

/// A key from a file name: its stem folded (`Attention Is All You Need.pdf` →
/// `attentionisallyouneed`), at most 64 characters, `item` when nothing is left.
fn from_file_name(name: &str) -> String {
    let stem = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = match stem.rsplit_once('.') {
        Some((s, _)) if !s.is_empty() => s,
        _ => stem,
    };
    let mut k = fold_ascii(stem);
    k.truncate(64);
    if k.is_empty() { "item".to_string() } else { k }
}

/// The key an entry's own data gives, before collisions: none when it says nothing to make one
/// of (no names and no title, or none that spell anything in ASCII).
pub(crate) fn of_entry(e: &Entry) -> Option<String> {
    let family = e.people().first().map_or_default(|p| if p.family.chars().any(is_han) { surname_pinyin(&p.family) } else { fold_ascii(&p.family) });
    let year = e.year().unwrap_or_default();
    let words = e.title().map_or_default(|t| content_words(&t));
    let key = if !family.is_empty() {
        format!("{family}{year}{}", words.first().map_or_default(String::as_str))
    } else if !words.is_empty() {
        format!("{}{year}", words.iter().take(2).cloned().collect::<String>())
    } else {
        String::new()
    };
    // A year alone names nothing.
    // A long organisation's name or title word would make a key past the limit.
    (!key.is_empty() && key != year).then(|| cut(&key, MAX_LEN).to_string())
}

/// The key an entry would get, before collisions; `file_name` (the attachment's original name)
/// is the last resort.
pub fn base(entry: Option<&Entry>, file_name: Option<&str>) -> String {
    entry.and_then(of_entry).unwrap_or_else(|| from_file_name(file_name.unwrap_or("")))
}

/// A name to go by until there is something to make a key of: `new-item-1`, `new-item-2`…, the
/// first one `taken` says is free.
pub(crate) fn temporary(taken: impl Fn(&str) -> bool) -> String {
    temporary_from(&mut 0, taken)
}

/// The same for many: `n` is the last number tried, whose name is taken.
pub(crate) fn temporary_from(n: &mut usize, taken: impl Fn(&str) -> bool) -> String {
    loop {
        *n += 1;
        let key = format!("new-item-{n}");
        if !taken(&key) {
            return key;
        }
    }
}

/// `base` itself when free, else `base` + `a`, `b`, … `z`, `aa`, `ab`, … : the first one
/// `taken` says is free. A name Windows reserves ([`is_reserved`]) counts as taken. Each
/// candidate is cut to fit [`MAX_LEN`] with its suffix, the base giving way.
pub(crate) fn with_suffix(base: &str, taken: impl Fn(&str) -> bool) -> String {
    with_suffix_from(base, &mut 0, taken)
}

/// The same for many keys of one base: `n` says how many suffixes were tried for those before,
/// which are all taken.
pub fn with_suffix_from(base: &str, n: &mut usize, taken: impl Fn(&str) -> bool) -> String {
    let taken = |k: &str| is_reserved(k) || taken(k);
    let base = cut(base, MAX_LEN);
    if !taken(base) {
        return base.to_string();
    }
    loop {
        // Bijective base 26: 0 → a, 25 → z, 26 → aa.
        let mut suffix = Vec::new();
        let mut k = *n + 1;
        while k > 0 {
            k -= 1;
            suffix.push(b"abcdefghijklmnopqrstuvwxyz"[k % 26]);
            k /= 26;
        }
        suffix.reverse();
        let candidate = format!("{}{}", cut(base, MAX_LEN - suffix.len()), String::from_utf8(suffix).unwrap_or_default());
        *n += 1;
        if !taken(&candidate) {
            return candidate;
        }
    }
}

/// The key a new item gets: [`base`], made unique with [`with_suffix`]. `taken` answers for the
/// whole project (every reference directory), without case.
pub fn generate(entry: Option<&Entry>, file_name: Option<&str>, taken: impl Fn(&str) -> bool) -> String {
    with_suffix(&base(entry, file_name), taken)
}
