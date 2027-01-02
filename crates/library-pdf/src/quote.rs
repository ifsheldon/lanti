//! Where a quoted passage sits in a PDF: the page, one quad per line in PDF user space, the text
//! as the PDF has it, and a little context either side (spec 5: what an annotation records so a
//! diff reads, search finds it, and it can be found again in another version of the file).
//!
//! The matching is the document search's own (`reader_core::search`, as `search` and the app's
//! find bar use): whitespace runs match any whitespace including line breaks, a word hyphenated
//! across lines matches unhyphenated, curly quotes and dashes fold to ASCII. Case and accents
//! must match: a quote names one passage, and "Attention" at a sentence start isn't
//! "attention" in a heading.

use crate::of_engine;
use crate::space::PageSpace;
use reader_core::{CancelToken, Document, FindEvent, FindRequest, Query, SearchOptions, TextPage};
use lanti_library::annotate::CONTEXT_CHARS;
use lanti_library::look::Passage;
use lanti_library::{Error, ErrorKind, Result};
use reader_ops::edit::turned;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// One place a quote matched.
#[derive(Clone, Debug, PartialEq)]
pub struct QuoteMatch {
    /// 0-based.
    pub page: usize,
    /// PDF user space (points, origin bottom-left), one per line, each
    /// `[x0, y0, x1, y0, x0, y1, x1, y1]`.
    pub quads: Vec<[f64; 8]>,
    /// Which way each runs ([`look::turns`](lanti_library::look::turns)).
    pub turns: Vec<u8>,
    /// As the page's text has it (lines joined by a space, a hyphenated word whole).
    pub passage: Passage,
}

const EXACT: SearchOptions = SearchOptions { case_sensitive: true, whole_word: false, ignore_diacritics: false, regex: false };

fn query(quote: &str) -> Result<Query> {
    Query::new(quote, EXACT).map_err(|e| Error::new(ErrorKind::InvalidArgument, e.message))
}

/// Whether two readings of a passage are the same but for spaces, signs and capitals.
pub fn same_letters(a: &str, b: &str) -> bool {
    let letters = |s: &str| s.nfkc().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    letters(a) == letters(b)
}

/// Whether `quote` has anything the search can look for. Text of invisible characters alone (a
/// soft hyphen at a line's end, a zero-width space) has not, though it isn't blank to
/// `str::trim`: [`find`] refuses it as an empty query.
pub(crate) fn searchable(quote: &str) -> bool {
    query(quote).is_ok()
}

/// Every place `quote` matches, in page order: on `pages` (0-based) only, or the whole document.
/// `InvalidArgument` for a quote with nothing in it to look for; else a page that can't be read,
/// under the engine's own code.
pub fn find(doc: &Document, quote: &str, pages: Option<Vec<usize>>) -> Result<Vec<QuoteMatch>> {
    run(doc, query(quote)?, pages)
}

/// Every place a quote stored from another version of the document may be: the lines break elsewhere
/// there, so spaces and hyphens don't count. `None`: it has nothing the search can look for.
pub(crate) fn find_again(doc: &Document, quote: &str) -> Result<Option<Vec<QuoteMatch>>> {
    let look = |q: &str, opts| Query::across_layouts(q, opts).ok().map(|q| run(doc, q, None)).transpose();
    let found = look(quote, EXACT)?;
    if found.as_ref().is_some_and(Vec::is_empty) && quote.contains(accent) {
        // Up to 0.1.3 a page's text had TeX's accents apart from their letters, and so have the quotes
        // stored then: before the letter ("K¨ahler") or after it ("Go´mez"), which can't be told from the
        // quote. So the letters are looked for, whatever is on them.
        let bare: String = quote.nfd().filter(|c| !accent(*c) && !is_combining_mark(*c)).map(dotted).collect();
        return Ok(look(&bare, SearchOptions { ignore_diacritics: true, ..EXACT })?.or(found));
    }
    Ok(found)
}

/// An accent as a character of its own.
pub(crate) fn accent(c: char) -> bool {
    matches!(c, '`' | '´' | 'ˆ' | '˜' | '¯' | '˘' | '˙' | '¨' | '˚' | '˝' | 'ˇ' | '¸' | '˛')
}

/// The letter TeX puts an accent on in place of `i` and `j`, as those.
pub(crate) fn dotted(c: char) -> char {
    match c {
        'ı' => 'i',
        'ȷ' => 'j',
        c => c,
    }
}

fn run(doc: &Document, query: Query, pages: Option<Vec<usize>>) -> Result<Vec<QuoteMatch>> {
    let mut req = FindRequest::new(query);
    req.pages = pages;
    req.max_matches = usize::MAX;
    // A one-shot command: building the index in the background would only cost.
    req.build_index = false;
    let mut found = Vec::new();
    doc.find(&req, &CancelToken::new(), |ev| {
        if let FindEvent::Page(pm) = ev
            && !pm.matches.is_empty()
        {
            found.push(pm);
        }
        true
    })
    .map_err(of_engine)?;
    found.sort_by_key(|pm| pm.page);
    let mut out = Vec::new();
    for pm in found {
        let tp = doc.text_page(pm.page).map_err(of_engine)?;
        let space = PageSpace::of(doc, pm.page);
        for h in doc.resolve_matches(pm.page, &pm.matches).map_err(of_engine)? {
            let rects: Vec<[f64; 4]> = h.rects.iter().map(|r| [r.x0, r.y0, r.x1, r.y1].map(f64::from)).collect();
            out.push(QuoteMatch { page: pm.page, quads: rects.iter().map(|r| space.quad(*r)).collect(), turns: turned::under(&tp, &rects), passage: passage(&tp, h.start..h.end) });
        }
    }
    Ok(out)
}

/// The characters `range` of a page's text and those around them, whether a command found the passage
/// or a person selected it. Written by the search itself, as it reads the page, so that relocation's
/// search for a stored quote finds the passage it came from: written here by rules of its own, a word
/// split by a hyphen was kept as `atten- tion`, and never found again.
pub fn passage(tp: &TextPage, range: std::ops::Range<usize>) -> Passage {
    let (start, end) = (range.start, range.end.min(tp.chars.len()));
    let text = |r| tp.as_searched(r);
    // Where a line starts, the space that joins it to the last is before the passage.
    Passage { quote: text(start..end).trim_start().to_string(), before: text(start.saturating_sub(CONTEXT_CHARS)..start), after: text(end..(end + CONTEXT_CHARS).min(tp.chars.len())) }
}
