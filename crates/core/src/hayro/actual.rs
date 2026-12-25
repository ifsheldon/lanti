//! `/ActualText`: what a piece of marked content says, for the glyphs whose own text can't say it.
//!
//! Where a cluster of letters and marks is drawn with more or fewer glyphs than it has characters
//! (most Hindi words, Arabic with vowel marks), a font's ToUnicode can't spell it: Typst gives each
//! glyph the text of the first cluster it was used in, whatever it is part of here, and says the
//! cluster in an `/ActualText`. Read without it, दादी came out as दादादादी: not found by search, and
//! stored so in a mark's quote.

use crate::backend::RawGlyph;
use crate::geom::{Point, Quad};
use crate::text::{is_bidi_digit, is_rtl, is_strong_ltr, normalize};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// The longest text read (bytes as the file has them): a file may name one long text from any
/// number of places.
pub(super) const MAX_BYTES: usize = 1024;

/// The glyphs of `glyphs` (one span's, in drawn order) that stand for some of `actual` together:
/// where they are in it, their text and their box. `None` leaves them as they are.
///
/// It's taken at its word where it or a glyph has a mark, or it's right to left: there clusters are,
/// and what the glyphs say may be another's. Elsewhere it has to be theirs, with every character they say. And
/// it has not many more than they are. So a formula's source, a picture's description or a text that
/// hides another doesn't replace what is drawn, and a hyphen at a line's end said to be a soft one
/// stays the hyphen the reader sees.
///
/// `thin`: whether a glyph takes no room (a mark over the one before), so its box says nothing.
pub(super) fn cluster(glyphs: &[RawGlyph], actual: &str, thin: impl Fn(usize) -> bool) -> Option<(std::ops::Range<usize>, String, Quad)> {
    // More glyphs than the longest text has letters aren't a cluster (nor read once a level, in a file
    // that nests such pieces).
    if glyphs.is_empty() || glyphs.len() > MAX_BYTES {
        return None;
    }
    // As a page's letters are: with their accents, and without the marks that only turn a line's direction.
    let actual = normalize(&actual.chars().filter(|c| !matches!(*c as u32, 0x061C | 0x200E | 0x200F | 0x202A..=0x202E | 0x2066..=0x2069)).nfc().collect::<String>());
    // What each glyph says; one with no mapping, or a private one, says nothing.
    let own: Vec<Vec<char>> = glyphs.iter().map(|g| normalize(&g.text.nfc().collect::<String>()).into_iter().filter(|&c| !private(c)).collect()).collect();
    let ink = |c: &&char| !c.is_whitespace();
    let rtl = actual.iter().any(|&c| is_rtl(c));
    let clusters = rtl || actual.iter().chain(own.iter().flatten()).any(|&c| is_combining_mark(c));
    let says = |c: char| own.iter().flatten().any(|&o| o == c);
    if !actual.iter().any(|c| !c.is_whitespace() && *c != '\u{AD}')
        || !clusters && own.iter().flatten().filter(ink).any(|c| !actual.contains(c))
        || actual.contains(&'\\') && !says('\\')
    {
        return None;
    }
    // Such a line is put in order from where its characters are: one box can't hold both directions.
    if rtl && actual.iter().any(|&c| is_strong_ltr(c) || is_bidi_digit(c)) {
        return None;
    }
    // The glyphs that say their part keep their own places: those before and after the cluster.
    let (mut a, mut z) = (0, glyphs.len());
    let (mut from, mut to) = (0, actual.len());
    if !rtl {
        while a < z && !own[a].is_empty() && actual[from..to].starts_with(&own[a]) {
            from += own[a].len();
            a += 1;
        }
        while a < z && !own[z - 1].is_empty() && actual[from..to].ends_with(&own[z - 1]) {
            to -= own[z - 1].len();
            z -= 1;
        }
        // Every glyph says its part.
        if a == z && from == to {
            return None;
        }
        // A mark goes with the letter before it: alone, its box is over what follows.
        while a > 0 && from < to && is_combining_mark(actual[from]) {
            a -= 1;
            from -= own[a].len();
        }
        // Glyphs with no text left for them (each said the whole cluster), or text with no glyph
        // left for it: with the one before them, or after.
        if a == z || from == to {
            if a > 0 {
                a -= 1;
                from -= own[a].len();
            } else {
                to += own[z].len();
                z += 1;
            }
        }
    }
    let (text, glyphs) = (&actual[from..to], &glyphs[a..z]);
    if text.is_empty() || text.len() > 4 * glyphs.len() + 4 {
        return None;
    }
    // In a line, one after another: a text over two lines has no one box.
    let wide = (0..glyphs.len()).filter(|&i| !thin(a + i)).max_by(|&i, &j| width(&glyphs[i]).total_cmp(&width(&glyphs[j]))).unwrap_or(0);
    let base = &glyphs[wide];
    let dir = base.quad.direction();
    let along = |p: Point| p.x * dir.x + p.y * dir.y;
    let across = |p: Point| p.y * dir.x - p.x * dir.y;
    let [tl, tr, br, bl] = base.quad.points;
    let mut spans = Vec::with_capacity(glyphs.len());
    for (i, g) in glyphs.iter().enumerate() {
        let d = g.quad.direction();
        if d.x * dir.x + d.y * dir.y < 0.95 || (across(g.quad.points[3]) - across(bl)).abs() > base.size {
            return None;
        }
        if !thin(a + i) {
            spans.push((along(g.quad.points[0]), along(g.quad.points[1])));
        }
    }
    spans.sort_by(|p, q| p.0.total_cmp(&q.0));
    let (lo, mut hi) = spans.first().copied().unwrap_or((along(tl), along(tr)));
    for (l, r) in spans {
        if l > hi + base.size {
            return None;
        }
        hi = hi.max(r);
    }
    let at = |p: Point, to: f32| {
        let by = to - along(p);
        Point::new(p.x + dir.x * by, p.y + dir.y * by)
    };
    Some((a..z, text.iter().collect(), Quad { points: [at(tl, lo), at(tr, hi), at(br, hi), at(bl, lo)] }))
}

/// Whether glyph `i`, which takes no room, says once more what the letter it's drawn with says.
/// Typst draws a mark set off the baseline in a piece of its own, and has both say the cluster:
/// "شكرًا" had its "رً" twice.
pub(super) fn repeats(glyphs: &[RawGlyph], i: usize, thin: impl Fn(usize) -> bool) -> bool {
    let g = &glyphs[i];
    if !g.text.chars().any(is_combining_mark) || g.text.chars().nth(1).is_none() {
        return false;
    }
    [i.checked_sub(1), Some(i + 1)].into_iter().flatten().filter(|&k| k < glyphs.len() && !thin(k)).any(|k| {
        let (a, b) = (g.quad.bbox(), glyphs[k].quad.bbox());
        glyphs[k].text == g.text && a.x0 <= b.x1 && b.x0 <= a.x1 && a.y0 <= b.y1 && b.y0 <= a.y1
    })
}

fn width(g: &RawGlyph) -> f32 {
    let [a, b, ..] = g.quad.points;
    (b.x - a.x).hypot(b.y - a.y)
}

fn private(c: char) -> bool {
    matches!(c as u32, 0xE000..=0xF8FF | 0xFFFD | 0xF0000..=0x10FFFF)
}
