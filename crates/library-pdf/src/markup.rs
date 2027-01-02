//! An annotation file's record and the editor's markup operation, each as the other (spec 5.1,
//! 6): the place in PDF user space the file keeps, and the shape in page space (the displayed
//! page, origin top-left) the editor draws and the command line's `--box`, `--quads`, `--at` and
//! `--points` give. The app's tools, the command line's `annotate` on an item and `render @KEY`
//! all go through here, so a mark made one way is drawn the same by the others.
//!
//! The page a record is drawn on follows the edited document's pages: a record keeps the page
//! number it has in the attachment, and a document whose pages were deleted, inserted,
//! duplicated or moved shows it on wherever that page is now ([`PageMap`]).

use crate::quote::{passage, searchable};
use crate::space::PageSpace;
use lanti_library::annotate::{num, quads_json, rect_json, turn_json};
use lanti_library::look::{self, ENDS, Passage, TEXT_SIZE, WIDTH, lists, nums};
use lanti_library::{Annotation, Json, MarkKind, color};
use reader_core::TextPage;
use reader_core::measure::{AnnotStatus, MeasureData, MeasureKind, Scale, Unit};
use reader_ops::edit::annots::{self, LineEnding, Markup, Shape};
use reader_ops::edit::{EditDoc, FontSpec, Op, OpResult, StandardFont, turned};
use reader_ops::pdf::Ref;

/// What the file calls a shape (spec 5.1).
pub fn kind_of(shape: &Shape) -> MarkKind {
    match shape {
        Shape::Highlight(_) => MarkKind::Highlight,
        Shape::Underline(_) => MarkKind::Underline,
        Shape::Squiggly(_) => MarkKind::Squiggly,
        Shape::StrikeOut(_) => MarkKind::StrikeOut,
        Shape::Note(_) => MarkKind::Note,
        Shape::Ink(_) | Shape::PressureInk(_) => MarkKind::Ink,
        Shape::Square(_) => MarkKind::Square,
        Shape::Circle(_) => MarkKind::Circle,
        Shape::Arrow(..) | Shape::Line { .. } => MarkKind::Line,
        Shape::Polygon(_) => MarkKind::Polygon,
        Shape::PolyLine(_) => MarkKind::PolyLine,
        Shape::Caret(_) => MarkKind::Caret,
        Shape::FreeText { .. } => MarkKind::FreeText,
    }
}

/// A mark of `kind`, one that takes a quote, before it has a place.
pub fn text_mark(kind: MarkKind) -> Shape {
    match kind {
        MarkKind::Underline => Shape::Underline(Vec::new()),
        MarkKind::Squiggly => Shape::Squiggly(Vec::new()),
        MarkKind::StrikeOut => Shape::StrikeOut(Vec::new()),
        MarkKind::Note => Shape::Note([0.0, 0.0]),
        _ => Shape::Highlight(Vec::new()),
    }
}

/// The keys a place is under: a record has one of them.
const PLACES: [&str; 5] = ["rect", "quads", "ink", "line", "points"];

/// A shape's place in the file's terms: `quads`, `ink` strokes, a `line`'s two ends, a polygon's
/// `points`, or the `rect` of the rest (a note's is its icon).
fn place_of(shape: &Shape, space: &PageSpace) -> (&'static str, Json) {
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

/// How many lines of text a shape is on, or has: the words of a mark and of a text box run one way
/// or another, a drawing's don't.
fn lines(shape: &Shape) -> usize {
    match shape {
        Shape::Highlight(v) | Shape::Underline(v) | Shape::Squiggly(v) | Shape::StrikeOut(v) => v.len(),
        Shape::FreeText { .. } => 1,
        _ => 0,
    }
}

fn pairs(v: &[f64]) -> impl Iterator<Item = [f64; 2]> + '_ {
    v.as_chunks::<2>().0.iter().copied()
}

/// A line's ending as the file names it (`--start-end`'s names, which `LineEnding::parse` reads).
fn ending(e: LineEnding) -> &'static str {
    ENDS.iter().map(|n| n.0).find(|n| LineEnding::parse(n) == Some(e)).unwrap_or("none")
}

/// How a text box's words are set, in PDF's order (`/Q`).
const ALIGN: [&str; 3] = ["left", "center", "right"];

/// A text box's font by its name in the file; none when it isn't installed here (the box is drawn
/// in Helvetica, and the file keeps the name).
fn font_named(name: &str) -> Option<FontSpec> {
    let f = StandardFont::from_name(name).map_or_else(|| FontSpec::System(name.to_string()), FontSpec::Standard);
    annots::normalize_text_box_font(Some(f)).filter(annots::text_box_font_available)
}

