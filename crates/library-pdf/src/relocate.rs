//! Finding annotations again after their attachment changed (spec 5): an annotation on text
//! that still sits on its quote stays, however its place was drawn; otherwise its quote is looked for with its context, then
//! alone, and moves only when exactly one place matches. None or several: it is marked
//! `"unlocated": true` and keeps its old place, for a person to confirm, never a guess (the same
//! words can appear more than once). In a book, whose notes put down by hand are between words too,
//! those go by the words around them.

use crate::book_marks::{self, BookText};
use crate::cfi::{self, Written};
use crate::markup::text_at;
use crate::ocr;
use crate::quote::{self, QuoteMatch};
use crate::space::PageSpace;
use reader_core::Document;
use reader_core::search::fold_text;
use lanti_library::annotate::{self, bounds, set_place};
use lanti_library::ingest::Relocated;
use lanti_library::{Annotation, AnnotationFile, Error, Json, Run, look};
use std::collections::HashMap;
use std::path::Path;

/// What happened to one annotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Still on its quote, where it was.
    Kept,
    /// Was unlocated; found where it was recorded.
    Found,
    /// Its quote and context, or the quote alone, matched one other place: page and quads changed.
    Moved,
    /// Not found, or found in several places: marked unlocated, place kept.
    Unlocated,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Kept => "kept",
            Outcome::Found => "found",
            Outcome::Moved => "moved",
            Outcome::Unlocated => "unlocated",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Relocation {
    pub id: String,
    /// The attachment it is on.
    pub file: String,
    pub outcome: Outcome,
    /// 1-based, before and after: a page, or a book's chapter.
    pub page: u64,
    pub new_page: u64,
    pub in_book: bool,
    /// Places the quote alone matched in the document.
    pub matches: usize,
    /// Of those, places its context matched too.
    pub context_matches: usize,
    /// The file changed for this annotation.
    pub changed: bool,
}

/// For comparing with another version's text, whose lines break elsewhere: without spaces and hyphens,
/// or accents, which quotes stored by older versions have apart from their letters
/// (`quote::find_again`).
fn folded(s: &str) -> String {
    let (mut out, mut from) = (String::new(), Vec::new());
    fold_text(s, &mut out, &mut from);
    out.chars().filter(|c| !matches!(c, ' ' | '-') && !quote::accent(*c)).map(quote::dotted).collect()
}

fn corners([x0, y0, x1, y1]: [f64; 4]) -> [f64; 8] {
    [x0, y0, x1, y0, x0, y1, x1, y1]
}

fn stored_quads(a: &Annotation) -> Vec<[f64; 8]> {
    look::rect(a).map_or_else(|| look::lists(a, "quads").into_iter().filter_map(|q| q.try_into().ok()).collect(), |r| vec![corners(r)])
}

/// Whether a match covers the place the annotation records, to within a point (a hundredth is
/// what the file keeps; another version's typesetting moves text by far more than a point).
fn same_place(a: &Annotation, m: &QuoteMatch) -> bool {
    let had = stored_quads(a);
    let got = if a.get("rect").is_some() { bounds(&m.quads).map_or_default(|r| vec![corners(r)]) } else { m.quads.clone() };
    a.page() == Some(m.page as u64 + 1) && had.len() == got.len() && had.iter().zip(&got).all(|(h, g)| h.iter().zip(g).all(|(x, y)| (x - y).abs() <= 1.0))
}

/// Whether the text under the place the annotation records is still its quote. Another program's
/// mark can be taller or shorter than the lines the search gives, or be on two passages apart,
/// whose quote is nowhere as a whole; and what is said several times on a page tells no place.
fn on_its_quote(doc: &Document, a: &Annotation, quote: &str) -> bool {
    let under = || {
        let page = usize::try_from(a.page()?.checked_sub(1)?).ok().filter(|p| *p < doc.page_count())?;
        text_at(&*doc.text_page(page).ok()?, &PageSpace::of(doc, page), &look::areas(a))
    };
    under().is_some_and(|p| folded(&p.quote) == folded(quote))
}

