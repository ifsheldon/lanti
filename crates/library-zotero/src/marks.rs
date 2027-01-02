//! Zotero's annotations as the library's (spec 5.1, 5.3). Both keep places in PDF user space, so a
//! place is copied, not computed; the PDF is opened only for the words under a mark and around
//! them, written as this app's own marks have them. In a book Zotero keeps an EPUB CFI, which the book
//! is needed to make a place of; until it is there a mark keeps that ([`CFI`]), unlocated.

use crate::note::plain;
use crate::source::Annotation as Mark;
use lanti_library::annotate::{self, num, quads_json, rect_json};
use lanti_library::look::Passage;
use lanti_library::{Annotation, AnnotationFile, FileKind, Json, MarkKind, look};
use lanti_library_pdf::cfi::{Cfi, Written};
use lanti_library_pdf::markup::{set_turn, text_at};
use lanti_library_pdf::space::PageSpace;
use ref_formats::text::collapse_ws;
use reader_core::{DocLocation, Document};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

/// The line of an area's box, in points: Zotero's own.
const AREA_WIDTH: f64 = 2.0;
/// The size of text typed on a page that doesn't say its own.
const TEXT_SIZE: f64 = 14.0;
/// The field of a mark in a book that isn't on this computer: where Zotero has it.
const CFI: &str = "cfi";

/// An item's file, open to look up what marks on it are on.
pub enum Open {
    Pdf(Document),
    Book(Book),
}

impl Open {
    pub fn at(path: &Path) -> Option<Open> {
        match FileKind::of_name(path.to_str()?)? {
            FileKind::Pdf => Document::open(path).ok().map(Open::Pdf),
            FileKind::Epub => Written::open(path).map(|b| Open::Book(Book(b))),
        }
    }

    pub fn book(&self) -> Option<&Book> {
        if let Open::Book(b) = self { Some(b) } else { None }
    }

    /// The marks on `name`, this file, that came in when it wasn't there, given their places and words.
    pub fn anchor(&self, file: &mut AnnotationFile, name: &str) {
        match self {
            Open::Pdf(doc) => anchor(file, name, doc),
            Open::Book(b) => file.annotations.iter_mut().filter(|a| a.file() == Some(name)).for_each(|a| b.anchor(a)),
        }
    }
}

/// A book, with Zotero's places in it.
pub struct Book(Written);

impl Book {
    /// Where `at` is: in the book's own words, on which page (0-based), and of how many.
    pub fn location(&self, at: &Cfi) -> Option<(DocLocation, usize, usize)> {
        let (place, page) = self.0.text().location(self.0.place(at, "")?)?;
        Some((place, page, self.0.text().document().page_count()))
    }

    /// A mark with Zotero's place alone, given the library's. One that isn't found keeps it.
    fn anchor(&self, a: &mut Annotation) {
        let Some(at) = a.get(CFI).and_then(Json::as_str).and_then(Cfi::parse) else { return };
        let text = a.get("quote").and_then(Json::as_str).unwrap_or_default().to_string();
        let Some(place) = self.0.place(&at, &text) else { return };
        self.0.text().put(a, place);
        a.unset("unlocated");
        if !text.is_empty() && letters(&text) != letters(a.get("quote").and_then(Json::as_str).unwrap_or_default()) {
            a.set("original_text", Json::Str(text));
        }
    }
}

fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().map_or_default(|a| a.iter().filter_map(Value::as_f64).filter(|n| n.is_finite()).collect())
}

/// Rectangles `[x0, y0, x1, y1]`, each with its corners in order.
fn rects(v: Option<&Value>) -> Vec<[f64; 4]> {
    let all = v.and_then(Value::as_array).into_iter().flatten();
    all.filter_map(|r| <[f64; 4]>::try_from(numbers(r)).ok()).map(|[a, b, c, d]| [a.min(c), b.min(d), a.max(c), b.max(d)]).collect()
}

