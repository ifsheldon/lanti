//! The annotations the PDF itself has: listed read-only after the file's, and never changed.

use crate::library::backend::jobs::Job;
use super::{Own, mode, mode_mut};
use crate::app::App;
use lanti_library_pdf::own;
use reader_ops::edit::EditDoc;
use reader_ops::pdf::Ref;
use std::collections::HashSet;
use std::sync::Arc;

/// The PDF's own annotations, by page, once read (`poll` reads them when the list first shows).
pub fn own(s: &App, i: usize) -> Option<Arc<[Own]>> {
    mode(s, i)?.own.clone()
}

/// Whether the PDF has annotations of its own to copy; false until that's known.
pub fn has_own(s: &App, i: usize) -> bool {
    mode(s, i).is_some_and(|m| m.has_own)
}

/// `work` on a thread, on the PDF as it was opened and the places of those of its annotations that
/// aren't shown.
fn on_pdf<T: Send + 'static>(s: &App, i: usize, name: &str, work: impl FnOnce(&reader_core::Document, &HashSet<(usize, usize)>) -> T + Send + 'static) -> Option<Job<T>> {
    let tab = s.tabs.get(i)?;
    let base = tab.edit.editor.as_ref().map(|e| e.base.clone()).or_else(|| tab.doc.clone())?;
    let hidden: Vec<String> = mode(s, i)?.shown.hidden.to_vec();
    Some(Job::spawn(name, move || work(&base, &own::hidden_places(&base, &hidden.iter().map(String::as_str).collect::<Vec<_>>()))))
}

/// Whether the list shows it: not a link, a form field, a reply or something that plays.
fn listed(a: &reader_core::outline::PageAnnot) -> bool {
    a.reply_to.is_none() && !a.is_media() && !matches!(a.subtype.as_str(), "Link" | "Widget" | "Popup")
}

/// Look for the PDF's own annotations on a thread (`has_own`).
pub(super) fn look_for_own(s: &mut App, i: usize) {
    let any = on_pdf(s, i, "library-own-annotations", |base, hidden| {
        // `has_markup` first: it is cheap, and most pages have none.
        (0..base.page_count()).any(|p| base.has_markup(p) && base.annots(p).iter().any(|a| !hidden.contains(&(p, a.index)) && listed(a)))
    });
    if let Some(m) = mode_mut(s, i) {
        m.any_own = any;
    }
}

/// Read the PDF's own annotations for the list, on a thread: each one's page is read for its text.
pub(super) fn read_own(s: &mut App, i: usize) {
    let read = on_pdf(s, i, "library-read-own-annotations", |base, hidden| {
        let mut out = Vec::new();
        for p in 0..base.page_count() {
            let list = base.annots(p);
            let shown: Vec<_> = list.iter().filter(|a| !hidden.contains(&(p, a.index)) && listed(a)).cloned().collect();
            if shown.is_empty() {
                continue;
            }
            let tp = shown.iter().any(reader_core::outline::PageAnnot::text_mark).then(|| base.text_page(p).ok()).flatten();
            out.extend(shown.into_iter().map(|a| Own { page: p, quote: tp.as_ref().and_then(|tp| reader_core::notes::quote(tp, &a)), annot: a }));
        }
        Arc::from(out)
    });
    if let Some(m) = mode_mut(s, i) {
        m.reading_own = read;
    }
}

/// What `look_for_own` found, once it's in.
pub(super) fn take_any(s: &mut App, i: usize) {
    let Some(m) = mode_mut(s, i) else { return };
    match m.any_own.as_ref().and_then(Job::poll) {
        Some(Ok(any)) => m.has_own = any,
        Some(Err(e)) => tracing::warn!("couldn't look for the PDF's own annotations: {e}"),
        None => {}
    }
}

/// What `read_own` read, once it's in. True when it just came.
pub(super) fn take_own(s: &mut App, i: usize) -> bool {
    let Some(m) = mode_mut(s, i) else { return false };
    let Some(read) = m.reading_own.as_ref().and_then(Job::poll) else { return false };
    // Without them the list still has the file's.
    m.own = Some(read.unwrap_or_else(|e| {
        tracing::warn!("couldn't read the PDF's own annotations: {e}");
        Arc::default()
    }));
    true
}

/// Whether annotation `index` on page `page` of the tab in view is one of a library
/// attachment's own (read-only), rather than one its annotation file draws.
pub fn own_at(s: &App, page: usize, index: usize) -> bool {
    if mode(s, s.active).is_none() {
        return false;
    }
    match s.tab().and_then(|t| t.edit.editor.as_ref()) {
        Some(ed) => reader_ops::edit::annots::at(&ed.doc, page, index).is_none_or(|r| !EditDoc::in_layer(r)),
        None => true,
    }
}

/// Whether the annotation `r` on tab `i` is the PDF's own (read-only in library mode, so it isn't
/// picked to be moved or changed).
pub fn read_only(s: &App, i: usize, r: Ref) -> bool {
    !r.is_new() && mode(s, i).is_some()
}
