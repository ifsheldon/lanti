//! Where a quoted passage sits in a PDF: the page, one quad per line in PDF user space, the text
//! as the PDF has it, and a little context either side (spec 5: what an annotation records so a
//! diff reads, search finds it, and it can be found again in another version of the file).
//!
//! The matching is the document search's own (`reader_core::search`, as `search` and the app's
//! find bar use): whitespace runs match any whitespace including line breaks, a word hyphenated
//! across lines matches unhyphenated, curly quotes and dashes fold to ASCII. Case and accents
//! must match: a quote names one passage, and "Attention" at a sentence start isn't
//! "attention" in a heading.

use reader_core::text::is_cjk;
use reader_core::{CancelToken, Document, FindEvent, FindRequest, Query, SearchOptions, TextPage};
use lanti_library::annotate::CONTEXT_CHARS;

/// One place a quote matched.
#[derive(Clone, Debug, PartialEq)]
pub struct QuoteMatch {
    /// 0-based.
    pub page: usize,
    /// PDF user space (points, origin bottom-left), one per line, each
    /// `[x0, y0, x1, y0, x0, y1, x1, y1]`.
    pub quads: Vec<[f64; 8]>,
    /// The passage as the page's text has it (lines joined by a space, a hyphenated word whole).
    pub text: String,
    /// Up to [`CONTEXT_CHARS`] characters of the page's text before and after it, on its page.
    pub before: String,
    pub after: String,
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
            let (text, before, after) = context(&tp, h.start..h.end);
            out.push(QuoteMatch { page: pm.page, quads: h.rects.iter().map(|r| space.quad([r.x0, r.y0, r.x1, r.y1].map(f64::from))).collect(), text, before, after });
        }
    }
    Ok(out)
}

/// The characters `range` of a page's text, and up to [`CONTEXT_CHARS`] of the page's text either
/// side of them, line breaks as spaces (spec 5.1): an annotation's `quote`, `before` and `after`,
/// whether a command found the passage or a person selected it.
pub fn context(tp: &TextPage, range: std::ops::Range<usize>) -> (String, String, String) {
    let (start, end) = (range.start, range.end.min(tp.chars.len()));
    (as_searched(&tp.text_range(start..end)), as_searched(&tp.text_range(start.saturating_sub(CONTEXT_CHARS)..start)), as_searched(&tp.text_range(end..(end + CONTEXT_CHARS).min(tp.chars.len()))))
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

/// One page's two spaces: page space (the displayed page, origin top-left, y down, as the
/// viewer and the editor work) and PDF user space (points, origin bottom-left, as the annotation
/// file keeps places). The engine's render transform (`/Rotate` and the crop box's offset
/// included) and its inverse; without it (a backend that doesn't say) the page is taken as
/// unrotated with its box at the origin.
#[derive(Clone, Copy, Debug)]
pub struct PageSpace {
    to_user: [f64; 6],
    to_page: [f64; 6],
}

fn apply(m: &[f64; 6], x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn invert(m: [f64; 6]) -> Option<[f64; 6]> {
    let [a, b, c, d, e, f] = m;
    let det = a * d - b * c;
    (det.abs() >= 1e-12).then(|| [d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det])
}

impl PageSpace {
    pub fn of(doc: &Document, page: usize) -> PageSpace {
        let t = doc.engine_pdf().and_then(|pdf| pdf.pages().get(page).map(|p| p.initial_transform(true).as_coeffs()));
        if let Some(to_page) = t
            && let Some(to_user) = invert(to_page)
        {
            return PageSpace { to_user, to_page };
        }
        let h = doc.page_size(page).map_or(0.0, |s| f64::from(s.h));
        let flip = [1.0, 0.0, 0.0, -1.0, 0.0, h];
        PageSpace { to_user: flip, to_page: flip }
    }

    /// From the user-to-page transform (`[a, b, c, d, e, f]`), as the editor's page geometry
    /// gives it for an edited page (`markup::space_of`).
    pub fn from_to_page(to_page: [f64; 6]) -> PageSpace {
        let to_user = invert(to_page).unwrap_or(to_page);
        PageSpace { to_user, to_page }
    }

    /// A page-space rectangle `[x0, y0, x1, y1]` as a user-space quad `[x0, y0, x1, y0, x0, y1,
    /// x1, y1]` from its bottom-left (spec 5.1's order), rounded to hundredths (what the file
    /// keeps).
    pub fn quad(&self, r: [f64; 4]) -> [f64; 8] {
        let b = self.bounds(&[r[0], r[1], r[2], r[1], r[0], r[3], r[2], r[3]], &self.to_user);
        let r2 = |v: f64| (v * 100.0).round() / 100.0;
        let [x0, y0, x1, y1] = b.map(r2);
        [x0, y0, x1, y0, x0, y1, x1, y1]
    }

    /// A page-space point in user space, rounded to hundredths.
    pub fn point_to_user(&self, x: f64, y: f64) -> [f64; 2] {
        let (x, y) = apply(&self.to_user, x, y);
        [(x * 100.0).round() / 100.0, (y * 100.0).round() / 100.0]
    }

    /// User-space points (a quad's eight numbers, a `rect`'s four as two corners) as the page-space
    /// rectangle around them.
    pub fn rect(&self, pts: &[f64]) -> [f64; 4] {
        self.bounds(pts, &self.to_page)
    }

    /// A user-space point in page space.
    pub fn point_to_page(&self, x: f64, y: f64) -> [f64; 2] {
        let (x, y) = apply(&self.to_page, x, y);
        [x, y]
    }

    fn bounds(&self, pts: &[f64], m: &[f64; 6]) -> [f64; 4] {
        let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for p in pts.as_chunks::<2>().0 {
            let (x, y) = apply(m, p[0], p[1]);
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
        b
    }
}
