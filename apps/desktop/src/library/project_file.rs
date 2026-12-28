//! What is wrong in the project's file (`lanti.toml`; spec 2), over the table: people edit it by hand,
//! and Git leaves its conflict markers in it. The project shows all the same, with what could be
//! read. And the items it relates that aren't there, with a button that takes them out.

use super::backend::moves::{self, Between, Relate, Todo};
use super::{details, kit, notice, reveal_path};
use crate::app::App;
use lanti_library::marker::{Fault, Wrong};
use reader_i18n::t;
use rune::{El, Tx, col, icon, text};
use rune_kit::{Button, ButtonVariant, Kit};
use rune_theme_opencode::icons as ic;

/// How many mistakes are said: a file that went wrong at one place reads wrong at many after it.
const SAID: usize = 3;

fn says(f: &Fault) -> String {
    let what = match &f.wrong {
        Wrong::Conflict => t::library_fault_conflict().to_string(),
        Wrong::Syntax(_) => t::library_fault_syntax().to_string(),
        Wrong::Name => t::library_fault_name().to_string(),
        Wrong::Text(field) => t::library_fault_text(field),
        Wrong::Refs => t::library_fault_refs().to_string(),
        Wrong::RefsOutside(r) => t::library_fault_outside(r),
        Wrong::Related => t::library_fault_related().to_string(),
    };
    t::library_project_file_line(f.line as u64, what)
}

pub fn strip(s: &App, k: &Kit) -> Option<El> {
    let project = &s.library.data.as_ref()?.lib.project;
    let faults = &project.config.faults;
    if faults.is_empty() || !super::ON_DISK {
        return None;
    }
    let c = &k.c;
    let line = |words: String| text(words).font(k.ty.small).color(c.text_muted).wrap();
    let words = col()
        .gap(2.0)
        .child(text(t::library_project_file_wrong(faults.len() as u64, &project.marker)).font(k.ty.small_medium).color(c.text_base).wrap_anywhere())
        .children(faults.iter().take(SAID).map(|f| line(says(f)).selectable(true).selection_color(k.selection())));
    let show = Button::new(details::reveal_words())
        .variant(ButtonVariant::Neutral)
        .on_press(|s: &mut App, tx: &mut Tx| {
            if let Some(file) = s.library.data.as_ref().map(|d| d.lib.project.marker_path()) {
                reveal_path(s, &file, tx);
            }
        })
        .build(k)
        .key("library-reveal-project-file");
    Some(kit::strip("library-project-file", icon(&ic::WARNING, 16.0).color(c.warning.icon), words, k).child(show))
}

/// Items related in it that the project hasn't got.
pub fn missing(s: &App, k: &Kit) -> Option<El> {
    let missing = &s.library.missing.keys;
    if missing.is_empty() || !super::ON_DISK {
        return None;
    }
    let c = &k.c;
    let all = missing.join("\n");
    let words = col()
        .gap(2.0)
        .child(text(t::library_missing_related(notice::some_of(missing))).font(k.ty.small_medium).color(c.text_base).wrap_anywhere())
        .child(text(t::library_missing_related_about()).font(k.ty.small).color(c.text_muted).wrap());
    let forget = Button::new(t::library_forget_related()).variant(ButtonVariant::Neutral).on_press(|s: &mut App, _tx: &mut Tx| forget(s)).build(k).key("library-forget-related");
    Some(kit::strip("library-missing-related", icon(&ic::WARNING, 16.0).color(c.warning.icon).help(all), words, k).child(forget))
}

fn forget(s: &App) {
    if let Some(d) = &s.library.data {
        moves::start(s, Todo::Relate(Relate { root: d.lib.project.root.clone(), how: Between::Forgot, outside: 0 }));
    }
}
