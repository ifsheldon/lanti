//! A PDF's own annotations (another program's, or the ones Lanti drew in a copy it exported) as
//! records of the annotation file (spec 5.2): exported as XFDF, or brought into an item, whose
//! page then no longer shows them itself ([`hide_op`]).

use crate::markup::{self, record, space_of, text_at};
use crate::quote::PageSpace;
use lanti_library::xfdf::{self, Index, Style, close, iso_date, join_reply};
use lanti_library::{Annotation, AnnotationFile, Json, annotate, look};
use reader_core::Document;
use reader_ops::edit::annots::{self, Markup, Shape};
use reader_ops::edit::attachments::{AttachmentSpec, add_attachment, remove_attachment};
use reader_ops::edit::{EditDoc, Op, StandardFont};
use reader_ops::inspect::Inspector;
use reader_ops::pdf::{Dict, Obj, Ref};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

/// The name an exported PDF's XFDF is attached under, what it is known by again.
pub const EMBEDDED: &str = "annotations.xfdf";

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
        let (Ok(list), Some(space)) = (annots::list(doc, page), space_of(doc, page)) else { continue };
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
                    *out.skipped.entry(xfdf::UNSEEN.into()).or_default() += 1;
                }
                placed.insert(x.annot, None);
                continue;
            }
            let markup = x.markup.or_else(|| (x.subtype == "FreeText").then(|| text_box(doc, &a, x.rect))).and_then(|m| whole(m, x.rect));
            let Some(mut markup) = markup else {
                *out.skipped.entry(x.subtype).or_default() += 1;
                continue;
            };
            markup.contents = string(doc, &a, b"Contents");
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
                if xfdf::is_own_id(id) {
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
fn text_box(doc: &EditDoc, a: &Dict, rect: [f64; 4]) -> Markup {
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
pub fn hide_op(doc: &EditDoc, names: &[&str]) -> Option<Op> {
    let items = hidden_refs(doc, names);
    (!items.is_empty()).then_some(Op::DeleteAnnots { items })
}

fn index(own: &[Mark]) -> Index {
    Index::of(own.iter().map(|m| &m.record))
}

/// The keys of the page's annotations that `marks` are: what to hide once `marks` are in the
/// annotation file.
pub fn keys_of(own: &Own, marks: &[Annotation]) -> Vec<String> {
    let index = index(&own.marks);
    let them: BTreeSet<usize> = marks.iter().flat_map(|m| index.find(m)).collect();
    them.into_iter().filter_map(|at| own.marks.get(at)).map(|o| o.key.clone()).collect()
}

/// Fill in the text under each mark on text that came without it, from the attachment, and drop the
/// marks on pages it doesn't have: how many.
pub fn fill_quotes(doc: &Document, marks: &mut Vec<Annotation>) -> usize {
    let before = marks.len();
    marks.retain(|a| a.page().is_some_and(|p| p <= doc.page_count() as u64));
    let mut pages: HashMap<usize, Option<Arc<reader_core::TextPage>>> = HashMap::new();
    for a in marks.iter_mut().filter(|a| a.get("quote").is_none() && a.get("quads").is_some()) {
        let Some(page) = a.page().and_then(|p| usize::try_from(p).ok()).and_then(|p| p.checked_sub(1)) else { continue };
        let Some(tp) = pages.entry(page).or_insert_with(|| doc.text_page(page).ok()) else { continue };
        if let Some(words) = text_at(tp, &PageSpace::of(doc, page), &look::lists(a, "quads")) {
            look::set_quote(a, words);
        }
    }
    before - marks.len()
}

// ---- The XFDF in a PDF ----

/// `xml` as the attachment an exported PDF carries beside the marks drawn on its pages: those are
/// for people and any program, this has what a page has no place for (the quotes, the ids).
pub fn attachment(xml: String) -> AttachmentSpec {
    AttachmentSpec {
        name: EMBEDDED.to_string(),
        bytes: Arc::new(xml.into_bytes()),
        mime: Some("application/vnd.adobe.xfdf".into()),
        description: Some("The annotations, with the text they mark".into()),
        relationship: Some("Supplement".into()),
        page: None,
        rect: None,
    }
}

/// The XFDF an exported PDF carries, if it does.
pub fn embedded(pdf: &Inspector) -> Option<Result<xfdf::Read, String>> {
    let at = pdf.attachments().into_iter().find(|a| a.page.is_none() && a.filename == EMBEDDED)?;
    let bytes = pdf.attachment_bytes(at.index);
    Some(bytes.map_err(|e| e.message).and_then(|b| xfdf::read_bytes(&b).map_err(|e| e.message)))
}

/// Where a PDF's marks are taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The XFDF in it.
    Embedded,
    /// What its pages show.
    Pages,
}

/// The marks a PDF or an XFDF file brings, and what of it they leave out.
#[derive(Debug)]
pub struct Brought {
    pub marks: Vec<Annotation>,
    pub source: Source,
    /// Marks on the pages that the XFDF, taken here, doesn't have: they were the PDF's own before it
    /// was exported, or were added since. They stay on the pages, so it isn't a difference to ask
    /// about.
    pub pages_only: usize,
    pub skipped: BTreeMap<String, usize>,
    /// Why the XFDF in it doesn't read, when it doesn't: it is as if there were none.
    pub unread: Option<String>,
}

impl From<xfdf::Read> for Brought {
    fn from(x: xfdf::Read) -> Brought {
        Brought { marks: x.marks, source: Source::Embedded, pages_only: 0, skipped: x.skipped, unread: None }
    }
}

/// It has both an XFDF and marks on its pages, and another program changed or deleted some of the
/// latter: how many, and it's the person's to say which to take.
#[derive(Debug)]
pub struct Differs(pub usize);

/// The marks of the PDF `doc` and `pdf` are: those of the XFDF in it when it has one and the pages show the same, else
/// the pages', each with what the XFDF knows of the ones that weren't changed. `hidden` are left
/// out; `from` picks when they differ.
pub fn bring(doc: &EditDoc, pdf: &Inspector, hidden: &[&str], from: Option<Source>) -> Result<Brought, Differs> {
    let mut own = read(doc, &[]);
    let (known, shown): (Vec<Mark>, Vec<Mark>) = own.marks.into_iter().partition(|m| hidden.contains(&m.key.as_str()));
    own.marks = shown;
    let mut x = match embedded(pdf) {
        Some(Ok(x)) => x,
        Some(Err(why)) => return Ok(Brought { unread: Some(why), ..pages(own, &[]) }),
        None => return Ok(pages(own, &[])),
    };
    let known = index(&known);
    x.marks.retain(|a| known.find(a).is_empty());
    // All of it brought in before: what is asked for now is the rest.
    if x.marks.is_empty() && from.is_none() {
        return Ok(pages(own, &[]));
    }
    let on_pages = index(&own.marks);
    let mut in_xfdf = HashSet::new();
    let mut differ = 0;
    for a in &x.marks {
        let same = on_pages.find(a);
        differ += usize::from(!same.iter().filter_map(|at| own.marks.get(*at)).any(|m| looks_same(a, &m.record)));
        in_xfdf.extend(same);
    }
    match from {
        Some(Source::Pages) => Ok(pages(own, &x.marks)),
        None if differ > 0 => Err(Differs(differ)),
        _ => Ok(Brought { pages_only: own.marks.len() - in_xfdf.len(), ..Brought::from(x) }),
    }
}

/// What the pages have, each with what `known`, the XFDF, has of it when it wasn't changed.
fn pages(own: Own, known: &[Annotation]) -> Brought {
    let index = index(&own.marks);
    let mut marks: Vec<Annotation> = own.marks.into_iter().map(|m| m.record).collect();
    let mut taken = HashSet::new();
    for k in known {
        for at in index.find(k) {
            if let Some(m) = marks.get_mut(at).filter(|m| !taken.contains(&at) && looks_same(k, m)) {
                *m = k.clone();
                taken.insert(at);
            }
        }
    }
    Brought { marks, source: Source::Pages, pages_only: 0, skipped: own.skipped, unread: None }
}

/// Whether a mark drawn from a record still is as the record has it: where it is, its colours and
/// its words. The rest (a font this computer doesn't have) may be drawn otherwise than recorded
/// without anyone having changed it.
fn looks_same(a: &Annotation, b: &Annotation) -> bool {
    a.kind() == b.kind()
        && a.page() == b.page()
        && ["rect", "quads", "ink", "line", "points", "color", "fill", "width", "comment"].iter().all(|k| match (a.get(k), b.get(k)) {
            (Some(Json::Str(x)), Some(Json::Str(y))) if *k == "comment" => x.trim() == y.trim(),
            (Some(x), Some(y)) => close(x, y),
            (None, None) => true,
            _ => false,
        })
}

// ---- Into an item, and out of it ----

/// What bringing marks into an item's annotation file did.
#[derive(Debug)]
pub struct Imported {
    pub merged: xfdf::Merged,
    /// Marks on pages the attachment doesn't have.
    pub no_page: usize,
    /// As in [`Brought`], for who asked to be told.
    pub pages_only: usize,
    pub skipped: BTreeMap<String, usize>,
    pub unread: Option<String>,
    /// The attachment's own annotations that are no longer shown, being in the file now.
    pub hidden: usize,
}

/// Put the marks `b` brings in the annotation file of the item at `item_dir`, on its attachment `file`: `doc` and
/// `edit`, the attachment as it is on disk, give the text under those that came without it and the
/// annotations of its own that are among them, which stop being shown. Nothing is written with
/// `dry_run`.
pub fn import(item_dir: &Path, file: &str, (doc, edit): (&Document, &EditDoc), b: Brought, dry_run: bool) -> lanti_library::Result<Imported> {
    let Brought { mut marks, pages_only, skipped, unread, .. } = b;
    let before = annotate::read(item_dir)?;
    let no_page = fill_quotes(doc, &mut marks);
    let hidden = keys_of(&read(edit, &before.hidden(file)), &marks);
    let merged = xfdf::merge(item_dir, file, marks, &hidden, dry_run)?;
    Ok(Imported { merged, no_page, pages_only, skipped, unread, hidden: hidden.len() })
}

/// What [`draw_on`] put on the pages.
#[derive(Debug, Default)]
pub struct DrawnOn {
    pub drawn: usize,
    pub unlocated: usize,
    /// Of a kind that isn't drawn, or that couldn't be.
    pub skipped: usize,
}

/// Draw an item's annotations on `doc`, its attachment, for a copy to send: the marks of the
/// annotation file on `file`, in place of those of the page's own they were made from; with
/// `embed`, their XFDF attached too.
pub fn draw_on(doc: &mut EditDoc, annotations: &AnnotationFile, file: &str, embed: bool) -> reader_core::Result<DrawnOn> {
    let mut marks = Vec::new();
    for (id, op) in markup::layer_ops(doc, &annotations.annotations, file, &annotations.hidden(file)) {
        // The first, with no id, takes the page's own off.
        if id.is_empty() { drop(doc.apply(op)?) } else { marks.push((id, op)) }
    }
    // Together: `apply` copies everything changed so far before each, 2.5 s for 2,000 marks. A
    // batch is all or nothing, so with one that can't be drawn they go one by one, without it.
    if doc.apply_batch(marks.iter().map(|(_, op)| op.clone()).collect()).is_err() {
        marks.retain(|(_, op)| doc.apply(op.clone()).is_ok());
    }
    let drawn: HashSet<&str> = marks.iter().map(|(id, _)| id.as_str()).collect();
    let mut out = DrawnOn::default();
    for a in annotations.annotations.iter().filter(|a| a.file() == Some(file)) {
        let n = if a.unlocated() {
            &mut out.unlocated
        } else if a.id().is_some_and(|id| drawn.contains(id)) {
            &mut out.drawn
        } else {
            &mut out.skipped
        };
        *n += 1;
    }
    // One from whoever sent the attachment would say what its pages no longer show.
    remove_attachment(doc, EMBEDDED)?;
    if embed {
        add_attachment(doc, &attachment(xfdf::write(&annotations.annotations, file).xml))?;
    }
    Ok(out)
}
