//! The library's neutral hint pill (interaction.md: a confirmation is a neutral hint pill that leaves
//! with its countdown line; hover pauses it): what was copied or exported, a paper that was there
//! already with Add anyway, one that may be the same as another with a way to merge them. One at a time: a new one takes
//! the place of the one before. What can be undone has pills
//! of its own (`undo`), with their own time, so a notice showing never ends an Undo.

use super::annotations::exchange;
use super::backend::moved::Moved;
use super::{citing, ingest, merging};
use crate::app::App;
use crate::chrome::{self, Countdown};
use reader_i18n::t;
use rune::{El, Tx, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use rune::time::Instant;
use std::path::PathBuf;
use std::time::Duration;

/// How long a notice stays unless the pointer rests on it: long enough to reach its button.
pub const SHOWN: Duration = Duration::from_secs(6);

pub enum Action {
    /// A duplicate's: add it anyway (the request again, forced), or to the item that is there when the
    /// request says so ([`lanti_library::ingest::AddOptions::to`]).
    AddAnyway(Box<ingest::ToAdd>),
    /// Adds into another project: go to it (`ingest::show_in`).
    Show(Box<ingest::ShowIn>),
    /// What is left to do is in Settings.
    Settings,
    /// The annotations these papers' PDFs came with, into the library (`exchange`).
    BringIn(Vec<exchange::Paper>),
    /// Two items of the project at this path that may be the same work, by their keys: beside each
    /// other, to be merged (`merging`).
    Compare(PathBuf, [String; 2]),
    /// References were copied: again, in another style (`citing`).
    #[cfg_attr(target_arch = "wasm32", expect(dead_code, reason = "nothing is cited in the browser"))]
    ChangeStyle,
}

pub struct Notice {
    words: String,
    action: Option<Action>,
    countdown: Countdown,
}

impl Action {
    pub(super) fn follow(&mut self, moved: &Moved) {
        match self {
            Action::AddAnyway(job) => {
                job.follow(moved);
            }
            Action::Show(show) => show.follow(moved),
            Action::BringIn(papers) => papers.iter_mut().for_each(|p| p.follow(moved)),
            Action::Compare(root, keys) => keys.iter_mut().for_each(|key| moved.follow_key(root, key)),
            Action::Settings | Action::ChangeStyle => {}
        }
    }
}

impl Notice {
    /// What its button is about is elsewhere now perhaps.
    pub(super) fn follow(&mut self, moved: &Moved) {
        if let Some(a) = &mut self.action {
            a.follow(moved);
        }
    }

    /// It offers to bring annotations in ([`Action::BringIn`]), for these papers.
    pub(super) fn brings(&self) -> bool {
        matches!(self.action, Some(Action::BringIn(_)))
    }

    pub(super) fn papers(self) -> Vec<exchange::Paper> {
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

/// What else there is to say of what the notice showing is about: after its words, its button kept,
/// or with `action` when it has none.
pub(super) fn more(s: &mut App, words: String, action: Option<Action>) {
    match s.library.notice.take() {
        Some(n) => show(s, sentences(&[n.words, words]), n.action.or(action)),
        None => show(s, words, action),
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
        Some(Action::AddAnyway(job)) => ingest::again(s, *job, tx),
        Some(Action::Show(show)) => ingest::show_in(s, *show),
        Some(Action::BringIn(papers)) => exchange::bring_all(s, papers),
        Some(Action::Compare(root, keys)) => merging::open_keys(s, &root, &keys),
        Some(Action::Settings) => crate::settings::open(s, tx),
        Some(Action::ChangeStyle) => citing::change_style(s, tx),
        None => {}
    }
}

pub fn pill(s: &App, k: &Kit) -> Option<El> {
    let n = s.library.notice.as_ref()?;
    let label = n.action.as_ref().map(|a| {
        match a {
        Action::AddAnyway(job) => return job.to().map_or_else(|| t::library_add_anyway().to_string(), t::library_drop_attach),
        Action::Show(_) => reader_i18n::t::library_show_project(),
        Action::BringIn(_) => reader_i18n::t::library_bring_in(),
        Action::Compare(..) => reader_i18n::t::library_compare_merge(),
        Action::Settings => reader_i18n::t::settings(),
        Action::ChangeStyle => reader_i18n::t::library_style_change(),
        }
        .to_string()
    });
    let hover = |s: &mut App, over: bool, tx: &mut Tx| {
        if let Some(n) = &mut s.library.notice {
            n.countdown.hover(over, tx);
        }
    };
    Some(hint("library-notice", &n.words, label.as_deref().map(|l| (l, act)), &n.countdown, hover, k))
}

/// A hint pill: its words, a ghost button when it has one, the time left along its foot; the
/// pointer on it holds the time (`hover`).
pub(super) fn hint(key: &'static str, words: &str, button: Option<(&str, impl Fn(&mut App, &mut Tx) + 'static)>, countdown: &Countdown, hover: impl Fn(&mut App, bool, &mut Tx) + 'static, k: &Kit) -> El {
    let c = &k.c;
    // The countdown line spans the pill: its words, the button's, and the paddings between.
    let words_w = rune::text::measure(words, &[], k.ty.small_medium, None).0.ceil().min(520.0);
    let button_w = button.as_ref().map_or(0.0, |(l, _)| rune::text::measure(l, &[], k.ty.small_medium, None).0.ceil() + 16.0 + 6.0);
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
    chrome::lifted(super::kit::over_page(p), k)
}

/// `kinds`, each with how many there are when that is more than one.
pub(super) fn counted(kinds: &[(String, usize)]) -> Vec<String> {
    kinds.iter().map(|(name, n)| if *n > 1 { format!("{name} ({n})") } else { name.clone() }).collect()
}

/// How many names a line of words has before "and n more".
const NAMED: usize = 3;

/// `names`, the first few of them and how many more.
pub(super) fn some_of(names: &[String]) -> String {
    some_by(names, ", ")
}

/// The same for papers' titles: commas are in many, and some fill a line by themselves.
#[cfg_attr(target_arch = "wasm32", expect(dead_code, reason = "nothing is cited in the browser"))]
pub(super) fn some_titles(titles: &[String]) -> String {
    /// How many characters of a title, when it has more than a few over.
    const LONG: usize = 60;
    const OVER: usize = 10;
    let short: Vec<String> = titles.iter().map(|t| if t.chars().count() > LONG + OVER { format!("{}…", t.chars().take(LONG).collect::<String>().trim_end()) } else { t.clone() }).collect();
    some_by(&short, "; ")
}

fn some_by(names: &[String], between: &str) -> String {
    let first = names.iter().take(NAMED).cloned().collect::<Vec<_>>().join(between);
    if names.len() > NAMED { t::library_keys_and_more(first, names.len() - NAMED) } else { first }
}
