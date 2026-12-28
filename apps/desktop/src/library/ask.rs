//! The parts of the library's question dialogs (interaction.md: errors): the question as the
//! title, verbs on the buttons, Return on the one suggested. Esc is Cancel.

use crate::app::App;
use reader_i18n::t;
use rune::{El, IntoPressHandler, row};
use rune_kit::{Button, ButtonVariant, Dialog, Kit};

/// The question `title`, and `about` it in a sentence or two. Either can have a name in it that is one
/// long word.
pub(super) fn dialog(key: &'static str, title: impl Into<String>, about: Option<String>, close: fn(&mut App), k: &Kit) -> Dialog {
    crate::chrome::dialog(key, title, about, k).width(480.0).fit().open(true).on_close(close)
}

/// The row of buttons at its foot.
pub(super) fn buttons() -> El {
    row().w_full().padding(16.0).gap(8.0).center_y()
}

pub(super) fn cancel(key: &'static str, close: fn(&mut App), k: &Kit) -> El {
    Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(close).build(k).key(key)
}

/// The answer suggested.
pub(super) fn submit<M>(key: &'static str, words: impl Into<String>, go: impl IntoPressHandler<M>, k: &Kit) -> El {
    Button::new(words).variant(ButtonVariant::Submit).shortcut("↩").on_press(go).build(k).key(key).default_button().autofocus()
}
