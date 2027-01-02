//! Marks between an item and a PDF: the pages' own and the XFDF a PDF of ours carries brought into
//! an annotation file, and an annotation file's drawn on a copy to send (spec 5.2).

use crate::book_marks::BookText;
use crate::markup::{Layer, set_turn, text_at};
use crate::own::{Mark, Own, read};
use crate::space::PageSpace;
use crate::{ocr, of_engine};
use lanti_library::incoming::{self, BroughtIn, Index, close_in};
use lanti_library::{Annotation, AnnotationFile, Error, ErrorKind, Json, Result, Run, annotate, look, xfdf};
use reader_core::{CancelToken, Document};
use reader_ops::convert::{self, ConvertOptions};
use reader_ops::edit::attachments::{AttachmentSpec, add_attachment, remove_attachment};
use reader_ops::edit::{EditDoc, open_engine};
use reader_ops::inspect::Inspector;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

/// The name an exported PDF's XFDF is attached under, what it is known by again.
const EMBEDDED: &str = "annotations.xfdf";

fn index(own: &[Mark]) -> Index {
    Index::of(own.iter().map(|m| &m.record))
}

/// The keys of the page's annotations that `marks` are: what to hide once `marks` are in the
/// annotation file.
fn keys_of(own: &Own, marks: &[Annotation]) -> Vec<String> {
    let index = index(&own.marks);
    let them: BTreeSet<usize> = marks.iter().flat_map(|m| index.find(m)).collect();
    them.into_iter().filter_map(|at| own.marks.get(at)).map(|o| o.key.clone()).collect()
}

/// Fill in the text under each mark on text that came without it, from the attachment, and drop the
/// marks on pages it doesn't have: how many.
fn fill_quotes(doc: &Document, marks: &mut Vec<Annotation>) -> usize {
    let before = marks.len();
    marks.retain(|a| a.page().is_some_and(|p| p <= doc.page_count() as u64));
    let mut pages: HashMap<usize, Option<Arc<reader_core::TextPage>>> = HashMap::new();
    for a in marks.iter_mut().filter(|a| a.get("quote").is_none() && a.get("quads").is_some()) {
        let Some(page) = a.page().and_then(|p| usize::try_from(p).ok()).and_then(|p| p.checked_sub(1)) else { continue };
        let Some(tp) = pages.entry(page).or_insert_with(|| doc.text_page(page).ok()) else { continue };
        let space = PageSpace::of(doc, page);
        if let Some(p) = text_at(tp, &space, &look::lists(a, "quads")) {
            look::set_quote(a, p);
        }
        if a.get("turn").is_none() {
            set_turn(a, tp, &space);
        }
    }
    before - marks.len()
}