/// Check and re-anchor every annotation in `file` on `attachment` (its file name in the item)
/// against `doc`, the attachment as it is now. Changes `file` in memory; the caller writes it
/// (or doesn't, for a dry run). Annotations without a quote (ink, a note placed by hand), or with
/// one the search has nothing to look for in, aren't looked at.
fn relocate(doc: &Document, file: &mut AnnotationFile, attachment: &str) -> Result<Vec<Relocation>, Error> {
    // Per quote, its matches; `None` for one that can't be searched for.
    let mut cache: HashMap<String, Option<Vec<QuoteMatch>>> = HashMap::new();
    let mut out = Vec::new();
    for a in &mut file.annotations {
        if a.file() != Some(attachment) {
            continue;
        }
        let Some(q) = a.get("quote").and_then(Json::as_str).filter(|q| !q.trim().is_empty()).map(str::to_string) else { continue };
        if !cache.contains_key(&q) {
            cache.insert(q.clone(), quote::find_again(doc, &q)?);
        }
        let Some(found) = &cache[&q] else { continue };
        let page = a.page().unwrap_or(0);
        let id = a.id().unwrap_or("").to_string();
        let was_unlocated = a.unlocated();
        let (before, after) = (folded(a.get("before").and_then(Json::as_str).unwrap_or("")), folded(a.get("after").and_then(Json::as_str).unwrap_or("")));
        let in_context: Vec<&QuoteMatch> = found.iter().filter(|m| folded(&m.passage.before).ends_with(&before) && folded(&m.passage.after).starts_with(&after)).collect();
        let mut r = Relocation { id, file: attachment.to_string(), outcome: Outcome::Kept, page, new_page: page, in_book: false, matches: found.len(), context_matches: in_context.len(), changed: false };
        if found.iter().any(|m| same_place(a, m)) || on_its_quote(doc, a, &q) {
            r.outcome = if was_unlocated { Outcome::Found } else { Outcome::Kept };
        } else {
            let one = match (in_context.len(), found.len()) {
                (1, _) => Some(in_context[0]),
                (0, 1) => Some(&found[0]),
                _ => None,
            };
            match one {
                Some(m) => {
                    a.set("page", Json::num(m.page + 1));
                    set_place(a, &m.quads, &m.turns);
                    look::set_quote(a, m.passage.clone());
                    r.outcome = Outcome::Moved;
                    r.new_page = m.page as u64 + 1;
                    r.changed = true;
                }
                None => r.outcome = Outcome::Unlocated,
            }
        }
        settle(a, &mut r, was_unlocated);
        out.push(r);
    }
    Ok(out)
}

/// Says in the record whether its place is known now.
fn settle(a: &mut Annotation, r: &mut Relocation, was_unlocated: bool) {
    if r.outcome == Outcome::Unlocated {
        if !was_unlocated {
            a.set("unlocated", Json::Bool(true));
            r.changed = true;
        }
    } else if was_unlocated {
        a.unset("unlocated");
        r.changed = true;
    }
}

