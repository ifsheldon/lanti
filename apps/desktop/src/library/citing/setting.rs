//! The default style, a row in Settings ▸ General, with a citation made in it.

use super::picker::{self, Why};
use super::rich::Rich;
use super::sheet::{self, In};
use super::slot::Slot;
use crate::app::App;
use crate::settings::setting_with;
use crate::tokens;
use lanti_library::Entry;
use reader_i18n::t;
use rune::{El, Tx, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use rune_theme_opencode::icons as ic;
use std::path::PathBuf;
use std::sync::Arc;

/// By the style, the item it is shown by, and the items' revision.
pub type Laying = Slot<(In, Option<PathBuf>, u64), (String, Option<Rich>)>;

pub fn poll(s: &mut App) -> bool {
    let changed = s.library.citing.setting.poll();
    if s.settings.open {
        let of = super::usual();
        let key = (of.clone(), super::shown_by(s, 1).pop(), s.library.data_rev);
        if s.library.citing.setting.wants(&key) {
            return changed;
        }
        let entries: Arc<[Entry]> = super::sample(s, 1);
        s.library.citing.setting.want(key, || move || sheet::titled(&of, &entries));
    }
    changed
}

pub fn view(s: &App, k: &Kit) -> Option<El> {
    let tk = tokens::tokens(k.dark);
    let laid = s.library.citing.setting.last();
    let shown = laid.and_then(|r| r.as_ref().ok());
    let title = match laid {
        Some(Ok((title, _))) => title.clone(),
        Some(Err(_)) => super::usual().style,
        None => String::new(),
    };
    let about = match laid {
        Some(Err(why)) => Rich::plain(super::unusable(why)),
        _ => Rich::filled(&t::library_cite_default_about("\u{1}"), &[shown.and_then(|(_, r)| r.clone()).unwrap_or_default()]),
    };
    let about = about.el(k.ty.small, tk.text_muted).wrap();
    // Its name to a screen reader, before the style has one to show.
    let name = if title.is_empty() { t::library_cite_default().to_string() } else { title.clone() };
    let button = Button::new(name)
        .label_with(move |font, ink| row().gap(4.0).center_y().child(text(title).font(font).color(ink).truncate().max_w(260.0)).child(icon(&ic::CHEVRON_DOWN, 12.0).color(ink)))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press(|s: &mut App, tx: &mut Tx| picker::open(s, Why::Default, tx))
        .build(k)
        .key("library-default-style")
        .hit_slop_xy(0.0, 2.0);
    Some(setting_with(k, "citation-style", t::library_cite_default(), Some(about), Some(button)))
}
