//! An annotation file's record and the editor's markup operation, each as the other (spec 5.1,
//! 6): the place in PDF user space the file keeps, and the shape in page space (the displayed
//! page, origin top-left) the editor draws and the command line's `--box`, `--quads`, `--at` and
//! `--points` give. The app's tools, the command line's `annotate` on an item and `render @KEY`
//! all go through here, so a mark made one way is drawn the same by the others.
//!
//! The page a record is drawn on follows the edited document's pages: a record keeps the page
//! number it has in the attachment, and a document whose pages were deleted, inserted,
//! duplicated or moved shows it on wherever that page is now ([`PageMap`]).

use crate::quote::{PageSpace, context, searchable};
use reader_core::TextPage;
use lanti_library::annotate::{self, COLORS};
use lanti_library::{Annotation, Json};
use reader_ops::edit::annots::{self, Markup, Shape};
use reader_ops::edit::{EditDoc, Op, PageGeom};
use reader_ops::pdf::Ref;

/// The file's `kind` for a shape, when the file has that kind (spec 5.1: five).
pub fn kind_of(shape: &Shape) -> Option<&'static str> {
    Some(match shape {
        Shape::Highlight(_) => "highlight",
        Shape::Underline(_) => "underline",
        Shape::StrikeOut(_) => "strikeout",
        Shape::Note(_) => "note",
        Shape::Ink(_) | Shape::PressureInk(_) => "ink",
        _ => return None,
    })
}

/// The marks on text, whose `quote` is the text under them.
pub fn on_text(shape: &Shape) -> bool {
    matches!(shape, Shape::Highlight(_) | Shape::Underline(_) | Shape::StrikeOut(_))
}

/// A shape's place in the file's terms: `quads`, a note's `rect` (its icon), or `ink` strokes.
pub fn place_of(shape: &Shape, space: &PageSpace) -> Option<(&'static str, Json)> {
    let pt = |p: [f64; 2]| space.point_to_user(p[0], p[1]);
    Some(match shape {
        Shape::Highlight(v) | Shape::Underline(v) | Shape::StrikeOut(v) => ("quads", annotate::quads_json(&v.iter().map(|r| space.quad(*r)).collect::<Vec<_>>())),
        Shape::Note(at) => {
            let q = space.quad([at[0], at[1], at[0] + annots::NOTE, at[1] + annots::NOTE]);
            ("rect", annotate::rect_json([q[0], q[1], q[2], q[5]]))
        }
        Shape::Ink(st) => ("ink", Json::Arr(st.iter().map(|s| Json::Arr(s.iter().flat_map(|p| pt(*p)).map(annotate::num).collect())).collect())),
        Shape::PressureInk(st) => ("ink", Json::Arr(st.iter().map(|s| Json::Arr(s.iter().flat_map(|p| pt([p[0], p[1]])).map(annotate::num).collect())).collect())),
        _ => return None,
    })
}

fn nums(v: &Json) -> Vec<f64> {
    v.as_array().map_or_default(|a| a.iter().filter_map(Json::as_f64).collect())
}

/// A record's shape in page space and its colour's index in [`COLORS`], when the editor draws
/// its kind and it has a place.
pub fn shape_of(a: &Annotation, space: &PageSpace) -> Option<(Shape, usize)> {
    let kind = a.get("kind").and_then(Json::as_str)?;
    let lists = |key: &str| -> Vec<Vec<f64>> { a.get(key).and_then(Json::as_array).map_or_default(|l| l.iter().map(nums).collect()) };
    let rects = || -> Vec<[f64; 4]> { lists("quads").iter().filter(|q| q.len() >= 4 && q.len() % 2 == 0).map(|q| space.rect(q)).collect() };
    let shape = match kind {
        "highlight" => Shape::Highlight(rects()),
        "underline" => Shape::Underline(rects()),
        "strikeout" => Shape::StrikeOut(rects()),
        "note" => {
            let r = a.get("rect").map(nums).filter(|r| r.len() == 4)?;
            let r = space.rect(&r);
            Shape::Note([r[0], r[1]])
        }
        "ink" => Shape::Ink(lists("ink").iter().filter(|s| s.len() >= 2).map(|s| s.as_chunks::<2>().0.iter().map(|p| space.point_to_page(p[0], p[1])).collect()).collect()),
        _ => return None,
    };
    if matches!(&shape, Shape::Highlight(v) | Shape::Underline(v) | Shape::StrikeOut(v) if v.is_empty()) || matches!(&shape, Shape::Ink(v) if v.is_empty()) {
        return None;
    }
    let i = a.get("color").and_then(Json::as_str).and_then(|c| COLORS.iter().position(|n| *n == c)).unwrap_or(if kind == "ink" { 5 } else { 0 });
    Some((shape, i))
}

