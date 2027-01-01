//! A tab dragged out of its window. Outside, a window of its own follows the pointer, and is where
//! the tab is when it's let go of; over another window's tabs, it goes among them, where that window
//! shows it would. Inside its window the drag is what it was: back in the strip, or into a split
//! (split.rs).
//!
//! The window that follows shows another view of the document ([`Flight`]). The tab itself goes
//! there only when it's let go of: the drag is its strip's until then, and giving it up only
//! closes that window. Where the system can't hide a window without ending the drag (Linux), the
//! new window opens when the tab is let go of.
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

/// The window following the pointer with a dragged tab.
pub struct Flight {
    from: Id,
    to: Id,
    /// The view of the document it shows until the tab is there.
    view: u64,
    window: rune::WindowHandle,
}

/// Hidden over tabs that would take the tab, a window has to keep the drag going.
const FOLLOWS: bool = cfg!(any(target_os = "macos", windows));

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
        fly(s, id, screen);
        if s.drag_out.is_some() {
            s.split_drop = None;
        } else {
            tell(s, None);
        }
    });
}

/// The window that follows is under the pointer: opened when the tab first leaves its own, and
/// hidden where letting go wouldn't leave the tab in it.
fn fly(s: &mut App, id: u64, screen: Option<(i32, i32)>) {
    let shows = s.drag_out == Some(Out::New);
    let x = std::rc::Rc::clone(&s.shared);
    if let Some(f) = x.exchange.flight.borrow().as_ref() {
        if shows && let (Some((x, y)), Some(place)) = (screen, under(s, screen)) {
            if cfg!(target_os = "macos") {
                // In points, which don't depend on the display it crosses to.
                let (scale, hold) = (f64::from(s.display_scale()), hold(s));
                f.window.set_logical_position((f64::from(x) / scale - hold[0], f64::from(y) / scale - hold[1]));
            } else {
                f.window.set_position(place.position);
            }
        }
        show(f, shows);
        return;
    }
    if FOLLOWS && shows && let Some(place) = under(s, screen) && let Some((to, view, window)) = open::follow(s, id, place) {
        *x.exchange.flight.borrow_mut() = Some(Flight { from: s.id, to, view, window });
    }
}

fn show(f: &Flight, shows: bool) {
    if f.window.is_concealed() == shows {
        f.window.set_concealed(!shows);
    }
}

/// The tab didn't go to the window that followed it from here: that one closes.
fn call_off(s: &App) {
    let x = &s.shared.exchange;
    let Some(f) = x.flight.borrow_mut().take_if(|f| f.from == s.id) else { return };
    f.window.set_concealed(true);
    if let Some(h) = super::handle(f.to) {
        h.update(move |s: &mut App, tx: &mut Tx| {
            forget_view(s, f.view);
            tx.close_window();
        });
    }
}

/// This window closed, whichever end of a drag it was.
pub fn closed(s: &App) {
    call_off(s);
    s.shared.exchange.flight.borrow_mut().take_if(|f| f.to == s.id);
}

/// The dragged tab has come to this window: if it followed, the view it showed meanwhile goes.
pub fn landed(s: &mut App) {
    let flight = s.shared.exchange.flight.borrow_mut().take_if(|f| f.to == s.id);
    if let Some(f) = flight {
        forget_view(s, f.view);
    }
}

/// The system couldn't make the window that was to follow.
pub fn lost(s: &mut App) {
    landed(s);
}

/// Takes off a view that was never a tab of the person's: it isn't among the recent files.
fn forget_view(s: &mut App, view: u64) {
    if let Some(i) = s.tabs.iter().position(|t| t.id == view) {
        let tab = s.remove_tab(i, true);
        crate::documents::closed(s, tab.id, tab.edit.open);
    }
}

/// In the window's own points, which the system's text size makes larger than the view's.
fn hold(s: &App) -> [f64; 2] {
    let k = f64::from(crate::app::sanitize_text_scale(s.text_scale));
    if s.tab_layout.vertical { HOLD_SIDE } else { HOLD }.map(|v| v * k)
}

/// Which window the pointer is over, told where; and what letting go there does.
fn target(s: &App, screen: Option<(i32, i32)>) -> Out {
    let follower = s.shared.exchange.flight.borrow().as_ref().map(|f| f.to);
    let under = screen.and_then(|p| s.shared.windows.all().into_iter().filter(|w| *w != s.id && Some(*w) != follower).find_map(|w| Some((w, within(&s.shared.exchange.place(w)?, p, s.display_scale())?))));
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
    let Some(out) = s.drag_out.take() else {
        call_off(s);
        return false;
    };
    let follower = s.shared.exchange.flight.borrow().as_ref().map(|f| f.to);
    match out {
        Out::New if let Some(to) = follower => {
            tell(s, None);
            if !open::into_follower(s, id, to) {
                call_off(s);
            }
        }
        Out::New => {
            tell(s, None);
            let place = under(s, screen);
            open::to_new_window(s, id, place);
        }
        // Where it goes, that window has worked out: it's told no more after it took it.
        Out::Into(w) => {
            call_off(s);
            open::to_window(s, id, w, tx);
        }
    }
    true
}