/// [`relocate`] in a book: by the words, or for a note the words around it, in any chapter. One that has
/// only the place another program gives it is looked for there first.
fn relocate_in_book(text: &BookText, file: &mut AnnotationFile, path: &Path, attachment: &str) -> Vec<Relocation> {
    let waits = file.annotations.iter().any(|a| a.file() == Some(attachment) && a.get(cfi::FIELD).is_some());
    let written = waits.then(|| Written::open(path)).flatten().map(|w| (w.is_theirs(file, attachment), w));
    let mut out = Vec::new();
    for a in file.annotations.iter_mut().filter(|a| a.file() == Some(attachment) && a.chapter().is_some()) {
        let (chapter, was_unlocated) = (a.chapter().unwrap_or(0), a.unlocated());
        let mut r = Relocation { id: a.id().unwrap_or("").to_string(), file: attachment.to_string(), outcome: Outcome::Kept, page: chapter, new_page: chapter, in_book: true, matches: 1, context_matches: 1, changed: false };
        if written.as_ref().is_some_and(|(sure, w)| w.anchor(a, *sure)) {
            (r.outcome, r.new_page, r.changed) = (Outcome::Moved, a.chapter().unwrap_or(0), true);
        } else if text.stands(a).is_some() {
            r.outcome = if was_unlocated { Outcome::Found } else { Outcome::Kept };
        } else {
            let found = text.matches(a, text.all_chapters());
            (r.matches, r.context_matches) = (found.all.len(), found.in_context.len());
            match found.one() {
                Some(place) => {
                    text.put(a, place);
                    (r.outcome, r.new_page, r.changed) = (Outcome::Moved, place.chapter.into(), true);
                }
                None => r.outcome = Outcome::Unlocated,
            }
        }
        settle(a, &mut r, was_unlocated);
        out.push(r);
    }
    out
}

/// The marks of the item in `dir` on its book `name` alone, and written: those that came without it
/// have only the place another program gives them.
pub fn place_in_book(dir: &Path, name: &str) -> Result<(), Error> {
    annotate::locked(dir, |file| {
        let doc = book_marks::settled(ocr::open(dir, name, None)?)?;
        if book_marks::by_text(&doc) {
            relocate_in_book(&BookText::of(&doc), file, &dir.join(name), name);
        }
        Ok(())
    })
}

/// What [`relocate_item`] did to one item.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemRelocation {
    /// Each annotation on text checked, by attachment name then the file's order.
    pub results: Vec<Relocation>,
    /// Attachments annotations point at that aren't on disk (or aren't a file name in the
    /// folder): their annotations weren't checked.
    pub missing: Vec<String>,
    /// The annotation file was written (something changed, and not a dry run).
    pub written: bool,
}

impl ItemRelocation {
    /// In counts, as adding reports it.
    pub fn counts(self) -> Relocated {
        let n = |o: Outcome| self.results.iter().filter(|r| r.outcome == o).count();
        Relocated { checked: self.results.len(), moved: n(Outcome::Moved), unlocated: n(Outcome::Unlocated), missing: self.missing }
    }
}

/// Find the annotations on text of the item at `dir` again in every attachment they point at, as
/// it is on disk now, and write the annotation file when something changed:
/// what `lib relocate`, `lib add --new-version replace` and the app run after an attachment
/// changed; `password` opens those that need one. The file is read and written under the item's
/// annotation lock (`annotate::locked`), so an annotation another process adds meanwhile is
/// neither lost nor overwritten. An annotation file that doesn't read is the library's error, and
/// nothing is written.
pub fn relocate_item(dir: &Path, password: Option<&str>, run: Run) -> Result<ItemRelocation, Error> {
    let find = |file: &mut AnnotationFile| -> Result<ItemRelocation, Error> {
        let mut names: Vec<String> = file.annotations.iter().filter_map(|a| a.file().map(str::to_string)).collect();
        names.sort();
        names.dedup();
        let mut out = ItemRelocation::default();
        for name in names {
            let path = dir.join(&name);
            if name.contains(['/', '\\']) || !path.is_file() {
                out.missing.push(name);
                continue;
            }
            let doc = ocr::open(dir, &name, password)?;
            let found = if book_marks::by_text(&doc) {
                book_marks::settled(doc).map(|doc| relocate_in_book(&BookText::of(&doc), file, &path, &name))
            } else {
                relocate(&doc, file, &name)
            };
            out.results.extend(found.map_err(|e| e.at(&path))?);
        }
        out.written = run == Run::Real && out.results.iter().any(|r| r.changed);
        Ok(out)
    };
    match run {
        // Read only: changed in memory and dropped.
        Run::Dry => find(&mut annotate::read(dir)?),
        Run::Real => annotate::locked(dir, find),
    }
}