fn quad(r: &[f64; 4]) -> [f64; 8] {
    let [x0, y0, x1, y1] = *r;
    [x0, y0, x1, y0, x0, y1, x1, y1]
}

/// The letters and digits of `s`, for telling whether two readings of a passage are the same.
fn letters(s: &str) -> String {
    s.nfkc().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// A mark's comment: its words, and its tags as `#tag`, which the library's marks haven't got.
pub fn comment_of(m: &Mark) -> String {
    let mut c = plain(&m.comment);
    if !m.object.tags.is_empty() {
        let tags: Vec<String> = m.object.tags.iter().map(|t| format!("#{}", t.name.split_whitespace().collect::<Vec<_>>().join("_"))).collect();
        if !c.is_empty() {
            c.push('\n');
        }
        c.push_str(&tags.join(" "));
    }
    c
}

/// Whether a mark says anything: text, or a comment on it.
pub fn has_words(m: &Mark) -> bool {
    !m.text.trim().is_empty() || !comment_of(m).is_empty()
}

/// The words of `doc` under user-space places on `page` (0-based), with those around them.
fn words_at(doc: &Document, page: u64, places: &[Vec<f64>]) -> Option<Passage> {
    let page = usize::try_from(page).ok().filter(|p| *p < doc.page_count())?;
    text_at(&*doc.text_page(page).ok()?, &PageSpace::of(doc, page), places)
}

/// Give a mark on `page` (0-based) of `doc` the way its text runs there.
fn turn(a: &mut Annotation, doc: &Document, page: u64) {
    if let Some(page) = usize::try_from(page).ok().filter(|p| *p < doc.page_count())
        && let Ok(tp) = doc.text_page(page)
    {
        set_turn(a, &tp, &PageSpace::of(doc, page));
    }
}

/// Give a mark the words under it. `text`: what Zotero has for them, kept when it says something
/// else and is of this mark alone (`whole`), for the person can correct a mark's text there (a
/// scan's bad reading).
fn quote(a: &mut Annotation, words: Passage, text: &str, whole: bool) {
    if whole && !text.is_empty() && letters(text) != letters(&words.quote) {
        a.set("original_text", Json::Str(text.to_string()));
    }
    look::set_quote(a, words);
}

/// The marks on `name` that came in when it wasn't there, with Zotero's text alone or none, given
/// the words `doc`, that file, has under them.
fn anchor(file: &mut AnnotationFile, name: &str, doc: &Document) {
    let made: Vec<(Option<u64>, Option<Json>)> = file.annotations.iter().map(|a| (a.page(), a.get("created").cloned())).collect();
    for a in file.annotations.iter_mut().filter(|a| a.file() == Some(name) && a.get("before").is_none() && a.get("after").is_none()) {
        let quads = look::lists(a, "quads");
        let Some(page) = a.page().and_then(|p| p.checked_sub(1)).filter(|_| !quads.is_empty()) else { continue };
        let Some(words) = words_at(doc, page, &quads) else { continue };
        turn(a, doc, page);
        // One that goes on on the next page is two here, the text of both with the first.
        let goes_on = made.iter().any(|(p, at)| *p == Some(page + 2) && at.is_some() && at.as_ref() == a.get("created"));
        let text = a.get("quote").and_then(Json::as_str).unwrap_or_default().to_string();
        quote(a, words, &text, !goes_on);
    }
}

/// Writes the marks on one PDF or book into the item's annotation file.
pub struct Writer<'a> {
    pub file: &'a str,
    /// The file, when it is there and opens.
    pub on: Option<&'a Open>,
    /// A dry run goes without the words under the marks.
    pub dry: bool,
    /// Who made those that don't say.
    pub by: Option<&'a str>,
}

