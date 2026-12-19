//! Where a quoted passage sits in a PDF: the page, one quad per line in PDF user space, the text
//! as the PDF has it, and a little context either side (spec 5: what an annotation records so a
//! diff reads, search finds it, and it can be found again in another version of the file).
//!
//! The matching is the document search's own (`reader_core::search`, as `search` and the app's
//! find bar use): whitespace runs match any whitespace including line breaks, a word hyphenated
//! across lines matches unhyphenated, curly quotes and dashes fold to ASCII. Case and accents
//! must match: a quote names one passage, and "Attention" at a sentence start isn't
//! "attention" in a heading.

use reader_core::{CancelToken, Document, FindEvent, FindRequest, Query, Rect, SearchOptions, TextPage};
use reader_library::annotate::CONTEXT_CHARS;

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

/// Every place `quote` matches, in page order: on `pages` (0-based) only, or the whole document.
pub fn find(doc: &Document, quote: &str, pages: Option<Vec<usize>>) -> Result<Vec<QuoteMatch>, String> {
    let q = Query::new(quote, SearchOptions { case_sensitive: true, ..Default::default() }).map_err(|e| e.message)?;
    let mut req = FindRequest::new(q);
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
        let to_user = user_transform(doc, pm.page, &tp);
        for h in doc.resolve_matches(pm.page, &pm.matches).map_err(|e| e.message)? {
            let flat = |s: String| s.replace('\n', " ");
            out.push(QuoteMatch {
                page: pm.page,
                quads: h.rects.iter().map(|r| quad(&to_user, r)).collect(),
                text: flat(tp.text_range(h.start..h.end)),
                before: flat(tp.text_range(h.start.saturating_sub(CONTEXT_CHARS)..h.start)),
                after: flat(tp.text_range(h.end..(h.end + CONTEXT_CHARS).min(tp.chars.len()))),
            });
        }
    }
    Ok(out)
}

/// Page space (the displayed page, origin top-left, y down) to PDF user space: the inverse of
/// the transform the engine renders with (`/Rotate` and the crop box's offset included). The
/// engine always has it for a PDF; without it (a backend that doesn't say) the page is taken as
/// unrotated with its box at the origin.
fn user_transform(doc: &Document, page: usize, tp: &TextPage) -> [f64; 6] {
    let t = doc.engine_pdf().and_then(|pdf| pdf.pages().get(page).map(|p| p.initial_transform(true).as_coeffs()));
    match t {
        Some([a, b, c, d, e, f]) => {
            let det = a * d - b * c;
            if det.abs() < 1e-12 {
                return [1.0, 0.0, 0.0, -1.0, 0.0, tp.size.h as f64];
            }
            [d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det]
        }
        None => [1.0, 0.0, 0.0, -1.0, 0.0, tp.size.h as f64],
    }
}

/// A page-space rectangle as a user-space quad, rounded to hundredths (what the file keeps).
fn quad(m: &[f64; 6], r: &Rect) -> [f64; 8] {
    let p = |x: f32, y: f32| {
        let (x, y) = (x as f64, y as f64);
        (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
    };
    let pts = [p(r.x0, r.y0), p(r.x1, r.y0), p(r.x0, r.y1), p(r.x1, r.y1)];
    let r2 = |v: f64| (v * 100.0).round() / 100.0;
    let (x0, x1) = (r2(pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min)), r2(pts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max)));
    let (y0, y1) = (r2(pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min)), r2(pts.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max)));
    [x0, y0, x1, y0, x0, y1, x1, y1]
}