/// The colour under `key`, as the editor takes it.
fn rgb(a: &Annotation, key: &str) -> Option<[f64; 3]> {
    look::color(a, key).map(fractions)
}

/// A colour's bytes as parts of one.
pub fn fractions(c: [u8; 3]) -> [f64; 3] {
    c.map(|v| f64::from(v) / 255.0)
}

/// A colour as the file writes it.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to a byte's range before the cast")]
pub fn hex(c: [f64; 3]) -> String {
    color::hex(c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
}

/// A record's shape in page space, when the editor draws its kind and it has a place.
pub fn shape_of(a: &Annotation, space: &PageSpace) -> Option<Shape> {
    let quads = || -> Option<Vec<[f64; 4]>> {
        let v: Vec<[f64; 4]> = lists(a, "quads").iter().filter(|q| q.len() >= 4 && q.len() % 2 == 0).map(|q| space.rect(q)).collect();
        (!v.is_empty()).then_some(v)
    };
    let rect = || look::rect(a).map(|r| space.rect(&r));
    let at = |p: [f64; 2]| space.point_to_page(p[0], p[1]);
    let points = |key: &str, least: usize| -> Option<Vec<[f64; 2]>> { Some(pairs(&nums(a.get(key)?)).map(at).collect::<Vec<_>>()).filter(|p| p.len() >= least) };
    let word = |key: &str| a.get(key).and_then(Json::as_str);
    Some(match a.kind()? {
        MarkKind::Highlight => Shape::Highlight(quads()?),
        MarkKind::Underline => Shape::Underline(quads()?),
        MarkKind::Squiggly => Shape::Squiggly(quads()?),
        MarkKind::StrikeOut => Shape::StrikeOut(quads()?),
        MarkKind::Note => {
            let r = rect()?;
            Shape::Note([r[0], r[1]])
        }
        MarkKind::Ink => {
            let strokes: Vec<Vec<[f64; 2]>> = lists(a, "ink").iter().filter(|s| s.len() >= 2).map(|s| pairs(s).map(at).collect()).collect();
            if strokes.is_empty() {
                return None;
            }
            let pressed = lists(a, "pressure");
            if pressed.len() == strokes.len() && strokes.iter().zip(&pressed).all(|(s, p)| s.len() == p.len()) {
                Shape::PressureInk(strokes.iter().zip(&pressed).map(|(s, p)| s.iter().zip(p).map(|(q, w)| [q[0], q[1], w.clamp(0.0, 1.0)]).collect()).collect())
            } else {
                Shape::Ink(strokes)
            }
        }
        MarkKind::Square => Shape::Square(rect()?),
        MarkKind::Circle => Shape::Circle(rect()?),
        MarkKind::Caret => Shape::Caret(rect()?),
        MarkKind::Line => {
            let p = points("line", 2)?;
            let ends = a.get("ends").and_then(Json::as_array).unwrap_or_default();
            let end = |i: usize| ends.get(i).and_then(Json::as_str).and_then(LineEnding::parse).unwrap_or_default();
            match (end(0), end(1)) {
                (LineEnding::None, LineEnding::OpenArrow) => Shape::Arrow(p[0], p[1]),
                (start_end, end_end) => Shape::Line { from: p[0], to: p[1], start_end, end_end },
            }
        }
        MarkKind::Polygon => Shape::Polygon(points("points", 3)?),
        MarkKind::PolyLine => Shape::PolyLine(points("points", 2)?),
        MarkKind::FreeText => Shape::FreeText {
            rect: rect()?,
            size: a.get("size").and_then(Json::as_f64).filter(|s| s.is_finite()).unwrap_or(TEXT_SIZE).clamp(4.0, 144.0),
            align: word("align").and_then(|w| ALIGN.iter().position(|x| *x == w)).and_then(|i| u8::try_from(i).ok()),
            border_color: rgb(a, "border"),
            fill_color: rgb(a, "fill"),
            font: word("font").and_then(font_named),
            fit: a.get("fit") == Some(&Json::Bool(true)),
        },
    })
}

/// A shape in the look a mark has when nothing else is said about it (the command line's, whose
/// options then change it), in `color`.
pub fn plain_mark(shape: Shape, color: [f64; 3]) -> Markup {
    let fill_color = if let Shape::FreeText { fill_color, .. } = &shape { *fill_color } else { None };
    Markup { opacity: kind_of(&shape).usual_opacity(), width: WIDTH, fill_color, shape, color, ..Markup::default() }
}

/// A shape's colour when nothing says another (`--color` left out, a record without one).
pub fn usual_color(shape: &Shape) -> [f64; 3] {
    fractions(kind_of(shape).usual_color())
}

/// A record as the markup it is drawn as, with its comment and `by`.
pub fn markup_of(a: &Annotation, space: &PageSpace) -> Option<Markup> {
    let shape = shape_of(a, space)?;
    let color = rgb(a, "color").unwrap_or_else(|| usual_color(&shape));
    let mut m = plain_mark(shape, color);
    let of = |key: &str| a.get(key).and_then(Json::as_f64).filter(|v| v.is_finite());
    m.opacity = of("opacity").map_or(m.opacity, |v| v.clamp(0.0, 1.0));
    m.width = of("width").map_or(m.width, |v| v.clamp(0.0, 48.0));
    m.dash = a.get("dash").map_or_default(nums);
    m.fill_color = rgb(a, "fill");
    m.contents = a.get("comment").and_then(Json::as_str).map(str::to_string);
    m.author = a.get("by").and_then(Json::as_str).map(str::to_string);
    m.subject = a.get("subject").and_then(Json::as_str).map(str::to_string);
    m.status = a.get("status").and_then(Json::as_str).and_then(AnnotStatus::parse).unwrap_or_default();
    m.measure = a.get("measure").and_then(measure_of);
    m.turns = space.turns_to_page(&look::turns(a), lines(&m.shape));
    Some(m)
}

/// How a markup looks in the file's terms: each key with its value, none where the file leaves it
/// out (it is as usual, or this kind of mark hasn't it). Always the same keys in the same order.
fn look(m: &Markup, space: &PageSpace) -> Vec<(&'static str, Option<Json>)> {
    let word = |w: &str| Json::Str(w.to_string());
    let list = |v: &mut dyn Iterator<Item = f64>| Json::Arr(v.map(num).collect());
    let kind = kind_of(&m.shape);
    let drawn = kind.has_line();
    let mut out = vec![
        ("color", Some(word(&hex(m.color)))),
        ("opacity", ((m.opacity - kind.usual_opacity()).abs() > 0.004).then(|| num(m.opacity))),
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
    let subject = m.subject.as_deref().filter(|s| !s.trim().is_empty()).map(word);
    let status = (m.status != AnnotStatus::None).then(|| word(&m.status.as_pdf_str().to_lowercase()));
    out.extend([("border", border), ("size", size), ("font", font), ("align", align), ("fit", fit), ("ends", ends), ("pressure", pressure)]);
    out.push(("turn", turn_json(&space.turns_to_record(&m.turns, lines(&m.shape)))));
    out.extend([("measure", m.measure.as_ref().map(measure_json)), ("subject", subject), ("status", status)]);
    out
}

/// A measurement as the file has it (spec 5.1): what is measured, in what unit, by what scale.
/// The numbers of a scale are written whole, not to the hundredths a place is.
fn measure_json(m: &MeasureData) -> Json {
    let word = |w: &str| Json::Str(w.to_string());
    let whole = |v: f64| Json::Num(v.to_string());
    let mut out = vec![("kind", word(m.kind.as_str())), ("unit", word(m.unit.as_str()))];
    if let Some(s) = &m.scale {
        let mut scale = vec![("per_point", whole(s.units_per_pt)), ("unit", word(s.unit.as_str()))];
        if !s.ratio_label.is_empty() {
            scale.push(("ratio", word(&s.ratio_label)));
        }
        out.push(("scale", object(scale)));
    }
    out.extend(m.depth.map(|d| ("depth", whole(d))));
    out.extend(m.label.as_deref().map(|l| ("label", word(l))));
    out.extend(m.count_index.map(|n| ("number", Json::num(u64::from(n)))));
    object(out)
}

fn object(fields: Vec<(&str, Json)>) -> Json {
    Json::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn measure_of(j: &Json) -> Option<MeasureData> {
    let Json::Obj(_) = j else { return None };
    let word = |j: &Json, key: &str| j.get(key).and_then(Json::as_str).map(str::to_string);
    let unit = |j: &Json| word(j, "unit").and_then(|u| Unit::parse(&u));
    let scale = j.get("scale").and_then(|s| {
        let scale = Scale { units_per_pt: s.get("per_point")?.as_f64()?, unit: unit(s)?, ratio_label: word(s, "ratio").unwrap_or_default() };
        scale.is_valid().then_some(scale)
    });
    Some(MeasureData {
        kind: MeasureKind::parse(&word(j, "kind")?)?,
        unit: unit(j)?,
        scale,
        depth: j.get("depth").and_then(Json::as_f64).filter(|d| d.is_finite()),
        label: word(j, "label"),
        count_index: j.get("number").and_then(Json::as_u64).and_then(|n| u32::try_from(n).ok()),
    })
}

/// The drawing scale record `a` was measured by.
pub fn scale_of(a: &Annotation) -> Option<Scale> {
    measure_of(a.get("measure")?)?.scale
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
    for ((key, old), (_, new)) in look(&was, space).into_iter().zip(look(now, space)) {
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
    if let (Shape::Note(old), Shape::Note(new), Some(r)) = (&was.shape, &now.shape, look::rect(a)) {
        let r = space.rect(&r);
        let (dx, dy) = (new[0] - old[0], new[1] - old[1]);
        let q = space.quad([r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy]);
        a.set("rect", rect_json([q[0], q[1], q[2], q[5]]));
        return;
    }
    // A box that was turned is a polygon.
    if kind_of(&was.shape) != kind_of(&now.shape) {
        a.set_kind(kind_of(&now.shape));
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
pub fn text_under(tp: &TextPage, rects: &[[f64; 4]]) -> Option<Passage> {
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
    let quote = runs.iter().map(|r| passage(tp, r.0..r.1).quote).collect::<Vec<_>>().join(" ");
    (!quote.trim().is_empty()).then(|| Passage { quote, ..passage(tp, s..e) })
}

/// The same under places in user space (`look::areas`) on the page `space` is of: what a mark that
/// came without its text gets. `None` for text no search could find again.
pub fn text_at(tp: &TextPage, space: &PageSpace, places: &[Vec<f64>]) -> Option<Passage> {
    let on_page: Vec<[f64; 4]> = places.iter().map(|p| space.rect(p)).collect();
    text_under(tp, &on_page).filter(|p| searchable(&p.quote))
}

/// A mark on text says which way the text under it runs: one made elsewhere doesn't. `tp` is its
/// page's text, `space` that page as the attachment shows it.
pub fn set_turn(a: &mut Annotation, tp: &TextPage, space: &PageSpace) {
    let on_page: Vec<[f64; 4]> = lists(a, "quads").iter().map(|q| space.rect(q)).collect();
    put(a, "turn", turn_json(&turned::under(tp, &on_page)));
}

/// A mark on text that is on other words now gets their text: its quote is what finds it again in
/// another PDF, and what is copied and exported. `tp` is its page's text, `space` that page.
pub fn requote(a: &mut Annotation, tp: Option<&TextPage>, space: &PageSpace) {
    match tp.and_then(|tp| text_at(tp, space, &lists(a, "quads"))) {
        Some(p) => look::set_quote(a, p),
        None => ["quote", "before", "after"].iter().for_each(|k| a.unset(k)),
    }
}

/// Where each of the attachment's pages is in an edited document: the edited document's pages
/// that are the attachment's page (none when it was deleted, several when duplicated), found by
/// the page object, which deleting, inserting and moving pages leave as it is. An attachment may
/// list one object as several of its pages: they are told apart by their order.
#[derive(Clone, PartialEq)]
pub struct PageMap {
    /// For each page of the edited document, the attachment's page it is (0-based), if any.
    original: Vec<Option<usize>>,
}

impl PageMap {
    pub fn of(doc: &EditDoc) -> PageMap {
        if doc.source_count() == 0 {
            return PageMap { original: Vec::new() };
        }
        // Last page first, so that the first is taken off the end; the last stays, for the copies.
        let mut places: std::collections::HashMap<Ref, Vec<usize>> = std::collections::HashMap::new();
        for (i, r) in doc.source(0).page_refs().iter().enumerate().rev() {
            places.entry(*r).or_default().push(i);
        }
        let place = |r: &Ref| places.get_mut(&doc.stands_for(*r).0).and_then(|p| if p.len() > 1 { p.pop() } else { p.first().copied() });
        PageMap { original: doc.pages().iter().map(place).collect() }
    }

    /// The attachment's page shown as page `i` of the edited document, or whose place that took.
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
}

/// What places a layer's marks: which of the attachment's pages each page is, and how it is shown.
/// The marks are placed by the pages as they were when it was made, so a page moved, turned or
/// cropped since needs another.
#[derive(Clone, PartialEq)]
pub struct Placing {
    map: PageMap,
    spaces: Vec<Option<PageSpace>>,
}

impl Placing {
    pub fn of(doc: &EditDoc) -> Placing {
        Placing { map: PageMap::of(doc), spaces: (0..doc.page_count()).map(|i| PageSpace::edited(doc, i)).collect() }
    }
}

/// The name (`/NM`) record `id` has where it is drawn. The editor takes a text box for one of its
/// own, to be typed in again, only by a name that starts so.
fn name_of(id: &str, shape: &Shape) -> String {
    if matches!(shape, Shape::FreeText { .. }) { format!("{BOX}{id}") } else { id.to_string() }
}

pub(crate) const BOX: &str = "reader-";

/// What shows an attachment's annotations on its pages: the layer the app lays over a library
/// attachment and `render @KEY` draws.
pub struct Layer {
    /// Takes the file's `hidden` (`AnnotationFile::hidden`) off the pages. Goes first.
    pub hide: Option<Op>,
    pub marks: Vec<Drawing>,
}

/// One annotation as it is drawn on one page.
pub struct Drawing {
    pub id: String,
    /// Of the edited document.
    pub page: usize,
    pub op: Op,
}

/// A mark [`Layer::lay`] drew.
pub struct Laid {
    /// Its record's.
    pub id: String,
    /// Of the edited document, from 0.
    pub page: usize,
    /// The annotation on that page.
    pub annot: Ref,
}

impl Layer {
    /// Each record of `file` in `list` that is located and of a kind the editor draws, on every
    /// page of `doc` that shows its page of the attachment.
    pub fn of(doc: &EditDoc, list: &[Annotation], file: &str, hidden: &[&str]) -> Layer {
        let map = PageMap::of(doc);
        let mut spaces: std::collections::HashMap<usize, Option<PageSpace>> = std::collections::HashMap::new();
        let mut marks = Vec::new();
        for a in list.iter().filter(|a| a.file() == Some(file)) {
            let (Some(id), Some(page)) = (a.id(), a.page()) else { continue };
            if a.unlocated() || page == 0 {
                continue;
            }
            // Page 0 was passed over above.
            for at in map.shown(usize::try_from(page - 1).unwrap_or(usize::MAX)) {
                let Some(space) = *spaces.entry(at).or_insert_with(|| PageSpace::edited(doc, at)) else { continue };
                let Some(markup) = markup_of(a, &space) else { continue };
                let date = a.get("modified").or_else(|| a.get("created")).and_then(Json::as_str).unwrap_or("").to_string();
                marks.push(Drawing { id: id.to_string(), page: at, op: add_op(at, markup, id, date) });
            }
        }
        Layer { hide: crate::own::hide_op(doc, hidden), marks }
    }

    /// Lay it over `doc` in place of the layer it has (`EditDoc::set_layer`): the marks that
    /// could be drawn.
    pub fn lay(self, doc: &mut EditDoc) -> Vec<Laid> {
        let Layer { hide, marks } = self;
        let first = usize::from(hide.is_some());
        let (at, ops): (Vec<_>, Vec<_>) = marks.into_iter().map(|m| ((m.id, m.page), m.op)).unzip();
        let results = doc.set_layer(hide.into_iter().chain(ops).collect());
        let drawn = results.into_iter().skip(first).zip(at);
        drawn.filter_map(|(r, (id, page))| if let Ok(OpResult::Annot(annot)) = r { Some(Laid { id, page, annot }) } else { None }).collect()
    }
}

/// The operation that draws record `id`.
pub fn add_op(page: usize, markup: Markup, id: &str, date: String) -> Op {
    Op::AddMarkup { page, id: name_of(id, &markup.shape), markup, date }
}

/// A new record for a mark on page `page` of the attachment (from 0; the record counts from 1): its look, its
/// words and who made it from the markup, its place from `space`; `passage` is the text under a mark
/// on text, when there is any. `id` and `created` are the caller's (the file gives the id when it
/// is added). A quote the search has nothing to look for in (a box over a line-end soft hyphen
/// alone) isn't stored, nor its context: the record is a mark by its place only, which relocation
/// passes over, as it does ink. The app's marks and `annotate add` both come through here.
pub fn record(file: &str, page: usize, m: &Markup, space: &PageSpace, passage: Option<Passage>, created: &str) -> Annotation {
    let mut a = Annotation::default();
    a.set("file", Json::Str(file.to_string()));
    a.set("page", Json::num(page as u64 + 1));
    a.set_kind(kind_of(&m.shape));
    for (key, v) in look(m, space) {
        if let Some(v) = v {
            a.set(key, v);
        }
    }
    let (key, place) = place_of(&m.shape, space);
    a.set(key, place);
    if let Some(p) = passage.filter(|p| searchable(&p.quote)) {
        look::set_quote(&mut a, p);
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