impl Writer<'_> {
    fn pdf(&self) -> Option<&Document> {
        if let Some(Open::Pdf(doc)) = self.on { Some(doc) } else { None }
    }

    /// The PDF, for the words under the marks.
    fn doc(&self) -> Option<&Document> {
        self.pdf().filter(|_| !self.dry)
    }

    /// `m`, on `page` (0-based), as a record without its place there; none when the PDF has no such
    /// page.
    fn base(&self, m: &Mark, page: u64, kind: MarkKind) -> Option<Annotation> {
        let number = page.checked_add(1)?;
        if self.pdf().is_some_and(|d| page >= d.page_count() as u64) {
            return None;
        }
        let mut a = self.look(m, kind);
        a.set("page", Json::num(number));
        Some(a)
    }

    /// `m` as a record that is nowhere yet.
    fn look(&self, m: &Mark, kind: MarkKind) -> Annotation {
        // As Zotero has it; one it doesn't say, or nobody can read, is the kind's yellow.
        let color = annotate::color_of(&m.color, kind).or_else(|_| annotate::color_of("yellow", kind)).unwrap_or_default();
        let mut a = Annotation::default();
        a.set("file", Json::Str(self.file.to_string()));
        a.set_kind(kind);
        a.set("color", Json::Str(color));
        if let Some(by) = Some(m.author.trim()).filter(|a| !a.is_empty()).or(self.by) {
            a.set("by", Json::Str(by.to_string()));
        }
        a.set("created", Json::Str(m.object.added.clone()));
        if m.object.modified != m.object.added && !m.object.modified.is_empty() {
            a.set("modified", Json::Str(m.object.modified.clone()));
        }
        a
    }

    /// `m`, in a book: its place from Zotero's, when the book is there.
    fn in_book(&self, m: &Mark, position: &Value) -> Option<Annotation> {
        let kind = match m.kind {
            1 => MarkKind::Highlight,
            5 => MarkKind::Underline,
            2 => MarkKind::Note,
            _ => return None,
        };
        let cfi = position.get("value").and_then(Value::as_str)?;
        let mut a = self.look(m, kind);
        a.set("chapter", Json::num(Cfi::parse(cfi)?.chapter()));
        a.set("at", Json::Arr(vec![Json::num(0), Json::num(0)]));
        a.set(CFI, Json::Str(cfi.to_string()));
        a.set("unlocated", Json::Bool(true));
        let text = collapse_ws(&m.text);
        if kind != MarkKind::Note && !text.is_empty() {
            a.set("quote", Json::Str(text));
        }
        if let Some(book) = self.on.and_then(Open::book).filter(|_| !self.dry) {
            book.anchor(&mut a);
        }
        Some(a)
    }

    /// The words under `rects` on `page` as the PDF has them, with those around them.
    fn words(&self, page: u64, rects: &[[f64; 4]]) -> Option<Passage> {
        words_at(self.doc()?, page, &rects.iter().map(|r| r.to_vec()).collect::<Vec<_>>())
    }

    /// A mark on text: on its page, and the rest of it on the next when it goes on there.
    fn on_text(&self, m: &Mark, page: u64, position: &Value, kind: MarkKind) -> Vec<Annotation> {
        let mut out = Vec::new();
        let parts = [(page, rects(position.get("rects"))), (page.saturating_add(1), rects(position.get("nextPageRects")))];
        let whole = parts.iter().filter(|(_, r)| !r.is_empty()).count() == 1;
        for (page, rects) in parts.iter().filter(|(_, r)| !r.is_empty()) {
            let Some(mut a) = self.base(m, *page, kind) else { continue };
            a.set("quads", quads_json(&rects.iter().map(quad).collect::<Vec<_>>()));
            if let Some(doc) = self.doc() {
                turn(&mut a, doc, *page);
            }
            let text = collapse_ws(&m.text);
            match self.words(*page, rects) {
                Some(words) => quote(&mut a, words, &text, whole),
                None if out.is_empty() && !text.is_empty() => a.set("quote", Json::Str(text)),
                None => {}
            }
            out.push(a);
        }
        out
    }

    /// `m` as the library's records, in no file yet (no `id`); none when it has no place.
    pub fn records(&self, m: &Mark) -> Vec<Annotation> {
        let Ok(position) = serde_json::from_str::<Value>(&m.position) else { return Vec::new() };
        let in_book = FileKind::of_name(self.file) == Some(FileKind::Epub);
        let page = position.get("pageIndex").and_then(Value::as_u64);
        let Some(page) = page.or_else(|| in_book.then_some(0)) else { return Vec::new() };
        let mut comment = comment_of(m);
        let mut out = match m.kind {
            _ if in_book => self.in_book(m, &position).into_iter().collect(),
            1 => self.on_text(m, page, &position, MarkKind::Highlight),
            5 => self.on_text(m, page, &position, MarkKind::Underline),
            2 | 3 | 6 => {
                let Some(r) = rects(position.get("rects")).first().copied() else { return Vec::new() };
                let (kind, own) = match m.kind {
                    2 => (MarkKind::Note, None),
                    3 => (MarkKind::Square, Some(("width", AREA_WIDTH))),
                    _ => (MarkKind::FreeText, Some(("size", position.get("fontSize").and_then(Value::as_f64).filter(|s| *s > 0.0).unwrap_or(TEXT_SIZE)))),
                };
                let Some(mut a) = self.base(m, page, kind) else { return Vec::new() };
                a.set("rect", rect_json(r));
                if let Some((field, v)) = own {
                    a.set(field, num(v));
                }
                vec![a]
            }
            4 => {
                let strokes: Vec<Json> = position.get("paths").and_then(Value::as_array).into_iter().flatten().map(numbers).filter(|p| p.len() >= 2).map(|p| Json::Arr(p.as_chunks::<2>().0.iter().flatten().map(|v| num(*v)).collect())).collect();
                if strokes.is_empty() {
                    return Vec::new();
                }
                let Some(mut a) = self.base(m, page, MarkKind::Ink) else { return Vec::new() };
                a.set("ink", Json::Arr(strokes));
                if let Some(w) = position.get("width").and_then(Value::as_f64) {
                    a.set("width", num(w));
                }
                vec![a]
            }
            _ => Vec::new(),
        };
        // The text typed on a page is Zotero's comment; an older one had it as the text.
        if m.kind == 6 && comment.is_empty() {
            comment = plain(&m.text);
        }
        if let Some(a) = out.first_mut()
            && !comment.is_empty()
        {
            a.set("comment", Json::Str(comment));
        }
        out
    }
}

