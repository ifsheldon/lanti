//! Finding a style by what a person types.

use crate::pack::{Entry, Kind};
use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::is_combining_mark;

/// Which styles are looked through.
#[derive(Clone, Copy, Debug, Default)]
pub struct Filter<'a> {
    pub kind: Option<Kind>,
    /// One of CSL's names of subjects.
    pub field: Option<&'a str>,
}

/// The styles asked for most, those first that a search has more than one of. Of GB/T 7714 the ones
/// that write each entry in its own language come before the CSL project's, which can't.
pub const COMMON: &[&str] = &[
    "GB-T-7714—2025（顺序编码，双语）",
    "GB-T-7714—2025（著者-出版年，双语）",
    "GB-T-7714—2025（注释，双语）",
    "GB-T-7714—2015（顺序编码，双语）",
    "GB-T-7714—2015（著者-出版年，双语）",
    "GB-T-7714—2015（注释，双语）",
    "apa",
    "ieee",
    "modern-language-association",
    "chicago-author-date",
    "chicago-notes-bibliography",
    "chicago-shortened-notes-bibliography",
    "nature",
    "science",
    "cell",
    "american-medical-association",
    "nlm-citation-sequence",
    "vancouver",
    "american-chemical-society",
    "harvard-cite-them-right",
    "elsevier-harvard",
    "american-sociological-association",
    "american-political-science-association",
    "association-for-computing-machinery",
    "springer-basic-author-date",
    "royal-society-of-chemistry",
    "american-institute-of-physics",
];

/// Small letters without accents, with a space for each mark.
pub(crate) fn fold(s: &str) -> String {
    let bare: String = s.nfkd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    bare.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How well a style answers: the smaller the better; `None`: not at all.
fn rank(e: &Entry, words: &[&str], whole: &str) -> Option<usize> {
    let short = e.short.as_deref().map(fold).unwrap_or_default();
    let title = fold(&e.title);
    let id = fold(&e.id);
    let starts = |s: &str, w: &str| s.split(' ').any(|p| p.starts_with(w));
    let has = |w: &str| short.contains(w) || title.contains(w) || id.contains(w);
    if !words.iter().all(|w| has(w)) {
        return None;
    }
    Some(if short == whole || id == whole || title == whole {
        0
    } else if title.starts_with(whole) || short.starts_with(whole) {
        1
    } else if words.iter().all(|w| starts(&title, w) || starts(&short, w) || starts(&id, w)) {
        2
    } else {
        3
    })
}

/// The styles of `all` that `query` fits, the likeliest first; all of them for nothing typed: the
/// common ones, then by title.
pub fn search<'a>(all: &'a [Entry], query: &str, filter: Filter) -> Vec<&'a Entry> {
    let whole = fold(query);
    let words: Vec<&str> = whole.split(' ').filter(|w| !w.is_empty()).collect();
    let fits = |e: &&Entry| filter.kind.is_none_or(|k| e.kind == Some(k)) && filter.field.is_none_or(|f| e.fields.iter().any(|x| x == f));
    let common = |e: &Entry| COMMON.iter().position(|c| *c == e.id).unwrap_or(COMMON.len());
    let mut found: Vec<(usize, usize, bool, bool, usize, String, &Entry)> = all
        .iter()
        .filter(fits)
        .filter_map(|e| {
            let rank = if words.is_empty() { 0 } else { rank(e, &words, &whole)? };
            let common = common(e);
            // One of the common ones that fits by a word isn't below another whose title begins so.
            let rank = if common < COMMON.len() { rank.min(1) } else { rank };
            let len = if words.is_empty() { 0 } else { e.title.chars().count() };
            // The CSL project's GB/T 7714 after the Chinese ones.
            let after = e.id.starts_with("china-national-standard");
            Some((rank, common, e.parent.is_some(), after, len, fold(&e.title), e))
        })
        .collect();
    found.sort_by(|a, b| (!a.6.own, a.0, a.1, a.2, a.3, a.4, &a.5).cmp(&(!b.6.own, b.0, b.1, b.2, b.3, b.4, &b.5)));
    found.into_iter().map(|f| f.6).collect()
}
