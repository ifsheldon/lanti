//! A tab dragged out of its window. Let go of outside, it opens in a window of its own under the
//! pointer; over another window's tabs, it goes among them, where that window shows it would.
//! Inside its window the drag is what it was: back in the strip, or into a split (split.rs).
//!
//! The pointer belongs to the window the drag began in, which tells the others where it is
//! ([`super::open::Exchange::over`]); each knows its own tabs' places and answers whether it
//! takes the tab. Where the system says no window's place (Wayland), only leaving the window
//! counts, and a new window goes where the desktop puts it.

use super::{Id, open, wake};
use crate::app::App;
use crate::rail::Place;
use reader_i18n::t;
use rune::{El, Tx, WindowPlacement, col, el, row, text};
use rune_kit::Kit;
use std::collections::HashMap;

/// Where the pointer is in a new window: about the middle of its document's tab.
const HOLD: [f64; 2] = [270.0, 22.0];
/// The same with the tabs down the side.
const HOLD_SIDE: [f64; 2] = [90.0, 90.0];

/// What letting go does while a tab is outside its window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    New,
    Into(Id),
}

/// A tab dragged over another window: which it is, where in its points, and whether it's over
/// its tabs, which it answers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Over {
    pub to: Id,
    pub at: [f32; 2],
    pub taken: bool,
}

/// Another window's tab over this one's.
#[derive(Default)]
pub struct Incoming {
    at: [f32; 2],
    /// Its tabs' places, by id, and the end of the strip.
    tabs: HashMap<u64, [f32; 4]>,
    end: Option<[f32; 4]>,
}

/// The dragged tab moved, `torn` off the strip, the pointer at `at` in the window and at `screen`
/// on the desktop (physical pixels).
pub fn moved(s: &mut App, id: u64, at: [f32; 2], screen: Option<(i32, i32)>, torn: bool, tx: &mut Tx) {
    if !super::BUILT {
        return;
    }
    s.dragged = Some(id);
    tx.read_layout("root", move |s: &mut App, rect: Option<[f32; 4]>, _: &mut Tx| {
        // Let go of in the frame it moved in: this comes after.
        let (Some([_, _, w, h]), Some(_)) = (rect, s.dragged.filter(|d| *d == id)) else { return };
        let inside = (0.0..w).contains(&at[0]) && (0.0..h).contains(&at[1]);
        let can = s.tabs.iter().position(|t| t.id == id).is_some_and(|i| open::movable(s, i));
        s.drag_out = (torn && !inside && can).then(|| target(s, screen));
        if s.drag_out.is_some() {
            s.split_drop = None;
        } else {
            tell(s, None);
        }
    });
}

/// Which window the pointer is over, told where; and what letting go there does.
fn target(s: &App, screen: Option<(i32, i32)>) -> Out {
    let under = screen.and_then(|p| s.shared.windows.all().into_iter().filter(|w| *w != s.id).find_map(|w| Some((w, within(&s.shared.exchange.place(w)?, p, s.scale)?))));
    let was = s.shared.exchange.over.get();
    let taken = under.is_some_and(|(w, _)| was.is_some_and(|o| o.to == w && o.taken));
    tell(s, under.map(|(to, at)| Over { to, at, taken }));
    match under {
        Some((w, _)) if taken => Out::Into(w),
        _ => Out::New,
    }
}

fn tell(s: &App, over: Option<Over>) {
    if s.shared.exchange.over.replace(over) != over {
        wake();
    }
}

/// `screen` in the points of the window at `p`, if it's in it. macOS puts all displays in one
/// space of points, and gives them as pixels at the scale of the window that was asked.
fn within(p: &WindowPlacement, screen: (i32, i32), scale: f32) -> Option<[f32; 2]> {
    let (x, y) = (f64::from(screen.0), f64::from(screen.1));
    let (left, top) = (f64::from(p.content_position.0), f64::from(p.content_position.1));
    let (x, y) = if cfg!(target_os = "macos") {
        (x / f64::from(scale) - left / p.scale, y / f64::from(scale) - top / p.scale)
    } else {
        ((x - left) / p.scale, (y - top) / p.scale)
    };
    let (w, h) = p.logical_content_size();
    let at = [x as f32, y as f32];
    ((0.0..w).contains(&at[0]) && (0.0..h).contains(&at[1])).then_some(at)
}

/// Let go of. False when that was inside the window: a split's or nothing.
pub fn dropped(s: &mut App, id: u64, screen: Option<(i32, i32)>, tx: &mut Tx) -> bool {
    s.dragged = None;
    let Some(out) = s.drag_out.take() else { return false };
    match out {
        Out::New => {
            tell(s, None);
            let place = under(s, screen);
            open::to_new_window(s, id, place);
        }
        // Where it goes, that window has worked out: it's told no more after it took it.
        Out::Into(w) => open::to_window(s, id, w, tx),
    }
    true
}

/// The drag was given up (Esc, the window left).
pub fn over(s: &mut App) {
    s.dragged = None;
    s.drag_out = None;
    s.split_drop = None;
    tell(s, None);
}

