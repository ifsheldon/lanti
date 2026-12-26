//! The tips (spec 10.1): four, one at a time, each beside what it's about, for someone whose
//! library was just made, or asked for again. Each goes on when the person has done it (a paper is
//! in, it's open, something in it is marked, its BibTeX is copied) or by Next, so someone with no
//! paper to add yet can read them all: with none to point at, they stand over the table's place.
//! They're in nothing's way: no veil, no focus taken, and in another tab they aren't there until
//! the person is back. Close ends them for good.
//!
//! The step is the app's, not a window's; the window used last shows it.

use crate::library::{annotations, notice};
use super::welcome;
use crate::app::App;
use reader_i18n::t;
use rune::{Align, El, Side, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed};

const ADD: u8 = 1;
const OPEN: u8 = 2;
const MARK: u8 = 3;
const CITE: u8 = 4;

/// The step it's at; 0, none.
static STEP: AtomicU8 = AtomicU8::new(0);
/// Asked for again: the papers there already aren't the one the first tip asks for.
static AGAIN: AtomicBool = AtomicBool::new(false);
/// Which showing of them this is, for each window to count its papers once from its start.
static SHOWING: AtomicU64 = AtomicU64::new(0);

/// The papers of the project a window shows, as far as they were counted.
#[derive(Default)]
pub struct Counted {
    showing: u64,
    project: Option<PathBuf>,
    /// `State::data_rev`.
    rev: u64,
    /// How many there were when the tips began, or the project was shown: one more is one added.
    had: usize,
}

/// Whether the tip is in the window: where things are is known only while drawing.
static DRAWN: AtomicBool = AtomicBool::new(false);

/// As the app starts, where the last run left them.
pub fn resume(step: u8) {
    if step <= CITE {
        STEP.store(step, Relaxed);
    }
}

pub fn start(again: bool) {
    AGAIN.store(again, Relaxed);
    SHOWING.fetch_add(1, Relaxed);
    go(ADD);
}

/// There is a library to show around in.
pub fn can_show(s: &App) -> bool {
    crate::library::ON_DISK && s.library.global.is_some()
}

/// The palette's: the tips alone.
pub fn again(s: &mut App, tx: &mut Tx) {
    if s.settings.open {
        crate::settings::leave(s, tx);
    }
    crate::library::show(s);
    start(true);
}

fn go(step: u8) {
    STEP.store(step, Relaxed);
    welcome::keep(|st| st.tour = step);
    // The other windows show or drop it too.
    crate::library::wake();
}

/// Items with a PDF to open.
fn papers(s: &App) -> usize {
    s.library.data.as_ref().map_or(0, |d| d.lib.items.iter().filter(|i| crate::library::main_attachment(i).is_some()).count())
}

/// Whether a paper was added to the project shown. Counted only when its items changed.
fn added(s: &mut App) -> bool {
    let (showing, rev) = (SHOWING.load(Relaxed), s.library.data_rev);
    let c = &s.library.counted;
    let begun = c.showing == showing && c.project == s.library.current;
    if s.library.data.is_none() || s.library.stale() || begun && c.rev == rev {
        return false;
    }
    let papers = papers(s);
    // The first time, papers there already do.
    let had = if begun { s.library.counted.had } else if AGAIN.load(Relaxed) { papers } else { 0 };
    s.library.counted = Counted { showing, project: s.library.current.clone(), rev, had };
    papers > had
}

/// Whether the step under way was done since.
pub fn poll(s: &mut App) -> bool {
    let next = match STEP.load(Relaxed) {
        ADD if added(s) => OPEN,
        OPEN if !crate::library::home(s) && annotations::mode(s, s.active).is_some() => MARK,
        _ => return false,
    };
    go(next);
    true
}

/// A mark was made on a paper.
pub fn marked() {
    if STEP.load(Relaxed) == MARK {
        go(CITE);
    }
}

/// BibTeX was copied: the confirmation's last words when it was the tips' last step.
pub fn copied() -> Option<&'static str> {
    (STEP.load(Relaxed) == CITE).then(|| {
        go(0);
        t::tour_done()
    })
}

fn next(s: &mut App) {
    match STEP.load(Relaxed) {
        0 => {}
        CITE => {
            go(0);
            notice::show(s, t::tour_done().to_string(), None);
        }
        n => go(n + 1),
    }
}

/// The table's place in the library, full or empty.
const LIST: &str = "library-list";

