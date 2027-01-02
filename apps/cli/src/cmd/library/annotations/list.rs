//! `annotations @KEY`: the item's annotation file's together with the PDF's own (read-only).

use super::annotation_value;
use super::draw::unreadable_note;
use crate::Global;
use crate::cmd::library::common::warn;
use crate::cmd::library::item_ref::{self, ItemRef};
use crate::cmd::library::schema;
use crate::input::Input;
use crate::out::{Fail, line, note, print_json};
use lanti_library::item::ANNOTATION_FILE;
use lanti_library::{Annotation, Json, MarkKind, annotate};
use lanti_library_pdf::book_marks::{self, BookText, Place};
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeSet;

/// One annotation in `annotations @KEY`.
#[derive(Serialize, JsonSchema)]
pub struct ListedAnnotation {
    /// `library` (the item's annotation.jsonc) or `pdf` (the PDF's own, read-only: spec 5).
    source: &'static str,
    /// 1-based. In a book (EPUB), the page `text` and `render` have it on.
    page: usize,
    /// In a book: the chapter, from 1 in the reading order.
    #[serde(skip_serializing_if = "Option::is_none")]
    chapter: Option<u64>,
    /// The library's `kind` (highlight, underline, strikeout, note, ink...) or the PDF's subtype.
    kind: String,
    /// The library's `id`, or the PDF object's (`"12 0"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    /// The marked text: the library's `quote`, or the text under a PDF text mark.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    /// The library's `comment`, or the PDF annotation's contents.
    #[serde(skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
    /// The library's `by`, or the PDF annotation's author.
    #[serde(skip_serializing_if = "Option::is_none")]
    by: Option<String>,
    read_only: bool,
    /// The library's annotation couldn't be found again in a new version of the file.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unlocated: bool,
    /// The whole record: the line from annotation.jsonc (PDF user space), or `annotations`'
    /// record of the PDF's annotation (page space, as `reader.annotations/1`).
    record: serde_json::Value,
}

/// `lanti.lib-annotations/1`
#[derive(Serialize, JsonSchema)]
pub struct LibAnnotationsDoc {
    schema: String,
    key: String,
    /// The attachment (its file name in the item folder) and its path.
    file: String,
    path: String,
    annotation_file: String,
    /// Why the annotation file's are left out: it doesn't read, or is a newer version's. The
    /// PDF's own are still listed.
    #[serde(skip_serializing_if = "Option::is_none")]
    annotation_error: Option<String>,
    count: usize,
    /// By page; on a page the library's first, each source in its own order.
    annotations: Vec<ListedAnnotation>,
}

/// The page of a book an annotation is on, from 1: of one that isn't found, where it was counted to.
fn page_in(book: &BookText, a: &Annotation) -> usize {
    book.find(a).or_else(|| Place::of(a)).and_then(|p| book.page_of(p)).map_or(1, |p| p + 1)
}

/// `annotations` on one input that is a library attachment (`@KEY`, or its path, as each input
/// is resolved): `None` for any other, which `annotations` lists as before. Each of several inputs
/// is looked at on its own, so `annotations @a @b plain.pdf` lists both items' files.
pub fn annotations(input: &Input, a: &crate::cmd::inspect::AnnotationsArgs, g: &Global) -> Option<Result<(), Fail>> {
    if input.name == "-" {
        return None;
    }
    let r = item_ref::item_ref(&input.name)?;
    Some(r.and_then(|r| list(&r, input, a, g)))
}

