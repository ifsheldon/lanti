//! arXiv's stamp on a local PDF (spec 7.2): which version of an arXiv paper a file is. arXiv sets
//! one line of 20 pt text up the left margin of page 1 of every PDF it serves,
//! `arXiv:1706.03762v7 [cs.CL] 2 Aug 2023`; the engine reads it as one line of its own, standing
//! upright about 15–37 pt from the page's left edge.
//!
//! Strict, because a wrong version is worse than none: the line must be the whole stamp in its
//! exact shape ([`parse_arxiv_stamp`]), set vertically, and stand in the left fifth of page 1. An
//! arXiv id in the title page, the body or the references is none of these, and a publisher's
//! version of the same paper carries no stamp.

use reader_core::Document;
use reader_core::text::TextPage;
use lanti_library::ids::{ArxivStamp, parse_arxiv_stamp};
use std::path::Path;

/// The stamp on page 1 of the PDF at `path`, if it has one (a file that doesn't open has none).
pub fn read(path: &Path) -> Option<ArxivStamp> {
    let doc = Document::open(path).ok()?;
    if doc.page_count() == 0 {
        return None;
    }
    find(&*doc.text_page(0).ok()?)
}

/// The stamp among a page's lines.
pub(crate) fn find(tp: &TextPage) -> Option<ArxivStamp> {
    tp.lines.iter().find_map(|line| {
        let b = line.bbox;
        // Upright and in the left margin: a line many times taller than wide, ending in the
        // page's left fifth (arXiv's ends at 6% of a letter page's width).
        if b.x1 > tp.size.w * 0.2 || (b.y1 - b.y0) < 4.0 * (b.x1 - b.x0) {
            return None;
        }
        let chars = &tp.chars[line.chars.clone()];
        // Its characters run up or down the page, not across: rotated text, not a narrow column.
        let first = chars.iter().find(|c| !c.synthetic && !c.c.is_whitespace())?;
        let [p0, p1, ..] = first.quad.points;
        if (p1.y - p0.y).abs() < 2.0 * (p1.x - p0.x).abs() {
            return None;
        }
        parse_arxiv_stamp(&chars.iter().map(|c| c.c).collect::<String>())
    })
}
