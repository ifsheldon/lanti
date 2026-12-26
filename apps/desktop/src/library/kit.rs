//! What the library's pages are built of: the library's own, a reference file's and the reading
//! shelf's look and behave as one.

use super::{ingest, prefs};
use crate::app::App;
use reader_i18n::t;
use rune::{Align, Drag, El, Phase, Tx, col, el, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit};

/// The frame's corners, as the reader's (`chrome::FRAME_RADIUS`).
const FRAME_RADIUS: f32 = 10.0;
/// An empty state's paragraph: at most 64 Latin or 36 CJK characters wide (visual.md 3), so
/// about 13 pt × 36 for either.
pub const PARAGRAPH_W: f32 = 440.0;
/// A pane's edge the pointer takes to resize it.
const HANDLE_W: f32 = 6.0;
/// Dragged this far under its narrowest, a pane is put away.
const COLLAPSE: f32 = 64.0;
/// Below this the last of the columns shown at first would be cut off: title 200, authors 80 and
/// venue 64 at their narrowest, year 64 and added 100, tags 48, and a few points over. With more
/// columns the table scrolls sideways.
pub const TABLE_MIN: f32 = 560.0;

/// The raised frame the reader's pages sit in (`chrome::frame`), holding the library's view.
pub fn frame(content: El, k: &Kit, sidebar: bool) -> El {
    let c = &k.c;
    let inside = col().key("frame-clip").w_full().grow(1.0).min_h(0.0).clip_rounded(FRAME_RADIUS).child(content);
    let f = col().key("frame").grow(1.0).h_full().min_w(0.0).ml(if sidebar { 0.0 } else { crate::chrome::INSET }).mr(crate::chrome::INSET).radius(FRAME_RADIUS).fill(c.bg_deep).child(inside);
    let f = k.elevate(f, &k.elevation.raised);
    if sidebar { f } else { row().key("body").w_full().grow(1.0).min_h(0.0).pt(crate::chrome::INSET).pb(crate::chrome::INSET).child(f) }
}

/// `e`, over the page while the page stays in use (Add…, a tip, a pill): a press on it stops at it,
/// and the keyboard's focus stays where it is. A fill alone takes no press: one beside Add…'s text
/// landed in the title of the item under the card, which then took what was typed.
pub fn over_page(e: El) -> El {
    e.on_press(|_: &mut App| {}).preserve_focus_on_press(true)
}

/// A card [`over_page`].
pub fn floating(card: El, k: &Kit) -> El {
    k.elevate(over_page(card), &k.elevation.floating)
}

/// A pane's resizing edge: the pointer drags it 1:1 (interaction.md), within visual.md 7's range,
/// and past its narrowest puts the pane away. `detail`: the details pane's (its leading edge).
pub fn handle(key: &'static str, detail: bool) -> El {
    let pin = if detail { el().pin(Some(0.0), Some(0.0), None, Some(0.0)) } else { el().pin(None, Some(0.0), Some(0.0), Some(0.0)) };
    pin.key(key).w(HANDLE_W).cursor(rune::Cursor::ResizeEw).on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| {
        let p = &mut s.library.panes;
        let (now, (_, lo, hi)) = if detail { (p.detail, prefs::DETAIL) } else { (p.side, prefs::SIDE) };
        if d.phase == Phase::Down {
            d.data = now;
            return;
        }
        // The details pane grows to the start, the sidebar to the end; mirrored right to left.
        let rtl = crate::i18n::direction() == rune::Direction::Rtl;
        let dx = if detail != rtl { -d.dx } else { d.dx };
        let want = d.data + dx;
        tx.instant();
        if want < lo - COLLAPSE {
            if detail { p.detail_open = false } else { p.side_open = false }
        } else if detail {
            p.detail = want.clamp(lo, hi);
        } else {
            p.side = want.clamp(lo, hi);
        }
        if d.phase == Phase::Up {
            super::save_prefs(s);
        }
    })
}

/// A pane shown or put away from the bar: the change lands at once (interaction.md: a change that
/// resizes the content isn't animated).
pub fn set_pane(s: &mut App, detail: bool, open: bool) {
    let p = &mut s.library.panes;
    if detail { p.detail_open = open } else { p.side_open = open }
    super::save_prefs(s);
}

/// The details pane shown, if it was put away.
pub fn show_details(s: &mut App) {
    if !s.library.panes.detail_open {
        set_pane(s, true, true);
    }
}

/// An icon button in the bar: a pane's toggle.
pub fn pane_toggle(key: &'static str, icon: &'static rune::Icon, help: &str, f: fn(&mut App, &mut Tx), k: &Kit) -> El {
    IconButton::new(icon).variant(IconButtonVariant::GhostMuted).help(help.to_string()).on_press(f).build(k).key(key)
}

/// A line over a table that says something of what it shows: a mark, and the words in the room
/// that is left.
pub fn strip(key: &'static str, mark: El, words: El, k: &Kit) -> El {
    row()
        .key(key)
        .role("status")
        .w_full()
        .gap(8.0)
        .px(12.0)
        .py(6.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_weak)
        .child(mark)
        .child(words.grow(1.0).shrink().min_w(0.0))
}

/// An empty view: what goes here, in a headline and a sentence, and the one action, if any.
pub fn empty(title: &str, words: &str, action: Option<El>, k: &Kit) -> El {
    let c = &k.c;
    col()
        .key("library-empty")
        .w_full()
        .grow(1.0)
        .center()
        .gap(8.0)
        .px(24.0)
        .child(text(title.to_string()).font(rune::TextStyle::new(20.0, 600.0).lh(28.0)).color(c.text_strong).wrap().align(Align::Center).max_w(PARAGRAPH_W))
        // The search as typed is in these words: a pasted run with no spaces (citation keys joined
        // by commas) breaks anywhere, and a very long one stops at three lines with "…".
        .child(text(words.to_string()).font(k.ty.ui).color(c.text_muted).wrap_anywhere().max_lines(3).align(Align::Center).max_w(PARAGRAPH_W))
        .children(action.map(|a| a.mt(8.0)))
}

/// An action that failed, until it's closed.
pub fn failed_pill(s: &App, k: &Kit) -> Option<El> {
    s.library.failed.as_ref().map(|f| {
        let details = f.details.clone().map(|why| crate::chrome::Details {
            why,
            shown: f.shown,
            toggle: |s: &mut App| {
                if let Some(f) = &mut s.library.failed {
                    f.shown = !f.shown;
                }
            },
        });
        let fix = ingest::can_retry(s).then(|| crate::chrome::fix("library-retry-add", t::library_try_again(), ingest::retry, k));
        over_page(crate::chrome::error_pill(crate::chrome::Failed { key: "library-error", title: f.title.clone(), about: None, fix, details, close: |s: &mut App| s.library.failed = None }, k))
    })
}
