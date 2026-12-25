//! What the end of a line says about its words, for search. A page has no more than the line's last
//! character and the next line's first: whether the words have a space there, or a hyphen of their
//! own, is for the writing to say, and some leave it open (Korean breaks a line inside a word as
//! well as between two). `search.rs` writes the likeliest, and finds a query by the others too.

use crate::search::walk_page;
use crate::text::{TextPage, is_cjk};
use std::ops::Range;

/// What `walk_page` gives where it left out a hyphen. Never part of a page's search text itself: a soft
/// hyphen is dropped from it.
pub(crate) const SPLIT: char = '\u{00AD}';

/// Whether two lines join with a space: `last` ends one and `first` starts the next; `before` is what
/// stands right before `last` (a space, if there is one). The characters are the page's own, not
/// their search form, where a full-width comma is an ASCII one.
pub(crate) fn spaced(before: char, last: char, first: char) -> bool {
    // "GPT-" "4", "1990–" "2000"
    let dash = matches!(last, '-' | '\u{2010}'..='\u{2015}') && before.is_alphanumeric() && first.is_alphanumeric();
    // Chinese and Japanese, and their quotes, dashes and ellipses, which Latin has too.
    let beside = |a: char, b: char| is_cjk(a) && (is_cjk(b) || !b.is_alphanumeric());
    !(dash || beside(last, first) || beside(first, last))
}

/// A character of a writing whose lines break without regard to spaces: Chinese, Japanese, Korean,
/// Thai, Lao, Tibetan, Burmese, Khmer. A space beside one doesn't count in a search.
pub(crate) fn unspaced(c: char) -> bool {
    !c.is_ascii() && (is_cjk(c) || matches!(c as u32, 0xAC00..=0xD7A3 | 0x0E00..=0x0FFF | 0x1000..=0x109F | 0x1780..=0x17FF))
}

/// Drop the spaces of a needle that don't count.
pub(crate) fn close_gaps(needle: &mut Vec<char>) {
    let beside = |i: usize| needle.get(i).copied().is_some_and(unspaced);
    let keep: Vec<bool> = (0..needle.len()).map(|i| needle[i] != ' ' || !(i > 0 && beside(i - 1) || beside(i + 1))).collect();
    let mut keep = keep.into_iter();
    needle.retain(|_| keep.next().unwrap_or(true));
}

impl TextPage {
    /// The page's own characters in `range`, written the way the search reads them: a word split over
    /// two lines whole, lines joined as the search joins them, whitespace as single spaces, invisible
    /// characters left out. A search for it finds it.
    pub fn as_searched(&self, range: Range<usize>) -> String {
        let mut out = String::new();
        let mut done = None;
        walk_page(self, |c, i| {
            if !range.contains(&i) || c == SPLIT {
                return;
            }
            if c == ' ' {
                out.push(' ');
            } else if done.replace(i) != Some(i) {
                out.push(self.chars[i].c);
            }
        });
        out
    }
}
