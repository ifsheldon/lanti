//! `links --preview`: with each link inside the document, what it leads to
//! (`lanti_library_pdf::preview`), as the app shows it when the pointer rests on the link.

use crate::Global;
use crate::out::{Fail, par_map};
use lanti_library_pdf::preview::{MOST_PLACES, Previews};
use reader_core::{CancelToken, Document};
use reader_ops::inspect::Link;
use schemars::JsonSchema;
use serde::Serialize;

/// A link, and what it leads to when that was asked for.
#[derive(Serialize, JsonSchema)]
pub struct Previewed {
    #[serde(flatten)]
    link: Link,
    /// With `--preview`: absent for a link that leaves the document, leads to a page as a whole, or
    /// whose place can't be told for certain (none is, on a page more than 500 places are on).
    #[serde(skip_serializing_if = "Option::is_none")]
    preview: Option<Shown>,
}

#[derive(Clone, Serialize, JsonSchema)]
struct Shown {
    /// `reference`, `figure` (a table's or an algorithm's too), `equation`, `footnote` or `text`.
    kind: &'static str,
    /// In reading order: more than one when a reference runs on in the next column or page.
    areas: Vec<Area>,
    /// The words there; a figure's are its caption's.
    text: String,
}

#[derive(Clone, Serialize, JsonSchema)]
struct Area {
    page: usize,
    /// `[x0, y0, x1, y1]` in page space.
    rect: [f32; 4],
}

/// `doc` is read only for previews.
pub fn with<'a>(doc: impl FnOnce() -> Result<&'a Document, Fail>, links: Vec<Link>, preview: bool, g: &Global) -> Result<Vec<Previewed>, Fail> {
    if !preview {
        return Ok(links.into_iter().map(|link| Previewed { link, preview: None }).collect());
    }
    let previews = Previews::new(doc()?);
    // Each place once, those on one page together: a paper cites a reference many times over.
    let mut places: Vec<_> = links.iter().filter(|l| l.action.kind == "goto").filter_map(|l| Some((l, l.action.dest.as_ref()?))).collect();
    let key = |d: &reader_ops::inspect::Dest| (d.page, d.name.clone(), d.x.map(f32::to_bits), d.y.map(f32::to_bits));
    places.sort_by_key(|(_, d)| key(d));
    places.dedup_by_key(|(_, d)| key(d));
    let pages: Vec<_> = places.chunk_by(|a, b| a.1.page == b.1.page).filter(|p| p.len() <= MOST_PLACES).collect();
    let cancel = CancelToken::new();
    let round = |v: f32| (v * 100.0).round() / 100.0;
    let found: std::collections::HashMap<_, _> = par_map(&pages, g.threads, |places| {
        places
            .iter()
            .filter_map(|(l, d)| {
                let p = previews.as_ref()?.of(l, &cancel)?;
                let areas = p.areas.iter().map(|a| Area { page: a.page + 1, rect: [a.rect.x0, a.rect.y0, a.rect.x1, a.rect.y1].map(round) }).collect();
                Some((key(d), Shown { kind: p.kind.id(), areas, text: p.text }))
            })
            .collect::<Vec<_>>()
    })
    .into_iter()
    .flatten()
    .collect();
    Ok(links
        .into_iter()
        .map(|link| {
            let preview = link.action.dest.as_ref().filter(|_| link.action.kind == "goto").and_then(|d| found.get(&key(d)).cloned());
            Previewed { link, preview }
        })
        .collect())
}
