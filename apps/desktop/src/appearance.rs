//! Light or dark (Settings ▸ Appearance ▸ Theme): as the system is, or always one of them. The
//! window draws from [`dark`]; what the platform draws (the menus, the file dialogs, a title bar)
//! is told the same through Rune's app-wide colour scheme.
//!
//! `theme` in settings.toml: "light" or "dark"; absent, the system's.

use crate::app::App;
use reader_i18n::t;
use rune::{ColorScheme, El, Tx};
use rune_kit::{Kit, SegmentedControl};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The setting's key in settings.toml.
const KEY: &str = "theme";

/// The choices in the order the setting shows them, with the file's words.
const ALL: [(ColorScheme, Option<&str>); 3] = [(ColorScheme::System, None), (ColorScheme::Light, Some("light")), (ColorScheme::Dark, Some("dark"))];

/// The place in `ALL` of the one chosen; read from the file the first time it's asked for.
static CHOSEN: AtomicUsize = AtomicUsize::new(UNREAD);
const UNREAD: usize = usize::MAX;

pub fn chosen() -> usize {
    match CHOSEN.load(Ordering::Relaxed) {
        UNREAD => read(),
        n => n,
    }
}

/// The file's choice; a word this version doesn't know is the system's, and kept.
fn read() -> usize {
    let word = crate::config::string(KEY);
    let n = word.and_then(|w| ALL.iter().position(|(_, id)| *id == Some(w.as_str()))).unwrap_or(0);
    CHOSEN.store(n, Ordering::Relaxed);
    n
}

/// Whether the window draws dark, when the system's setting is `system_dark`.
pub fn dark(system_dark: bool) -> bool {
    match ALL[chosen()].0 {
        ColorScheme::System => system_dark,
        ColorScheme::Light => false,
        ColorScheme::Dark => true,
    }
}

/// Before a window opens, so its first frame has the title bar to match.
pub fn start() {
    tell();
}

/// settings.toml changed, or was imported.
pub fn reread() {
    read();
    tell();
}

fn tell() {
    if let Some(h) = crate::windows::any_handle() {
        h.set_color_scheme(ALL[chosen()].0);
    }
}

pub fn set(n: usize, tx: &mut Tx) {
    CHOSEN.store(n, Ordering::Relaxed);
    crate::config::set(KEY, ALL[n].1);
    tell();
    tx.instant();
}

/// The choices' names, in `ALL`'s order.
pub fn words() -> [&'static str; 3] {
    [t::mobile_appearance_system(), t::mobile_appearance_light(), t::mobile_appearance_dark()]
}

/// Settings ▸ Appearance's row.
pub fn setting(k: &Kit) -> El {
    let control = SegmentedControl::new(&words(), Some(chosen())).fit().label(t::appearance_theme()).on_pick(|_: &mut App, i, tx: &mut Tx| set(i, tx)).build(k).key("theme");
    crate::settings::setting(k, "theme", t::appearance_theme(), None, Some(control))
}
