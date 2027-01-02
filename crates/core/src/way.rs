//! Which way a line of text runs as its page shows it: a page may be turned, a label run up its
//! margin, a line of vertical Japanese down it. What looks for the text at a point, or places
//! something at a line's ends, does it where the line is upright, as if all lines were. In quarter
//! turns clockwise from upright: 1 runs down the page, 2 is upside down, 3 runs up.

use crate::geom::{Point, Rect};
use crate::text::{TextLine, TextPage};

/// The quarter turns clockwise nearest direction (`dx`, `dy`), y down, from upright text's, left
/// to right.
pub fn quarter(dx: f64, dy: f64) -> u8 {
    if dx.abs() >= dy.abs() { if dx < 0.0 { 2 } else { 0 } } else if dy > 0.0 { 1 } else { 3 }
}

/// Page point `p` where text that runs `way` is upright, turned about the page's top-left.
pub(crate) fn upright(p: Point, way: u8) -> Point {
    match way {
        1 => Point::new(p.y, -p.x),
        2 => Point::new(-p.x, -p.y),
        3 => Point::new(-p.y, p.x),
        _ => p,
    }
}

/// Rectangle `r`, as [`upright`] turns its corners.
pub(crate) fn upright_rect(r: Rect, way: u8) -> Rect {
    let (a, b) = (upright(Point::new(r.x0, r.y0), way), upright(Point::new(r.x1, r.y1), way));
    Rect::new(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
}

impl TextPage {
    /// Which way `line` runs: as its first character that says (a space put in has a plain box).
    pub fn way(&self, line: &TextLine) -> u8 {
        let mut sides = self.chars[line.chars.clone()].iter().filter(|c| !c.synthetic).map(|c| (c.quad.points[0], c.quad.points[1]));
        sides.find(|(a, b)| a != b).map_or(0, |(a, b)| quarter(f64::from(b.x - a.x), f64::from(b.y - a.y)))
    }

    /// Which way most of the page's text runs.
    fn most(&self) -> u8 {
        let mut chars = [0usize; 4];
        for l in &self.lines {
            chars[usize::from(self.way(l))] += l.chars.len();
        }
        (1..4).fold(0, |best, w| if chars[usize::from(w)] > chars[usize::from(best)] { w } else { best })
    }

    /// Which way the page is read for a drag at `p`: as the line it began on, at caret `from`, so
    /// one past the end of a label up the margin stays on the label; as most of its text for a
    /// press, so one between two lines beside that label stays on those. A line's end is the next
    /// one's start too: of the two, the nearer `p`.
    pub(crate) fn way_from(&self, from: Option<usize>, p: Point) -> u8 {
        let Some(from) = from else { return self.most() };
        let far = |r: &Rect| (r.x0 - p.x).max(p.x - r.x1).max(0.0) + (r.y0 - p.y).max(p.y - r.y1).max(0.0);
        let lines = [from.saturating_sub(1), from].into_iter().filter_map(|i| self.lines.get(self.line_of(i)?));
        lines.min_by(|a, b| far(&a.bbox).total_cmp(&far(&b.bbox))).map_or(0, |l| self.way(l))
    }
}
