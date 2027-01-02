//! A PDF's own annotations (another program's, or the ones Lanti drew in a copy it exported) as
//! records of the annotation file (spec 5.2), and those of them taken off the page because the
//! annotation file has them now.

use crate::markup::{self, record};
use crate::space::PageSpace;
use lanti_library::foreign::{self, Style, iso_date, join_reply};
use lanti_library::{Annotation, Json, look};
use reader_core::Document;
use reader_ops::edit::annots::{self, Markup, Shape};
use reader_ops::edit::{EditDoc, Op, PageGeom, StandardFont, turned};
use reader_ops::pdf::{Dict, Obj, Ref};
use std::collections::{BTreeMap, HashMap, HashSet};

/// One of the page's annotations.
#[derive(Debug)]
pub struct Mark {
    /// What the annotation file calls it when it isn't to be shown (`AnnotationFile::hide`).
    pub key: String,
    /// As a record, without a `file`; its `id` or `name` as an XFDF file of it would give.
    pub record: Annotation,
}

/// What a PDF's pages have.
#[derive(Debug, Default)]
pub struct Own {
    /// By page, in the page's order; replies are in the comment of what they answer.
    pub marks: Vec<Mark>,
    /// Kinds no record is made of (a stamp, a video), and how many of each. Links and form
    /// fields aren't annotations to a reader, and aren't counted.
    pub skipped: BTreeMap<String, usize>,
}

/// A text string, its line ends (a lone `\r` in most programs' comments) as `\n`: the editor's
/// reading, which is for names and titles, drops them.
fn string(doc: &EditDoc, a: &Dict, key: &[u8]) -> Option<String> {
    let Some(Obj::Str(s)) = doc.dget(a, key) else { return None };
    let s = reader_core::decode_text_raw(&s).replace("\r\n", "\n").replace('\r', "\n");
    let s: String = s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
    Some(s.trim().to_string()).filter(|s| !s.is_empty())
}

fn number(doc: &EditDoc, a: &Dict, key: &[u8]) -> Option<f64> {
    doc.dget(a, key).and_then(|v| v.as_f64()).filter(|v| v.is_finite())
}

/// What each annotation is known by in the annotation file: its name (`/NM`), which a new version
/// of the PDF would have too, or its object's number when it has none or shares it with one
/// before it.
struct Keys(HashSet<String>);

impl Keys {
    /// And its name, when that is its key.
    fn next(&mut self, doc: &EditDoc, r: Ref, a: &Dict) -> (String, Option<String>) {
        match string(doc, a, b"NM").filter(|n| self.0.insert(n.clone())) {
            Some(n) => (n.clone(), Some(n)),
            None => (format!("{} {}", r.num, r.gn), None),
        }
    }
}

/// The pages' annotations as records, `hidden` (keys) left out. Each page is read in the space it
/// is shown in, so a document whose pages were moved gives them where they are now.
pub fn read(doc: &EditDoc, hidden: &[&str]) -> Own {
    let mut out = Own::default();
    let mut keys = Keys(HashSet::new());
    for page in 0..doc.pages().len() {
        let (Ok(list), Some(space)) = (annots::list(doc, page), PageSpace::edited(doc, page)) else { continue };
        // Where each annotation of this page went, for the replies to it: `None`, left out.
        let mut placed: HashMap<Ref, Option<usize>> = HashMap::new();
        let mut replies: Vec<(Ref, Dict, Ref)> = Vec::new();
        for x in list {
            if matches!(x.subtype.as_str(), "Link" | "Widget") {
                continue;
            }
            let Some(a) = doc.get_dict(x.annot) else { continue };
            let (key, name) = keys.next(doc, x.annot, &a);
            if a.get(b"StateModel").is_some() {
                continue;
            }
            if let Some(to) = a.get(b"IRT").and_then(Obj::as_ref)
                && a.name(b"RT") != Some(b"Group")
            {
                replies.push((x.annot, a, to));
                continue;
            }
            // Brought in already, or not shown (`/F` bit 2) by its writer's choice.
            let known = hidden.contains(&key.as_str());
            if known || number(doc, &a, b"F").is_some_and(|f| f.rem_euclid(4.0) >= 2.0) {
                if !known {
                    *out.skipped.entry(foreign::UNSEEN.into()).or_default() += 1;
                }
                placed.insert(x.annot, None);
                continue;
            }
            let markup = x.markup.or_else(|| (x.subtype == "FreeText").then(|| text_box(doc, page, &a, x.rect))).and_then(|m| whole(m, x.rect));
            let Some(mut markup) = markup else {
                *out.skipped.entry(x.subtype).or_default() += 1;
                continue;
            };
            markup.contents = string(doc, &a, b"Contents");
            // Many programs write a mark's kind here ("Highlight"): only a measurement's says more.
            if markup.measure.is_none() {
                markup.subject = None;
            }
            // The editor writes a caret's rectangle half a line's width out on each side, as a
            // box's, and reads it back so; another program's caret has no line.
            if let Shape::Caret(r) = &mut markup.shape
                && a.get(b"BS").is_some()
            {
                let h = markup.width / 2.0;
                *r = [r[0] + h, r[1] + h, r[2] - h, r[3] - h];
            }
            let date = |k: &[u8]| string(doc, &a, k).and_then(|d| iso_date(&d));
            let (created, modified) = (date(b"CreationDate"), date(b"M"));
            let mut r = record("", page, &markup, &space, None, created.as_deref().unwrap_or_default());
            r.unset("file");
            if created.is_none() {
                r.unset("created");
            }
            if let Some(m) = modified.filter(|m| Some(m) != created.as_ref()) {
                r.set("modified", Json::Str(m));
            }
            if let Some(n) = name {
                let id = n.trim_prefix(markup::BOX);
                if foreign::is_own_id(id) {
                    r.set("id", Json::Str(id.to_string()));
                } else {
                    r.set("name", Json::Str(n));
                }
            }
            placed.insert(x.annot, Some(out.marks.len()));
            out.marks.push(Mark { key, record: r });
        }
        // A reply may be listed before what it answers, and answer a reply.
        loop {
            let before = replies.len();
            replies.retain(|(r, a, to)| {
                let Some(at) = placed.get(to).copied() else { return true };
                if let (Some(parent), Some(words)) = (at.and_then(|i| out.marks.get_mut(i)), string(doc, a, b"Contents")) {
                    join_reply(&mut parent.record, string(doc, a, b"T").as_deref(), &words);
                }
                placed.insert(*r, at);
                false
            });
            if replies.len() == before {
                break;
            }
        }
        for _ in replies {
            *out.skipped.entry("Reply".into()).or_default() += 1;
        }
    }
    out
}

