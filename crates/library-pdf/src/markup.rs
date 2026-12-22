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
use lanti_library::annotate::{num, quads_json, rect_json};
use lanti_library::{Annotation, Json, color};
use reader_core::TextPage;
use reader_ops::edit::annots::{self, LineEnding, Markup, Shape};
use reader_ops::edit::{EditDoc, FontSpec, Op, PageGeom, StandardFont};
use reader_ops::pdf::Ref;

/// The file's `kind` for a shape (spec 5.1).
pub fn kind_of(shape: &Shape) -> &'static str {
    match shape {
        Shape::Highlight(_) => "highlight",
        Shape::Underline(_) => "underline",
        Shape::Squiggly(_) => "squiggly",
        Shape::StrikeOut(_) => "strikeout",
        Shape::Note(_) => "note",
        Shape::Ink(_) | Shape::PressureInk(_) => "ink",
        Shape::Square(_) => "square",
        Shape::Circle(_) => "circle",
        Shape::Arrow(..) | Shape::Line { .. } => "line",
        Shape::Polygon(_) => "polygon",
        Shape::PolyLine(_) => "polyline",
        Shape::Caret(_) => "caret",
        Shape::FreeText { .. } => "freetext",
    }
}

/// The marks on text, whose `quote` is the text under them.
pub fn on_text(shape: &Shape) -> bool {
    matches!(shape, Shape::Highlight(_) | Shape::Underline(_) | Shape::Squiggly(_) | Shape::StrikeOut(_))
}

/// The keys a place is under: a record has one of them.
const PLACES: [&str; 5] = ["rect", "quads", "ink", "line", "points"];

/// A shape's place in the file's terms: `quads`, `ink` strokes, a `line`'s two ends, a polygon's
/// `points`, or the `rect` of the rest (a note's is its icon).
pub fn place_of(shape: &Shape, space: &PageSpace) -> (&'static str, Json) {
    let flat = |pts: &mut dyn Iterator<Item = [f64; 2]>| Json::Arr(pts.flat_map(|p| space.point_to_user(p[0], p[1])).map(num).collect());
    let rect = |r: [f64; 4]| {
        let q = space.quad(r);
        ("rect", rect_json([q[0], q[1], q[2], q[5]]))
    };
    match shape {
        Shape::Highlight(v) | Shape::Underline(v) | Shape::Squiggly(v) | Shape::StrikeOut(v) => ("quads", quads_json(&v.iter().map(|r| space.quad(*r)).collect::<Vec<_>>())),
        Shape::Note(at) => rect([at[0], at[1], at[0] + annots::NOTE, at[1] + annots::NOTE]),
        Shape::Ink(st) => ("ink", Json::Arr(st.iter().map(|s| flat(&mut s.iter().copied())).collect())),
        Shape::PressureInk(st) => ("ink", Json::Arr(st.iter().map(|s| flat(&mut s.iter().map(|p| [p[0], p[1]]))).collect())),
        Shape::Square(r) | Shape::Circle(r) | Shape::Caret(r) | Shape::FreeText { rect: r, .. } => rect(*r),
        Shape::Arrow(from, to) | Shape::Line { from, to, .. } => ("line", flat(&mut [*from, *to].into_iter())),
        Shape::Polygon(v) | Shape::PolyLine(v) => ("points", flat(&mut v.iter().copied())),
    }
}

fn nums(v: &Json) -> Vec<f64> {
    v.as_array().map_or_default(|a| a.iter().filter_map(Json::as_f64).collect())
}

fn pairs(v: &[f64]) -> impl Iterator<Item = [f64; 2]> + '_ {
    v.as_chunks::<2>().0.iter().copied()
}

