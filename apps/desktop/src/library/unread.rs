//! Folders of the project the scan couldn't read, or didn't find (`ScanProblem`): the papers in
//! them aren't in the table, and a table that is short, or empty, for that reason says so, or
//! they look deleted. A strip over the table when there are other papers, the table's place when
//! there are none; either names the folders, says why, and offers Try again.

use super::why;
use crate::app::App;
use crate::privacy::{self, Pane};
use lanti_library::scan::ScanProblem;
use reader_i18n::t;
use rune::{Align, El, Tx, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, Kit};
use rune_theme_opencode::icons as ic;

/// How many folders are named before "and n more".
const NAMED: usize = 3;

struct Unread {
    title: String,
    about: String,
    /// System Settings can help.
    settings: bool,
    /// Nothing is wrong: the folder isn't there yet, and adding a paper makes it.
    fresh: bool,
}

fn unread(s: &App) -> Option<Unread> {
    let lib = &s.library.data.as_ref()?.lib;
    // Not the folder an add just made, until the scan that follows says it's there.
    let made = |p: &ScanProblem| p.made_by_adding && lib.items.iter().any(|i| i.dir.starts_with(&p.path));
    let hidden: Vec<&ScanProblem> = lib.problems.iter().filter(|p| p.hides_items() && !made(p)).collect();
    let first = hidden.first()?;
    let names: Vec<String> = hidden.iter().take(NAMED).map(|p| p.path.strip_prefix(&lib.project.root).unwrap_or(&p.path).display().to_string()).collect();
    let names = names.join(", ");
    let names = if hidden.len() > NAMED { t::library_keys_and_more(names, hidden.len() - NAMED) } else { names };
    if hidden.iter().all(|p| p.made_by_adding) {
        return Some(Unread { title: t::library_no_refs(names), about: t::library_no_refs_about(t::library_empty()), settings: false, fresh: true });
    }
    let errors: Vec<lanti_library::Error> = hidden.iter().map(|p| lanti_library::Error { os_error: p.os_error, ..lanti_library::Error::new(p.code, p.message.clone()).at(&p.path) }).collect();
    let reason = if first.code == "refs_missing" { t::library_unread_missing().to_string() } else { why::why(&errors[0]) };
    Some(Unread { title: t::library_unread_folders(names), about: t::library_unread_folders_about(reason), settings: errors.iter().any(lanti_library::Error::is_privacy), fresh: false })
}

fn retry(k: &Kit) -> El {
    Button::new(t::library_try_again()).variant(ButtonVariant::Neutral).on_press(|s: &mut App, _tx: &mut Tx| s.library.rescan()).build(k).key("library-unread-retry")
}

/// Over the table, with the papers that were read.
pub fn strip(s: &App, k: &Kit) -> Option<El> {
    let u = unread(s).filter(|_| s.library.data.as_ref().is_some_and(|d| !d.rows.is_empty()))?;
    let c = &k.c;
    let words = col().gap(2.0).grow(1.0).shrink().min_w(0.0).child(text(u.title).font(k.ty.small_medium).color(c.text_base).wrap_anywhere()).child(text(u.about).font(k.ty.small).color(c.text_muted).wrap());
    Some(
        row()
            .key("library-unread")
            .role("status")
            .w_full()
            .gap(8.0)
            .px(12.0)
            .py(6.0)
            .center_y()
            .border_sides([0.0, 0.0, 1.0, 0.0], c.border_weak)
            .child(icon(&ic::WARNING, 16.0).color(c.warning.icon))
            .child(words)
            .children(u.settings.then(|| privacy::button(Pane::Files, "library-unread-settings", k)))
            .child(retry(k)),
    )
}

/// In the table's place, where "No items yet" would be.
pub fn screen(s: &App, k: &Kit) -> Option<El> {
    const W: f32 = 460.0;
    let u = unread(s)?;
    let c = &k.c;
    let add = u.fresh.then(|| Button::new(t::library_add()).variant(ButtonVariant::Neutral).on_press(super::ingest::open_field).build(k).key("library-unread-add"));
    Some(
        col()
            .key("library-unread")
            .w_full()
            .grow(1.0)
            .center()
            .gap(8.0)
            .px(24.0)
            .child(text(u.title).font(rune::TextStyle::new(20.0, 600.0).lh(28.0)).color(c.text_strong).wrap_anywhere().align(Align::Center).max_w(W))
            .child(text(u.about).font(k.ty.ui).color(c.text_muted).wrap().align(Align::Center).max_w(W))
            .child(row().gap(8.0).mt(8.0).flex_wrap().justify_center().children(add).children(u.fresh.then(|| super::import::button(k)).flatten()).children(u.settings.then(|| privacy::button(Pane::Files, "library-unread-settings", k))).child(retry(k))),
    )
}
