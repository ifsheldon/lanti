//! What a box is drawn around, as a small picture in the list of annotations: a box has no words
//! to know it by, as a mark on text has. Cut from the attachment's own page, which never changes,
//! so without the marks on it; drawn on a worker once the list is out, and kept while the box is
//! where it is.

use crate::background::Lane;
use lanti_library::{Annotation, Json, MarkKind};
use lanti_library_pdf::space::PageSpace;
use reader_core::{CancelToken, Document, PixelRect, RenderRequest};
use rune::Pixels;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};

/// The room a picture has in a row, in points: a row's width in the sidebar, and as high as
/// leaves several rows in view.
const ROOM: [f32; 2] = [224.0, 110.0];
/// A small box is shown up to this many times its size.
const MOST: f32 = 2.0;

/// A page and its box's `rect` there, each number's bits: what a picture is of.
type Place = (usize, [u64; 4]);

struct Job {
    doc: Document,
    place: Place,
    /// Page-space rectangle.
    rect: [f32; 4],
    size: [f32; 2],
    density: f32,
}

struct Done {
    place: Place,
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}

/// A picture and its size in points; `None` in the map until it is drawn.
type Picture = (Pixels, [f32; 2]);

pub struct Areas {
    lane: Option<Lane<Job>>,
    tx: Sender<Done>,
    rx: Receiver<Done>,
    got: HashMap<Place, ([f32; 2], Option<Pixels>)>,
}

impl Default for Areas {
    fn default() -> Self {
        let (tx, rx) = channel();
        Areas { lane: None, tx, rx, got: HashMap::new() }
    }
}

/// Where a box is, for the kinds that have a picture.
fn place(a: &Annotation) -> Option<(Place, [f64; 4])> {
    if !matches!(a.kind(), Some(MarkKind::Square | MarkKind::Circle)) || a.get("measure").is_some() || a.unlocated() {
        return None;
    }
    let page = usize::try_from(a.page()?.checked_sub(1)?).ok()?;
    let r: Vec<f64> = a.get("rect")?.as_array()?.iter().filter_map(Json::as_f64).collect();
    let r: [f64; 4] = r.try_into().ok()?;
    Some(((page, r.map(f64::to_bits)), r))
}

impl Areas {
    pub fn of(&self, a: &Annotation) -> Option<Picture> {
        let (size, px) = self.got.get(&place(a)?.0)?;
        Some((px.clone()?, *size))
    }

    /// Asks for the pictures of `list`'s boxes that aren't there yet, forgets those of boxes that
    /// moved, and takes what the worker drew; true when there is something new to show.
    pub fn follow(&mut self, list: &[Annotation], doc: &Document, density: f32) -> bool {
        let places: Vec<(Place, [f64; 4])> = list.iter().filter_map(place).collect();
        self.got.retain(|p, _| places.iter().any(|(q, _)| p == q));
        for (place, rect) in places {
            if self.got.contains_key(&place) {
                continue;
            }
            let Some((rect, size)) = cut(doc, place.0, rect) else { continue };
            self.got.insert(place, (size, None));
            if self.lane.is_none() {
                let tx = self.tx.clone();
                self.lane = Lane::new("annotation-areas", move |job| {
                    if let Some(d) = render(&job)
                        && tx.send(d).is_ok()
                    {
                        crate::boot::wake();
                    }
                    true
                })
                .ok();
            }
            if let Some(lane) = &self.lane {
                lane.send(Job { doc: doc.clone(), place, rect, size, density });
            }
        }
        let mut news = false;
        while let Ok(d) = self.rx.try_recv() {
            if let Some((_, px)) = self.got.get_mut(&d.place) {
                *px = Some(Pixels::from_rgba(d.w, d.h, d.rgba));
                news = true;
            }
        }
        news
    }
}

/// The part of the page inside the box, in page space, and the size it is shown at.
#[expect(clippy::cast_possible_truncation, reason = "points on a page")]
fn cut(doc: &Document, page: usize, rect: [f64; 4]) -> Option<([f32; 4], [f32; 2])> {
    let sz = doc.page_size(page).ok()?;
    let r = PageSpace::of(doc, page).rect(&rect).map(|v| v as f32);
    let r = [r[0].clamp(0.0, sz.w), r[1].clamp(0.0, sz.h), r[2].clamp(0.0, sz.w), r[3].clamp(0.0, sz.h)];
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    let k = (ROOM[0] / w).min(ROOM[1] / h).min(MOST);
    (w >= 1.0 && h >= 1.0).then_some((r, [w * k, h * k]))
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a length on a page, not below zero")]
fn pixels(v: f32) -> u32 {
    v.round().max(0.0) as u32
}

fn render(job: &Job) -> Option<Done> {
    let [x0, y0, x1, _] = job.rect;
    let scale = job.size[0] / (x1 - x0) * job.density;
    let region = PixelRect { x: pixels(x0 * scale), y: pixels(y0 * scale), w: pixels(job.size[0] * job.density).max(1), h: pixels(job.size[1] * job.density).max(1) };
    let req = RenderRequest { region: Some(region), annotations: false, display_list: false, ..RenderRequest::page(job.place.0, scale) };
    let b = job.doc.render(&req, &CancelToken::new()).ok()?;
    (b.width > 0 && b.height > 0).then_some(Done { place: job.place, w: b.width, h: b.height, rgba: b.data })
}
