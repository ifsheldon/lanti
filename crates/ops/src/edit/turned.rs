//! Marks whose text doesn't read upright as the page is shown: the page was turned, or the text
//! runs up or down its margin. An underline drawn along the bottom of such a line's box was a
//! short thick bar across it, and a text box's words were set again in the narrow width a
//! sideways box has. So a markup says which way its text runs ([`Markup::turns`]), and is drawn
//! as on a page that shows it upright, then turned back.

use super::annots::{Markup, Shape};
use crate::pdf::{Dict, Obj};
use kurbo::{Affine, Point, Rect};
use reader_core::TextPage;
use std::borrow::Cow;

/// The quarter turns clockwise nearest direction `d` (page space, y down) from upright text's,
/// left to right.
pub fn quarter(d: Point) -> u8 {
    if d.x.abs() >= d.y.abs() { if d.x < 0.0 { 2 } else { 0 } } else if d.y > 0.0 { 1 } else { 3 }
}

/// What turns page space `turn` quarters clockwise, about the page's top-left.
fn clockwise(turn: u8) -> Affine {
    let (cos, sin) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][usize::from(turn % 4)];
    Affine::new([cos, sin, -sin, cos, 0.0, 0.0])
}

/// Direction `d` as `t` turns it.
fn along(t: Affine, d: Point) -> Point {
    let [a, b, c, e, ..] = t.as_coeffs();
    Point::new(a * d.x + c * d.y, b * d.x + e * d.y)
}

fn mapped(r: [f64; 4], t: Affine) -> [f64; 4] {
    let r = t.transform_rect_bbox(Rect::new(r[0], r[1], r[2], r[3]));
    [r.x0, r.y0, r.x1, r.y1]
}

/// Page-space rectangle `r`, whose text runs `turn`, where its text is upright.
pub fn upright_rect(r: [f64; 4], turn: u8) -> [f64; 4] {
    mapped(r, clockwise(4 - turn % 4))
}

/// An [`upright_rect`] back on the page. Its top-left is the corner the text starts at, so one
/// that grows right and down there grows along its text and its lines here.
pub fn page_rect(r: [f64; 4], turn: u8) -> [f64; 4] {
    mapped(r, clockwise(turn))
}

/// Page point `p` where text that runs `turn` is upright.
pub fn upright_point(p: [f64; 2], turn: u8) -> [f64; 2] {
    turned_point(p, 4 - turn % 4)
}

/// An [`upright_point`] back on the page.
pub fn turned_point(p: [f64; 2], turn: u8) -> [f64; 2] {
    let p = clockwise(turn) * Point::new(p[0], p[1]);
    [p.x, p.y]
}

/// What takes where its text is upright to the page, for text that runs `turn`.
pub fn to_page(turn: u8) -> Affine {
    clockwise(turn)
}

/// The rectangle a text box's words are set in, upright: its `rect`, by its markup's `turns`.
pub fn set_rect(rect: [f64; 4], turns: &[u8]) -> [f64; 4] {
    upright_rect(rect, turns.first().copied().unwrap_or(0))
}

/// The turns of a mark's lines as a markup keeps them: none when all are upright.
pub fn kept(turns: Vec<u8>) -> Vec<u8> {
    if turns.iter().all(|t| *t == 0) { Vec::new() } else { turns }
}

/// Which way the text under each of `rects` (page space) runs: as most of its characters do.
pub fn under(tp: &TextPage, rects: &[[f64; 4]]) -> Vec<u8> {
    let most = |r: &[f64; 4]| {
        let mut votes = [0usize; 4];
        for c in tp.chars.iter().filter(|c| !c.synthetic) {
            let (b, d) = (c.quad.bbox(), c.quad.direction());
            let (x, y) = (f64::from(b.x0 + b.x1) / 2.0, f64::from(b.y0 + b.y1) / 2.0);
            if x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3] {
                votes[usize::from(quarter(Point::new(d.x.into(), d.y.into())))] += 1;
            }
        }
        // The first of equals: upright with no text under it.
        (1..4).fold(0, |best, t| if votes[usize::from(t)] > votes[usize::from(best)] { t } else { best })
    };
    kept(rects.iter().map(most).collect())
}

