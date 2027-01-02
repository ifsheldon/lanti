//! Marks on text that a page shows sideways or upside down, and text boxes like that, in the app
//! (`reader_ops::edit::turned`). Such a box is typed in upright, as a field takes its keys, over
//! the page where it is, and goes back as it was turned when it's kept.

use crate::app::App;
use reader_ops::edit::turned::{self, page_rect, upright_rect};

/// Room kept between a box that grows and the page's edge, in points.
const EDGE: f64 = 8.0;

/// Which way the text under each of `rects` on `page` runs (`Markup::turns`).
pub fn under(s: &App, page: usize, rects: &[[f64; 4]]) -> Vec<u8> {
    s.tab().and_then(|t| t.doc.as_ref()).and_then(|d| d.text_page(page).ok()).map_or(Vec::new(), |tp| turned::under(&tp, rects))
}

fn page_size(s: &App, page: usize) -> [f64; 2] {
    s.tab().and_then(|t| t.view.layout.sizes.get(page)).map_or([612.0, 792.0], |z| [z.w as f64, z.h as f64])
}

/// How wide a box at `rect` on `page`, its text running `turn`, can grow: to the edge of the page
/// its lines run to.
pub fn room(s: &App, page: usize, rect: [f64; 4], turn: u8) -> f64 {
    let [w, h] = page_size(s, page);
    upright_rect([0.0, 0.0, w, h], turn)[2] - EDGE - upright_rect(rect, turn)[0]
}

/// Where the box at `rect` on `page` is typed in: there, or upright about its middle, on the page.
pub fn typed_at(s: &App, page: usize, rect: [f64; 4], turn: u8) -> [f64; 4] {
    if turn == 0 {
        return rect;
    }
    let [x0, y0, x1, y1] = upright_rect(rect, turn);
    let (size, [w, h]) = (page_size(s, page), [x1 - x0, y1 - y0]);
    let at = |i: usize, long: f64| ((rect[i] + rect[i + 2] - long) / 2.0).min(size[i] - EDGE - long).max(EDGE);
    let (x, y) = (at(0, w), at(1, h));
    [x, y, x + w, y + h]
}

/// `typed`, where the box at `rect` was typed in, as large as it is now, back on the page: its
/// text starts at the corner it did.
pub fn put_back(rect: [f64; 4], turn: u8, typed: [f64; 4]) -> [f64; 4] {
    if turn == 0 {
        return typed;
    }
    let [x0, y0, ..] = upright_rect(rect, turn);
    page_rect([x0, y0, x0 + typed[2] - typed[0], y0 + typed[3] - typed[1]], turn)
}
