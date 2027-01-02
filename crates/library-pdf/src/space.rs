//! Where things are on a page: as the file keeps them, and as the page is shown.

use lanti_library::look::around;
use reader_core::Document;
use reader_ops::edit::{EditDoc, PageGeom, turned};
use reader_ops::pdf::Ref;

/// One page's two spaces: page space (the displayed page, origin top-left, y down, as the
/// viewer and the editor work) and PDF user space (points, origin bottom-left, as the annotation
/// file keeps places). The engine's render transform (`/Rotate` and the crop box's offset
/// included) and its inverse; without it (a backend that doesn't say) the page is taken as
/// unrotated with its box at the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSpace {
    to_user: [f64; 6],
    to_page: [f64; 6],
    /// How many quarter turns clockwise of how the attachment itself shows it the page is shown:
    /// a page turned in an edited document. A record's `turn` is counted from the attachment's.
    turned: u8,
}

/// The `/Rotate` the attachment shows page `page` with, whatever `doc` has made of it since; none
/// for a page that isn't the attachment's.
fn own_rotate(doc: &EditDoc, page: Ref) -> Option<f64> {
    let first = doc.source(0);
    if page.src != 0 || page.is_new() {
        return None;
    }
    let mut at = page;
    // As deep as `EditDoc::inherited` goes.
    for _ in 0..64 {
        if let Some(r) = first.get_key(at.num, at.gn, b"Rotate") {
            return doc.resolve(&r).as_f64();
        }
        let Some(up) = first.get_key(at.num, at.gn, b"Parent").and_then(|p| p.as_ref()) else { break };
        at = up;
    }
    Some(0.0)
}

fn apply(m: &[f64; 6], x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn invert(m: [f64; 6]) -> Option<[f64; 6]> {
    let [a, b, c, d, e, f] = m;
    let det = a * d - b * c;
    (det.abs() >= 1e-12).then_some([d / det, -b / det, -c / det, a / det, (c * f - d * e) / det, (b * e - a * f) / det])
}

impl PageSpace {
    pub fn of(doc: &Document, page: usize) -> PageSpace {
        let t = doc.engine_pdf().and_then(|pdf| pdf.pages().get(page).map(|p| p.initial_transform(true).as_coeffs()));
        if let Some(to_page) = t
            && let Some(to_user) = invert(to_page)
        {
            return PageSpace { to_user, to_page, turned: 0 };
        }
        let h = doc.page_size(page).map_or(0.0, |s| f64::from(s.h));
        let flip = [1.0, 0.0, 0.0, -1.0, 0.0, h];
        PageSpace { to_user: flip, to_page: flip, turned: 0 }
    }

    /// Page `i` of an edited document as it is now, its crop and rotation included, for turning a
    /// record's place into the page space the editor draws in and back.
    pub fn edited(doc: &EditDoc, i: usize) -> Option<PageSpace> {
        let page = doc.page(i).ok()?;
        // A page put in another's place keeps the marks of that one where they were.
        let (was, moved) = doc.stands_for(page);
        let shown = PageGeom::of(doc, page).to_page() * moved;
        let turned = own_rotate(doc, was).map_or(0, |r| turned::of_rotate(r, shown));
        let to_page = shown.as_coeffs();
        Some(PageSpace { to_user: invert(to_page).unwrap_or(to_page), to_page, turned })
    }

    /// Which way a record's `lines` lines run on the page as it is shown now, by its `turn`
    /// ([`look::turns`](lanti_library::look::turns)).
    pub(crate) fn turns_to_page(&self, record: &[u8], lines: usize) -> Vec<u8> {
        turned::kept((0..lines).map(|i| (record.get(i).copied().unwrap_or(0) + self.turned) % 4).collect())
    }

    /// The other way: a mark's `turns` as its record has them.
    pub(crate) fn turns_to_record(&self, shown: &[u8], lines: usize) -> Vec<u8> {
        (0..lines).map(|i| (shown.get(i).copied().unwrap_or(0) + 4 - self.turned) % 4).collect()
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
    pub(crate) fn point_to_user(&self, x: f64, y: f64) -> [f64; 2] {
        let (x, y) = apply(&self.to_user, x, y);
        [(x * 100.0).round() / 100.0, (y * 100.0).round() / 100.0]
    }

    /// User-space points (a quad's eight numbers, a `rect`'s four as two corners) as the page-space
    /// rectangle around them.
    pub fn rect(&self, pts: &[f64]) -> [f64; 4] {
        self.bounds(pts, &self.to_page)
    }

    /// A user-space point in page space.
    pub(crate) fn point_to_page(&self, x: f64, y: f64) -> [f64; 2] {
        let (x, y) = apply(&self.to_page, x, y);
        [x, y]
    }

    fn bounds(&self, pts: &[f64], m: &[f64; 6]) -> [f64; 4] {
        let points = pts.as_chunks::<2>().0.iter().map(|p| apply(m, p[0], p[1]).into());
        around(points).unwrap_or([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY])
    }
}
