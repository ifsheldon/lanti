//! What a link to a place in the same PDF leads to, shown beside it while the pointer rests on
//! it: a reference's entry, a figure, an equation, the start of a section (spec 6). What to
//! show is `lanti_library_pdf::preview`'s to say; here is when, where and how it looks.
//!
//! The areas are found and drawn on a worker, from a moment after the pointer reaches the link,
//! so they are usually there when the card is due. A card has its size before its pixels. It
//! goes as the pointer leaves the link, so it never holds the text it covers, and on a press, a
//! key, or when the view moves.

use crate::app::App;
use lanti_library_pdf::preview::Previews;
use reader_core::{CancelToken, Document, LinkTarget, PageLink, PageTheme, PixelRect, Rect, RenderRequest};
use rune::time::Instant;
use rune::{Color, El, PointerEvent, PointerKind, Tx, col, el};
use rune_kit::Kit;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// On the link this long, the card shows: past a pointer only crossing it on its way.
const REST: Duration = Duration::from_millis(300);
/// On the link this long, its place is looked up and drawn ahead (as `reading::AHEAD`).
const AHEAD: Duration = Duration::from_millis(80);
/// Another link this soon after a card shows its own without the rest: going over [3], [4], [5].
const NEXT: Duration = Duration::from_millis(400);
/// From the link to the card, and from the card to the pane's edge.
const GAP: f32 = 8.0;
/// Around the pieces of page, and between two of them.
const PAD: f32 = 12.0;
const BETWEEN: f32 = 6.0;
/// The card's most, the padding in it.
const WIDEST: f32 = 720.0;
const TALLEST: f32 = 720.0;
/// The page's own zoom within these: a page shown whole has its text too small to read, and one
/// zoomed far in would fill the card with a word.
const ZOOM: std::ops::RangeInclusive<f32> = 1.0..=2.0;
/// Text drawn smaller than this, to the page's points, can't be read: no card then.
const LEAST: f32 = 0.6;

#[derive(Default)]
pub struct State {
    over: Option<Over>,
    /// When the last card went.
    left: Option<Instant>,
    /// A card was put away since the last look (`poll`): the view changed.
    put_away: bool,
    /// The document's places, read once: handed from worker to worker, and dropped with its tab.
    known: Option<(u64, Arc<Previews>)>,
    news: Option<(Sender<Done>, Receiver<Done>)>,
    asked: u64,
}

impl State {
    pub fn forget_doc(&mut self, doc: u64) {
        self.known.take_if(|(d, _)| *d == doc);
        if let Some(o) = self.over.take_if(|o| o.doc == doc) {
            self.put_away |= o.shown;
        }
    }
}

/// The link the pointer is on.
struct Over {
    doc: u64,
    tab: u64,
    page: usize,
    rect: [f32; 4],
    since: Instant,
    /// The view's place, which moves under a still pointer when it scrolls.
    view: ([f32; 2], f32),
    /// The link and its pane, in window points.
    link: Rect,
    pane: Rect,
    /// The worker's job for it, once there is one.
    ask: Option<u64>,
    cancel: CancelToken,
    card: Option<Card>,
    shown: bool,
    /// Put away by a press or a key: not again until the pointer comes back to it.
    closed: bool,
}

struct Card {
    at: [f32; 2],
    size: [f32; 2],
    paper: [u8; 4],
    words: String,
    pieces: Vec<Piece>,
}

/// A piece of page on the card: its box, then its pixels.
struct Piece {
    size: [f32; 2],
    px: Option<rune::Pixels>,
}

enum Done {
    Known(u64, Arc<Previews>),
    Card(u64, Card),
    Pixels(u64, usize, reader_core::Bitmap),
}