/// A tab dragged by its title, `across` points off the strip: a drag that starts across the strip is
/// the title's own, and not the strip's (`chrome::rename_title_trigger`). It does as the strip's.
pub fn by_title(s: &mut App, id: u64, d: &rune::Drag, across: f32, tx: &mut Tx) {
    let torn = across.abs() > 20.0;
    match d.phase {
        rune::Phase::Move if torn || s.dragged_by_title => {
            s.dragged_by_title = true;
            crate::split::tear_move(s, d.window_point(), torn);
            moved(s, id, d.window_point(), d.screen_point(), torn, tx);
        }
        rune::Phase::Up if std::mem::take(&mut s.dragged_by_title) => {
            if d.cancelled() {
                over(s);
            } else if !dropped(s, id, d.screen_point(), tx) {
                crate::split::tear_out(s, &id.to_string(), Some(d.window_point()));
            }
        }
        _ => tx.live_only(),
    }
}

/// The drag was given up (Esc, the window left).
pub fn over(s: &mut App) {
    s.dragged = None;
    s.drag_out = None;
    s.split_drop = None;
    tell(s, None);
    call_off(s);
}

/// As large as this window, its tab under the pointer.
fn under(s: &App, screen: Option<(i32, i32)>) -> Option<WindowPlacement> {
    let (x, y) = screen?;
    let from = s.window.filter(crate::session::SavedWindow::valid)?;
    let hold = hold(s);
    // Points are pixels of the display it lands on, but on macOS (`within`).
    let on = rune::displays().into_iter().find(|d| (d.position.0..d.position.0 + d.size.0 as i32).contains(&x) && (d.position.1..d.position.1 + d.size.1 as i32).contains(&y));
    let scale = on.filter(|_| !cfg!(target_os = "macos")).map_or(f64::from(s.display_scale()), |d| d.scale);
    let (w, h) = from.size_points();
    let px = |v: f64| (v * scale) as i32;
    Some(WindowPlacement { position: (x - px(hold[0]), y - px(hold[1])), content_size: (px(f64::from(w)) as u32, px(f64::from(h)) as u32), scale, ..Default::default() })
}

/// Once a frame: whether another window's tab is over this one's tabs, and where it would go.
/// True when that changed.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    // Given up without a word: Esc in the strip.
    let flies = s.shared.exchange.flight.borrow().as_ref().is_some_and(|f| f.from == s.id);
    if (s.drag_out.is_some() || flies && s.dragged.is_some()) && s.tab_groups.is_empty() && s.tab_drag.dragging().is_none() && !s.dragged_by_title {
        over(s);
        return true;
    }
    // The window under the pointer says after the pointer came whether that's on its tabs: it may
    // not move again before the tab is let go of.
    if s.drag_out.is_some() {
        let out = s.shared.exchange.over.get().filter(|o| o.taken).map_or(Out::New, |o| Out::Into(o.to));
        if s.drag_out != Some(out) {
            s.drag_out = Some(out);
            if let Some(f) = s.shared.exchange.flight.borrow().as_ref() {
                show(f, out == Out::New);
            }
            return true;
        }
    }
    let mine = s.shared.exchange.over.get().filter(|o| o.to == s.id);
    let Some(o) = mine else {
        return s.incoming.take().is_some();
    };
    // From the window's points to the view's, which the tabs are laid out in.
    let k = crate::app::sanitize_text_scale(s.text_scale);
    let at = o.at.map(|v| v / k);
    if s.incoming.as_ref().is_some_and(|i| i.at == at) {
        return false;
    }
    s.incoming.get_or_insert_default().at = at;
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
        let taken = on_tabs(s, at);
        let x = &s.shared.exchange;
        if x.over.get().is_some_and(|now| now.to == s.id && now.taken != taken) {
            x.over.set(x.over.get().map(|now| Over { taken, ..now }));
            wake();
        }
    });
    true
}

/// Whether point `at` of the view is on the window's tabs: the band across its top or foot, or the
/// rail.
fn on_tabs(s: &App, at: [f32; 2]) -> bool {
    let k = crate::app::sanitize_text_scale(s.text_scale);
    let (w, h) = s.window.map_or((at[0] + 1.0, at[1] + 1.0), |w| {
        let (w, h) = w.size_points();
        (w / k, h / k)
    });
    match crate::rail::place(s.tab_layout) {
        Place::Top => at[1] < crate::chrome::titlebar_h(s.text_scale),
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
    let [w, h] = s.canvas;
    // In the window under the pointer already.
    if s.drag_out? == Out::New && s.shared.exchange.flight.borrow().is_some() {
        return Some(col().key("drag-out").absolute(0.0, 0.0).size(w, h).fill(k.c.bg_deep));
    }
    let words = match s.drag_out? {
        Out::New => t::mobile_move_to_new_window().to_string(),
        Out::Into(w) => t::move_to_window(&open::others(s).into_iter().find(|(x, _)| *x == w)?.1).to_string(),
    };
    Some(col().key("drag-out").absolute(0.0, 0.0).size(w, h).fill(k.c.bg_accent.alpha(0.12)).center()
            .child(row().px(12.0).py(6.0).radius(k.radius.md).fill(k.c.bg_base).border(1.0, k.c.border_focus).child(text(words).font(k.ty.ui_medium).color(k.c.text_strong))))
}
