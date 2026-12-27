//! What a record of the annotation file is taken to look like: its place, and what it says nothing
//! of. One place for what reads records: XFDF ([`crate::xfdf`]) and the page they are drawn on
//! (`lanti-library-pdf`), which have to agree, or a mark would change by being exported.

use crate::annotation::{Annotation, Json};
use crate::color;

/// A line's width, and the size of a text box's type, in points, when the record doesn't say.
pub const WIDTH: f64 = 2.0;
pub const TEXT_SIZE: f64 = 12.0;

/// How a line can end: the record's names, and PDF's.
pub const ENDS: [(&str, &str); 8] = [
    ("none", "None"),
    ("open_arrow", "OpenArrow"),
    ("closed_arrow", "ClosedArrow"),
    ("square", "Square"),
    ("circle", "Circle"),
    ("diamond", "Diamond"),
    ("butt", "Butt"),
    ("slash", "Slash"),
];

/// The kinds on text, whose `quote` is the text under them.
pub fn on_text(kind: &str) -> bool {
    matches!(kind, "highlight" | "underline" | "squiggly" | "strikeout")
}

/// The kinds drawn with a line, which has a width.
pub fn has_line(kind: &str) -> bool {
    matches!(kind, "ink" | "square" | "circle" | "line" | "polygon" | "polyline")
}

/// How opaque a mark is when its record doesn't say: a highlight lets its text through, the rest
/// don't.
pub fn usual_opacity(kind: &str) -> f64 {
    if kind == "highlight" { 0.4 } else { 1.0 }
}

/// Its colour when the record doesn't say, in the shade its kind has: yellow for a mark on text and
/// a note, black for what is drawn.
pub fn usual_color(kind: &str) -> [u8; 3] {
    color::parse(if on_text(kind) || kind == "note" { "yellow" } else { "black" }, color::Shade::of(kind)).unwrap_or_default()
}

/// An array's numbers.
pub fn nums(v: &Json) -> Vec<f64> {
    v.as_array().map_or_default(|a| a.iter().filter_map(Json::as_f64).collect())
}

/// The arrays of numbers under `key`: quads, strokes.
pub fn lists(a: &Annotation, key: &str) -> Vec<Vec<f64>> {
    a.get(key).and_then(Json::as_array).map_or_default(|l| l.iter().map(nums).collect())
}

/// The four numbers of its `rect`.
pub fn rect(a: &Annotation) -> Option<[f64; 4]> {
    a.get("rect").map(nums).and_then(|r| r.try_into().ok())
}

/// Where a mark on text, or a note, is: its quads, or its rectangle.
pub fn areas(a: &Annotation) -> Vec<Vec<f64>> {
    rect(a).map_or_else(|| lists(a, "quads"), |r| vec![r.to_vec()])
}

/// The box around points.
pub fn around(points: impl IntoIterator<Item = [f64; 2]>) -> Option<[f64; 4]> {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for [x, y] in points {
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    (b[0] <= b[2]).then_some(b)
}

/// A stretch of a page's text, as an annotation on it records it (spec 5.1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Passage {
    pub quote: String,
    /// Up to [`annotate::CONTEXT_CHARS`](crate::annotate::CONTEXT_CHARS) characters of the page's
    /// text before and after it.
    pub before: String,
    pub after: String,
}

/// Give a mark the text under it and that around it.
pub fn set_quote(a: &mut Annotation, p: Passage) {
    a.set("quote", Json::Str(p.quote));
    a.set("before", Json::Str(p.before));
    a.set("after", Json::Str(p.after));
}