/// As large as this window, its tab under the pointer.
fn under(s: &App, screen: Option<(i32, i32)>) -> Option<WindowPlacement> {
    let (x, y) = screen?;
    let from = s.window.filter(crate::session::SavedWindow::valid)?;
    let hold = if s.tab_layout.vertical { HOLD_SIDE } else { HOLD };
    // Points are pixels of the display it lands on, but on macOS (`within`).
    let on = rune::displays().into_iter().find(|d| (d.position.0..d.position.0 + d.size.0 as i32).contains(&x) && (d.position.1..d.position.1 + d.size.1 as i32).contains(&y));
    let scale = on.filter(|_| !cfg!(target_os = "macos")).map_or(f64::from(s.scale), |d| d.scale);
    let (w, h) = from.size_points();
    let px = |v: f64| (v * scale) as i32;
    Some(WindowPlacement { position: (x - px(hold[0]), y - px(hold[1])), content_size: (px(f64::from(w)) as u32, px(f64::from(h)) as u32), scale, ..Default::default() })
}

/// Once a frame: whether another window's tab is over this one's tabs, and where it would go.
/// True when that changed.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    // Given up without a word: Esc in the strip.
    if s.drag_out.is_some() && s.tab_groups.is_empty() && s.tab_drag.dragging().is_none() {
        over(s);
        return true;
    }
    let mine = s.shared.exchange.over.get().filter(|o| o.to == s.id);
    let Some(o) = mine else {
        return s.incoming.take().is_some();
    };
    if s.incoming.as_ref().is_some_and(|i| i.at == o.at) {
        return false;
    }
    s.incoming.get_or_insert_default().at = o.at;
    for id in s.tabs.iter().map(|t| t.id) {
        tx.read_layout(format!("t-{id}"), move |s: &mut App, rect: Option<[f32; 4]>, _: &mut Tx| {
            if let (Some(i), Some(r)) = (&mut s.incoming, rect) {
                i.tabs.insert(id, r);
            }
        });
    }
    tx.read_layout("new-tab", move |s: &mut App, rect: Option<[f32; 4]>, _: &mut Tx| {
        if let Some(i) = &mut s.incoming {
            i.end = rect;
        }
        let taken = on_tabs(s, o.at);
        let x = &s.shared.exchange;
        if x.over.get().is_some_and(|now| now.to == s.id && now.taken != taken) {
            x.over.set(x.over.get().map(|now| Over { taken, ..now }));
            wake();
        }
    });
    true
}

/// Whether point `at` is on the window's tabs: the band across its top or foot, or the rail.
fn on_tabs(s: &App, at: [f32; 2]) -> bool {
    let (w, h) = s.window.map_or((at[0] + 1.0, at[1] + 1.0), |w| w.size_points());
    match crate::rail::place(s.tab_layout) {
        Place::Top => at[1] < crate::chrome::TITLEBAR_H,
        Place::Bottom => at[1] > h - crate::rail::FOOT,
        Place::Left => at[0] < crate::rail::reserved(s.tab_layout, w),
        Place::Right => at[0] > w - crate::rail::reserved(s.tab_layout, w),
    }
}

/// Where among the documents' tabs the one over them would go.
pub fn slot(s: &App) -> Option<usize> {
    let i = s.incoming.as_ref()?;
    let before = |r: &[f32; 4]| match () {
        _ if s.tab_layout.vertical => r[1] + r[3] * 0.5 < i.at[1],
        _ if crate::rail::rtl() => r[0] + r[2] * 0.5 > i.at[0],
        _ => r[0] + r[2] * 0.5 < i.at[0],
    };
    Some(s.tabs.iter().filter(|t| i.tabs.get(&t.id).is_some_and(before)).count())
}

/// The line between two tabs where the one over them would go.
pub fn line(s: &App, k: &Kit) -> Option<El> {
    if !s.shared.exchange.over.get().is_some_and(|o| o.to == s.id && o.taken) {
        return None;
    }
    let at = slot(s)?;
    let i = s.incoming.as_ref()?;
    // The near edge of the tab it goes before, else the start of what follows the last.
    let next = s.tabs.get(at).and_then(|t| i.tabs.get(&t.id)).copied().or(i.end)?;
    let bar = el().key("tab-incoming").fill(k.c.border_focus).radius(1.0);
    Some(if s.tab_layout.vertical {
        bar.absolute(next[0], next[1] - 2.0).size(next[2], 2.0)
    } else {
        let x = if crate::rail::rtl() { next[0] + next[2] + 1.0 } else { next[0] - 3.0 };
        bar.absolute(x, next[1]).size(2.0, next[3])
    })
}

/// What letting go would do, said over the page the tab shows.
pub fn tint(s: &App, k: &Kit) -> Option<El> {
    let words = match s.drag_out? {
        Out::New => t::mobile_move_to_new_window().to_string(),
        Out::Into(w) => t::move_to_window(&open::others(s).into_iter().find(|(x, _)| *x == w)?.1).to_string(),
    };
    let [w, h] = s.canvas;
    Some(col().key("drag-out").absolute(0.0, 0.0).size(w, h).fill(k.c.bg_accent.alpha(0.12)).center()
            .child(row().px(12.0).py(6.0).radius(k.radius.md).fill(k.c.bg_base).border(1.0, k.c.border_focus).child(text(words).font(k.ty.ui_medium).color(k.c.text_strong))))
}