/// What the step points at now ([`LIST`]: nothing, it stands there), and what it says; none, when
/// it isn't in the window.
fn tip(s: &App) -> Option<(String, &'static str)> {
    let there = |key: &str| rune::memo::layout_size(key).is_some();
    let library = crate::library::shown(s);
    // The row picked (a paper just added is), else the first with a paper.
    let row = || {
        let d = s.library.data.as_ref()?;
        let has = |i: &usize| d.lib.items.get(*i).is_some_and(|it| crate::library::main_attachment(it).is_some());
        let i = s.library.selected().filter(has).or_else(|| s.library.visible.iter().copied().find(|i| has(i)))?;
        d.ids.get(i).cloned()
    };
    Some(match STEP.load(Relaxed) {
        ADD if library && s.library.ingest.field.is_none() => ("library-add".to_string(), t::tour_add()),
        OPEN if library => row().map_or_else(|| (LIST.to_string(), t::tour_open_none()), |r| (r, t::tour_open())),
        MARK if annotations::mode(s, s.active).is_some() && !crate::library::home(s) => ("tool-highlight".to_string(), t::tour_mark()),
        MARK if library => (row().unwrap_or_else(|| LIST.to_string()), t::tour_mark_library()),
        CITE if !library => ("t-library".to_string(), t::tour_back()),
        CITE if there("library-copy-bib") => ("library-copy-bib".to_string(), t::tour_cite()),
        // The details put away, or no room for them.
        CITE => (row().unwrap_or_else(|| LIST.to_string()), t::tour_cite_menu()),
        _ => return None,
    })
}

/// Esc, with nothing over the tip to close: Close.
pub fn escape(s: &App) -> bool {
    let up = showing(s) && DRAWN.load(Relaxed);
    if up {
        go(0);
    }
    up
}

/// Whether this window shows the tips.
fn showing(s: &App) -> bool {
    STEP.load(Relaxed) != 0 && !s.settings.open && welcome::up(s).is_none() && s.library.drag.is_none() && s.shared.windows.last_used().is_none_or(|w| w == s.id)
}

/// The tip and the ring round what it points at, over the window's body and under all that opens.
pub fn layers(s: &App, k: &Kit, layer: &mut Vec<El>) {
    if !showing(s) {
        return;
    }
    let step = STEP.load(Relaxed);
    let found = tip(s).and_then(|t| rune::memo::layout_size(&t.0).map(|size| (t, size)));
    DRAWN.store(found.is_some(), Relaxed);
    let Some(((key, words), [w, h])) = found else { return };
    let pointed = key != LIST;
    // At nothing: near the top of the table's place, over where the first papers go.
    let gap = if pointed { 10.0 } else { 16.0 - h };
    layer.extend(pointed.then(|| el().key("tour-ring").size(w + 6.0, h + 6.0).radius(8.0).border(2.0, k.c.border_focus).a11y_hidden().anchored(key.clone(), Side::Bottom, Align::Center, -(h + 3.0)).anchored_flip(false).anchored_margin(0.0)));
    let small = |words: &str, v: ButtonVariant, key: &str, f: fn(&mut App)| Button::new(words.to_string()).variant(v).control_size(ControlSize::Small).on_press(f).build(k).key(key.to_string());
    let last = step == CITE && crate::library::shown(s);
    let on = if last {
        Some(small(t::tour_ok(), ButtonVariant::Neutral, "tour-ok", next))
    } else {
        (step != CITE).then(|| small(t::tour_next(), ButtonVariant::Neutral, "tour-next", next))
    };
    let foot = row()
        .w_full()
        .gap(4.0)
        .center_y()
        .child(text(format!("{step} / {CITE}")).font(k.ty.small.features(crate::chrome::TNUM)).color(k.c.text_faint))
        .child(el().grow(1.0))
        .children((!last).then(|| small(t::close(), ButtonVariant::Ghost, "tour-close", |_| go(0))))
        .children(on);
    let bubble = col()
        .key("tour-tip")
        .role("status")
        .w(280.0)
        .pt(12.0)
        .pb(8.0)
        .pl(14.0)
        .pr(8.0)
        .gap(8.0)
        .radius(10.0)
        .fill(k.c.bg_base)
        .child(text(words).font(k.ty.ui).color(k.c.text_base).wrap().w_full().pr(6.0))
        .child(foot);
    layer.push(k.elevate(bubble, &k.elevation.floating).anchored(key, Side::Bottom, Align::Center, gap).anchored_flip(pointed));
}