/// A record as the markup it is drawn as: its shape, coloured by `mark` (the caller's look for
/// colour `i`: the app's theme, or [`plain_mark`]), with its comment and `by`.
pub fn markup_of(a: &Annotation, space: &PageSpace, mark: &dyn Fn(Shape, usize) -> Markup) -> Option<Markup> {
    let (shape, i) = shape_of(a, space)?;
    let mut m = mark(shape, i);
    m.contents = a.get("comment").and_then(Json::as_str).map(str::to_string);
    m.author = a.get("by").and_then(Json::as_str).map(str::to_string);
    Some(m)
}

/// The six colours as RGB, in [`COLORS`]' order: the values the command line's colour names
/// have (`annotate add --color yellow`), for drawing without the app's theme.
pub const PLAIN_RGB: [[f64; 3]; 6] = [[1.0, 0.85, 0.2], [0.2, 0.65, 0.3], [0.15, 0.4, 0.9], [0.55, 0.3, 0.8], [0.85, 0.15, 0.1], [0.0, 0.0, 0.0]];

/// A mark in colour `i` without the app's theme: highlights translucent (0.4, as the tools make
/// them), the rest opaque.
pub fn plain_mark(shape: Shape, i: usize) -> Markup {
    let highlight = matches!(shape, Shape::Highlight(_));
    Markup { shape, color: PLAIN_RGB[i % PLAIN_RGB.len()], opacity: if highlight { 0.4 } else { 1.0 }, width: 2.0, ..Markup::default() }
}

/// The text under page-space rectangles on a page, with its context: a mark's `quote`,
/// `before` and `after` when it was placed by its geometry rather than found from a quote.
/// Characters count when their box's centre is inside a rectangle (half a point of slack);
/// `None` when none is.
pub fn text_under(tp: &TextPage, rects: &[[f64; 4]]) -> Option<(String, String, String)> {
    let inside = |x: f64, y: f64| rects.iter().any(|r| x >= r[0].min(r[2]) - 0.5 && x <= r[0].max(r[2]) + 0.5 && y >= r[1].min(r[3]) - 0.5 && y <= r[1].max(r[3]) + 0.5);
    // Runs of characters under the rectangles; characters between two runs that aren't under
    // any (the rest of a line the rectangles skip) split them, and the quote joins them by a
    // space.
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut open = false;
    for (i, c) in tp.chars.iter().enumerate() {
        let b = c.quad.bbox();
        let under = inside(f64::from((b.x0 + b.x1) / 2.0), f64::from((b.y0 + b.y1) / 2.0));
        if c.c.is_whitespace() {
            continue;
        }
        match (under, open, runs.last_mut()) {
            (true, true, Some(r)) => r.1 = i + 1,
            (true, _, _) => {
                runs.push((i, i + 1));
                open = true;
            }
            (false, ..) => open = false,
        }
    }
    let (s, e) = (runs.first()?.0, runs.last()?.1);
    let (_, before, after) = context(tp, s..e);
    let quote = runs.iter().map(|r| context(tp, r.0..r.1).0).collect::<Vec<_>>().join(" ");
    (!quote.trim().is_empty()).then_some((quote, before, after))
}

/// Where each of the attachment's pages is in an edited document: the edited document's pages
/// that are the attachment's page (none when it was deleted, several when duplicated), found by
/// the page object, which deleting, inserting and moving pages leave as it is.
#[derive(Clone)]
pub struct PageMap {
    /// For each page of the edited document, the attachment's page it is (0-based), if any.
    original: Vec<Option<usize>>,
}

impl PageMap {
    pub fn of(doc: &EditDoc) -> PageMap {
        if doc.source_count() == 0 {
            return PageMap { original: Vec::new() };
        }
        let own = doc.source(0).page_refs();
        let index: std::collections::HashMap<Ref, usize> = own.iter().enumerate().map(|(i, r)| (*r, i)).collect();
        PageMap { original: doc.pages().iter().map(|r| index.get(r).copied()).collect() }
    }

