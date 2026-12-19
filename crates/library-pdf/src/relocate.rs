//! Finding annotations again after their attachment changed (spec 5): an annotation on text
//! that still sits on its quote stays; otherwise its quote is looked for with its context, then
//! alone, and moves only when exactly one place matches. None or several: it is marked
//! `"unlocated": true` and keeps its old place, for a person to confirm, never a guess (the same
//! words can appear more than once).

use crate::quote::{self, QuoteMatch};
use reader_core::Document;
use reader_core::search::fold_text;
use reader_library::annotate::{bounds, set_place};
use reader_library::{Annotation, AnnotationFile, Json};
use std::collections::HashMap;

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

fn folded(s: &str) -> String {
    let (mut out, mut from) = (String::new(), Vec::new());
    fold_text(s, &mut out, &mut from);
    out
}

fn stored_quads(a: &Annotation) -> Vec<[f64; 8]> {
    let nums = |v: &Json| -> Vec<f64> { v.as_array().map(|a| a.iter().filter_map(Json::as_f64).collect()).unwrap_or_default() };
    if let Some(r) = a.get("rect").map(nums).filter(|r| r.len() == 4) {
        return vec![[r[0], r[1], r[2], r[1], r[0], r[3], r[2], r[3]]];
    }
    a.get("quads").and_then(Json::as_array).unwrap_or_default().iter().map(nums).filter(|q| q.len() == 8).map(|q| q.try_into().unwrap()).collect()
}

/// Whether a match covers the place the annotation records, to within a point (a hundredth is
/// what the file keeps; another version's typesetting moves text by far more than a point).
fn same_place(a: &Annotation, m: &QuoteMatch) -> bool {
    let had = stored_quads(a);
    let got = if a.get("rect").is_some() { bounds(&m.quads).map(|r| vec![[r[0], r[1], r[2], r[1], r[0], r[3], r[2], r[3]]]).unwrap_or_default() } else { m.quads.clone() };
    a.page() == Some(m.page as u64 + 1) && had.len() == got.len() && had.iter().zip(&got).all(|(h, g)| h.iter().zip(g).all(|(x, y)| (x - y).abs() <= 1.0))
}

/// Check and re-anchor every annotation in `file` on `attachment` (its file name in the item)
/// against `doc`, the attachment as it is now. Changes `file` in memory; the caller writes it
/// (or doesn't, for a dry run). Annotations without a quote (ink, a note placed by hand) aren't
/// looked at.
pub fn relocate(doc: &Document, file: &mut AnnotationFile, attachment: &str) -> Result<Vec<Relocation>, String> {
    let mut cache: HashMap<String, Vec<QuoteMatch>> = HashMap::new();
    let mut out = Vec::new();
    for a in &mut file.annotations {
        if a.file() != Some(attachment) {
            continue;
        }
        let Some(q) = a.get("quote").and_then(Json::as_str).filter(|q| !q.trim().is_empty()).map(str::to_string) else { continue };
        if !cache.contains_key(&q) {
            cache.insert(q.clone(), quote::find(doc, &q, None)?);
        }
        let found = &cache[&q];
        let page = a.page().unwrap_or(0);
        let id = a.id().unwrap_or("").to_string();
        let was_unlocated = a.unlocated();
        let (before, after) = (folded(a.get("before").and_then(Json::as_str).unwrap_or("")), folded(a.get("after").and_then(Json::as_str).unwrap_or("")));
        let in_context: Vec<&QuoteMatch> = found.iter().filter(|m| folded(&m.before).ends_with(&before) && folded(&m.after).starts_with(&after)).collect();
        let mut r = Relocation { id, outcome: Outcome::Kept, page, new_page: page, matches: found.len(), context_matches: in_context.len(), changed: false };
        if found.iter().any(|m| same_place(a, m)) {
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
                    a.set("quote", Json::Str(m.text.clone()));
                    a.set("before", Json::Str(m.before.clone()));
                    a.set("after", Json::Str(m.after.clone()));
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
            a.fields.retain(|(k, _)| k != "unlocated");
            r.changed = true;
        }
        out.push(r);
    }
    Ok(out)
}
