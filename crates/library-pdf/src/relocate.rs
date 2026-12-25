//! Finding annotations again after their attachment changed (spec 5): an annotation on text
//! that still sits on its quote stays, however its place was drawn; otherwise its quote is looked for with its context, then
//! alone, and moves only when exactly one place matches. None or several: it is marked
//! `"unlocated": true` and keeps its old place, for a person to confirm, never a guess (the same
//! words can appear more than once).

use crate::markup::text_at;
use crate::ocr;
use crate::quote::{self, QuoteMatch};
use crate::space::PageSpace;
use reader_core::Document;
use reader_core::search::fold_text;
use lanti_library::annotate::{self, bounds, set_place};
use lanti_library::ingest::Relocated;
use lanti_library::{Annotation, AnnotationFile, Error, Json, look};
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
    pub outcome: Outcome,
    /// 1-based, before and after.
    pub page: u64,
    pub new_page: u64,
    /// Places the quote alone matched in the document.
    pub matches: usize,
    /// Of those, places its context matched too.
    pub context_matches: usize,
    /// The file changed for this annotation.
    pub changed: bool,
}

/// For comparing with another version's text, whose lines break elsewhere: without spaces and hyphens
/// (`quote::find_again`).
fn folded(s: &str) -> String {
    let (mut out, mut from) = (String::new(), Vec::new());
    fold_text(s, &mut out, &mut from);
    out.retain(|c| !matches!(c, ' ' | '-'));
    out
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
pub fn relocate(doc: &Document, file: &mut AnnotationFile, attachment: &str) -> Result<Vec<Relocation>, String> {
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
        let mut r = Relocation { id, outcome: Outcome::Kept, page, new_page: page, matches: found.len(), context_matches: in_context.len(), changed: false };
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
                    set_place(a, &m.quads);
                    look::set_quote(a, m.passage.clone());
                    r.outcome = Outcome::Moved;
                    r.new_page = m.page as u64 + 1;
                    r.changed = true;
                }
                None => r.outcome = Outcome::Unlocated,
            }
        }
        if r.outcome == Outcome::Unlocated {
            if !was_unlocated {
                a.set("unlocated", Json::Bool(true));
                r.changed = true;
            }
        } else if was_unlocated {
            a.unset("unlocated");
            r.changed = true;
        }
        out.push(r);
    }
    Ok(out)
}

/// What [`relocate_item`] did to one item.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemRelocation {
    /// Each annotation on text checked: the attachment it is on, and what happened, by attachment
    /// name then the file's order.
    pub results: Vec<(String, Relocation)>,
    /// Attachments annotations point at that aren't on disk (or aren't a file name in the
    /// folder): their annotations weren't checked.
    pub missing: Vec<String>,
    /// The annotation file was written (something changed, and not a dry run).
    pub written: bool,
}

impl ItemRelocation {
    /// In counts, as adding reports it.
    pub fn counts(self) -> Relocated {
        let n = |o: Outcome| self.results.iter().filter(|(_, r)| r.outcome == o).count();
        Relocated { checked: self.results.len(), moved: n(Outcome::Moved), unlocated: n(Outcome::Unlocated), missing: self.missing }
    }
}

/// The attachment `name` of the item at `dir`, with the words its OCR file has for its scanned
/// pages: a mark on one is found by them. The engine's errors as the library's (`io`,
/// `invalid_pdf`, `truncated`, `encrypted`), at the file.
fn open(dir: &Path, name: &str, password: Option<&str>) -> Result<Document, Error> {
    let path = dir.join(name);
    let doc = Document::open_with_password(&path, password).map_err(|e| Error::new(e.code(), e.message).at(path))?;
    ocr::apply(&doc, dir, name)?;
    Ok(doc)
}

/// Find the annotations on text of the item at `dir` again in every attachment they point at, as
/// it is on disk now, and write the annotation file when something changed (unless `dry_run`):
/// what `lib relocate`, `lib add --new-version replace` and the app run after an attachment
/// changed; `password` opens those that need one. The file is read and written under the item's
/// annotation lock (`annotate::locked`), so an annotation another process adds meanwhile is
/// neither lost nor overwritten. An annotation file that doesn't read is the library's error, and
/// nothing is written.
pub fn relocate_item(dir: &Path, password: Option<&str>, dry_run: bool) -> Result<ItemRelocation, Error> {
    let run = |file: &mut AnnotationFile| -> Result<ItemRelocation, Error> {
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
            let doc = open(dir, &name, password)?;
            let rs = relocate(&doc, file, &name).map_err(|e| Error::new("invalid_pdf", e).at(&path))?;
            out.results.extend(rs.into_iter().map(|r| (name.clone(), r)));
        }
        out.written = !dry_run && out.results.iter().any(|(_, r)| r.changed);
        Ok(out)
    };
    if dry_run {
        // Read only: changed in memory and dropped.
        return run(&mut annotate::read(dir)?);
    }
    annotate::locked(dir, run)
}