    /// The attachment's page shown as page `i` of the edited document.
    pub fn original(&self, i: usize) -> Option<usize> {
        self.original.get(i).copied().flatten()
    }

    /// The edited document's pages that show the attachment's page `p`.
    pub fn shown(&self, p: usize) -> impl Iterator<Item = usize> + '_ {
        self.original.iter().enumerate().filter(move |(_, o)| **o == Some(p)).map(|(i, _)| i)
    }

    /// Nothing moved: every page is where it is in the attachment.
    pub fn identity(&self) -> bool {
        self.original.iter().enumerate().all(|(i, o)| *o == Some(i))
    }

    /// The same pages in the same places as `other`.
    pub fn same(&self, other: &PageMap) -> bool {
        self.original == other.original
    }
}

/// Page `i` of the edited document as it is now (its crop and rotation included), for turning
/// a record's user-space place into the page space the editor draws in and back.
pub fn space_of(doc: &EditDoc, i: usize) -> Option<PageSpace> {
    let geom = PageGeom::of(doc, doc.page(i).ok()?);
    Some(PageSpace::from_to_page(geom.to_page().as_coeffs()))
}

/// The markup operation each drawable record of `file` is drawn as on `doc`, with its id: on
/// every page of the edited document that shows its page of the attachment, located, of a kind
/// the editor draws. The layer the app lays over a library attachment and `render @KEY` draws.
pub fn layer_ops(doc: &EditDoc, list: &[Annotation], file: &str, mark: &dyn Fn(Shape, usize) -> Markup) -> Vec<(String, Op)> {
    let map = PageMap::of(doc);
    let mut spaces: std::collections::HashMap<usize, Option<PageSpace>> = std::collections::HashMap::new();
    let mut out = Vec::new();
    for a in list.iter().filter(|a| a.file() == Some(file)) {
        let (Some(id), Some(page)) = (a.id(), a.page()) else { continue };
        if a.unlocated() || page == 0 {
            continue;
        }
        // Page 0 was passed over above.
        for at in map.shown(usize::try_from(page - 1).unwrap_or(usize::MAX)) {
            let Some(space) = *spaces.entry(at).or_insert_with(|| space_of(doc, at)) else { continue };
            let Some(markup) = markup_of(a, &space, mark) else { continue };
            let date = a.get("modified").or_else(|| a.get("created")).and_then(Json::as_str).unwrap_or("").to_string();
            out.push((id.to_string(), Op::AddMarkup { page: at, markup, id: id.to_string(), date }));
        }
    }
    out
}

/// A new record for a shape on page `page` of the attachment (1-based in the file) in colour
/// `color`, its place from `space`; `quote` is the text under a mark on text, when there is any.
/// `id` and `created` are the caller's (the file gives the id when it is added). A quote the
/// search has nothing to look for in (a box over a line-end soft hyphen alone) isn't stored,
/// nor its context: the record is a mark by its place only, which relocation passes over, as it
/// does ink. The app's marks and `annotate add` both come through here.
#[expect(clippy::too_many_arguments, reason = "one per field of the record it makes, all from the caller: a struct for them would only rename the call")]
pub fn record(file: &str, page: usize, shape: &Shape, space: &PageSpace, color: &str, quote: Option<(String, String, String)>, comment: Option<&str>, by: Option<&str>, created: &str) -> Option<Annotation> {
    let mut a = Annotation::default();
    a.set("file", Json::Str(file.to_string()));
    a.set("page", Json::num(page as u64 + 1));
    a.set("kind", Json::Str(kind_of(shape)?.to_string()));
    a.set("color", Json::Str(color.to_string()));
    let (key, place) = place_of(shape, space)?;
    a.set(key, place);
    if let Some((q, b, af)) = quote.filter(|(q, _, _)| searchable(q)) {
        a.set("quote", Json::Str(q));
        a.set("before", Json::Str(b));
        a.set("after", Json::Str(af));
    }
    if let Some(c) = comment.filter(|c| !c.trim().is_empty()) {
        a.set("comment", Json::Str(c.to_string()));
    }
    if let Some(b) = by {
        a.set("by", Json::Str(b.to_string()));
    }
    a.set("created", Json::Str(created.to_string()));
    Some(a)
}