fn list(r: &ItemRef, input: &Input, a: &crate::cmd::inspect::AnnotationsArgs, g: &Global) -> Result<(), Fail> {
    let pages = a.common.pages(input)?;
    let wanted: BTreeSet<usize> = pages.iter().copied().collect();
    // A file that doesn't read (or is a newer version's) is said, and the PDF's own are still
    // listed (spec 6).
    let (file, annotation_error) = match annotate::read(&r.item.dir) {
        Ok(f) => (f, None),
        Err(e) => {
            let msg = unreadable_note(e);
            warn(&msg);
            (lanti_library::AnnotationFile::new(), Some(msg))
        }
    };
    let mut out: Vec<ListedAnnotation> = Vec::new();
    let s = |a: &Annotation, k: &str| a.get(k).and_then(Json::as_str).map(str::to_string);
    let book = input.doc()?;
    let settled = crate::input::settle_ref(book)?;
    let book = book_marks::by_text(book).then(|| BookText::of(settled.as_ref().unwrap_or(book)));
    for x in file.annotations.iter().filter(|x| x.file() == Some(r.file.as_str())) {
        let page = match &book {
            Some(book) => page_in(book, x),
            None => usize::try_from(x.page().unwrap_or(0)).unwrap_or(usize::MAX),
        };
        if !wanted.contains(&page.wrapping_sub(1)) {
            continue;
        }
        let kind = x.kind_word().to_string();
        if !a.types.is_empty() && !a.types.iter().any(|t| t.eq_ignore_ascii_case(&kind)) {
            continue;
        }
        out.push(ListedAnnotation { source: "library", page, chapter: x.chapter(), kind, id: s(x, "id"), text: s(x, "quote"), comment: s(x, "comment"), by: s(x, "by"), read_only: false, unlocated: x.unlocated(), record: annotation_value(x) });
    }
    // A book has none of its own.
    let insp = if book.is_none() { Some(input.inspector()?) } else { None };
    // Those the file has are listed from there.
    let names = file.hidden(&r.file);
    let hidden: BTreeSet<String> = if names.is_empty() {
        BTreeSet::new()
    } else {
        let edit = crate::cmd::edit::open(input, a.common.password.get()?)?;
        lanti_library_pdf::own::hidden_refs(&edit, &names).into_iter().map(|(_, r)| format!("{} {}", r.num, r.gn)).collect()
    };
    for (insp, &p) in insp.iter().flat_map(|i| pages.iter().map(move |p| (i, p))) {
        for mut x in insp.annotations(p)? {
            if x.id.as_ref().is_some_and(|id| hidden.contains(id)) {
                continue;
            }
            if !a.types.is_empty() && !a.types.iter().any(|t| t.eq_ignore_ascii_case(&x.subtype)) {
                continue;
            }
            // An item's listing is its marks: a paper's hundred links, its form fields and the
            // popups that hold notes' text are left out unless --type names them.
            if (a.markup_only || a.types.is_empty()) && matches!(x.subtype.as_str(), "Widget" | "Popup" | "Link") {
                continue;
            }
            if MarkKind::of_subtype(&x.subtype).is_some_and(MarkKind::on_text) {
                let areas: Vec<[f32; 4]> = if x.quads.is_empty() {
                    vec![x.rect]
                } else {
                    x.quads
                        .iter()
                        .map(|q| {
                            let (xs, ys) = (q.map(|p| p[0]), q.map(|p| p[1]));
                            [xs.iter().copied().fold(f32::INFINITY, f32::min), ys.iter().copied().fold(f32::INFINITY, f32::min), xs.iter().copied().fold(f32::NEG_INFINITY, f32::max), ys.iter().copied().fold(f32::NEG_INFINITY, f32::max)]
                        })
                        .collect()
                };
                x.text = crate::cmd::inspect::text_under(input, p, &areas);
            }
            if a.no_raw {
                x.raw = serde_json::Value::Null;
            }
            out.push(ListedAnnotation {
                source: "pdf",
                page: p + 1,
                chapter: None,
                kind: x.subtype.clone(),
                id: x.id.clone(),
                text: x.text.clone(),
                comment: x.contents.clone(),
                by: x.author.clone(),
                read_only: true,
                unlocated: false,
                record: serde_json::to_value(&x).unwrap_or_default(),
            });
        }
    }
    // Stable: each source keeps its own order (the file's by position, the PDF's by /Annots).
    out.sort_by_key(|x| (x.page, x.source != "library"));
    let doc = LibAnnotationsDoc {
        schema: schema("lib-annotations"),
        key: r.item.key.clone(),
        file: r.file.clone(),
        path: r.path.to_string_lossy().into_owned(),
        annotation_file: r.item.dir.join(ANNOTATION_FILE).to_string_lossy().into_owned(),
        annotation_error,
        count: out.len(),
        annotations: out,
    };
    if g.json {
        return print_json(&doc);
    }
    for x in &doc.annotations {
        let who = x.by.as_deref().map_or_default(|b| format!(" ({b})"));
        let text = x.text.as_deref().map_or_default(|t| format!(" \"{t}\""));
        let comment = x.comment.as_deref().map_or_default(|c| format!(" — {c}"));
        let flag = if x.unlocated { " [unlocated]" } else { "" };
        line(format!("page {:<3} {:<7} {:<10} {}{who}{text}{comment}{flag}", x.page, x.source, x.kind, x.id.as_deref().unwrap_or("")))?;
    }
    if doc.annotations.is_empty() && doc.annotation_error.is_none() {
        note("no annotations");
    }
    Ok(())
}
