//! The library's neutral hint pill (DESIGN.md: a confirmation is a neutral hint pill that leaves
//! with its countdown line; hover pauses it): what Delete did with Undo, a paper that was there
//! already with Add anyway, one that may be the same as another. One at a time: a new one takes
//! the place of the one before, and Undo goes with its pill (the folders go to the trash).

use crate::app::App;
use crate::chrome::{self, Countdown};
use rune::{El, Tx, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use std::time::{Duration, Instant};

/// How long a notice stays unless the pointer rests on it: long enough to reach Undo.
const SHOWN: Duration = Duration::from_secs(6);

pub enum Action {
    /// Delete's: the items back.
    Undo,
    /// A duplicate's: add it anyway (the request again, forced).
    AddAnyway(Box<super::ingest::Job>),
}

pub struct Notice {
    words: String,
    action: Option<Action>,
    countdown: Countdown,
}

pub fn show(s: &mut App, words: String, action: Option<Action>) {
    end(s);
    s.library.notice = Some(Notice { words, action, countdown: Countdown::new(SHOWN, Instant::now()) });
}

/// The notice goes (its time is up, or another takes its place): Delete's folders to the trash.
fn end(s: &mut App) {
    if let Some(n) = s.library.notice.take()
        && matches!(n.action, Some(Action::Undo))
    {
        super::trash::flush(s);
    }
}

pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let Some(until) = s.library.notice.as_ref().and_then(|n| n.countdown.until) else { return false };
    let now = Instant::now();
    if now < until {
        tx.wake_after(until - now);
        return false;
    }
    end(s);
    true
}

fn act(s: &mut App, tx: &mut Tx) {
    let Some(n) = s.library.notice.take() else { return };
    match n.action {
        Some(Action::Undo) => super::trash::undo(s),
        Some(Action::AddAnyway(job)) => super::ingest::again(s, *job, tx),
        None => {}
    }
}

pub fn pill(s: &App, k: &Kit) -> Option<El> {
    let n = s.library.notice.as_ref()?;
    let c = &k.c;
    let label = match &n.action {
        Some(Action::Undo) => Some(reader_i18n::t::undo()),
        Some(Action::AddAnyway(_)) => Some(reader_i18n::t::library_add_anyway()),
        None => None,
    };
    // The countdown line spans the pill: its words, the button's, and the paddings between.
    let words_w = rune::text::measure(&n.words, &[], k.ty.small_medium, None).0.ceil().min(520.0);
    let button_w = label.map_or(0.0, |l| rune::text::measure(l, &[], k.ty.small_medium, None).0.ceil() + 16.0 + 6.0);
    let w = 12.0 + words_w + button_w + if label.is_some() { 4.0 } else { 12.0 };
    let button = label.map(|l| Button::new(l).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press(act).build(k).key("library-notice-act"));
    let p = row()
        .key("library-notice")
        .role("status")
        .min_h(28.0)
        .py(2.0)
        .pl(12.0)
        .pr(if label.is_some() { 4.0 } else { 12.0 })
        .gap(6.0)
        .radius(14.0)
        .center_y()
        .shrink()
        .min_w(0.0)
        .fill(c.bg_base)
        .child(text(n.words.clone()).font(k.ty.small_medium).color(c.text_muted).wrap().shrink().min_w(0.0).max_w(520.0))
        .children(button)
        .child(n.countdown.line("library-notice-time", w, 14.0, k))
        .on_hover_change(|s: &mut App, over: bool, tx: &mut Tx| {
            if let Some(n) = &mut s.library.notice {
                n.countdown.hover(over, tx);
            }
        });
    Some(chrome::lifted(p, k))
}