/// Put records into `file`, each with an id no other there has.
pub fn insert(file: &mut AnnotationFile, records: Vec<Annotation>, seed: u64) {
    // Looked up in a set: 16,000 marks on one PDF took 9 s, each going through those before it.
    let mut taken: HashSet<String> = file.annotations.iter().filter_map(|a| a.id().map(str::to_string)).collect();
    for (i, mut a) in records.into_iter().enumerate() {
        let id = annotate::free_id(seed.wrapping_add(i as u64), |id| taken.contains(id));
        taken.insert(id.clone());
        a.set("id", Json::Str(id));
        file.insert(a);
    }
}

/// The marks on a file the library's annotation file has no places for (a web page), as a Markdown
/// note: each passage quoted, its comment under it, in Zotero's order.
pub fn as_markdown(title: &str, marks: &[&Mark]) -> String {
    let mut out = format!("# {title}\n");
    for m in marks {
        let text = collapse_ws(&m.text);
        let comment = comment_of(m);
        if text.is_empty() && comment.is_empty() {
            continue;
        }
        if !text.is_empty() {
            out.push_str("\n> ");
            out.push_str(&text);
            if !m.page_label.is_empty() {
                out.push_str(" (p. ");
                out.push_str(&m.page_label);
                out.push(')');
            }
            out.push('\n');
        }
        if !comment.is_empty() {
            out.push('\n');
            out.push_str(&comment);
            out.push('\n');
        }
    }
    out
}