/// `xml` as the attachment an exported PDF carries beside the marks drawn on its pages: those are
/// for people and any program, this has what a page has no place for (the quotes, the ids).
fn attachment(xml: String) -> AttachmentSpec {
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

/// A PDF open for its marks: the text under them, its pages' annotations, and the XFDF in it.
pub struct Pdf {
    doc: Document,
    edit: EditDoc,
}

impl Pdf {
    pub fn open(path: &Path, password: Option<&str>) -> Result<Pdf> {
        let doc = Document::open_with_password(path, password).map_err(|e| of_engine(e).at(path))?;
        Pdf::of(&doc, password).map_err(|e| e.at(path))
    }

    /// The attachment `file` of the item at `dir`, with what was recognised on its scanned pages:
    /// a mark brought onto one gets its text from that. When that can't be read, the marks come
    /// without it: opening the PDF is where the person hears of it.
    pub fn attachment(dir: &Path, file: &str, password: Option<&str>) -> Result<Pdf> {
        let path = dir.join(file);
        let doc = Document::open_with_password(&path, password).map_err(|e| of_engine(e).at(&path))?;
        drop(ocr::apply(&doc, dir, file));
        Pdf::of(&doc, password).map_err(|e| e.at(path))
    }

    /// One that is open already, with this password. What was recognised on its scanned pages
    /// (`ocr::apply`) is there for the marks on them when `doc` has it.
    pub fn of(doc: &Document, password: Option<&str>) -> Result<Pdf> {
        let engine = doc.engine_pdf().ok_or_else(|| Error::new(ErrorKind::Unsupported, "its annotations can't be read here"))?;
        let edit = open_engine(engine, password, None).map_err(of_engine)?;
        Ok(Pdf { doc: doc.clone(), edit })
    }

    /// The XFDF an exported PDF carries, if it does.
    pub fn embedded(&self) -> Option<Result<xfdf::Read>> {
        let pdf = self.doc.engine_pdf().map(Inspector::from_engine)?;
        let at = pdf.attachments().into_iter().find(|a| a.page.is_none() && a.filename == EMBEDDED)?;
        let bytes = pdf.attachment_bytes(at.index);
        Some(bytes.map_err(of_engine).and_then(|b| xfdf::read_bytes(&b)))
    }

    /// Its marks: those of the XFDF in it when it has one and the pages show the same, else the
    /// pages', each with what the XFDF knows of the ones that weren't changed. `hidden` are left out
    /// (`AnnotationFile::hidden`, for an item's own attachment); `from` picks when they differ.
    pub fn bring(&self, hidden: &[&str], from: Option<Source>) -> std::result::Result<Brought, Differs> {
        let mut own = read(&self.edit, &[]);
        let (known, shown): (Vec<Mark>, Vec<Mark>) = own.marks.into_iter().partition(|m| hidden.contains(&m.key.as_str()));
        own.marks = shown;
        let mut x = match self.embedded() {
            Some(Ok(x)) => x,
            Some(Err(e)) => return Ok(Brought { unread: Some(e.message), ..pages(own, &[]) }),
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
    a.kind_word() == b.kind_word()
        && a.page() == b.page()
        && ["rect", "quads", "ink", "line", "points", "color", "fill", "width", "comment"].iter().all(|k| match (a.get(k), b.get(k)) {
            (Some(Json::Str(x)), Some(Json::Str(y))) if *k == "comment" => x.trim() == y.trim(),
            (Some(x), Some(y)) => close_in(a.kind(), k, x, y),
            (None, None) => true,
            _ => false,
        })
}

/// What bringing marks into an item's annotation file did.
#[derive(Debug)]
pub struct Imported {
    pub marks: BroughtIn,
    /// Marks on pages the attachment doesn't have.
    pub no_page: usize,
    /// As in [`Brought`], for who asked to be told.
    pub pages_only: usize,
    pub skipped: BTreeMap<String, usize>,
    pub unread: Option<String>,
    /// The attachment's own annotations that are no longer shown, being in the file now.
    pub hidden: usize,
}

/// Put the marks `b` brings in the annotation file of the item at `item_dir`, on its attachment `file`: `pdf`,
/// that attachment as it is on disk, gives the text under those that came without it and the
/// annotations of its own that are among them, which stop being shown.
pub fn import(item_dir: &Path, file: &str, pdf: &Pdf, b: Brought, run: Run) -> Result<Imported> {
    let Brought { mut marks, pages_only, skipped, unread, .. } = b;
    let before = annotate::read(item_dir)?;
    let no_page = fill_quotes(&pdf.doc, &mut marks);
    let hidden = keys_of(&read(&pdf.edit, &before.hidden(file)), &marks);
    let marks = incoming::bring_in(item_dir, file, marks, &hidden, run)?;
    Ok(Imported { marks, no_page, pages_only, skipped, unread, hidden: hidden.len() })
}

/// Whether a copy to send carries its annotations' XFDF beside the marks drawn on its pages: with
/// that, another Lanti has them back as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Xfdf {
    Attach,
    LeaveOut,
}

/// What [`draw_on`] put on the pages.
#[derive(Debug, Default)]
pub struct DrawnOn {
    pub drawn: usize,
    pub unlocated: usize,
    /// Of a kind that isn't drawn, or that couldn't be.
    pub skipped: usize,
}

/// A book as a PDF of the pages it is laid out on, with the item's annotations on it, for a copy to
/// send. The XFDF has no place for a mark in a book, so there is none in it.
pub fn book_as_pdf(text: &BookText, annotations: &AnnotationFile, file: &str) -> Result<(EditDoc, DrawnOn)> {
    let bytes = convert::to_pdf(text.document(), &ConvertOptions::default(), &CancelToken::new()).map_err(of_engine)?;
    let mut doc = reader_ops::edit::open(Arc::new(reader_ops::Bytes::Owned(bytes)), None, None).map_err(of_engine)?;
    let pieces = text.on_pages(&annotations.annotations, file);
    let marks = Layer::of(&doc, &pieces, file, &[]).marks;
    doc.apply_batch(marks.iter().map(|m| m.op.clone()).collect()).map_err(of_engine)?;
    let drawn: HashSet<&str> = marks.iter().map(|m| m.id.as_str()).collect();
    let all = || annotations.annotations.iter().filter(|a| a.file() == Some(file));
    let unlocated = all().filter(|a| a.unlocated()).count();
    let out = DrawnOn { drawn: drawn.len(), unlocated, skipped: all().count() - unlocated - drawn.len() };
    Ok((doc, out))
}

/// Draw an item's annotations on `doc`, its attachment, for a copy to send: the marks of the
/// annotation file on `file`, in place of those of the page's own they were made from.
pub fn draw_on(doc: &mut EditDoc, annotations: &AnnotationFile, file: &str, with: Xfdf) -> reader_core::Result<DrawnOn> {
    let Layer { hide, mut marks } = Layer::of(doc, &annotations.annotations, file, &annotations.hidden(file));
    if let Some(op) = hide {
        doc.apply(op)?;
    }
    // Together: `apply` copies everything changed so far before each, 2.5 s for 2,000 marks. A
    // batch is all or nothing, so with one that can't be drawn they go one by one, without it.
    if doc.apply_batch(marks.iter().map(|m| m.op.clone()).collect()).is_err() {
        marks.retain(|m| doc.apply(m.op.clone()).is_ok());
    }
    let drawn: HashSet<&str> = marks.iter().map(|m| m.id.as_str()).collect();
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
    if with == Xfdf::Attach {
        add_attachment(doc, &attachment(xfdf::write(&annotations.annotations, file).xml))?;
    }
    Ok(out)
}