/// A line's endings as the file names them (`--start-end`'s names, which `LineEnding::parse`
/// reads).
fn ending(e: LineEnding) -> &'static str {
    match e {
        LineEnding::None => "none",
        LineEnding::OpenArrow => "open_arrow",
        LineEnding::ClosedArrow => "closed_arrow",
        LineEnding::Square => "square",
        LineEnding::Circle => "circle",
        LineEnding::Diamond => "diamond",
        LineEnding::Butt => "butt",
        LineEnding::Slash => "slash",
    }
}

const ALIGN: [&str; 3] = ["left", "center", "right"];

/// A text box's font by its name in the file; none when it isn't installed here (the box is drawn
/// in Helvetica, and the file keeps the name).
fn font_named(name: &str) -> Option<FontSpec> {
    let f = StandardFont::from_name(name).map_or_else(|| FontSpec::System(name.to_string()), FontSpec::Standard);
    annots::normalize_text_box_font(Some(f)).filter(annots::text_box_font_available)
}

/// The colour under `key`: `#rrggbb`, or a name in the shade its kind of mark has.
fn rgb(a: &Annotation, key: &str) -> Option<[f64; 3]> {
    let c = a.get(key).and_then(Json::as_str)?;
    color::parse(c, a.kind()).map(|c| c.map(|v| f64::from(v) / 255.0))
}