impl Drop for Over {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// The pointer is on `link`, or on none (`nav::hover`). True when the view changed.
pub fn over(s: &mut App, link: Option<&PageLink>, p: &PointerEvent, tx: &mut Tx) -> bool {
    // A finger or a pen has no rest over a link: what it does is a press.
    let place = link.filter(|l| p.pointer_kind() == PointerKind::Mouse && l.next.is_empty() && matches!(l.target, LinkTarget::Page { .. }));
    let busy = s.space.is_some() || s.panning.is_some() || crate::snapshot::active(s);
    let Some(link) = place.filter(|_| !busy) else { return leave(s) };
    let Some(tab) = s.tab() else { return leave(s) };
    let Some(doc) = &tab.doc else { return leave(s) };
    let v = &tab.view;
    let Some((page, _)) = v.hit_page(p.x, p.y) else { return leave(s) };
    if s.link_preview.over.as_ref().is_some_and(|o| o.doc == doc.id() && o.tab == tab.id && o.page == page && o.rect == link.rect) {
        return false;
    }
    // The pointer is at the same point in the pane and in the window: that places the rest.
    let at = |x: f32, y: f32| {
        let w = v.layout.to_view(page, reader_core::Point::new(x, y));
        [p.window_x - p.x + w.x - v.scroll[0], p.window_y - p.y + w.y - v.scroll[1]]
    };
    let ([x0, y0], [x1, y1]) = (at(link.rect[0], link.rect[1]), at(link.rect[2], link.rect[3]));
    let over = Over {
        doc: doc.id(),
        tab: tab.id,
        page,
        rect: link.rect,
        since: Instant::now(),
        view: (v.scroll, v.layout.zoom),
        link: Rect::new(x0, y0, x1, y1),
        pane: Rect::from_xywh(p.window_x - p.x, p.window_y - p.y, p.w, p.h),
        ask: None,
        cancel: CancelToken::new(),
        card: None,
        shown: false,
        closed: false,
    };
    let changed = leave(s);
    s.link_preview.over = Some(over);
    tx.wake_after(AHEAD);
    changed
}

/// The pointer left the link. True when a card went with it.
pub fn leave(s: &mut App) -> bool {
    let Some(o) = s.link_preview.over.take() else { return false };
    if o.shown {
        s.link_preview.left = Some(Instant::now());
    }
    o.shown
}

/// Put away until the pointer comes back to the link: a press, or a key. True when there was a
/// card.
pub fn close(s: &mut App) -> bool {
    let Some(o) = &mut s.link_preview.over else { return false };
    o.closed = true;
    o.cancel.cancel();
    let shown = std::mem::take(&mut o.shown);
    s.link_preview.put_away |= shown;
    shown
}

// The reader puts its own card away by these names; here they are for this one.

/// The view changed, or something else took the pointer.
pub fn dismiss(s: &mut App) -> bool {
    close(s)
}

/// The document's pages are no longer what the card shows.
pub fn dismiss_doc(s: &mut App, doc: u64) {
    if s.link_preview.over.as_ref().is_some_and(|o| o.doc == doc) {
        close(s);
    }
}

/// The document closed, or an edit made another of it.
pub fn forget_doc(s: &mut App, doc: u64) {
    s.link_preview.forget_doc(doc);
}

/// The window rests. Nothing to give back: no pixels outlive their card, and the document's places
/// are kept on purpose, for finding them again would hold back the next card.
pub fn trim_cache(_: &mut App) {}

pub fn on_pane_leave(s: &mut App, _side: Option<usize>) -> bool {
    leave(s)
}

/// What the workers sent, and the time for the next step. True when the view changed.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    // A key that does nothing else draws nothing by itself.
    let mut changed = std::mem::take(&mut s.link_preview.put_away);
    if let Some(o) = &s.link_preview.over
        && (!still(s, o) || crate::keymap::document_blocked(s, tx))
    {
        changed |= leave(s);
    }
    let open = |doc: u64| s.tabs.iter().any(|t| t.doc.as_ref().is_some_and(|d| d.id() == doc));
    if s.link_preview.known.as_ref().is_some_and(|(doc, _)| !open(*doc)) {
        s.link_preview.known = None;
    }
    let news: Vec<Done> = s.link_preview.news.as_ref().map(|(_, rx)| rx.try_iter().collect()).unwrap_or_default();
    for done in news {
        let ours = |o: &&mut Over, ask: u64| o.ask == Some(ask) && !o.closed;
        match done {
            Done::Known(doc, known) => {
                if s.tabs.iter().any(|t| t.doc.as_ref().is_some_and(|d| d.id() == doc)) {
                    s.link_preview.known = Some((doc, known));
                }
            }
            Done::Card(ask, card) => {
                if let Some(o) = s.link_preview.over.as_mut().filter(|o| ours(o, ask)) {
                    o.card = Some(card);
                }
            }
            Done::Pixels(ask, i, b) => {
                if let Some(o) = s.link_preview.over.as_mut().filter(|o| ours(o, ask))
                    && let Some(piece) = o.card.as_mut().and_then(|c| c.pieces.get_mut(i))
                {
                    let px = rune::Pixels::new();
                    px.set(b.width, b.height, b.data);
                    piece.px = Some(px);
                    changed |= o.shown;
                }
            }
        }
    }
    let follows = s.link_preview.left.is_some_and(|t| t.elapsed() < NEXT + AHEAD);
    let Some(o) = s.link_preview.over.as_mut().filter(|o| !o.closed) else { return changed };
    let on = o.since.elapsed();
    if on < AHEAD {
        tx.wake_after(AHEAD - on);
        return changed;
    }
    let rest = if follows { AHEAD } else { REST };
    if o.card.is_some() && !o.shown {
        if on >= rest {
            o.shown = true;
            tracing::debug!("link preview: shown {:.0} ms after the pointer reached the link", on.as_secs_f64() * 1000.0);
            changed = true;
        } else {
            tx.wake_after(rest - on);
        }
    }
    if o.ask.is_none() {
        ask(s);
    }
    changed
}