/// A text mark's lines, or a text box's rectangle.
fn rects(s: &Shape) -> Option<Cow<'_, [[f64; 4]]>> {
    match s {
        Shape::Highlight(v) | Shape::Underline(v) | Shape::StrikeOut(v) | Shape::Squiggly(v) => Some(v.into()),
        Shape::FreeText { rect, .. } => Some(vec![*rect].into()),
        _ => None,
    }
}

/// `m` as drawn where its text is upright, a part for each way its lines run, with what takes
/// each part back to the page.
pub(super) fn upright(m: &Markup) -> Vec<(Cow<'_, Markup>, Affine)> {
    let Some(rects) = rects(&m.shape).filter(|_| !m.turns.is_empty()) else { return vec![(Cow::Borrowed(m), Affine::IDENTITY)] };
    let part = |turn: u8| {
        let lines: Vec<[f64; 4]> = rects.iter().enumerate().filter(|(i, _)| m.turn(*i) == turn).map(|(_, r)| upright_rect(*r, turn)).collect();
        let first = *lines.first()?;
        let mut part = m.clone();
        match &mut part.shape {
            Shape::Highlight(v) | Shape::Underline(v) | Shape::StrikeOut(v) | Shape::Squiggly(v) => *v = lines,
            Shape::FreeText { rect, .. } => *rect = first,
            _ => {}
        }
        Some((Cow::Owned(part), to_page(turn)))
    };
    (0..4).filter_map(part).collect()
}

/// The page-space corners of line `i` of text mark `m`, its rectangle `r`, in the order writers
/// use for QuadPoints: top-left, top-right, bottom-left, bottom-right, as its text reads.
pub(super) fn corners(m: &Markup, i: usize, r: &[f64; 4]) -> [[f64; 2]; 4] {
    let turn = m.turn(i);
    let u = upright_rect(*r, turn);
    [[u[0], u[1]], [u[2], u[1]], [u[0], u[3]], [u[2], u[3]]].map(|p| turned_point(p, turn))
}

/// Which way the text under each of an annotation's `/QuadPoints` runs on a page `to_page` shows:
/// along the quad's first side. One that starts at a line's top right and goes left is a
/// right-to-left line's (some writers start where the reading does), not text upside down.
pub(super) fn of_quads(quads: &[f64], to_page: Affine) -> Vec<u8> {
    let turn = |q: &[f64; 8]| {
        let [a, b, c] = [Point::new(q[0], q[1]), Point::new(q[2], q[3]), Point::new(q[4], q[5])].map(|p| to_page * p);
        let turn = quarter((b - a).to_point());
        if turn == 2 && c.y > a.y { 0 } else { turn }
    };
    kept(quads.as_chunks::<8>().0.iter().map(turn).collect())
}

/// A text box's `/Rotate`: how far its text is turned on the page, in degrees counterclockwise in
/// user space, as a form field's `/MK /R` says it. Other programs write and read it too. Always
/// written: a box without one was made before this was, upright on the page as it was shown.
pub(super) const ROTATE: &[u8] = b"Rotate";

/// [`ROTATE`] of a box whose text runs `turn`, on a page `to_page` shows.
pub(super) fn rotate(turn: u8, to_page: Affine) -> i64 {
    let d = along(to_page.inverse() * clockwise(turn), Point::new(1.0, 0.0));
    // User space's y goes up: a quarter further is one counterclockwise.
    i64::from(quarter(d)) * 90
}

/// Which way text turned `degrees` counterclockwise in user space runs on a page `to_page`
/// shows: a text box's by its [`ROTATE`], a page's upright text by the `/Rotate` it is shown with.
pub fn of_rotate(degrees: f64, to_page: Affine) -> u8 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    quarter(along(to_page, Point::new(cos, sin)))
}

/// Annotation `a`, put on a page shown `degrees` further clockwise with its text upright as
/// before.
pub(super) fn carried(a: &mut Dict, degrees: i32) {
    if a.name(b"Subtype") == Some(b"FreeText")
        && let Some(was) = a.get(ROTATE).and_then(Obj::as_f64)
    {
        a.set(ROTATE, Obj::Int((was as i64 + i64::from(degrees)).rem_euclid(360)));
    }
}
