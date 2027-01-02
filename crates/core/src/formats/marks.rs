#![forbid(unsafe_code)]
//! Marks over the pages of a document that isn't a PDF. An editor of PDFs makes its annotations on
//! a sheet, a PDF of as many blank pages of the same sizes ([`crate::Document::sheet`]), and what it
//! made is laid over the document's own pages (`Document::with_overlay`): drawn on them, picked and
//! listed as a PDF's annotations are. The document itself isn't changed.

use crate::backend::{Backend, Overlay};
use crate::display::{ListOptions, PageList, PageListBuilder, Sink};
use crate::error::Result;
use crate::geom::Size;
use crate::hayro::HayroBackend;
use crate::outline::PageAnnot;
use hayro_interpret::hayro_syntax::Pdf;
use std::fmt::Write;
use std::sync::{Arc, Mutex, OnceLock};

/// A document's marks, and the sheet they are made on. None to begin with; the sheet is made when
/// it is first asked for.
#[derive(Default)]
pub(super) struct Marks {
    sheet: Arc<OnceLock<Option<HayroBackend>>>,
    over: Option<Over>,
}

struct Over {
    /// The sheet with the marks on it.
    marks: Box<dyn Backend>,
    /// Pages with their marks, as last drawn: a page's tiles are drawn one after another.
    lists: Mutex<Vec<(usize, u32, ListOptions, PageList)>>,
}

/// As many as the document keeps of its own.
const LISTS: usize = 4;

impl Marks {
    fn sheet(&self, sizes: impl FnOnce() -> Vec<Size>) -> Option<&HayroBackend> {
        self.sheet.get_or_init(|| HayroBackend::open(blank(&sizes()).into(), None).ok()).as_ref()
    }

    pub(super) fn pdf(&self, sizes: impl FnOnce() -> Vec<Size>) -> Option<Arc<Pdf>> {
        self.sheet(sizes)?.engine_pdf()
    }

    /// The same document with `overlay`, an edit of its sheet, over it in place of what was.
    pub(super) fn with(&self, sizes: impl FnOnce() -> Vec<Size>, overlay: Overlay) -> Option<Result<Marks>> {
        let marks = self.sheet(sizes)?.with_overlay(overlay)?;
        Some(marks.map(|marks| Marks { sheet: Arc::clone(&self.sheet), over: Some(Over { marks, lists: Mutex::default() }) }))
    }

    pub(super) fn annots(&self, page: usize) -> Vec<PageAnnot> {
        self.over.as_ref().map_or_else(Vec::new, |o| o.marks.annots(page))
    }

    pub(super) fn has_markup(&self, page: usize) -> bool {
        self.over.as_ref().is_some_and(|o| o.marks.has_markup(page))
    }

    /// `list`, the document's own page `page` at `scale`, with the marks on it. They are recorded in
    /// the colours the page was.
    pub(super) fn on(&self, list: PageList, page: usize, scale: f32, opts: ListOptions, max_bytes: usize) -> PageList {
        let Some(over) = self.over.as_ref().filter(|o| opts.annotations && o.marks.has_markup(page)) else { return list };
        let key = (page, scale.to_bits(), opts);
        let kept = || over.lists.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((.., hit)) = kept().iter().find(|(p, s, o, _)| (*p, *s, *o) == key) {
            return hit.clone();
        }
        let Some(marks) = over.marks.display_list(page, scale, ListOptions { theme: opts.theme.drawn(), ..opts }) else { return list };
        let (w, h) = list.size();
        let mut both = PageListBuilder::new(w, h, scale, list.theme(), max_bytes);
        list.replay(&mut both, None);
        both.reset_state();
        marks.replay(&mut both, None);
        let Some(both) = both.finish() else { return list };
        let mut kept = kept();
        kept.insert(0, (key.0, key.1, key.2, both.clone()));
        kept.truncate(LISTS);
        both
    }
}

/// A PDF of blank pages of these sizes. Each is an object of its own, for an editor tells pages
/// apart by them.
fn blank(sizes: &[Size]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut at = Vec::with_capacity(sizes.len() + 2);
    let mut object = |out: &mut String, body: &dyn Fn(&mut String)| {
        at.push(out.len());
        let _ = writeln!(out, "{} 0 obj", at.len());
        body(out);
        out.push_str("\nendobj\n");
    };
    object(&mut out, &|o| o.push_str("<</Type/Catalog/Pages 2 0 R>>"));
    object(&mut out, &|o| {
        let _ = write!(o, "<</Type/Pages/Count {}/Kids[", sizes.len());
        for i in 0..sizes.len() {
            let _ = write!(o, "{} 0 R ", i + 3);
        }
        o.push_str("]>>");
    });
    for s in sizes {
        object(&mut out, &|o| {
            let _ = write!(o, "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {} {}]>>", s.w, s.h);
        });
    }
    let xref = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", at.len() + 1);
    for a in &at {
        let _ = writeln!(out, "{a:010} 00000 n ");
    }
    let _ = write!(out, "trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{xref}\n%%EOF\n", at.len() + 1);
    out.into_bytes()
}