/// The view and document are where they were when the pointer came: nothing moved under it.
fn still(s: &App, o: &Over) -> bool {
    let shows = |t: &crate::tab::Tab, v: &crate::tab::View| t.id == o.tab && t.doc.as_ref().is_some_and(|d| d.id() == o.doc) && (v.scroll, v.layout.zoom) == o.view && v.pinch == 1.0;
    s.tab().is_some_and(|t| !t.reading.on && shows(t, &t.view)) || crate::split::other_view(s).is_some_and(|(t, v)| shows(t, v))
}

/// Look the link's place up and draw it, on a worker.
fn ask(s: &mut App) {
    let screen = s.scale;
    let state = &s.link_preview;
    let Some(o) = &state.over else { return };
    let Some(tab) = s.tabs.iter().find(|t| t.id == o.tab) else { return };
    let Some(doc) = tab.doc.clone() else { return };
    let (tx, id) = (state.news.as_ref().map(|n| n.0.clone()), state.asked + 1);
    let tx = match tx {
        Some(tx) => tx,
        None => {
            let (tx, rx) = channel();
            s.link_preview.news = Some((tx.clone(), rx));
            tx
        }
    };
    let state = &mut s.link_preview;
    let known = state.known.as_ref().filter(|(d, _)| *d == doc.id()).map(|(_, k)| Arc::clone(k));
    let Some(o) = &mut state.over else { return };
    state.asked = id;
    o.ask = Some(id);
    // The page as it is on screen: what is seen there needs no card.
    let v = [Some(&tab.view), tab.second.as_ref()].into_iter().flatten().find(|v| (v.scroll, v.layout.zoom) == o.view).unwrap_or(&tab.view);
    let (l, z) = (&v.layout, v.layout.zoom);
    let seen = l.range(v.scroll[1], v.scroll[1] + o.pane.height());
    let seen = seen.map(|i| {
        let r = l.page_rect(i);
        (i, Rect::from_xywh((v.scroll[0] - r.x0) / z, (v.scroll[1] - r.y0) / z, o.pane.width() / z, o.pane.height() / z))
    });
    let job = Job { doc, page: o.page, rect: o.rect, zoom: z, screen, theme: v.page_theme, link: o.link, pane: o.pane, seen: seen.collect(), cancel: o.cancel.clone() };
    let _ = crate::background::spawn("link-preview", move || job.run(known, &|done| {
        let _ = tx.send(match done {
            Step::Known(doc, k) => Done::Known(doc, k),
            Step::Card(c) => Done::Card(id, c),
            Step::Pixels(i, b) => Done::Pixels(id, i, b),
        });
        crate::ocr::wake();
    }));
}

struct Job {
    doc: Document,
    page: usize,
    rect: [f32; 4],
    zoom: f32,
    /// Pixels to a point of the screen.
    screen: f32,
    theme: PageTheme,
    link: Rect,
    pane: Rect,
    /// The pages in view, and what of each is.
    seen: Vec<(usize, Rect)>,
    cancel: CancelToken,
}

enum Step {
    Known(u64, Arc<Previews>),
    Card(Card),
    Pixels(usize, reader_core::Bitmap),
}

impl Job {
    fn run(self, known: Option<Arc<Previews>>, tell: &dyn Fn(Step)) {
        let places = match known {
            Some(k) => k,
            None => {
                let Some(k) = Previews::new(&self.doc).map(Arc::new) else { return };
                tell(Step::Known(self.doc.id(), Arc::clone(&k)));
                k
            }
        };
        let Some(found) = places.of_link(self.page, self.rect, &self.cancel) else { return };
        let inside = |a: &Rect, b: &Rect| a.x0 >= b.x0 - 1.0 && a.x1 <= b.x1 + 1.0 && a.y0 >= b.y0 - 1.0 && a.y1 <= b.y1 + 1.0;
        if found.areas.iter().all(|a| self.seen.iter().any(|(p, r)| *p == a.page && inside(&a.rect, r))) || self.cancel.is_cancelled() {
            return;
        }
        let areas: Vec<Rect> = found.areas.iter().map(|a| a.rect).collect();
        let Some((zoom, [x, y])) = place(&areas, self.zoom, &self.link, &self.pane) else { return };
        // Whole pixels, so a piece is drawn at the size it is shown.
        let scale = zoom * self.screen;
        let px = |v: f32| (v * scale).round().max(0.0) as u32;
        let boxes: Vec<PixelRect> = areas.iter().map(|r| PixelRect { x: px(r.x0), y: px(r.y0), w: px(r.width()).max(1), h: px(r.height()).max(1) }).collect();
        let pieces: Vec<Piece> = boxes.iter().map(|b| Piece { size: [b.w as f32 / self.screen, b.h as f32 / self.screen], px: None }).collect();
        let snap = |v: f32| (v * self.screen).round() / self.screen;
        let size = [pieces.iter().map(|p| p.size[0]).fold(0.0, f32::max) + 2.0 * PAD, pieces.iter().map(|p| p.size[1]).sum::<f32>() + BETWEEN * (pieces.len() as f32 - 1.0) + 2.0 * PAD];
        tell(Step::Card(Card { at: [snap(x), snap(y)], size, paper: self.theme.paper(), words: found.text, pieces }));
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1)) as u16;
        for (i, (area, region)) in found.areas.iter().zip(boxes).enumerate() {
            let mut req = RenderRequest::page(area.page, scale).threads(threads).region(region);
            req.theme = self.theme;
            // The notes' markers are the app's, over its pages.
            req.no_zoom = false;
            match self.doc.render(&req, &self.cancel) {
                Ok(b) => tell(Step::Pixels(i, b)),
                Err(_) => return,
            }
        }
    }
}

