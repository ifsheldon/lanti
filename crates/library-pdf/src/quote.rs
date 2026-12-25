//! Where a quoted passage sits in a PDF: the page, one quad per line in PDF user space, the text
//! as the PDF has it, and a little context either side (spec 5: what an annotation records so a
//! diff reads, search finds it, and it can be found again in another version of the file).
//!
//! The matching is the document search's own (`reader_core::search`, as `search` and the app's
//! find bar use): whitespace runs match any whitespace including line breaks, a word hyphenated
//! across lines matches unhyphenated, curly quotes and dashes fold to ASCII. Case and accents
//! must match: a quote names one passage, and "Attention" at a sentence start isn't
//! "attention" in a heading.

use crate::space::PageSpace;
use reader_core::text::is_cjk;
use reader_core::{CancelToken, Document, FindEvent, FindRequest, Query, SearchOptions, TextPage};
use lanti_library::annotate::CONTEXT_CHARS;
use lanti_library::look::Passage;

/// One place a quote matched.
#[derive(Clone, Debug, PartialEq)]
pub struct QuoteMatch {
    /// 0-based.
    pub page: usize,
    /// PDF user space (points, origin bottom-left), one per line, each
    /// `[x0, y0, x1, y0, x0, y1, x1, y1]`.
    pub quads: Vec<[f64; 8]>,
    /// As the page's text has it (lines joined by a space, a hyphenated word whole).
    pub passage: Passage,
}

fn query(quote: &str) -> Result<Query, String> {
    Query::new(quote, SearchOptions { case_sensitive: true, ..Default::default() }).map_err(|e| e.message)
}

/// Whether `quote` has anything the search can look for. Text of invisible characters alone (a
/// soft hyphen at a line's end, a zero-width space) has not, though it isn't blank to
/// `str::trim`: [`find`] refuses it as an empty query.
pub fn searchable(quote: &str) -> bool {
    query(quote).is_ok()
}

/// Every place `quote` matches, in page order: on `pages` (0-based) only, or the whole document.
pub fn find(doc: &Document, quote: &str, pages: Option<Vec<usize>>) -> Result<Vec<QuoteMatch>, String> {
    let mut req = FindRequest::new(query(quote)?);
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
    .map_err(|e| e.message)?;
    found.sort_by_key(|pm| pm.page);
    let mut out = Vec::new();
    for pm in found {
        let tp = doc.text_page(pm.page).map_err(|e| e.message)?;
        let space = PageSpace::of(doc, pm.page);
        for h in doc.resolve_matches(pm.page, &pm.matches).map_err(|e| e.message)? {
            out.push(QuoteMatch { page: pm.page, quads: h.rects.iter().map(|r| space.quad([r.x0, r.y0, r.x1, r.y1].map(f64::from))).collect(), passage: passage(&tp, h.start..h.end) });
        }
    }
    Ok(out)
}

/// The characters `range` of a page's text and those around them, line breaks as spaces, whether a
/// command found the passage or a person selected it.
pub fn passage(tp: &TextPage, range: std::ops::Range<usize>) -> Passage {
    let (start, end) = (range.start, range.end.min(tp.chars.len()));
    let text = |r| as_searched(&tp.text_range(r));
    Passage { quote: text(start..end), before: text(start.saturating_sub(CONTEXT_CHARS)..start), after: text(end..(end + CONTEXT_CHARS).min(tp.chars.len())) }
}

/// Characters the document search passes over (`reader_core::search`'s `expand`): the soft
/// hyphen, zero-width spaces and joiners, direction marks, the word joiner, the BOM.
fn invisible(c: char) -> bool {
    matches!(c, '\u{00AD}' | '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FEFF}')
}

/// Page text (lines joined by `\n`) as a mark stores it, written the way the document search
/// reads the page, so that relocation's search for a stored quote finds the passage it came
/// from: a line ending in a soft hyphen runs on into the next (`inter\u{AD}` / `national` is
/// `international`; kept as `inter national` it was searched as two words and never found),
/// two lines of CJK join without a space, any other line break is a space, and the invisible
/// characters are left out (the search drops them; in the file they only make the quote read
/// the same and compare different).
fn as_searched(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut lines = s.split('\n').peekable();
    while let Some(line) = lines.next() {
        out.extend(line.chars().filter(|&c| !invisible(c)));
        let Some(next) = lines.peek() else { break };
        let soft = line.trim_end().ends_with('\u{00AD}');
        if soft {
            out.truncate(out.trim_end().len());
        }
        let first = next.chars().find(|c| !c.is_whitespace() && !invisible(*c));
        let cjk = out.chars().next_back().is_some_and(is_cjk) && first.is_some_and(is_cjk);
        if !soft && !cjk && !out.is_empty() {
            out.push(' ');
        }
    }
    out
}
