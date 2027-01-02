//! What a record of the annotation file is taken to look like: its place, and what it says nothing
//! of. One place for what reads records: XFDF ([`crate::xfdf`]) and the page they are drawn on
//! (`lanti-library-pdf`), which have to agree, or a mark would change by being exported.

use crate::annotation::{Annotation, Json};
use crate::color::{self, Shade};
use crate::mark_kind::MarkKind;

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

/// Which of a named colour's two a mark has: its kind's, the dark one for a kind this version doesn't
/// know.
pub fn shade(a: &Annotation) -> Shade {
    a.kind().map_or(Shade::Dark, MarkKind::shade)
}

/// The colour under `key`: `#rrggbb`, or a name in the mark's [`shade`].
pub fn color(a: &Annotation, key: &str) -> Option<[u8; 3]> {
    color::parse(a.get(key).and_then(Json::as_str)?, shade(a))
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

/// Which way each line of its text runs, in quarter turns clockwise from upright as the attachment
/// shows the page (spec 5.1's `turn`): fewer than its lines where the rest are upright.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "one of 0 to 3")]
pub fn turns(a: &Annotation) -> Vec<u8> {
    let quarters = |degrees: f64| if degrees.is_finite() { (degrees / 90.0).round().rem_euclid(4.0) as u8 } else { 0 };
    match a.get("turn") {
        Some(Json::Arr(v)) => v.iter().map(|d| d.as_f64().map_or(0, quarters)).collect(),
        // One for all of them.
        Some(d) => vec![d.as_f64().map_or(0, quarters); lists(a, "quads").len().max(1)],
        None => Vec::new(),
    }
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
