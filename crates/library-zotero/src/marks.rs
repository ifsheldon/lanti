//! Zotero's annotations as the library's (spec 5.1). Both keep places in PDF user space, so a
//! place is copied, not computed; the PDF is opened only for the words under a mark and around
//! them, written as this app's own marks have them.
//!
//! What the library has no kind for keeps its place and its words: an area is drawn as its
//! outline (`ink`), text typed on a page is a note holding it.

use crate::note::plain;
use crate::source::Annotation as Mark;
use lanti_library::annotate::{self, COLORS, num, quads_json, rect_json};
use lanti_library::{Annotation, AnnotationFile, Json};
use lanti_library_pdf::markup::text_under;
use lanti_library_pdf::quote::{PageSpace, searchable};
use reader_core::Document;
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

/// Zotero's eight colours → ours, the nearest by eye; any other goes by its hue.
const ZOTERO: [(&str, &str); 8] = [("#ffd400", "yellow"), ("#ff6666", "red"), ("#5fb236", "green"), ("#2ea8e5", "blue"), ("#a28ae5", "purple"), ("#e56eee", "purple"), ("#f19837", "yellow"), ("#aaaaaa", "black")];
/// Those of them that are ours by another shade, and say nothing more by being kept.
const SAME: usize = 5;

fn color_of(hex: &str) -> (&'static str, bool) {
    let hex = hex.trim().to_ascii_lowercase();
    if let Some(i) = ZOTERO.iter().position(|(z, _)| *z == hex) {
        let name = ZOTERO.get(i).map_or("yellow", |(_, n)| n);
        return (COLORS.iter().find(|c| **c == name).copied().unwrap_or("yellow"), i < SAME);
    }
    let part = |i: usize| hex.get(1 + i * 2..3 + i * 2).and_then(|h| u8::from_str_radix(h, 16).ok()).map(f64::from);
    let (Some(r), Some(g), Some(b)) = (part(0), part(1), part(2)) else { return ("yellow", hex.is_empty()) };
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    if max - min < 40.0 {
        return ("black", false);
    }
    let d = max - min;
    let hue = if max <= r { ((g - b) / d).rem_euclid(6.0) } else if max <= g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 } * 60.0;
    let name = match hue {
        h if h < 20.0 => "red",
        h if h < 70.0 => "yellow",
        h if h < 170.0 => "green",
        h if h < 250.0 => "blue",
        h if h < 330.0 => "purple",
        _ => "red",
    };
    (name, false)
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
        let tags: Vec<String> = m.object.tags.iter().map(|(t, _)| format!("#{}", t.split_whitespace().collect::<Vec<_>>().join("_"))).collect();
        if !c.is_empty() {
            c.push('\n');
        }
        c.push_str(&tags.join(" "));
    }
    c
}

/// Writes the marks on one PDF into the item's annotation file.
pub struct Writer<'a> {
    pub file: &'a str,
    /// The PDF, when it is there and opens.
    pub doc: Option<&'a Document>,
    /// Who made those that don't say.
    pub by: Option<&'a str>,
}

impl Writer<'_> {
    fn base(&self, m: &Mark, page: u64, kind: &str) -> Annotation {
        let (color, same) = color_of(&m.color);
        let mut a = Annotation::default();
        a.set("file", Json::Str(self.file.to_string()));
        a.set("page", Json::num(page + 1));
        a.set("kind", Json::Str(kind.to_string()));
        a.set("color", Json::Str(color.to_string()));
        if !same {
            a.set("original_color", Json::Str(m.color.clone()));
        }
        if let Some(by) = Some(m.author.trim()).filter(|a| !a.is_empty()).or(self.by) {
            a.set("by", Json::Str(by.to_string()));
        }
        a.set("created", Json::Str(m.object.added.clone()));
        if m.object.modified != m.object.added && !m.object.modified.is_empty() {
            a.set("modified", Json::Str(m.object.modified.clone()));
        }
        a
    }

    /// The words under `rects` on `page` as the PDF has them, with those around them.
    fn words(&self, page: u64, rects: &[[f64; 4]]) -> Option<(String, String, String)> {
        let (doc, page) = (self.doc?, usize::try_from(page).ok()?);
        if page >= doc.page_count() {
            return None;
        }
        let space = PageSpace::of(doc, page);
        let on_page: Vec<[f64; 4]> = rects.iter().map(|r| space.rect(r)).collect();
        text_under(&*doc.text_page(page).ok()?, &on_page).filter(|(q, _, _)| searchable(q))
    }

    /// A mark on text: on its page, and the rest of it on the next when it goes on there.
    fn on_text(&self, m: &Mark, page: u64, position: &Value, kind: &str) -> Vec<Annotation> {
        let mut out = Vec::new();
        let parts = [(page, rects(position.get("rects"))), (page + 1, rects(position.get("nextPageRects")))];
        let whole = parts.iter().filter(|(_, r)| !r.is_empty()).count() == 1;
        for (page, rects) in parts.iter().filter(|(_, r)| !r.is_empty()) {
            let mut a = self.base(m, *page, kind);
            a.set("quads", quads_json(&rects.iter().map(quad).collect::<Vec<_>>()));
            let text = m.text.split_whitespace().collect::<Vec<_>>().join(" ");
            match self.words(*page, rects) {
                Some((quote, before, after)) => {
                    // The person can correct a mark's text in Zotero (a scan's bad reading).
                    if whole && !text.is_empty() && letters(&text) != letters(&quote) {
                        a.set("original_text", Json::Str(text));
                    }
                    a.set("quote", Json::Str(quote));
                    a.set("before", Json::Str(before));
                    a.set("after", Json::Str(after));
                }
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
        let Some(page) = position.get("pageIndex").and_then(Value::as_u64) else { return Vec::new() };
        let area = || rects(position.get("rects")).first().copied();
        let mut comment = comment_of(m);
        let mut out = match m.kind {
            1 => self.on_text(m, page, &position, "highlight"),
            5 => self.on_text(m, page, &position, "underline"),
            2 | 6 => area().map_or_default(|r| {
                let mut a = self.base(m, page, "note");
                a.set("rect", rect_json(r));
                vec![a]
            }),
            3 => area().map_or_default(|[x0, y0, x1, y1]| {
                let mut a = self.base(m, page, "ink");
                let outline = [x0, y0, x1, y0, x1, y1, x0, y1, x0, y0];
                a.set("ink", Json::Arr(vec![Json::Arr(outline.map(num).to_vec())]));
                vec![a]
            }),
            4 => {
                let strokes: Vec<Json> = position.get("paths").and_then(Value::as_array).into_iter().flatten().map(numbers).filter(|p| p.len() >= 2).map(|p| Json::Arr(p.as_chunks::<2>().0.iter().flatten().map(|v| num(*v)).collect())).collect();
                if strokes.is_empty() {
                    return Vec::new();
                }
                let mut a = self.base(m, page, "ink");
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
    for (i, mut a) in records.into_iter().enumerate() {
        let id = annotate::new_id(file, seed.wrapping_add(i as u64));
        a.set("id", Json::Str(id));
        file.insert(a);
    }
}

/// The marks on a file the library's annotation file has no places for (an EPUB, a web page), as
/// a Markdown note: each passage quoted, its comment under it, in Zotero's order.
pub fn as_markdown(title: &str, marks: &[&Mark]) -> String {
    let mut out = format!("# {title}\n");
    for m in marks {
        let text = m.text.split_whitespace().collect::<Vec<_>>().join(" ");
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
