//! The library's neutral hint pill (interaction.md: a confirmation is a neutral hint pill that leaves
//! with its countdown line; hover pauses it): what was copied or exported, a paper that was there
//! already with Add anyway, one that may be the same as another. One at a time: a new one takes
//! the place of the one before. Delete's Undo is the trash's own pill (`trash::pill`), with its
//! own time, so a notice showing never ends a pending Undo.

use super::went::Went;
use crate::app::App;
use crate::chrome::{self, Countdown};
use reader_i18n::t;
use rune::{El, Tx, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use rune::time::Instant;
use std::time::Duration;

/// How long a notice stays unless the pointer rests on it: long enough to reach its button.
pub const SHOWN: Duration = Duration::from_secs(6);

pub enum Action {
    /// A duplicate's: add it anyway (the request again, forced).
    AddAnyway(Box<super::ingest::Job>),
    /// Adds into another project: go to it (`ingest::show_in`).
    Show(Box<super::ingest::ShowIn>),
    /// What is left to do is in Settings.
    Settings,
    /// The annotations these papers' PDFs came with, into the library (`exchange`).
    BringIn(Vec<super::exchange::Paper>),
    /// Items taken out of a collection: put them back (Undo).
    PutBack(Box<super::moves::PutBack>),
}

pub struct Notice {
    words: String,
    action: Option<Action>,
    countdown: Countdown,
}

impl Action {
    pub(super) fn went(&mut self, w: &Went) {
        match self {
            Action::AddAnyway(job) => {
                job.went(w);
            }
            Action::Show(show) => show.went(w),
            Action::BringIn(papers) => papers.iter_mut().for_each(|p| p.went(w)),
            Action::PutBack(p) => p.went(w),
            Action::Settings => {}
        }
    }
}

impl Notice {
    /// What its button is about is elsewhere now perhaps.
    pub(super) fn went(&mut self, w: &Went) {
        if let Some(a) = &mut self.action {
            a.went(w);
        }
    }

    /// It offers to bring annotations in ([`Action::BringIn`]), for these papers.
    pub(super) fn brings(&self) -> bool {
        matches!(self.action, Some(Action::BringIn(_)))
    }

    pub(super) fn papers(self) -> Vec<super::exchange::Paper> {
        if let Some(Action::BringIn(p)) = self.action { p } else { Vec::new() }
    }
}

pub fn show(s: &mut App, words: String, action: Option<Action>) {
    s.library.notice = Some(Notice { words, action, countdown: Countdown::new(SHOWN, Instant::now()) });
}

/// `all` one after the other: a language that ends its sentences with 。 has no space after them.
pub(super) fn sentences(all: &[String]) -> String {
    let tag = reader_i18n::Language::current().tag();
    all.join(if tag.starts_with("zh") || tag.starts_with("ja") { "" } else { " " })
}

/// What else there is to say of what the notice showing is about: after its words, its button kept.
pub(super) fn more(s: &mut App, words: String) {
    match s.library.notice.take() {
        Some(n) => show(s, sentences(&[n.words, words]), n.action),
        None => show(s, words, None),
    }
}

/// Whether the notice showing offers something about a paper that was added, or not.
pub(super) fn of_paper(s: &App) -> bool {
    matches!(s.library.notice, Some(Notice { action: Some(Action::AddAnyway(_) | Action::BringIn(_)), .. }))
}

pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let Some(until) = s.library.notice.as_ref().and_then(|n| n.countdown.until) else { return false };
    let now = Instant::now();
    if now < until {
        tx.wake_after(until - now);
        return false;
    }
    s.library.notice = None;
    true
}

fn act(s: &mut App, tx: &mut Tx) {
    let Some(n) = s.library.notice.take() else { return };
    match n.action {
        Some(Action::AddAnyway(job)) => super::ingest::again(s, *job, tx),
        Some(Action::Show(show)) => super::ingest::show_in(s, *show),
        Some(Action::BringIn(papers)) => super::exchange::bring_all(s, papers),
        Some(Action::Settings) => crate::settings::open(s, tx),
        Some(Action::PutBack(p)) => super::moves::run(s, super::moves::Todo::PutBack(*p)),
        None => {}
    }
}

/// Ctrl/Cmd+Z in the library, as the pill's Undo: true when there was one.
pub(super) fn undo(s: &mut App, tx: &mut Tx) -> bool {
    let has = can_undo(s);
    if has {
        act(s, tx);
    }
    has
}

pub(super) fn can_undo(s: &App) -> bool {
    matches!(s.library.notice, Some(Notice { action: Some(Action::PutBack(_)), .. }))
}

pub fn pill(s: &App, k: &Kit) -> Option<El> {
    let n = s.library.notice.as_ref()?;
    let label = n.action.as_ref().map(|a| match a {
        Action::AddAnyway(_) => reader_i18n::t::library_add_anyway(),
        Action::Show(_) => reader_i18n::t::library_show_project(),
        Action::BringIn(_) => reader_i18n::t::library_bring_in(),
        Action::Settings => reader_i18n::t::settings(),
        Action::PutBack(_) => reader_i18n::t::undo(),
    });
    let hover = |s: &mut App, over: bool, tx: &mut Tx| {
        if let Some(n) = &mut s.library.notice {
            n.countdown.hover(over, tx);
        }
    };
    Some(hint("library-notice", &n.words, label.map(|l| (l, act as Press)), &n.countdown, hover, k))
}

/// A pill button's action.
pub(super) type Press = fn(&mut App, &mut Tx);

/// A hint pill: its words, a ghost button when it has one, the time left along its foot; the
/// pointer on it holds the time (`hover`).
pub(super) fn hint(key: &'static str, words: &str, button: Option<(&str, Press)>, countdown: &Countdown, hover: fn(&mut App, bool, &mut Tx), k: &Kit) -> El {
    let c = &k.c;
    // The countdown line spans the pill: its words, the button's, and the paddings between.
    let words_w = rune::text::measure(words, &[], k.ty.small_medium, None).0.ceil().min(520.0);
    let button_w = button.map_or(0.0, |(l, _)| rune::text::measure(l, &[], k.ty.small_medium, None).0.ceil() + 16.0 + 6.0);
    let w = 12.0 + words_w + button_w + if button.is_some() { 4.0 } else { 12.0 };
    let has = button.is_some();
    let button = button.map(|(l, f)| Button::new(l).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press(f).build(k).key(format!("{key}-act")));
    let p = row()
        .key(key)
        .role("status")
        .min_h(28.0)
        .py(2.0)
        .pl(12.0)
        .pr(if has { 4.0 } else { 12.0 })
        .gap(6.0)
        .radius(14.0)
        .center_y()
        .shrink()
        .min_w(0.0)
        .fill(c.bg_base)
        .child(text(words.to_string()).font(k.ty.small_medium).color(c.text_muted).wrap().shrink().min_w(0.0).max_w(520.0))
        .children(button)
        .child(countdown.line(&format!("{key}-time"), w, 14.0, k))
        .on_hover_change(hover);
    chrome::lifted(p, k)
}

/// How many names a line of words has before "and n more".
const NAMED: usize = 3;

/// `names`, the first few of them and how many more.
pub(super) fn some_of(names: &[String]) -> String {
    let first = names.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > NAMED { t::library_keys_and_more(first, names.len() - NAMED) } else { first }
}