/// A colour as the file writes it.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to a byte's range before the cast")]
pub fn hex(c: [f64; 3]) -> String {
    color::hex(c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
}

/// A record's shape in page space, when the editor draws its kind and it has a place.
pub fn shape_of(a: &Annotation, space: &PageSpace) -> Option<Shape> {
    let lists = |key: &str| -> Vec<Vec<f64>> { a.get(key).and_then(Json::as_array).map_or_default(|l| l.iter().map(nums).collect()) };
    let quads = || -> Option<Vec<[f64; 4]>> {
        let v: Vec<[f64; 4]> = lists("quads").iter().filter(|q| q.len() >= 4 && q.len() % 2 == 0).map(|q| space.rect(q)).collect();
        (!v.is_empty()).then_some(v)
    };
    let rect = || a.get("rect").map(nums).filter(|r| r.len() == 4).map(|r| space.rect(&r));
    let at = |p: [f64; 2]| space.point_to_page(p[0], p[1]);
    let points = |key: &str, least: usize| -> Option<Vec<[f64; 2]>> { Some(pairs(&nums(a.get(key)?)).map(at).collect::<Vec<_>>()).filter(|p| p.len() >= least) };
    let word = |key: &str| a.get(key).and_then(Json::as_str);
    Some(match a.kind() {
        "highlight" => Shape::Highlight(quads()?),
        "underline" => Shape::Underline(quads()?),
        "squiggly" => Shape::Squiggly(quads()?),
        "strikeout" => Shape::StrikeOut(quads()?),
        "note" => {
            let r = rect()?;
            Shape::Note([r[0], r[1]])
        }
        "ink" => {
            let strokes: Vec<Vec<[f64; 2]>> = lists("ink").iter().filter(|s| s.len() >= 2).map(|s| pairs(s).map(at).collect()).collect();
            if strokes.is_empty() {
                return None;
            }
            let pressed = lists("pressure");
            if pressed.len() == strokes.len() && strokes.iter().zip(&pressed).all(|(s, p)| s.len() == p.len()) {
                Shape::PressureInk(strokes.iter().zip(&pressed).map(|(s, p)| s.iter().zip(p).map(|(q, w)| [q[0], q[1], w.clamp(0.0, 1.0)]).collect()).collect())
            } else {
                Shape::Ink(strokes)
            }
        }
        "square" => Shape::Square(rect()?),
        "circle" => Shape::Circle(rect()?),
        "caret" => Shape::Caret(rect()?),
        "line" => {
            let p = points("line", 2)?;
            let ends = a.get("ends").and_then(Json::as_array).unwrap_or_default();
            let end = |i: usize| ends.get(i).and_then(Json::as_str).and_then(LineEnding::parse).unwrap_or_default();
            match (end(0), end(1)) {
                (LineEnding::None, LineEnding::OpenArrow) => Shape::Arrow(p[0], p[1]),
                (start_end, end_end) => Shape::Line { from: p[0], to: p[1], start_end, end_end },
            }
        }
        "polygon" => Shape::Polygon(points("points", 3)?),
        "polyline" => Shape::PolyLine(points("points", 2)?),
        "freetext" => Shape::FreeText {
            rect: rect()?,
            size: a.get("size").and_then(Json::as_f64).filter(|s| s.is_finite()).unwrap_or(TEXT_SIZE).clamp(4.0, 144.0),
            align: word("align").and_then(|w| ALIGN.iter().position(|x| *x == w)).and_then(|i| u8::try_from(i).ok()),
            border_color: rgb(a, "border"),
            fill_color: rgb(a, "fill"),
            font: word("font").and_then(font_named),
            fit: a.get("fit") == Some(&Json::Bool(true)),
        },
        _ => return None,
    })
}

/// The width of a line, and the size of a text box's type, in points, when the file doesn't say.
pub const WIDTH: f64 = 2.0;
const TEXT_SIZE: f64 = 12.0;

/// How opaque a mark is when the file doesn't say: a highlight lets its text through, the rest
/// don't.
fn usual_opacity(shape: &Shape) -> f64 {
    if matches!(shape, Shape::Highlight(_)) { 0.4 } else { 1.0 }
}

/// Whether a shape is drawn with a line whose width can be set.
fn has_width(shape: &Shape) -> bool {
    !on_text(shape) && !matches!(shape, Shape::Note(_) | Shape::FreeText { .. } | Shape::Caret(_))
}

/// A shape in the look a mark has when nothing else is said about it (the command line's, whose
/// options then change it), in `color`.
pub fn plain_mark(shape: Shape, color: [f64; 3]) -> Markup {
    let fill_color = if let Shape::FreeText { fill_color, .. } = &shape { *fill_color } else { None };
    Markup { opacity: usual_opacity(&shape), width: WIDTH, fill_color, shape, color, ..Markup::default() }
}

/// A named colour in the shade `kind` has (`--color` left out: yellow for a mark on text and a
/// note, black for what is drawn).
pub fn usual_color(kind: &str) -> [f64; 3] {
    let name = if matches!(kind, "highlight" | "underline" | "squiggly" | "strikeout" | "note") { "yellow" } else { "black" };
    color::parse(name, kind).unwrap_or_default().map(|v| f64::from(v) / 255.0)
}

/// A record as the markup it is drawn as, with its comment and `by`.
pub fn markup_of(a: &Annotation, space: &PageSpace) -> Option<Markup> {
    let mut m = plain_mark(shape_of(a, space)?, rgb(a, "color").unwrap_or_else(|| usual_color(a.kind())));
    let of = |key: &str| a.get(key).and_then(Json::as_f64).filter(|v| v.is_finite());
    m.opacity = of("opacity").map_or(m.opacity, |v| v.clamp(0.0, 1.0));
    m.width = of("width").map_or(m.width, |v| v.clamp(0.0, 48.0));
    m.dash = a.get("dash").map_or_default(nums);
    m.fill_color = rgb(a, "fill");
    m.contents = a.get("comment").and_then(Json::as_str).map(str::to_string);
    m.author = a.get("by").and_then(Json::as_str).map(str::to_string);
    Some(m)
}

/// How a markup looks in the file's terms: each key with its value, none where the file leaves it
/// out (it is as usual, or this kind of mark hasn't it). Always the same keys in the same order.
fn look(m: &Markup) -> Vec<(&'static str, Option<Json>)> {
    let word = |w: &str| Json::Str(w.to_string());
    let list = |v: &mut dyn Iterator<Item = f64>| Json::Arr(v.map(num).collect());
    let drawn = has_width(&m.shape);
    let mut out = vec![
        ("color", Some(word(&hex(m.color)))),
        ("opacity", ((m.opacity - usual_opacity(&m.shape)).abs() > 0.004).then(|| num(m.opacity))),
        ("width", drawn.then(|| num(m.width))),
        ("dash", (drawn && !m.dash.is_empty()).then(|| list(&mut m.dash.iter().copied()))),
        ("fill", m.fill_color.filter(|_| drawn || matches!(m.shape, Shape::FreeText { .. })).map(|c| word(&hex(c)))),
    ];
    let (mut border, mut size, mut font, mut align, mut fit) = (None, None, None, None, None);
    if let Shape::FreeText { size: s, align: a, border_color, font: f, fit: whole, .. } = &m.shape {
        border = border_color.map(|c| word(&hex(c)));
        size = Some(num(*s));
        font = f.as_ref().map(|f| word(&f.describe()));
        align = a.filter(|a| *a > 0).and_then(|a| ALIGN.get(usize::from(a))).map(|a| word(a));
        fit = whole.then_some(Json::Bool(true));
    }
    let ends = match &m.shape {
        Shape::Arrow(..) => Some((LineEnding::None, LineEnding::OpenArrow)),
        Shape::Line { start_end, end_end, .. } => Some((*start_end, *end_end)),
        _ => None,
    };
    let ends = ends.filter(|e| *e != (LineEnding::None, LineEnding::None)).map(|(a, b)| Json::Arr(vec![word(ending(a)), word(ending(b))]));
    let pressure = if let Shape::PressureInk(st) = &m.shape { Some(Json::Arr(st.iter().map(|s| list(&mut s.iter().map(|p| p[2]))).collect())) } else { None };
    out.extend([("border", border), ("size", size), ("font", font), ("align", align), ("fit", fit), ("ends", ends), ("pressure", pressure)]);
    out
}

fn put(a: &mut Annotation, key: &str, v: Option<Json>) {
    match v {
        Some(v) => a.set(key, v),
        None => a.unset(key),
    }
}

/// The record changed to what `now` is: only what differs from what it is drawn as, so what this
/// version draws otherwise than the file says (a font that isn't installed here) stays as the
/// file has it. `by` is the caller's to change.
pub fn update(a: &mut Annotation, now: &Markup, space: &PageSpace) {
    let Some(was) = markup_of(a, space) else { return };
    for ((key, old), (_, new)) in look(&was).into_iter().zip(look(now)) {
        if old != new {
            put(a, key, new);
        }
    }
    let words = |m: &Markup| m.contents.clone().filter(|c| !c.trim().is_empty());
    if words(&was) != words(now) {
        put(a, "comment", words(now).map(Json::Str));
    }
    let (from, to) = (place_of(&was.shape, space), place_of(&now.shape, space));
    if near(&from, &to) {
        return;
    }
    // A note keeps its rectangle's size (one the command line made spans its quote).
    if let (Shape::Note(old), Shape::Note(new), Some(r)) = (&was.shape, &now.shape, a.get("rect").map(nums).filter(|r| r.len() == 4)) {
        let r = space.rect(&r);
        let (dx, dy) = (new[0] - old[0], new[1] - old[1]);
        let q = space.quad([r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy]);
        a.set("rect", rect_json([q[0], q[1], q[2], q[5]]));
        return;
    }
    // A box that was turned is a polygon.
    if kind_of(&was.shape) != kind_of(&now.shape) {
        a.set("kind", Json::Str(kind_of(&now.shape).to_string()));
    }
    for key in PLACES.iter().filter(|k| **k != to.0) {
        a.unset(key);
    }
    a.set(to.0, to.1);
}

/// The same place, to within the hundredths the file rounds to: a shape read back from the page
/// it was drawn on isn't the file's to the last digit.
fn near(a: &(&str, Json), b: &(&str, Json)) -> bool {
    fn same(a: &Json, b: &Json) -> bool {
        match (a, b) {
            (Json::Arr(a), Json::Arr(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
            _ => a.as_f64().zip(b.as_f64()).is_some_and(|(a, b)| (a - b).abs() < 0.02),
        }
    }
    a.0 == b.0 && same(&a.1, &b.1)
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

/// The name (`/NM`) record `id` has where it is drawn. The editor takes a text box for one of its
/// own, to be typed in again, only by a name that starts so.
fn name_of(id: &str, shape: &Shape) -> String {
    if matches!(shape, Shape::FreeText { .. }) { format!("{BOX}{id}") } else { id.to_string() }
}

pub(crate) const BOX: &str = "reader-";

/// The markup operation each drawable record of `file` is drawn as on `doc`, with its id: on
/// every page of the edited document that shows its page of the attachment, located, of a kind
/// the editor draws. Before them, with no id, the one that takes `hidden` (the file's
/// `AnnotationFile::hidden`) off the pages. The layer the app lays over a library attachment and
/// `render @KEY` draws.
pub fn layer_ops(doc: &EditDoc, list: &[Annotation], file: &str, hidden: &[&str]) -> Vec<(String, Op)> {
    let map = PageMap::of(doc);
    let mut spaces: std::collections::HashMap<usize, Option<PageSpace>> = std::collections::HashMap::new();
    let mut out: Vec<(String, Op)> = crate::own::hide_op(doc, hidden).map(|op| (String::new(), op)).into_iter().collect();
    for a in list.iter().filter(|a| a.file() == Some(file)) {
        let (Some(id), Some(page)) = (a.id(), a.page()) else { continue };
        if a.unlocated() || page == 0 {
            continue;
        }
        // Page 0 was passed over above.
        for at in map.shown(usize::try_from(page - 1).unwrap_or(usize::MAX)) {
            let Some(space) = *spaces.entry(at).or_insert_with(|| space_of(doc, at)) else { continue };
            let Some(markup) = markup_of(a, &space) else { continue };
            let date = a.get("modified").or_else(|| a.get("created")).and_then(Json::as_str).unwrap_or("").to_string();
            out.push((id.to_string(), add_op(at, markup, id, date)));
        }
    }
    out
}

/// The operation that draws record `id`.
pub fn add_op(page: usize, markup: Markup, id: &str, date: String) -> Op {
    Op::AddMarkup { page, id: name_of(id, &markup.shape), markup, date }
}

/// A new record for a mark on page `page` of the attachment (1-based in the file): its look, its
/// words and who made it from the markup, its place from `space`; `quote` is the text under a mark
/// on text, when there is any. `id` and `created` are the caller's (the file gives the id when it
/// is added). A quote the search has nothing to look for in (a box over a line-end soft hyphen
/// alone) isn't stored, nor its context: the record is a mark by its place only, which relocation
/// passes over, as it does ink. The app's marks and `annotate add` both come through here.
pub fn record(file: &str, page: usize, m: &Markup, space: &PageSpace, quote: Option<(String, String, String)>, created: &str) -> Annotation {
    let mut a = Annotation::default();
    a.set("file", Json::Str(file.to_string()));
    a.set("page", Json::num(page as u64 + 1));
    a.set("kind", Json::Str(kind_of(&m.shape).to_string()));
    for (key, v) in look(m) {
        if let Some(v) = v {
            a.set(key, v);
        }
    }
    let (key, place) = place_of(&m.shape, space);
    a.set(key, place);
    if let Some((q, b, af)) = quote.filter(|(q, _, _)| searchable(q)) {
        a.set("quote", Json::Str(q));
        a.set("before", Json::Str(b));
        a.set("after", Json::Str(af));
    }
    if let Some(c) = m.contents.as_ref().filter(|c| !c.trim().is_empty()) {
        a.set("comment", Json::Str(c.clone()));
    }
    if let Some(b) = &m.author {
        a.set("by", Json::Str(b.clone()));
    }
    a.set("created", Json::Str(created.to_string()));
    a
}