/// The zoom `areas` show at and the card's top left, inside the pane and clear of the link: under
/// it, over it, else beside it, the first where they show at the page's own size, or where they
/// show largest. None where they'd be too small to read.
fn place(areas: &[Rect], zoom: f32, link: &Rect, pane: &Rect) -> Option<(f32, [f32; 2])> {
    let wide = areas.iter().map(|r| r.width()).fold(1.0, f32::max);
    let tall = areas.iter().map(|r| r.height()).sum::<f32>().max(1.0);
    let between = BETWEEN * (areas.len() as f32 - 1.0) + 2.0 * PAD;
    let want = zoom.clamp(*ZOOM.start(), *ZOOM.end()).min((WIDEST - 2.0 * PAD) / wide).min((TALLEST - between) / tall);
    let (all_w, all_h) = (pane.width() - 2.0 * GAP, pane.height() - 2.0 * GAP);
    let fits = |w: f32, h: f32| want.min((w - 2.0 * PAD) / wide).min((h - between) / tall);
    let mut best: Option<(Side, f32)> = None;
    for (side, w, h) in [
        (Side::Under, all_w, pane.y1 - link.y1 - 2.0 * GAP),
        (Side::Over, all_w, link.y0 - pane.y0 - 2.0 * GAP),
        (Side::Right, pane.x1 - link.x1 - 2.0 * GAP, all_h),
        (Side::Left, link.x0 - pane.x0 - 2.0 * GAP, all_h),
    ] {
        let z = fits(w, h);
        if best.is_none_or(|(_, b)| z > b + 0.01) {
            best = Some((side, z));
        }
    }
    let (side, z) = best.filter(|(_, z)| *z >= want.min(LEAST))?;
    let (w, h) = (wide * z + 2.0 * PAD, tall * z + between);
    let x = (f32::midpoint(link.x0, link.x1) - w / 2.0).min(pane.x1 - GAP - w).max(pane.x0 + GAP);
    let y = (f32::midpoint(link.y0, link.y1) - h / 2.0).min(pane.y1 - GAP - h).max(pane.y0 + GAP);
    let at = match side {
        Side::Under => [x, link.y1 + GAP],
        Side::Over => [x, link.y0 - GAP - h],
        Side::Right => [link.x1 + GAP, y],
        Side::Left => [link.x0 - GAP - w, y],
    };
    Some((z, at))
}

#[derive(Clone, Copy)]
enum Side {
    Under,
    Over,
    Right,
    Left,
}

/// The card, over the window's content and under everything that opens.
pub fn layer(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(card) = s.link_preview.over.as_ref().filter(|o| o.shown && !o.closed).and_then(|o| o.card.as_ref()) else { return };
    let [r, g, b, _] = card.paper;
    let pieces = card.pieces.iter().enumerate().map(|(i, p)| {
        let e = el().key(format!("link-preview-{i}")).size(p.size[0], p.size[1]);
        match &p.px {
            Some(px) => e.pixels(px),
            None => e,
        }
    });
    let paper = col()
        .key("link-preview")
        .role("tooltip")
        .label(card.words.clone())
        .absolute(card.at[0], card.at[1])
        .unmirrored()
        .size(card.size[0], card.size[1])
        .px(PAD)
        .py(PAD)
        .gap(BETWEEN)
        .radius(8.0)
        .fill(Color::srgb_u8(r, g, b))
        .children(pieces);
    layer.push(k.elevate(paper, &k.elevation.floating));
}