/// A markup with a place: a mark on text that gives no lines is taken to cover its rectangle.
fn whole(mut m: Markup, rect: [f64; 4]) -> Option<Markup> {
    let full = match &mut m.shape {
        Shape::Highlight(v) | Shape::Underline(v) | Shape::Squiggly(v) | Shape::StrikeOut(v) => {
            if v.is_empty() {
                v.push(rect);
            }
            true
        }
        Shape::Ink(s) => s.iter().any(|s| !s.is_empty()),
        Shape::PressureInk(s) => s.iter().any(|s| !s.is_empty()),
        Shape::Polygon(p) => p.len() > 2,
        Shape::PolyLine(p) => p.len() > 1,
        _ => true,
    };
    full.then_some(m)
}

/// Another program's text box, which the editor doesn't draw again (it would lose its rich text and
/// fonts) but a record can stand for: its words, their colour and size, its frame and ground.
fn text_box(doc: &EditDoc, page: usize, a: &Dict, rect: [f64; 4]) -> Markup {
    let style = Style::of_pdf(string(doc, a, b"DS").as_deref(), string(doc, a, b"DA").as_deref());
    let shade = |c: [u8; 3]| c.map(|v| f64::from(v) / 255.0);
    let color = style.color.map_or([0.0; 3], shade);
    let width = doc.dget(a, b"BS").and_then(|b| b.as_dict().and_then(|b| number(doc, b, b"W"))).unwrap_or(1.0);
    let ground = doc.dget(a, b"C").and_then(|c| c.as_array().map(|c| c.iter().filter_map(|v| doc.resolve(v).as_f64()).collect::<Vec<_>>()));
    let fill_color = ground.and_then(|c| match c[..] {
        [g] => Some([g; 3]),
        [r, g, b] => Some([r, g, b]),
        _ => None,
    });
    let align = match number(doc, a, b"Q") {
        Some(q) if q >= 2.0 => Some(2),
        Some(q) if q >= 1.0 => Some(1),
        _ => None,
    };
    Markup {
        shape: Shape::FreeText {
            rect,
            size: style.size.unwrap_or(look::TEXT_SIZE),
            align,
            border_color: (width > 0.0).then(|| style.edge.map_or(color, shade)),
            fill_color,
            font: style.font.and_then(|f| StandardFont::from_name(&f)).map(reader_ops::edit::FontSpec::Standard),
            fit: false,
        },
        color,
        fill_color,
        opacity: number(doc, a, b"CA").unwrap_or(1.0),
        contents: string(doc, a, b"Contents"),
        author: string(doc, a, b"T"),
        turns: turned::kept(number(doc, a, b"Rotate").and_then(|r| Some(turned::of_rotate(r, PageGeom::of(doc, doc.page(page).ok()?).to_page()))).into_iter().collect()),
        ..Markup::default()
    }
}

/// The page's annotations the annotation file says aren't shown (`AnnotationFile::hidden`): each
/// with the page of `doc` it is on.
pub fn hidden_refs(doc: &EditDoc, names: &[&str]) -> Vec<(usize, Ref)> {
    let mut out = Vec::new();
    if names.is_empty() {
        return out;
    }
    let mut keys = Keys(HashSet::new());
    for page in 0..doc.pages().len() {
        for r in annots::refs(doc, page) {
            // The same ones in the same order as `read` names them.
            let Some(a) = doc.get_dict(r).filter(|a| annots::listed(doc, r) && !matches!(a.name(b"Subtype"), Some(b"Link" | b"Widget"))) else { continue };
            if names.contains(&keys.next(doc, r, &a).0.as_str()) {
                out.push((page, r));
            }
        }
    }
    out
}

/// The same in the PDF as it was opened, each by its place in its page's list (what
/// `reader_core::outline::PageAnnot::index` is).
pub fn hidden_places(doc: &Document, names: &[&str]) -> HashSet<(usize, usize)> {
    if names.is_empty() {
        return HashSet::new();
    }
    let Some(edit) = doc.engine_pdf().and_then(|p| reader_ops::edit::open_engine(p, None, None).ok()) else { return HashSet::new() };
    hidden_refs(&edit, names).into_iter().filter_map(|(page, r)| Some((page, annots::place(&edit, page, r)?))).collect()
}

/// The layer operation that takes them off the page, before the annotation file's are drawn.
pub(crate) fn hide_op(doc: &EditDoc, names: &[&str]) -> Option<Op> {
    let items = hidden_refs(doc, names);
    (!items.is_empty()).then_some(Op::DeleteAnnots { items })
}
